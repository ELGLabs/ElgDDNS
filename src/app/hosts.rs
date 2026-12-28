//! The CLI and dashboard share the same review and persistence rules.
use super::{Input, Session, Wizard, create_key, now, read_cache, save_cache};
use elgddns::{
    cloudflare::Cloudflare,
    dns::{Change, Family, Host},
    http::{Result, Token, public_ip},
    storage::{Item, Storage},
    sync::{Draft, State, shared_lookup},
    vault::{MAX_HOSTS, ManagedHost},
};
use std::sync::Arc;

const FULL: &str = "A vault can manage up to 16 hostnames.";
const DUPLICATE: &str = "Duplicate hostname. Each name can only be managed once.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HostAction {
    Add,
    Edit,
    Remove,
}

impl HostAction {
    pub fn available(self, count: usize) -> bool {
        match self {
            Self::Add => count < MAX_HOSTS,
            Self::Edit => count > 0,
            Self::Remove => count > 1,
        }
    }
}

fn parse_names(input: &str, existing: &[ManagedHost], replace: Option<usize>) -> Result<Vec<Host>> {
    let mut names = Vec::new();
    for part in input.split(',') {
        let host: Host = part.parse()?;
        if names.contains(&host)
            || existing
                .iter()
                .enumerate()
                .any(|(i, h)| Some(i) != replace && h.profile.hostname == host.as_str())
        {
            return Err(DUPLICATE);
        }
        names.push(host);
        if replace.is_some() && names.len() > 1 {
            return Err("Edit one hostname at a time. Use Add to manage more names.");
        }
        if existing.len() + names.len() - usize::from(replace.is_some()) > MAX_HOSTS {
            return Err(FULL);
        }
    }
    Ok(names)
}

fn review(
    ui: &mut impl Wizard,
    drafts: &[Draft],
    replacing: Option<&str>,
    upgrading: bool,
) -> Result<bool> {
    let count = drafts.len();
    for (i, draft) in drafts.iter().enumerate() {
        let mut lines = vec![format!("Host   {}", draft.host.as_str())];
        for (ip, change) in &draft.changes {
            let family = Family::of(*ip);
            lines.push(match change {
                Change::Create => format!("Create {family} {ip} (DNS only, public)"),
                Change::Update { previous, .. } => format!("Update {family} {previous} -> {ip}"),
                Change::Keep(_) => format!("Keep   {family} {ip}"),
            });
        }
        for target in &draft.deferred {
            lines.push(format!(
                "Keep   {} (IP unavailable, retry next sync)",
                target.family
            ));
        }
        if let Some(old) = replacing
            && old != draft.host.as_str()
        {
            lines.push(format!(
                "Stop syncing {old}. Its DNS records stay in place."
            ));
        }
        if upgrading && i + 1 == count {
            lines.push(
                "Older builds cannot read multiple names. Update your timer or worker first."
                    .into(),
            );
        }
        let title = if count == 1 {
            "Apply DNS and encrypt settings?".into()
        } else if i + 1 < count {
            lines.push("Nothing changes until the last confirmation.".into());
            format!("Review {}/{} and continue?", i + 1, count)
        } else {
            format!("Apply all {count} and encrypt settings?")
        };
        if !ui.confirm(&title, &lines)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn connect(
    ui: &mut impl Wizard,
    existing: &[ManagedHost],
    selected: Option<&ManagedHost>,
    replace: Option<usize>,
) -> Result<Option<(Vec<Draft>, Arc<Token>)>> {
    if !HostAction::Add.available(existing.len()) && replace.is_none() {
        return Err(FULL);
    }
    let replacing = replace.map(|i| existing[i].profile.hostname.as_str());
    let names = loop {
        let input = if let Some(old) = replacing {
            ui.ask(
                "Hostname",
                &format!("Enter keeps {old}. Type one name to replace it."),
                Input::OptionalText,
            )?
        } else {
            ui.ask(
                "Hostname",
                "Separate full names with commas, e.g. example.com, home.example.com, nas.example.net.",
                Input::Text,
            )?
        };
        let names = if input.is_empty() {
            replacing.unwrap_or("")
        } else {
            &input
        };
        match parse_names(names, existing, replace) {
            Ok(names) => break names,
            Err(error) => ui.retry("Check the list and enter the names again.", error)?,
        }
    };
    let upgrading = existing.len() == 1 && replace.is_none();
    'token: loop {
        let input = if let Some(current) = selected {
            let hint = format!(
                "Enter reuses the token for {}. Or paste a token for these names.",
                current.profile.hostname
            );
            ui.ask("Cloudflare API token", &hint, Input::OptionalSecret)?
        } else {
            ui.ask(
                "Cloudflare API token",
                "Grant Zone Read and DNS Write for the listed zones only. Input is hidden.",
                Input::Secret,
            )?
        };
        let token = match selected {
            Some(current) if input.is_empty() => Arc::clone(&current.token),
            _ => match Token::new(input) {
                Ok(token) => Arc::new(token),
                Err(error) => {
                    ui.retry("Enter the token again. Your names are kept.", error)?;
                    continue;
                }
            },
        };
        let api = Cloudflare::new(&token);
        let lookup = shared_lookup(public_ip);
        let mut drafts = Vec::with_capacity(names.len());
        for host in &names {
            let message = format!("Checking {} with Cloudflare...", host.as_str());
            match ui.working(&message, || {
                Draft::inspect_edit(
                    &api,
                    host.clone(),
                    &lookup,
                    replace.map(|i| &existing[i].profile),
                )
            }) {
                Ok(draft) => drafts.push(draft),
                Err(error) => {
                    ui.retry(
                        &format!(
                            "Could not check {}. Retry to enter the token again.",
                            host.as_str()
                        ),
                        error,
                    )?;
                    continue 'token;
                }
            }
        }
        return Ok(review(ui, &drafts, replacing, upgrading)?.then_some((drafts, token)));
    }
}

impl Session {
    pub fn setup(
        storage: &Storage,
        ui: &mut impl Wizard,
        previous: Option<(&Self, HostAction, usize)>,
    ) -> Result<Option<Self>> {
        let (session, action, index) = match previous {
            Some((session, action, index)) => (Some(session), action, index),
            None => (None, HostAction::Add, 0),
        };
        let existing = session.map_or(&[][..], |s| s.hosts.as_slice());
        let selected = existing.get(index);
        if session.is_some() && selected.is_none() {
            return Err("Select a saved hostname.");
        }
        let replace = (action == HostAction::Edit).then_some(index);
        let batch = if action == HostAction::Remove {
            if !action.available(existing.len()) {
                return Err(
                    "Keep one hostname. Use Edit to change the last name or Timer to stop sync.",
                );
            }
            if !ui.confirm(
                "Stop syncing this hostname?",
                &[
                    existing[index].profile.hostname.clone(),
                    "Remove only from this device. Cloudflare records stay in place.".into(),
                ],
            )? {
                return Ok(None);
            }
            None
        } else {
            let Some(batch) = connect(ui, existing, selected, replace)? else {
                return Ok(None);
            };
            Some(batch)
        };

        let lock = storage.lock()?;
        if storage.read(Item::Vault)?.as_deref() != session.map(|s| s.stored.as_slice()) {
            return Err("Settings changed in another process. Reopen elgddns.");
        }
        let key = match session {
            Some(session) => Arc::clone(&session.key),
            None => Arc::new(create_key(ui)?),
        };
        // A background run may have finished while the user was reviewing.
        let mut state = if session.is_some() {
            read_cache(storage, existing)?
        } else {
            State::default()
        };
        let mut hosts = existing.to_vec();
        if action != HostAction::Add {
            hosts.remove(index);
        }
        state.last_background = None;
        if let Some((drafts, token)) = batch {
            key.check_capacity(hosts.len() + drafts.len())?;
            let (profiles, fresh) = ui.working("Synchronizing DNS...", || {
                Draft::confirm_all(drafts, &Cloudflare::new(&token), now())
            })?;
            let at = replace.unwrap_or(hosts.len());
            hosts.splice(
                at..at,
                profiles.into_iter().map(|profile| ManagedHost {
                    profile,
                    token: Arc::clone(&token),
                }),
            );
            state.merge(fresh);
        }
        state.bind(hosts.iter().map(|h| &h.profile));
        let stored = key.seal(&hosts)?;
        lock.save(Item::Vault, &stored).map_err(|_| {
            if action == HostAction::Remove {
                "Could not save the vault. Reopen elgddns to check your settings."
            } else {
                "DNS applied, but saving the vault failed. Check your storage."
            }
        })?;
        save_cache(&lock, &state).map_err(
            |_| "Settings saved, but local status could not be updated. Reopen elgddns.",
        )?;
        let unattended = session.map_or_else(
            || !crate::container::active() && !crate::container::service() && key.cache_for_boot(),
            |old| old.unattended,
        );
        Ok(Some(Self {
            key,
            stored,
            hosts,
            state,
            unattended,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elgddns::sync::Profile;
    use zeroize::Zeroizing;

    #[test]
    fn parse_full_names_before_contacting_cloudflare() {
        let parsed = parse_names(
            " EXAMPLE.com., home.Example.com, nas.example.net ",
            &[],
            None,
        )
        .unwrap();
        assert_eq!(
            parsed.iter().map(Host::as_str).collect::<Vec<_>>(),
            ["example.com", "home.example.com", "nas.example.net"]
        );
        for input in [
            "",
            "example.com,",
            "example.com,,nas.example.com",
            "foo",
            "*.example.net",
            "home.example.com, HOME.example.com.",
        ] {
            assert!(parse_names(input, &[], None).is_err());
        }
        let all = (0..=MAX_HOSTS)
            .map(|n| format!("h{n}.example.com"))
            .collect::<Vec<_>>();
        assert_eq!(parse_names(&all.join(","), &[], None), Err(FULL));
        assert_eq!(
            parse_names(&all[..MAX_HOSTS].join(","), &[], None)
                .unwrap()
                .len(),
            MAX_HOSTS
        );
    }

    #[test]
    fn only_the_edited_name_may_be_reused() {
        let existing = ["home.example.com", "example.org"].map(|name| ManagedHost {
            profile: Profile {
                hostname: name.into(),
                zone: "z".into(),
                targets: vec![],
            },
            token: Arc::new(
                Token::new(Zeroizing::new("fixture_only_token_000000".into())).unwrap(),
            ),
        });
        assert!(parse_names("HOME.EXAMPLE.COM.", &existing, Some(0)).is_ok());
        assert_eq!(
            parse_names("HOME.EXAMPLE.COM.", &existing, Some(1)),
            Err(DUPLICATE)
        );
        assert!(parse_names("a.example.com,b.example.com", &existing, Some(0)).is_err());
        assert_eq!(
            parse_names("other.example.org,EXAMPLE.org.", &existing, None),
            Err(DUPLICATE)
        );
    }
}

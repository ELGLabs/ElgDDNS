//! Application state shared by interactive and scheduled invocations.
use elgddns::{
    cloudflare::Cloudflare,
    dns::{Change, Family, Host},
    http::{Result, Token, public_ip},
    storage::{Guard, Item, Storage},
    sync::{Draft, Outcome, Profile, State, Status, reconcile},
    vault::Key,
};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

pub trait Wizard {
    fn ask(&mut self, label: &'static str, hint: &str, secret: bool) -> Result<Zeroizing<String>>;
    fn unlock(&mut self) -> Result<Zeroizing<String>> {
        self.ask(
            "Vault passphrase",
            "Unlock the local vault to continue.",
            true,
        )
    }
    fn confirm(&mut self, title: &str, lines: &[String]) -> Result<bool>;
    fn progress(&mut self, message: &str) -> Result<()>;

    // CLI jobs stay on the calling thread. A TUI may service its event loop
    // until the same operation finishes.
    fn working<T: Send>(
        &mut self,
        message: &str,
        job: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        self.progress(message)?;
        job()
    }
}

pub struct Session {
    pub(crate) key: Arc<Key>,
    token: Token,
    stored: Vec<u8>,
    pub profile: Profile,
    pub state: State,
    pub unattended: bool,
}

/// One-off CLI runs can reuse the cache. Every due background run checks
/// the provider, even if the WAN address has not changed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    Once,
    Background,
    #[cfg(feature = "tui")]
    Manual,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(crate) fn read_cache(storage: &Storage, profile: &Profile) -> Result<State> {
    let mut state: State = storage
        .read(Item::State)?
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or_default();
    state.bind(std::iter::once(profile));
    Ok(state)
}

fn save_cache(lock: &Guard<'_>, state: &State) -> Result<()> {
    let bytes = serde_json::to_vec(state).map_err(|_| "Could not encode local DNS state.")?;
    lock.save(Item::State, &bytes)
}

fn create_key(ui: &mut impl Wizard) -> Result<Key> {
    if !crate::container::active()
        && !crate::container::service()
        && let Some(key) = Key::native()?
    {
        return Ok(key);
    }
    let pass = ui.ask(
        "Vault passphrase",
        "No device key store detected. Use at least 12 characters.",
        true,
    )?;
    let again = ui.ask(
        "Repeat passphrase",
        "Keep it safe. You may need it again after reboot.",
        true,
    )?;
    if pass != again {
        return Err("Passphrases did not match.");
    }
    ui.working("Protecting local credentials...", || Key::password(&pass))
}

impl Session {
    pub fn open(storage: &Storage, ui: &mut impl Wizard) -> Result<Option<Self>> {
        let Some(stored) = storage.read(Item::Vault)? else {
            return Ok(None);
        };
        let (key, token, profile) = Key::open(&stored, || ui.unlock())?;
        let unattended =
            !crate::container::active() && !crate::container::service() && key.cache_for_boot();
        let state = read_cache(storage, &profile)?;
        Ok(Some(Self {
            key: Arc::new(key),
            token,
            stored,
            profile,
            state,
            unattended,
        }))
    }

    pub fn protection(&self) -> &'static str {
        self.key.method()
    }

    pub fn setup(
        storage: &Storage,
        ui: &mut impl Wizard,
        previous: Option<&Self>,
    ) -> Result<Option<Self>> {
        let name = ui.ask(
            "Hostname",
            "Enter the full name, for example home.example.com.",
            false,
        )?;
        let host: Host = name.parse()?;
        let token = Token::new(ui.ask(
            "Cloudflare API token",
            "Limit it to this zone with Zone Read and DNS Write. Input is hidden.",
            true,
        )?)?;
        let api = Cloudflare::new(&token);
        let draft = ui.working(
            "Checking Cloudflare and detecting public addresses...",
            || Draft::inspect(&api, host, public_ip),
        )?;
        let mut preview = vec![format!("Host   {}", draft.host.as_str())];
        for (ip, change) in &draft.changes {
            let family = Family::of(*ip);
            preview.push(match change {
                Change::Create => format!("Create {family} {ip} (DNS only, public)"),
                Change::Update { previous, .. } => format!("Update {family} {previous} -> {ip}"),
                Change::Keep(_) => format!("Keep   {family} {ip}"),
            });
        }
        if previous.is_some() {
            preview.push("Replaces local settings. No DNS records will be deleted.".into());
        }
        if !ui.confirm("Apply DNS and encrypt settings?", &preview)? {
            return Ok(None);
        }
        let lock = storage.lock()?;
        if storage.read(Item::Vault)?.as_deref() != previous.map(|s| s.stored.as_slice()) {
            return Err("Settings changed in another process. Reopen elgddns.");
        }
        let key = match previous {
            Some(session) => Arc::clone(&session.key),
            None => Arc::new(create_key(ui)?),
        };
        let (profile, state) = ui.working("Synchronizing DNS...", || draft.confirm(&api, now()))?;
        let stored = key.seal(&token, &profile)?;
        lock.save(Item::Vault, &stored)
            .map_err(|_| "DNS applied, but saving the vault failed. Check your storage.")?;
        save_cache(&lock, &state)?;
        let unattended =
            !crate::container::active() && !crate::container::service() && key.cache_for_boot();
        Ok(Some(Self {
            key,
            token,
            stored,
            profile,
            state,
            unattended,
        }))
    }

    pub fn sync(&mut self, storage: &Storage, kind: SyncKind) -> Result<Vec<Outcome>> {
        let lock = storage.lock()?;
        self.sync_locked(storage, &lock, kind)
    }

    pub fn worker(storage: &Storage, previous: Option<&Session>) -> Result<Self> {
        let stored = storage.read(Item::Vault)?.ok_or("No saved profile.")?;
        let (key, token, profile) = match previous {
            Some(session) => session.key.reopen(&stored)?,
            None => Key::open_for_worker(&stored, std::io::stdin().lock())?,
        };
        Ok(Self {
            key: Arc::new(key),
            token,
            stored,
            profile,
            state: State::default(),
            unattended: false,
        })
    }

    pub fn changed(&self, storage: &Storage) -> Result<bool> {
        Ok(storage.read(Item::Vault)?.as_deref() != Some(self.stored.as_slice()))
    }

    pub fn sync_locked(
        &mut self,
        storage: &Storage,
        lock: &Guard<'_>,
        kind: SyncKind,
    ) -> Result<Vec<Outcome>> {
        if self.changed(storage)? {
            return Err("Settings changed. Reopen elgddns.");
        }
        self.state = read_cache(storage, &self.profile)?;
        let prior_failures = self.state.failed.len();
        let results = reconcile(
            &Cloudflare::new(&self.token),
            &self.profile,
            &mut self.state,
            public_ip,
            now(),
            kind != SyncKind::Once,
        )?;
        if kind == SyncKind::Background
            && !results.is_empty()
            && results.iter().all(|o| o.result.is_ok())
        {
            self.state.last_background = Some(now());
        }
        if prior_failures != self.state.failed.len()
            || results
                .iter()
                .any(|o| matches!(o.result, Ok((_, Status::Updated | Status::Verified))))
        {
            save_cache(lock, &self.state)?;
        }
        Ok(results)
    }
}

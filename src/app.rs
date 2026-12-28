//! Application state shared by interactive and scheduled invocations.
use elgddns::{
    cloudflare::Cloudflare,
    http::{Result, public_ip},
    storage::{Guard, Item, Storage},
    sync::{Outcome, State, Status, reconcile, shared_lookup},
    vault::{Key, ManagedHost},
};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

mod hosts;
pub use hosts::HostAction;
pub const CANCEL: &str = "Cancelled.";

#[derive(Clone, Copy)]
pub enum Input {
    Text,
    Secret,
    OptionalText,
    OptionalSecret,
}

impl Input {
    pub fn hidden(self) -> bool {
        matches!(self, Self::Secret | Self::OptionalSecret)
    }
}

pub fn pasted_line(data: &str, remaining: usize) -> Result<&str> {
    let line = data
        .strip_suffix("\r\n")
        .or_else(|| data.strip_suffix(['\n', '\r']))
        .unwrap_or(data);
    if line.is_empty() || line.chars().any(char::is_control) {
        return Err("Paste one non-empty line.");
    }
    if line.len() > remaining {
        return Err("Input too long.");
    }
    Ok(line)
}

pub trait Wizard {
    fn ask(&mut self, label: &'static str, hint: &str, input: Input) -> Result<Zeroizing<String>>;
    fn unlock(&mut self) -> Result<Zeroizing<String>> {
        self.ask(
            "Vault passphrase",
            "Unlock the local vault to continue.",
            Input::Secret,
        )
    }
    fn confirm(&mut self, title: &str, lines: &[String]) -> Result<bool>;
    /// Retry only the failed step, before any DNS writes have started.
    fn retry(&mut self, prompt: &str, error: &'static str) -> Result<()>;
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
    stored: Vec<u8>,
    pub hosts: Vec<ManagedHost>,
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

pub(crate) fn read_cache(storage: &Storage, hosts: &[ManagedHost]) -> Result<State> {
    let mut state: State = storage
        .read(Item::State)?
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or_default();
    state.bind(hosts.iter().map(|h| &h.profile));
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
    loop {
        let pass = ui.ask(
            "Vault passphrase",
            "No device key store detected. Use at least 12 characters.",
            Input::Secret,
        )?;
        if let Err(error) = Key::validate_password(&pass) {
            ui.retry("Choose another vault passphrase.", error)?;
            continue;
        }
        let again = ui.ask(
            "Repeat passphrase",
            "Keep it safe. You may need it again after reboot.",
            Input::Secret,
        )?;
        if pass == again {
            return ui.working("Protecting local credentials...", || Key::password(&pass));
        }
        ui.retry(
            "Enter the vault passphrase again.",
            "Passphrases did not match.",
        )?;
    }
}

impl Session {
    pub fn open(storage: &Storage, ui: &mut impl Wizard) -> Result<Option<Self>> {
        let Some(stored) = storage.read(Item::Vault)? else {
            return Ok(None);
        };
        let (key, hosts) = Key::open(&stored, || ui.unlock())?;
        let unattended =
            !crate::container::active() && !crate::container::service() && key.cache_for_boot();
        let state = read_cache(storage, &hosts)?;
        Ok(Some(Self {
            key: Arc::new(key),
            stored,
            hosts,
            state,
            unattended,
        }))
    }

    pub fn protection(&self) -> &'static str {
        self.key.method()
    }

    pub fn sync(&mut self, storage: &Storage, kind: SyncKind) -> Result<Vec<Outcome>> {
        let lock = storage.lock()?;
        self.sync_locked(storage, &lock, kind)
    }

    pub fn worker(storage: &Storage, previous: Option<&Session>) -> Result<Self> {
        let stored = storage.read(Item::Vault)?.ok_or("No saved profile.")?;
        let (key, hosts) = match previous {
            Some(session) => session.key.reopen(&stored)?,
            None => Key::open_for_worker(&stored, std::io::stdin().lock())?,
        };
        Ok(Self {
            key: Arc::new(key),
            stored,
            hosts,
            state: State::default(),
            unattended: false,
        })
    }

    pub fn changed(&self, storage: &Storage) -> Result<bool> {
        Ok(storage.read(Item::Vault)?.as_deref() != Some(self.stored.as_slice()))
    }

    /// Read both halves of the dashboard snapshot before replacing either.
    /// A vault written by a different installation needs an explicit unlock.
    #[cfg(feature = "tui")]
    pub fn refresh(&mut self, storage: &Storage) -> Result<bool> {
        let stored = storage
            .read(Item::Vault)?
            .ok_or("Vault removed. Reopen elgddns.")?;
        if stored == self.stored {
            self.state = read_cache(storage, &self.hosts)?;
            return Ok(false);
        }
        let (key, hosts) = self
            .key
            .reopen(&stored)
            .map_err(|_| "Vault changed. Reopen elgddns to unlock it.")?;
        let state = read_cache(storage, &hosts)?;
        self.key = Arc::new(key);
        self.hosts = hosts;
        self.state = state;
        self.stored = stored;
        Ok(true)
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
        self.state = read_cache(storage, &self.hosts)?;
        let prior_failures = self.state.failed.len();
        let lookup = shared_lookup(public_ip);
        let mut results = Vec::with_capacity(self.hosts.len());
        for host in &self.hosts {
            results.extend(reconcile(
                &Cloudflare::new(&host.token),
                &host.profile,
                &mut self.state,
                &lookup,
                now(),
                kind != SyncKind::Once,
            )?);
        }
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

#[cfg(test)]
#[test]
fn clipboard_accepts_one_complete_line_within_the_remaining_limit() {
    for suffix in ["", "\n", "\r", "\r\n"] {
        let text = format!("sample{suffix}");
        assert_eq!(pasted_line(&text, 6), Ok("sample"));
    }
    for input in ["", "\n", "x\n\n", "a\nb", "a\tb", "a\0b", "toolong"] {
        assert!(pasted_line(input, 6).is_err());
    }
    assert_eq!(pasted_line("  abc ", 6), Ok("  abc "));
}

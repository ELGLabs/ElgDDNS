//! Shared setup and reconciliation, without terminal or file I/O.
use crate::{
    cloudflare::Provider,
    dns::{Change, Family, Host, plan},
    http::Result,
};
use pbkdf2::sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};
use std::{net::IpAddr, sync::OnceLock};

pub const RECHECK_SECS: u64 = 6 * 60 * 60;
const CHANGED: &str = "DNS changed during setup. Review the new values and try again.";

#[derive(Clone, Serialize, Deserialize)]
pub struct Target {
    pub family: Family,
    pub id: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Profile {
    pub hostname: String,
    pub zone: String,
    pub targets: Vec<Target>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct State {
    pub entries: Vec<Entry>,
    /// A failed check leaves the last known good IP and time intact, but
    /// the next one-off check must retry it instead of using the cache.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<String>,
    /// Completion time of the last successful automatic sync. Manual
    /// checks never update it. Older caches do not have this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_background: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub ip: IpAddr,
    pub verified: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Updated,
    Verified,
    Cached,
}

impl Status {
    pub fn text(self) -> &'static str {
        match self {
            Self::Updated => "Updated",
            Self::Verified => "Verified",
            Self::Cached => "Unchanged",
        }
    }
}

pub struct Outcome {
    pub hostname: String,
    pub family: Family,
    pub result: Result<(IpAddr, Status)>,
}

/// All names in one run see the same WAN address (or the same lookup
/// failure). Skip families that no selected record needs.
pub fn shared_lookup(
    lookup: impl Fn(Family) -> Result<IpAddr>,
) -> impl Fn(Family) -> Result<IpAddr> {
    let v4 = OnceLock::new();
    let v6 = OnceLock::new();
    move |family| {
        let cell = match family {
            Family::V4 => &v4,
            Family::V6 => &v6,
        };
        *cell.get_or_init(|| lookup(family))
    }
}

pub struct Draft {
    pub host: Host,
    zone: String,
    pub changes: Vec<(IpAddr, Change)>,
    pub deferred: Vec<Target>,
}

impl Draft {
    pub fn inspect(
        api: &impl Provider,
        host: Host,
        lookup: impl Fn(Family) -> Result<IpAddr>,
    ) -> Result<Self> {
        Self::inspect_edit(api, host, lookup, None)
    }

    pub fn inspect_edit(
        api: &impl Provider,
        host: Host,
        lookup: impl Fn(Family) -> Result<IpAddr>,
        previous: Option<&Profile>,
    ) -> Result<Self> {
        let zone = api.zone(&host)?;
        let records = api.records(&zone, &host)?;
        let previous = previous.filter(|p| p.hostname == host.as_str() && p.zone == zone);
        let has_ip = records
            .iter()
            .any(|r| matches!(r.kind.as_str(), "A" | "AAAA"));
        let mut changes = Vec::new();
        let mut deferred = Vec::new();
        for family in [Family::V4, Family::V6] {
            // Existing sites keep their current address families. Never add an
            // AAAA next to an A just because this client has IPv6 connectivity.
            if has_ip && !records.iter().any(|r| r.kind == family.kind()) {
                continue;
            }
            let Ok(ip) = lookup(family) else {
                // A token edit during an outage must not unmanage a known
                // record or adopt a replacement without a visible review.
                if let Some(target) =
                    previous.and_then(|p| p.targets.iter().find(|t| t.family == family))
                {
                    check_deferred(&records, target)?;
                    deferred.push(target.clone());
                }
                continue;
            };
            if Family::of(ip) != family {
                return Err("Unexpected public IP family.");
            }
            changes.push((ip, plan(&host, ip, &records, None)?));
        }
        if changes.is_empty() && deferred.is_empty() {
            return Err("No matching public IP found. Check your network and DNS record types.");
        }
        Ok(Self {
            host,
            zone,
            changes,
            deferred,
        })
    }

    fn validate(&self, api: &impl Provider) -> Result<()> {
        let current = api.records(&self.zone, &self.host)?;
        for target in &self.deferred {
            check_deferred(&current, target)?;
        }
        for (ip, change) in &self.changes {
            if plan(&self.host, *ip, &current, None)? != *change {
                return Err(CHANGED);
            }
        }
        Ok(())
    }

    /// Recheck the full approved batch before the first Cloudflare write.
    /// Remote updates are separate requests and cannot be rolled back safely.
    pub fn confirm_all(
        drafts: Vec<Self>,
        api: &impl Provider,
        now: u64,
    ) -> Result<(Vec<Profile>, State)> {
        for draft in &drafts {
            draft.validate(api)?;
        }
        let mut profiles = Vec::with_capacity(drafts.len());
        let mut state = State::default();
        for draft in drafts {
            let profile = draft.apply(api, now, &mut state).map_err(|error| {
                if profiles.is_empty() {
                    error
                } else {
                    "Some names were applied. Local settings unchanged. Review DNS and retry."
                }
            })?;
            profiles.push(profile);
        }
        Ok((profiles, state))
    }

    pub fn confirm(self, api: &impl Provider, now: u64) -> Result<(Profile, State)> {
        self.validate(api)?;
        let mut state = State::default();
        Ok((self.apply(api, now, &mut state)?, state))
    }

    fn apply(self, api: &impl Provider, now: u64, state: &mut State) -> Result<Profile> {
        let mut profile = Profile {
            hostname: self.host.as_str().to_owned(),
            zone: self.zone,
            targets: vec![],
        };
        for (ip, change) in self.changes {
            let id = api
                .apply(&profile.zone, &self.host, ip, &change)
                .map_err(|error| {
                    if profile.targets.is_empty() {
                        error
                    } else {
                        "One record was saved, but another failed. Review DNS and run setup again."
                    }
                })?;
            state.verify(&profile.zone, &id, ip, now);
            profile.targets.push(Target {
                family: Family::of(ip),
                id,
            });
        }
        for target in self.deferred {
            state.failed.push(State::key(&profile.zone, &target.id));
            profile.targets.push(target);
        }
        profile.targets.sort_by_key(|t| t.family == Family::V6);
        Ok(profile)
    }
}

fn check_deferred(records: &[crate::dns::Record], target: &Target) -> Result<()> {
    let mut matching = records.iter().filter(|r| r.kind == target.family.kind());
    if matching.next().is_none_or(|r| r.id != target.id)
        || matching.next().is_some()
        || records.iter().any(|r| r.kind == "CNAME")
    {
        return Err(CHANGED);
    }
    Ok(())
}

impl State {
    /// Keep the last verified address of deferred records. Updated records
    /// replace their cached values and clear any earlier failure flags.
    pub fn merge(&mut self, fresh: Self) {
        for entry in fresh.entries {
            self.entries.retain(|old| old.id != entry.id);
            self.failed.retain(|key| *key != entry.id);
            self.entries.push(entry);
        }
        for id in fresh.failed {
            if !self.failed.contains(&id) {
                self.failed.push(id);
            }
        }
    }

    // Scope the cache without putting hostnames or zone IDs in state.json.
    fn key(zone: &str, id: &str) -> String {
        let digest = Sha256::new()
            .chain_update(zone)
            .chain_update([0])
            .chain_update(id)
            .finalize();
        use std::fmt::Write;
        let mut key = String::with_capacity(64);
        for byte in digest {
            write!(key, "{byte:02x}").unwrap();
        }
        key
    }

    /// The old cache stored plain record IDs for just one hostname.
    /// Only map those IDs while there is exactly one original profile.
    pub fn bind<'a>(&mut self, profiles: impl Iterator<Item = &'a Profile> + Clone) {
        let single = profiles.clone().count() == 1;
        let mut entries = Vec::new();
        let mut failed = Vec::new();
        for profile in profiles {
            for target in &profile.targets {
                let key = Self::key(&profile.zone, &target.id);
                if self.failed.contains(&key) {
                    failed.push(key.clone());
                }
                if let Some(index) = self.entries.iter().position(|e| {
                    (e.id == key || (single && e.id == target.id))
                        && Family::of(e.ip) == target.family
                }) {
                    let mut entry = self.entries.swap_remove(index);
                    entry.id = key;
                    entries.push(entry);
                }
            }
        }
        self.entries = entries;
        self.failed = failed;
    }

    pub fn failed(&self, zone: &str, id: &str) -> bool {
        !self.failed.is_empty() && self.failed.contains(&Self::key(zone, id))
    }

    pub fn get(&self, zone: &str, id: &str) -> Option<&Entry> {
        let id = Self::key(zone, id);
        self.entries.iter().find(|entry| entry.id == id)
    }

    fn verify(&mut self, zone: &str, id: &str, ip: IpAddr, verified: u64) {
        let id = Self::key(zone, id);
        self.failed.retain(|key| *key != id);
        self.entries.retain(|entry| entry.id != id);
        self.entries.push(Entry { id, ip, verified });
    }

    fn fresh(&self, zone: &str, id: &str, ip: IpAddr, now: u64) -> bool {
        !self.failed(zone, id)
            && self.get(zone, id).is_some_and(|entry| {
                entry.ip == ip
                    && now
                        .checked_sub(entry.verified)
                        .is_some_and(|age| age < RECHECK_SECS)
            })
    }
}

/// Reconcile each family independently. A failed lookup or write never
/// advances its verification timestamp. Fetch the record list at most once.
pub fn reconcile(
    api: &impl Provider,
    profile: &Profile,
    state: &mut State,
    lookup: impl Fn(Family) -> Result<IpAddr>,
    now: u64,
    force: bool,
) -> Result<Vec<Outcome>> {
    let host: Host = profile.hostname.parse()?;
    let mut snapshot = None;
    let mut outcomes = Vec::new();
    for target in &profile.targets {
        let result = (|| {
            let ip = lookup(target.family)?;
            if Family::of(ip) != target.family || !crate::dns::publishable(ip) {
                return Err("Invalid public address. DNS left unchanged.");
            }
            if !force && state.fresh(&profile.zone, &target.id, ip, now) {
                return Ok((ip, Status::Cached));
            }
            let records = snapshot
                .get_or_insert_with(|| api.records(&profile.zone, &host))
                .as_ref()
                .map_err(|e| *e)?;
            let change = plan(&host, ip, records, Some(&target.id))?;
            let status = match &change {
                Change::Keep(_) => Status::Verified,
                Change::Update { .. } => {
                    api.apply(&profile.zone, &host, ip, &change)?;
                    Status::Updated
                }
                Change::Create => return Err(CHANGED),
            };
            state.verify(&profile.zone, &target.id, ip, now);
            Ok((ip, status))
        })();
        if result.is_err() && !state.failed(&profile.zone, &target.id) {
            state.failed.push(State::key(&profile.zone, &target.id));
        }
        outcomes.push(Outcome {
            hostname: profile.hostname.clone(),
            family: target.family,
            result,
        });
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests;

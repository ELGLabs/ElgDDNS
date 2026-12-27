//! Shared setup and reconciliation, without terminal or file I/O.
use crate::{
    cloudflare::Provider,
    dns::{Change, Family, Host, plan},
    http::Result,
};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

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
    pub family: Family,
    pub result: Result<(IpAddr, Status)>,
}

pub struct Draft {
    pub host: Host,
    zone: String,
    pub changes: Vec<(IpAddr, Change)>,
}

impl Draft {
    pub fn inspect(
        api: &impl Provider,
        host: Host,
        lookup: impl Fn(Family) -> Result<IpAddr>,
    ) -> Result<Self> {
        let zone = api.zone(&host)?;
        let records = api.records(&zone, &host)?;
        let has_ip = records
            .iter()
            .any(|r| matches!(r.kind.as_str(), "A" | "AAAA"));
        let mut changes = Vec::new();
        for family in [Family::V4, Family::V6] {
            // Existing sites keep their current address families. Never add an
            // AAAA next to an A just because this client has IPv6 connectivity.
            if has_ip && !records.iter().any(|r| r.kind == family.kind()) {
                continue;
            }
            let Ok(ip) = lookup(family) else { continue };
            if Family::of(ip) != family {
                return Err("Unexpected public IP family.");
            }
            changes.push((ip, plan(&host, ip, &records, None)?));
        }
        if changes.is_empty() {
            return Err("No matching public IP found. Check your network and DNS record types.");
        }
        Ok(Self {
            host,
            zone,
            changes,
        })
    }

    pub fn confirm(self, api: &impl Provider, now: u64) -> Result<(Profile, State)> {
        let current = api.records(&self.zone, &self.host)?;
        for (ip, change) in &self.changes {
            if plan(&self.host, *ip, &current, None)? != *change {
                return Err(CHANGED);
            }
        }
        let mut profile = Profile {
            hostname: self.host.as_str().to_owned(),
            zone: self.zone,
            targets: vec![],
        };
        let mut state = State::default();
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
            profile.targets.push(Target {
                family: Family::of(ip),
                id: id.clone(),
            });
            state.entries.push(Entry {
                id,
                ip,
                verified: now,
            });
        }
        Ok((profile, state))
    }
}

impl State {
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    fn fresh(&self, id: &str, ip: IpAddr, now: u64) -> bool {
        self.get(id).is_some_and(|entry| {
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
            if !force && state.fresh(&target.id, ip, now) {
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
            state.entries.retain(|entry| entry.id != target.id);
            state.entries.push(Entry {
                id: target.id.clone(),
                ip,
                verified: now,
            });
            Ok((ip, status))
        })();
        outcomes.push(Outcome {
            family: target.family,
            result,
        });
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests;

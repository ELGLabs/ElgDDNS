//! The encrypted payload contains one NUL-terminated token per hostname,
//! followed by JSON metadata in the same order. Neither Token nor ManagedHost
//! can be serialized directly. A single hostname keeps the v1 payload.
use super::{INVALID, Result, Token};
use crate::{cloudflare::valid_id, dns::Host, sync::Profile};
use std::sync::Arc;
use zeroize::Zeroizing;

// 253 hostname bytes, up to two record IDs, a zone ID, JSON framing and
// a 256-byte token fit in 768 bytes. Even with decimal ciphertext encoding,
// 16 names leave room for the authenticated header in a 64 KiB vault.
pub const MAX_HOSTS: usize = 16;
pub(super) const BYTES_PER_HOST: usize = 768;

#[derive(Clone)]
pub struct ManagedHost {
    pub profile: Profile,
    pub token: Arc<Token>,
}

fn validate(hosts: &[ManagedHost]) -> Result<()> {
    if !(1..=MAX_HOSTS).contains(&hosts.len()) {
        return Err(INVALID);
    }
    for (i, host) in hosts.iter().enumerate() {
        let profile = &host.profile;
        let name: Host = profile.hostname.parse().map_err(|_| INVALID)?;
        if name.as_str() != profile.hostname
            || !valid_id(&profile.zone)
            || !(1..=2).contains(&profile.targets.len())
            || profile.targets.iter().any(|t| !valid_id(&t.id))
            || profile
                .targets
                .windows(2)
                .any(|pair| pair[0].family == pair[1].family || pair[0].id == pair[1].id)
            || hosts[..i]
                .iter()
                .any(|other| other.profile.hostname == profile.hostname)
        {
            return Err(INVALID);
        }
    }
    Ok(())
}

pub(super) fn encode(hosts: &[ManagedHost]) -> Result<Zeroizing<Vec<u8>>> {
    validate(hosts)?;
    let profiles = hosts.iter().map(|h| &h.profile).collect::<Vec<_>>();
    let json = if let [profile] = profiles.as_slice() {
        serde_json::to_vec(profile)
    } else {
        serde_json::to_vec(&profiles)
    }
    .map_err(|_| INVALID)?;
    let size = json.len()
        + hosts
            .iter()
            .map(|h| h.token.bytes().len() + 1)
            .sum::<usize>();
    if size > BYTES_PER_HOST * hosts.len() {
        return Err(INVALID);
    }
    let mut clear = Zeroizing::new(Vec::with_capacity(size));
    for host in hosts {
        clear.extend_from_slice(host.token.bytes());
        clear.push(0);
    }
    clear.extend_from_slice(&json);
    Ok(clear)
}

pub(super) fn decode(version: u8, clear: &[u8]) -> Result<Vec<ManagedHost>> {
    // A token is restricted to ASCII and JSON never contains a raw NUL.
    let end = clear.iter().rposition(|&b| b == 0).ok_or(INVALID)?;
    let json = &clear[end + 1..];
    let profiles: Vec<Profile> = match version {
        1 => vec![serde_json::from_slice(json).map_err(|_| INVALID)?],
        2 => serde_json::from_slice(json).map_err(|_| INVALID)?,
        _ => return Err(INVALID),
    };
    if !(version as usize..=MAX_HOSTS).contains(&profiles.len()) {
        return Err(INVALID);
    }
    let mut tokens = clear[..end].split(|&b| b == 0);
    let mut hosts: Vec<ManagedHost> = Vec::with_capacity(profiles.len());
    for profile in profiles {
        let bytes = tokens.next().ok_or(INVALID)?;
        let token = if let Some(previous) = hosts.iter().find(|h| h.token.bytes() == bytes) {
            Arc::clone(&previous.token)
        } else {
            let text = std::str::from_utf8(bytes).map_err(|_| INVALID)?;
            Arc::new(Token::new(Zeroizing::new(text.to_owned())).map_err(|_| INVALID)?)
        };
        hosts.push(ManagedHost { profile, token });
    }
    if tokens.next().is_some() {
        return Err(INVALID);
    }
    validate(&hosts)?;
    Ok(hosts)
}

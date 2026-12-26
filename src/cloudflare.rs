//! Cloudflare API v4 calls. Only content is sent on a PATCH, preserving
//! proxy, TTL, comments and tags on existing records.
use crate::{
    dns::{Change, Family, Host, Record},
    http::{Https, Request, Result, Token, Transport},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use std::net::IpAddr;

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    result: Option<T>,
    result_info: Option<Page>,
}

#[derive(Deserialize)]
struct Page {
    total_count: usize,
}

#[derive(Deserialize)]
struct Zone {
    id: String,
    name: String,
    status: String,
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub struct Cloudflare<'a>(Https<'a>);

impl<'a> Cloudflare<'a> {
    pub fn new(token: &'a Token) -> Self {
        Self(Https { token })
    }
}

pub trait Provider {
    fn zone(&self, host: &Host) -> Result<String>;
    fn records(&self, zone: &str, host: &Host) -> Result<Vec<Record>>;
    fn apply(&self, zone: &str, host: &Host, ip: IpAddr, change: &Change) -> Result<String>;
}

impl Provider for Cloudflare<'_> {
    fn zone(&self, host: &Host) -> Result<String> {
        find_zone(&self.0, host)
    }

    fn records(&self, zone: &str, host: &Host) -> Result<Vec<Record>> {
        records(&self.0, zone, host)
    }

    fn apply(&self, zone: &str, host: &Host, ip: IpAddr, change: &Change) -> Result<String> {
        apply(&self.0, zone, host, ip, change)
    }
}

const INVALID: &str = "Unexpected Cloudflare response. Check DNS before trying again.";

fn query<T: DeserializeOwned>(
    api: &impl Transport,
    request: Request<'_>,
) -> Result<(T, Option<Page>)> {
    let raw = api.send(request)?;
    let envelope: Envelope<T> = serde_json::from_slice(&raw).map_err(|_| INVALID)?;
    if !envelope.success {
        return Err("Cloudflare declined the operation. Check the token scope and zone.");
    }
    Ok((envelope.result.ok_or(INVALID)?, envelope.result_info))
}

fn list<T: DeserializeOwned>(api: &impl Transport, path: &str) -> Result<Vec<T>> {
    let (result, info) = query::<Vec<T>>(
        api,
        Request {
            method: "GET",
            path,
            body: None,
        },
    )?;
    if info.ok_or(INVALID)?.total_count != result.len() {
        return Err("Incomplete Cloudflare record list. Use a dedicated DDNS name.");
    }
    Ok(result)
}

fn find_zone(api: &impl Transport, host: &Host) -> Result<String> {
    for name in host.zones() {
        let candidates: Vec<Zone> = list(api, &format!("zones?name={name}&per_page=5"))?;
        match candidates.as_slice() {
            [] => continue,
            [zone] if zone.name.eq_ignore_ascii_case(name) && valid_id(&zone.id) => {
                if zone.status != "active" {
                    return Err("The Cloudflare zone is not active yet.");
                }
                return Ok(zone.id.clone());
            }
            _ => return Err("Cloudflare zone is ambiguous. Scope the token to one zone."),
        }
    }
    Err("Zone not found. Check your hostname and token permissions.")
}

fn records(api: &impl Transport, zone: &str, host: &Host) -> Result<Vec<Record>> {
    if !valid_id(zone) {
        return Err(INVALID);
    }
    let records: Vec<Record> = list(
        api,
        &format!(
            "zones/{zone}/dns_records?name={}&per_page=100",
            host.as_str()
        ),
    )?;
    if records
        .iter()
        .any(|r| !valid_id(&r.id) || !r.name.eq_ignore_ascii_case(host.as_str()))
    {
        return Err(INVALID);
    }
    Ok(records)
}

fn apply(
    api: &impl Transport,
    zone: &str,
    host: &Host,
    ip: IpAddr,
    change: &Change,
) -> Result<String> {
    if !valid_id(zone) || !crate::dns::publishable(ip) {
        return Err(INVALID);
    }
    let kind = Family::of(ip).kind();
    let mut path = format!("zones/{zone}/dns_records");
    let (method, payload) = match change {
        Change::Keep(id) if valid_id(id) => return Ok(id.clone()),
        Change::Update { id, previous } if valid_id(id) && previous.is_ipv4() == ip.is_ipv4() => {
            path.push('/');
            path.push_str(id);
            ("PATCH", json!({"content": ip}))
        }
        Change::Create => (
            "POST",
            json!({
                "name": host.as_str(), "type": kind, "content": ip, "ttl": 1, "proxied": false
            }),
        ),
        _ => return Err(INVALID),
    };
    let body = Some(serde_json::to_vec(&payload).map_err(|_| INVALID)?);
    let (saved, _) = query::<Record>(
        api,
        Request {
            method,
            path: &path,
            body,
        },
    )?;
    if !valid_id(&saved.id)
        || !saved.name.eq_ignore_ascii_case(host.as_str())
        || saved.kind != kind
        || saved.content.parse::<IpAddr>() != Ok(ip)
        || matches!(change, Change::Update { id, .. } if id != &saved.id)
    {
        return Err(INVALID);
    }
    Ok(saved.id)
}

#[cfg(test)]
mod tests;

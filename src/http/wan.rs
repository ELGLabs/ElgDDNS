//! OpenWrt's local WAN status is cheaper than a TLS request on small routers.
use crate::dns::publishable;
use serde::Deserialize;
use std::net::{IpAddr, Ipv4Addr};

#[derive(Deserialize)]
struct Wan {
    up: bool,
    #[serde(rename = "ipv4-address")]
    addresses: Vec<Address>,
}

#[derive(Deserialize)]
struct Address {
    address: Ipv4Addr,
}

fn parse(data: &[u8]) -> Option<IpAddr> {
    let wan: Wan = serde_json::from_slice(data).ok()?;
    let [entry] = wan.addresses.as_slice() else {
        return None;
    };
    let ip = IpAddr::V4(entry.address);
    (wan.up && publishable(ip)).then_some(ip)
}

#[cfg(target_os = "linux")]
pub(super) fn ipv4() -> Option<IpAddr> {
    use std::{path::Path, process::Command};
    if !Path::new("/etc/openwrt_release").is_file() {
        return None;
    }
    let reply = Command::new("/bin/ubus")
        .args(["-t", "2", "call", "network.interface.wan", "status"])
        .output()
        .ok()?;
    if !reply.status.success() {
        return None;
    }
    parse(&reply.stdout)
}

#[cfg(test)]
#[test]
fn only_uses_a_single_live_public_wan_address() {
    assert_eq!(
        parse(br#"{"up":true,"ipv4-address":[{"address":"1.1.1.1","mask":24}]}"#),
        Some(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)))
    );
    for data in [
        "{}",
        r#"{"up":false,"ipv4-address":[{"address":"1.1.1.1"}]}"#,
        r#"{"up":true,"ipv4-address":[{"address":"100.64.0.10"}]}"#,
        r#"{"up":true,"ipv4-address":[{"address":"192.168.1.1"}]}"#,
        r#"{"up":true,"ipv4-address":[{"address":"1.1.1.1"},{"address":"1.0.0.1"}]}"#,
    ] {
        assert_eq!(parse(data.as_bytes()), None);
    }
}

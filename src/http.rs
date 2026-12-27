//! Blocking HTTPS. Never send credentials to the address detection endpoint.
use crate::dns::{Family, publishable};
use std::{net::IpAddr, time::Duration};
use zeroize::Zeroizing;

pub type Result<T> = std::result::Result<T, &'static str>;

pub struct Token(Zeroizing<String>);

impl Token {
    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
    pub fn new(value: Zeroizing<String>) -> Result<Self> {
        // Only the bearer token alphabet. No spaces, control bytes or global keys.
        if !(20..=256).contains(&value.len())
            || value.starts_with("cfk_")
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
        {
            return Err("Enter a scoped Cloudflare API token.");
        }
        Ok(Self(value))
    }
}

pub(crate) struct Request<'a> {
    pub method: &'static str,
    pub path: &'a str,
    pub body: Option<Vec<u8>>,
}

pub(crate) trait Transport {
    fn send(&self, request: Request<'_>) -> Result<Vec<u8>>;
}

pub struct Https<'a> {
    pub token: &'a Token,
}

#[cfg(all(
    target_os = "linux",
    any(
        all(target_env = "musl", target_feature = "crt-static"),
        all(
            target_env = "gnu",
            any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                target_arch = "x86",
                target_arch = "riscv64"
            )
        )
    )
))]
#[path = "http/rustls.rs"]
mod backend;
#[cfg(not(all(
    target_os = "linux",
    any(
        all(target_env = "musl", target_feature = "crt-static"),
        all(
            target_env = "gnu",
            any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                target_arch = "x86",
                target_arch = "riscv64"
            )
        )
    )
)))]
#[path = "http/system.rs"]
mod backend;

#[cfg(any(test, target_os = "linux"))]
mod wan;

const API: &str = "https://api.cloudflare.com/client/v4/";
const TRACE: &str = "https://www.cloudflare.com/cdn-cgi/trace";

fn check_status(code: u32) -> Result<()> {
    match code {
        200..=299 => Ok(()),
        401 | 403 => Err("Access denied. Check your token, Zone Read and DNS Write permissions."),
        429 => Err("Cloudflare rate limit reached. Retry later."),
        400 | 409 => Err("Cloudflare rejected the request. Check the token and DNS records."),
        500..=599 => Err("Cloudflare is temporarily unavailable."),
        _ => Err("Unexpected Cloudflare HTTP response."),
    }
}

pub fn public_ip(family: Family) -> Result<IpAddr> {
    #[cfg(target_os = "linux")]
    if family == Family::V4
        && let Some(ip) = wan::ipv4()
    {
        return Ok(ip);
    }
    parse_trace(&backend::trace(family)?, family)
}

fn parse_trace(body: &[u8], family: Family) -> Result<IpAddr> {
    let invalid = "No valid public address for this IP family.";
    let mut ips = std::str::from_utf8(body)
        .map_err(|_| invalid)?
        .lines()
        .filter_map(|s| s.strip_prefix("ip="));
    let ip = ips.next().and_then(|s| s.parse().ok()).ok_or(invalid)?;
    if ips.next().is_some() || Family::of(ip) != family || !publishable(ip) {
        return Err(invalid);
    }
    Ok(ip)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_the_selected_family_and_rejects_ambiguous_traces() {
        for input in [
            "",
            "ip=127.0.0.1",
            "ip=1.1.1.1\nip=1.1.1.1",
            "ip=2606:4700:4700::1111",
        ] {
            assert!(parse_trace(input.as_bytes(), Family::V4).is_err());
        }
        assert_eq!(
            parse_trace(b"fl=abc\nip=1.1.1.1\r\ncolo=ABC", Family::V4),
            Ok("1.1.1.1".parse().unwrap())
        );
    }
    #[test]
    fn rejects_header_injection_and_global_keys() {
        for value in [
            "",
            "cfk_01234567890123456789",
            "12345678901234567890\nother: value",
        ] {
            assert!(Token::new(Zeroizing::new(value.into())).is_err());
        }
    }
    #[test]
    fn socket_timeouts_work_on_this_target() {
        // Catch target ABI mismatches before ureq needs a real connection.
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let timeout = Some(Duration::from_secs(5));
        socket.set_read_timeout(timeout).unwrap();
        socket.set_write_timeout(timeout).unwrap();
        assert_eq!(socket.read_timeout().unwrap(), timeout);
        assert_eq!(socket.write_timeout().unwrap(), timeout);
    }
    #[test]
    #[ignore = "contacts Cloudflare without credentials"]
    fn live_public_ipv4() {
        assert!(
            parse_trace(&backend::trace(Family::V4).unwrap(), Family::V4)
                .unwrap()
                .is_ipv4()
        );
    }
}

//! Blocking HTTPS. Never send credentials to the address detection endpoint.
use crate::dns::{Family, publishable};
use curl::easy::{Easy, IpResolve, List};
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

impl Transport for Https<'_> {
    fn send(&self, req: Request<'_>) -> Result<Vec<u8>> {
        let mut http = Easy::new();
        http.url(&format!(
            "https://api.cloudflare.com/client/v4/{}",
            req.path
        ))
        .map_err(network_error)?;
        let mut headers = List::new();
        let bearer = Zeroizing::new(format!("Authorization: Bearer {}", self.token.0.as_str()));
        headers.append(&bearer).map_err(network_error)?;
        if let Some(data) = req.body {
            headers
                .append("Content-Type: application/json")
                .map_err(network_error)?;
            http.post_fields_copy(&data).map_err(network_error)?;
        }
        http.custom_request(req.method).map_err(network_error)?;
        http.http_headers(headers).map_err(network_error)?;
        download(&mut http, 64 * 1024)
    }
}

fn network_error(error: curl::Error) -> &'static str {
    if error.is_operation_timedout() {
        "Cloudflare timed out. Try again later."
    } else if error.is_peer_failed_verification()
        || error.is_ssl_cacert_badfile()
        || error.is_ssl_connect_error()
    {
        "HTTPS verification failed. Check the clock and system CA certificates."
    } else if error.is_unsupported_protocol() {
        "Install libcurl with HTTPS support."
    } else {
        "Cloudflare unreachable. Check network access and DNS."
    }
}

fn download(http: &mut Easy, limit: usize) -> Result<Vec<u8>> {
    http.useragent(concat!("elgddns/", env!("CARGO_PKG_VERSION")))
        .map_err(network_error)?;
    http.proxy("").map_err(network_error)?;
    http.follow_location(false).map_err(network_error)?;
    http.ssl_verify_peer(true).map_err(network_error)?;
    http.ssl_verify_host(true).map_err(network_error)?;
    http.connect_timeout(Duration::from_secs(5))
        .map_err(network_error)?;
    http.timeout(Duration::from_secs(12))
        .map_err(network_error)?;
    let mut body = Vec::new();
    let mut too_big = false;
    let result = {
        let mut transfer = http.transfer();
        transfer
            .write_function(|data| {
                if data.len() > limit - body.len() {
                    too_big = true;
                    return Ok(0);
                }
                body.extend_from_slice(data);
                Ok(data.len())
            })
            .map_err(network_error)?;
        transfer.perform()
    };
    if too_big {
        return Err("Cloudflare response exceeded the safety limit.");
    }
    result.map_err(network_error)?;
    match http.response_code().map_err(network_error)? {
        200..=299 => Ok(body),
        401 | 403 => Err("Access denied. Check your token, Zone Read and DNS Write permissions."),
        429 => Err("Cloudflare rate limit reached. Retry later."),
        400 | 409 => Err("Cloudflare rejected the request. Check the token and DNS records."),
        500..=599 => Err("Cloudflare is temporarily unavailable."),
        _ => Err("Unexpected Cloudflare HTTP response."),
    }
}

/// Force the connection family to avoid publishing IPv4 as an AAAA or a
/// proxy's address. This request has no access to the API token.
pub fn public_ip(family: Family) -> Result<IpAddr> {
    let mut http = Easy::new();
    http.url("https://www.cloudflare.com/cdn-cgi/trace")
        .map_err(network_error)?;
    http.ip_resolve(match family {
        Family::V4 => IpResolve::V4,
        Family::V6 => IpResolve::V6,
    })
    .map_err(network_error)?;
    parse_trace(&download(&mut http, 4096)?, family)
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
    #[ignore = "contacts Cloudflare without credentials"]
    fn live_public_ipv4() {
        assert!(public_ip(Family::V4).unwrap().is_ipv4());
    }
}

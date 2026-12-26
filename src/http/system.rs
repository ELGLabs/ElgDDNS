use super::*;
use curl::easy::{Easy, IpResolve, List};

impl Transport for Https<'_> {
    fn send(&self, req: Request<'_>) -> Result<Vec<u8>> {
        let mut http = Easy::new();
        http.url(&format!("{API}{}", req.path))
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
    check_status(http.response_code().map_err(network_error)?)?;
    Ok(body)
}

/// Force the connection family to avoid publishing IPv4 as an AAAA or a
/// proxy's address. This request has no access to the API token.
pub(super) fn trace(family: Family) -> Result<Vec<u8>> {
    let mut http = Easy::new();
    http.url(TRACE).map_err(network_error)?;
    http.ip_resolve(match family {
        Family::V4 => IpResolve::V4,
        Family::V6 => IpResolve::V6,
    })
    .map_err(network_error)?;
    download(&mut http, 4096)
}

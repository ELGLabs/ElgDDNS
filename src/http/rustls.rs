//! Avoid loading the desktop distribution's entire libcurl dependency tree.
use super::*;
use ureq::{Agent, config::IpFamily};

fn agent(family: IpFamily) -> Agent {
    let builder = Agent::config_builder();
    #[cfg(target_env = "musl")]
    // rustls 0.23.48 deprecated ring for lack of post-quantum support.
    // It still supports the portable TLS 1.2/1.3 suites on MIPS.
    #[allow(deprecated)]
    let builder = builder.tls_config(
        ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
            .build(),
    );
    builder
        .https_only(true)
        .proxy(None)
        .ip_family(family)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(12)))
        .user_agent(concat!("elgddns/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn download(
    response: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    limit: u64,
) -> Result<Vec<u8>> {
    let mut response = response.map_err(|err| match err {
        ureq::Error::Timeout(_) => "Cloudflare timed out. Try again later.",
        ureq::Error::Rustls(_) | ureq::Error::Tls(_) => {
            "HTTPS verification failed. Check the clock and certificates."
        }
        _ => "Cloudflare unreachable. Check network access and DNS.",
    })?;
    check_status(response.status().as_u16().into())?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| "Incomplete or oversized Cloudflare response.")
}

impl Transport for Https<'_> {
    fn send(&self, req: Request<'_>) -> Result<Vec<u8>> {
        let agent = agent(IpFamily::Any);
        let url = format!("{API}{}", req.path);
        let bearer = Zeroizing::new(format!("Bearer {}", self.token.0.as_str()));
        let mut header =
            ureq::http::HeaderValue::from_str(&bearer).map_err(|_| "Invalid API token.")?;
        header.set_sensitive(true);
        let res = match (req.method, req.body) {
            ("GET", None) => agent.get(url).header("Authorization", header).call(),
            ("POST" | "PATCH", Some(data)) => {
                let r = if req.method == "POST" {
                    agent.post(url)
                } else {
                    agent.patch(url)
                };
                r.header("Authorization", header)
                    .header("Content-Type", "application/json")
                    .send(data.as_slice())
            }
            _ => return Err("Invalid Cloudflare request."),
        };
        download(res, 65536)
    }
}

pub(super) fn trace(family: Family) -> Result<Vec<u8>> {
    let ip = match family {
        Family::V4 => IpFamily::Ipv4Only,
        Family::V6 => IpFamily::Ipv6Only,
    };
    download(agent(ip).get(TRACE).call(), 4096)
}

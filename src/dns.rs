//! DNS policy independent of transport, credentials and user interface.
use std::{fmt, net::IpAddr, str::FromStr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host(String);

impl FromStr for Host {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        let name = value.strip_suffix('.').unwrap_or(value);
        if name.len() > 253
            || !name.contains('.')
            || name
                .rsplit('.')
                .next()
                .unwrap()
                .bytes()
                .all(|b| b.is_ascii_digit())
            || name.split('.').any(|label| {
                label.is_empty()
                    || label.len() > 63
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return Err(
                "Enter a complete DNS name such as home.example.com (use Punycode for IDNs).",
            );
        }
        Ok(Self(name.to_ascii_lowercase()))
    }
}

impl Host {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Try the longest possible zone first, including delegated subzones.
    pub fn zones(&self) -> impl Iterator<Item = &str> {
        std::iter::successors(Some(self.as_str()), |s| {
            s.split_once('.').map(|(_, rest)| rest)
        })
        .take_while(|s| s.contains('.'))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    pub fn of(ip: IpAddr) -> Self {
        if ip.is_ipv4() { Self::V4 } else { Self::V6 }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::V4 => "A",
            Self::V6 => "AAAA",
        }
    }
}

impl fmt::Display for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

/// Only publish ordinary public unicast addresses. Reject special-use
/// ranges conservatively, even if an individual anycast address is routed.
pub fn publishable(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(v6) => {
            let [a, b, ..] = v6.segments();
            (0x2000..=0x3fff).contains(&a)
                && !matches!(
                    (a, b),
                    (0x2001, 0..=0x1ff | 0xdb8) | (0x2002, _) | (0x3fff, 0..=0xfff)
                )
        }
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct Record {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Create,
    Keep(String),
    Update { id: String, previous: IpAddr },
}

/// Only initial setup may propose a new record. Scheduled runs are bound
/// to the record selected at setup, even if someone reuses the name.
pub fn plan(
    host: &Host,
    ip: IpAddr,
    records: &[Record],
    expected_id: Option<&str>,
) -> Result<Change, &'static str> {
    if !publishable(ip) {
        return Err("No public address available. DNS left unchanged.");
    }
    let family = Family::of(ip);
    let mut found = None;
    for record in records {
        if !record.name.eq_ignore_ascii_case(host.as_str()) {
            return Err("Unexpected DNS name in the Cloudflare response.");
        }
        if record.kind == "CNAME" {
            return Err("This name already has a CNAME. Choose another hostname.");
        }
        if record.kind == family.kind() && found.replace(record).is_some() {
            return Err("Multiple records of the same type. Choose a unique DDNS hostname.");
        }
    }
    let Some(record) = found else {
        return if expected_id.is_some() {
            Err("Managed record removed. Reconnect before updating DNS.")
        } else {
            Ok(Change::Create)
        };
    };
    if expected_id.is_some_and(|id| id != record.id) {
        return Err("Record identity changed. Reconnect before updating DNS.");
    }
    let previous = record.content.parse().map_err(|_| "Invalid DNS address.")?;
    if Family::of(previous) != family {
        return Err("Unexpected address family.");
    }
    Ok(if ip == previous {
        Change::Keep(record.id.clone())
    } else {
        Change::Update {
            id: record.id.clone(),
            previous,
        }
    })
}

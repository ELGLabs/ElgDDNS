//! One authenticated file pairs each API token with its selected record IDs.
//! The public header is authenticated as additional data. A raw key is never
//! persisted. Each write uses a new random 192-bit nonce.
use crate::http::{Result, Token};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

mod hosts;
#[cfg(target_os = "linux")]
mod linux;
pub use hosts::{MAX_HOSTS, ManagedHost};
#[cfg(windows)]
mod windows;

type Secret = Zeroizing<[u8; 32]>;
const INVALID: &str = "Cannot unlock vault. Check your passphrase and vault file.";
const STORE: &str = "The system key store is unavailable. Unlock it under the original account.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Protection {
    Password,
    Keychain,
    Dpapi(Vec<u8>),
    Tpm(Vec<u8>),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    version: u8,
    salt: [u8; 16],
    protection: Protection,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Vault {
    header: Header,
    nonce: [u8; 24],
    ciphertext: Vec<u8>,
}

/// Kept only for as long as needed to read or update the vault.
pub struct Key {
    secret: Secret,
    header: Header,
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| "OS randomness unavailable.")?;
    Ok(bytes)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn label(salt: &[u8; 16]) -> String {
    format!("elgddns-{:032x}", u128::from_be_bytes(*salt))
}

fn derive(password: &str, salt: &[u8; 16]) -> Secret {
    // A bounded-memory passphrase KDF for small routers. The work factor
    // is shared by both payload versions and cannot be reduced by editing the file.
    let mut secret = Secret::default();
    pbkdf2::pbkdf2_hmac::<pbkdf2::sha2::Sha256>(
        password.as_bytes(),
        salt,
        600_000,
        secret.as_mut(),
    );
    secret
}

impl Key {
    pub fn validate_password(password: &str) -> Result<()> {
        if password.trim().chars().count() < 12 {
            return Err("Use a passphrase of at least 12 characters.");
        }
        Ok(())
    }

    pub fn password(password: &str) -> Result<Self> {
        Self::validate_password(password)?;
        let salt = random()?;
        Ok(Self {
            secret: derive(password, &salt),
            header: Header {
                version: 1,
                salt,
                protection: Protection::Password,
            },
        })
    }

    pub fn native() -> Result<Option<Self>> {
        let salt = random()?;
        let secret = Zeroizing::new(random()?);
        let Some(protection) = protect(&secret, &salt)? else {
            return Ok(None);
        };
        let header = Header {
            version: 1,
            salt,
            protection,
        };
        if *recover(&header)? != *secret {
            return Err(STORE);
        }
        Ok(Some(Self { secret, header }))
    }

    pub fn method(&self) -> &'static str {
        match self.header.protection {
            Protection::Password => "Passphrase",
            Protection::Keychain => "macOS Keychain",
            Protection::Dpapi(_) => "Windows DPAPI",
            Protection::Tpm(_) => "Linux TPM2",
        }
    }

    pub fn cache_for_boot(&self) -> bool {
        if !matches!(self.header.protection, Protection::Password) {
            return true;
        }
        #[cfg(target_os = "linux")]
        return linux::cache(&label(&self.header.salt), &self.secret);
        #[cfg(not(target_os = "linux"))]
        false
    }

    pub fn seal(&self, hosts: &[ManagedHost]) -> Result<Vec<u8>> {
        self.check_capacity(hosts.len())?;
        let clear = hosts::encode(hosts)?;
        let header = Header {
            version: if hosts.len() == 1 { 1 } else { 2 },
            ..self.header.clone()
        };
        let nonce: [u8; 24] = random()?;
        let aad = serde_json::to_vec(&header).map_err(|_| INVALID)?;
        let cipher = XChaCha20Poly1305::new((&*self.secret).into());
        let ciphertext = cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &clear,
                    aad: &aad,
                },
            )
            .map_err(|_| INVALID)?;
        #[derive(Serialize)]
        struct Output<'a> {
            header: &'a Header,
            nonce: [u8; 24],
            ciphertext: Vec<u8>,
        }
        serde_json::to_vec(&Output {
            header: &header,
            nonce,
            ciphertext,
        })
        .map_err(|_| INVALID)
    }

    // Refuse an oversized configuration before applying a DNS plan. Each
    // byte in the outer JSON array takes at most four characters. Allow for
    // the 16-byte authentication tag, nonce, keys and punctuation.
    pub fn check_capacity(&self, count: usize) -> Result<()> {
        if !(1..=MAX_HOSTS).contains(&count)
            || serde_json::to_vec(&self.header).map_err(|_| INVALID)?.len()
                + 256
                + 4 * hosts::BYTES_PER_HOST * count
                > crate::storage::FILE_LIMIT
        {
            return Err("Too many hostnames for this vault.");
        }
        Ok(())
    }

    pub fn open(
        bytes: &[u8],
        ask: impl FnOnce() -> Result<Zeroizing<String>>,
    ) -> Result<(Self, Vec<ManagedHost>)> {
        let Vault {
            header,
            nonce,
            ciphertext,
        } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if !matches!(header.version, 1 | 2) {
            return Err(INVALID);
        }
        let secret = match header.protection {
            Protection::Password => {
                #[cfg(target_os = "linux")]
                let cached = linux::cached(&label(&header.salt));
                #[cfg(not(target_os = "linux"))]
                let cached = None;
                match cached {
                    Some(key) => key,
                    None => derive(&ask()?, &header.salt),
                }
            }
            _ => recover(&header)?,
        };
        Self::decrypt(header, nonce, ciphertext, secret)
    }

    /// The parent owns both ends of the anonymous pipe at creation. Only
    /// send to the newly spawned copy of this application, never to a file.
    pub fn send_to_worker(&self, mut pipe: std::process::ChildStdin) -> Result<()> {
        use std::io::Write;
        pipe.write_all(self.secret.as_ref()).map_err(|_| STORE)
    }

    /// The worker receives a fixed-size key, never the vault passphrase.
    /// A successful authenticated decrypt is required before signalling ready.
    pub fn open_for_worker(
        bytes: &[u8],
        mut pipe: impl std::io::Read,
    ) -> Result<(Self, Vec<ManagedHost>)> {
        let mut secret = Secret::default();
        pipe.read_exact(secret.as_mut()).map_err(|_| STORE)?;
        let Vault {
            header,
            nonce,
            ciphertext,
        } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        Self::decrypt(header, nonce, ciphertext, secret)
    }

    pub fn reopen(&self, bytes: &[u8]) -> Result<(Self, Vec<ManagedHost>)> {
        let Vault {
            header,
            nonce,
            ciphertext,
        } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        Self::decrypt(header, nonce, ciphertext, self.secret.clone())
    }

    fn decrypt(
        header: Header,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        secret: Secret,
    ) -> Result<(Self, Vec<ManagedHost>)> {
        if !matches!(header.version, 1 | 2) {
            return Err(INVALID);
        }
        let aad = serde_json::to_vec(&header).map_err(|_| INVALID)?;
        let cipher = XChaCha20Poly1305::new((&*secret).into());
        let clear = Zeroizing::new(
            cipher
                .decrypt(
                    &XNonce::from(nonce),
                    Payload {
                        msg: &ciphertext,
                        aad: &aad,
                    },
                )
                .map_err(|_| INVALID)?,
        );
        let hosts = hosts::decode(header.version, &clear)?;
        Ok((Self { secret, header }, hosts))
    }
}

#[cfg(target_os = "macos")]
const SERVICE: &str = "org.elglabs.elgddns";

fn protect(_secret: &Secret, _salt: &[u8; 16]) -> Result<Option<Protection>> {
    #[cfg(target_os = "macos")]
    {
        // Generic Keychain items are local by default. Never enable sync.
        security_framework::passwords::set_generic_password(
            SERVICE,
            &label(_salt),
            _secret.as_ref(),
        )
        .map_err(|_| STORE)?;
        Ok(Some(Protection::Keychain))
    }
    #[cfg(windows)]
    {
        Ok(Some(Protection::Dpapi(windows::protect(_secret)?)))
    }
    #[cfg(target_os = "linux")]
    {
        linux::protect(_secret).map(|key| key.map(Protection::Tpm))
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    Ok(None)
}

fn recover(header: &Header) -> Result<Secret> {
    match &header.protection {
        #[cfg(target_os = "macos")]
        Protection::Keychain => {
            let data = Zeroizing::new(
                security_framework::passwords::get_generic_password(SERVICE, &label(&header.salt))
                    .map_err(|_| STORE)?,
            );
            Ok(Zeroizing::new(
                data.as_slice().try_into().map_err(|_| STORE)?,
            ))
        }
        #[cfg(windows)]
        Protection::Dpapi(blob) => windows::recover(blob),
        #[cfg(target_os = "linux")]
        Protection::Tpm(blob) => linux::recover(blob),
        _ => Err(STORE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        dns::Family,
        sync::{Profile, Target},
    };
    use std::sync::Arc;

    fn example(name: &str, token: &str) -> ManagedHost {
        ManagedHost {
            profile: Profile {
                hostname: name.into(),
                zone: "a".repeat(32),
                targets: vec![Target {
                    family: Family::V4,
                    id: "b".repeat(32),
                }],
            },
            token: Arc::new(Token::new(Zeroizing::new(token.into())).unwrap()),
        }
    }

    fn test_key() -> Key {
        Key {
            secret: Zeroizing::new([42; 32]),
            header: Header {
                version: 1,
                salt: [0; 16],
                protection: Protection::Password,
            },
        }
    }

    #[test]
    fn encrypted_settings_round_trip_and_reject_wrong_key_and_damage() {
        let password = "a long test passphrase";
        let ask = || Ok(Zeroizing::new(password.to_string()));
        let first = example("home.example.com", "test_only_fake_token_000000");
        let key = Key::password(password).unwrap();
        let data = key.seal(std::slice::from_ref(&first)).unwrap();
        let next = key.seal(std::slice::from_ref(&first)).unwrap();
        assert_ne!(data, next);
        assert_eq!(
            serde_json::from_slice::<Vault>(&data)
                .unwrap()
                .header
                .version,
            1
        );
        let (_, read) = Key::open(&data, ask).unwrap();
        assert_eq!(read[0].token.bytes(), first.token.bytes());
        assert_eq!(read[0].profile.hostname, "home.example.com");
        let (worker, _) = Key::open_for_worker(&data, &key.secret[..]).unwrap();
        let second = example("work.example.net", "test_only_fake_token_111111");
        let third = example("nas.example.com", "test_only_fake_token_000000");
        let items = [first, second, third];
        let changed = key.seal(&items).unwrap();
        assert_eq!(
            serde_json::from_slice::<Vault>(&changed)
                .unwrap()
                .header
                .version,
            2
        );
        let (updated, hosts) = worker.reopen(&changed).unwrap();
        assert_eq!(hosts.len(), 3);
        assert!(Arc::ptr_eq(&hosts[0].token, &hosts[2].token));
        for (actual, expected) in hosts.iter().zip(&items) {
            assert_eq!(actual.profile.hostname, expected.profile.hostname);
            assert_eq!(actual.token.bytes(), expected.token.bytes());
            for bytes in [&changed, &data] {
                assert!(
                    !bytes
                        .windows(actual.token.bytes().len())
                        .any(|part| part == actual.token.bytes())
                );
                assert!(!String::from_utf8_lossy(bytes).contains("example."));
            }
        }
        let single = updated.seal(&hosts[1..2]).unwrap();
        assert_eq!(
            serde_json::from_slice::<Vault>(&single)
                .unwrap()
                .header
                .version,
            1
        );
        assert_eq!(
            key.reopen(&single).unwrap().1[0].token.bytes(),
            items[1].token.bytes()
        );
        for invalid in [&[0u8; 31][..], &[0u8; 32][..]] {
            assert!(Key::open_for_worker(&changed, invalid).is_err());
        }
        assert!(Key::open(&data, || Ok(Zeroizing::new("wrong".into()))).is_err());
        let mut corrupted = serde_json::from_slice::<Vault>(&changed).unwrap();
        corrupted.ciphertext[1] ^= 1;
        assert!(
            key.reopen(&serde_json::to_vec(&corrupted).unwrap())
                .is_err()
        );
        let mut downgraded = serde_json::from_slice::<Vault>(&changed).unwrap();
        downgraded.header.version = 1;
        assert!(
            key.reopen(&serde_json::to_vec(&downgraded).unwrap())
                .is_err()
        );
    }

    #[test]
    fn full_vault_fits_with_long_names_dual_stack_and_unique_tokens() {
        let key = test_key();
        let mut hosts = Vec::new();
        for i in 0..MAX_HOSTS {
            let name = format!(
                "{i:02}{}.{}.{}.{}",
                "a".repeat(61),
                "b".repeat(63),
                "c".repeat(63),
                "d".repeat(61)
            );
            assert_eq!(name.len(), 253);
            let mut host = example(&name, &format!("{i:0256}"));
            host.profile.targets[0].id = format!("{i:032x}");
            host.profile.targets.push(Target {
                family: Family::V6,
                id: format!("{:032x}", i + MAX_HOSTS),
            });
            hosts.push(host);
        }
        let data = key.seal(&hosts).unwrap();
        assert!(data.len() <= crate::storage::FILE_LIMIT);
        assert_eq!(key.reopen(&data).unwrap().1.len(), MAX_HOSTS);
        assert!(key.check_capacity(MAX_HOSTS + 1).is_err());
        assert!(key.seal(&[]).is_err());
        assert!(key.seal(&[hosts[0].clone(), hosts[0].clone()]).is_err());
    }

    #[test]
    fn rejects_short_passphrases_and_invalid_files() {
        assert!(Key::password("short").is_err());
        assert!(Key::open(b"garbage", || panic!("must not prompt")).is_err());
        assert!(hosts::decode(2, b"test_only_fake_token_000000\0[]").is_err());
    }
}

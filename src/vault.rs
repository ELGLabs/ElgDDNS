//! One authenticated file pairs the API token with the selected record IDs.
//! The public header is authenticated as additional data. A raw key is never
//! persisted. Each write uses a new random 192-bit nonce.
use crate::http::{Result, Token};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use zeroize::Zeroizing;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

type Secret = Zeroizing<[u8; 32]>;
const INVALID: &str = "Cannot unlock vault. Check your passphrase and vault file.";
const STORE: &str = "The system key store is unavailable. Unlock it under the original account.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Protection {
    Password,
    Keychain,
    Dpapi(Vec<u8>),
    Tpm(Vec<u8>),
}

#[derive(Serialize, Deserialize)]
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
    // belongs to format version 1 and cannot be reduced by editing the file.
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
    pub fn password(password: &str) -> Result<Self> {
        if password.trim().chars().count() < 12 {
            return Err("Use a passphrase of at least 12 characters.");
        }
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

    pub fn seal<T: Serialize>(&self, token: &Token, config: &T) -> Result<Vec<u8>> {
        let config = serde_json::to_vec(config).map_err(|_| INVALID)?;
        let mut clear = Zeroizing::new(Vec::with_capacity(token.bytes().len() + 1 + config.len()));
        clear.extend_from_slice(token.bytes());
        clear.push(0);
        clear.extend_from_slice(&config);
        let nonce: [u8; 24] = random()?;
        let aad = serde_json::to_vec(&self.header).map_err(|_| INVALID)?;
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
            header: &self.header,
            nonce,
            ciphertext,
        })
        .map_err(|_| INVALID)
    }

    pub fn open<T: DeserializeOwned>(
        bytes: &[u8],
        ask: impl FnOnce() -> Result<Zeroizing<String>>,
    ) -> Result<(Self, Token, T)> {
        let Vault {
            header,
            nonce,
            ciphertext,
        } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if header.version != 1 {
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
    pub fn open_for_worker<T: DeserializeOwned>(
        bytes: &[u8],
        mut pipe: impl std::io::Read,
    ) -> Result<(Self, Token, T)> {
        let mut secret = Secret::default();
        pipe.read_exact(secret.as_mut()).map_err(|_| STORE)?;
        let Vault {
            header,
            nonce,
            ciphertext,
        } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        Self::decrypt(header, nonce, ciphertext, secret)
    }

    pub fn reopen<T: DeserializeOwned>(&self, bytes: &[u8]) -> Result<(Self, Token, T)> {
        let Vault {
            header,
            nonce,
            ciphertext,
        } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        Self::decrypt(header, nonce, ciphertext, self.secret.clone())
    }

    fn decrypt<T: DeserializeOwned>(
        header: Header,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        secret: Secret,
    ) -> Result<(Self, Token, T)> {
        if header.version != 1 {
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
        let delimiter = clear.iter().position(|b| *b == 0).ok_or(INVALID)?;
        let token = std::str::from_utf8(&clear[..delimiter]).map_err(|_| INVALID)?;
        let token = Token::new(Zeroizing::new(token.to_owned()))?;
        let config = serde_json::from_slice(&clear[delimiter + 1..]).map_err(|_| INVALID)?;
        Ok((Self { secret, header }, token, config))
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

    #[test]
    fn encrypted_settings_round_trip_and_reject_wrong_key_and_damage() {
        let password = "a long test passphrase";
        let ask = || Ok(Zeroizing::new(password.to_string()));
        let token = Token::new(Zeroizing::new("test_only_fake_token_000000".into())).unwrap();
        let key = Key::password(password).unwrap();
        let data = key.seal(&token, &"home.example.com").unwrap();
        let next = key.seal(&token, &"home.example.com").unwrap();
        assert_ne!(data, next);
        assert!(
            !data
                .windows(token.bytes().len())
                .any(|part| part == token.bytes())
        );
        assert!(!String::from_utf8_lossy(&data).contains("example.com"));
        let (_, read, host) = Key::open::<String>(&data, ask).unwrap();
        assert_eq!(read.bytes(), token.bytes());
        assert_eq!(host, "home.example.com");
        let (worker, _, _) = Key::open_for_worker::<String>(&data, &key.secret[..]).unwrap();
        let changed = key.seal(&token, &"work.example.com").unwrap();
        assert_eq!(
            worker.reopen::<String>(&changed).unwrap().2,
            "work.example.com"
        );
        for invalid in [&[0u8; 31][..], &[0u8; 32][..]] {
            assert!(Key::open_for_worker::<String>(&data, invalid).is_err());
        }
        assert!(Key::open::<String>(&data, || Ok(Zeroizing::new("wrong".into()))).is_err());
        let mut corrupted = serde_json::from_slice::<Vault>(&data).unwrap();
        corrupted.ciphertext[1] ^= 1;
        assert!(Key::open::<String>(&serde_json::to_vec(&corrupted).unwrap(), ask).is_err());
    }

    #[test]
    fn rejects_short_passphrases_and_invalid_files() {
        assert!(Key::password("short").is_err());
        assert!(Key::open::<String>(b"garbage", || panic!("must not prompt")).is_err());
    }
}

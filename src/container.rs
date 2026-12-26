//! A non-interactive image can unlock an existing passphrase vault with a
//! read-only secret mount. The API token stays in the encrypted volume.
use elgddns::http::Result;
use std::{io::Read, path::Path};
use zeroize::Zeroizing;

pub fn active() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("ELGDDNS_CONTAINER").as_deref() == Some(std::ffi::OsStr::new("1"))
}

pub fn unlock() -> Result<Zeroizing<String>> {
    passphrase(Path::new("/run/secrets/elgddns_passphrase"))
}

fn passphrase(path: &Path) -> Result<Zeroizing<String>> {
    const MISSING: &str = "Mount the vault passphrase at /run/secrets/elgddns_passphrase.";
    let mut pass = Zeroizing::new(String::with_capacity(1027));
    let file = std::fs::File::open(path).map_err(|_| MISSING)?;
    if !file.metadata().map_err(|_| MISSING)?.is_file() {
        return Err(MISSING);
    }
    file.take(1027)
        .read_to_string(&mut pass)
        .map_err(|_| MISSING)?;
    if pass.ends_with('\n') {
        pass.pop();
        if pass.ends_with('\r') {
            pass.pop();
        }
    }
    if pass.len() > 1024 || pass.is_empty() || pass.chars().any(char::is_control) {
        return Err("Expected a single-line vault passphrase.");
    }
    Ok(pass)
}

#[cfg(test)]
#[test]
fn accepts_only_a_single_bounded_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mount");
    assert!(passphrase(&path).is_err());
    for line in ["a test phrase", "a test phrase\r\n", "a test phrase\n"] {
        std::fs::write(&path, line).unwrap();
        assert_eq!(&**passphrase(&path).unwrap(), "a test phrase");
    }
    for bad in ["", "first\nsecond", &"x".repeat(1025)] {
        std::fs::write(&path, bad).unwrap();
        assert!(passphrase(&path).is_err());
    }
}

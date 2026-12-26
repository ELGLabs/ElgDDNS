//! Use TPM-backed systemd credentials when available. A passphrase-derived
//! key can live in a per-UID kernel keyring until expiry or reboot.
use super::{Result, STORE, Secret};
use linux_keyutils::{KeyPermissionsBuilder, KeyRing, KeyRingIdentifier, Permission};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use zeroize::Zeroizing;

const CREDS: &str = "/usr/bin/systemd-creds";

pub(super) fn protect(secret: &Secret) -> Result<Option<Vec<u8>>> {
    if !Path::new(CREDS).exists() || !Path::new("/dev/tpmrm0").exists() {
        return Ok(None);
    }
    match transform(secret.as_ref(), true) {
        Ok(blob) => Ok(Some(blob.to_vec())),
        // An unprivileged account may have no access to the TPM broker.
        // On first setup only, offer a passphrase instead.
        Err(_) => Ok(None),
    }
}

pub(super) fn recover(blob: &[u8]) -> Result<Secret> {
    let clear = transform(blob, false)?;
    Ok(Zeroizing::new(
        clear.as_slice().try_into().map_err(|_| STORE)?,
    ))
}

fn transform(bytes: &[u8], seal: bool) -> Result<Zeroizing<Vec<u8>>> {
    let mut cmd = Command::new(CREDS);
    // SAFETY: geteuid reads the caller's effective uid.
    if unsafe { libc::geteuid() } != 0 {
        cmd.arg("--user");
    }
    cmd.args(["--name=elgddns", "--no-ask-password"]);
    if seal {
        cmd.args(["--with-key=tpm2", "encrypt"]);
    } else {
        cmd.arg("decrypt");
    }
    let mut child = cmd
        .args(["-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| STORE)?;
    let write = child.stdin.take().ok_or(STORE)?.write_all(bytes);
    let output = child.wait_with_output().map_err(|_| STORE)?;
    let data = Zeroizing::new(output.stdout);
    if write.is_err() || !output.status.success() || data.is_empty() {
        return Err(STORE);
    }
    Ok(data)
}

fn ring() -> Option<KeyRing> {
    KeyRing::get_persistent(KeyRingIdentifier::Process).ok()
}

pub(super) fn cached(label: &str) -> Option<Secret> {
    let key = ring()?.search(label).ok()?;
    let mut secret = Secret::default();
    (key.read(&mut *secret).ok()? == 32).then_some(secret)
}

pub(super) fn cache(label: &str, secret: &Secret) -> bool {
    let Some(ring) = ring() else { return false };
    let Ok(key) = ring.add_key(label, &**secret) else {
        return false;
    };
    let permissions = KeyPermissionsBuilder::builder()
        .posessor(Permission::ALL)
        .user(Permission::ALL)
        .build();
    if key.set_perms(permissions).is_err() {
        let _ = key.invalidate();
        return false;
    }
    true
}

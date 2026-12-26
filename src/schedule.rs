//! Only install a timer on an explicit request inside setup or the dashboard.
//! Timer payloads contain the executable path and no arguments or credentials.
use crate::app::{Session, Wizard};
use elgddns::http::Result;
use std::process::{Command, Stdio};

#[cfg(target_os = "macos")]
#[path = "schedule/launchd.rs"]
mod native;
#[cfg(windows)]
#[path = "schedule/windows.rs"]
mod native;
#[cfg(not(any(target_os = "macos", windows)))]
#[path = "schedule/unix.rs"]
mod native;

const FAILED: &str = "Scheduler unavailable. DNS settings are saved. Run elglabs manually.";
const BAD_PATH: &str = "Move elglabs to a permanent path without special characters first.";

fn command(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| FAILED)?;
    if !status.success() {
        return Err(FAILED);
    }
    Ok(())
}

pub fn offer(ui: &mut impl Wizard, session: &Session) -> Result<&'static str> {
    if !session.unattended {
        return Ok("Automatic updates require an unlocked vault.");
    }
    let exe = std::env::current_exe().map_err(|_| BAD_PATH)?;
    let exe = exe.to_str().ok_or(BAD_PATH)?;
    if exe.chars().any(char::is_control) {
        return Err(BAD_PATH);
    }
    let mut detail = vec![
        format!("Run with {} every 5 minutes.", native::name()),
        format!("Keep this file in place: {exe}"),
    ];
    if session.protection() == "Passphrase" {
        detail.push("Unlock again after a reboot or kernel key expiry.".into());
    }
    if !ui.confirm("Enable automatic updates?", &detail)? {
        return Ok("Schedule unchanged.");
    }
    native::install(exe)?;
    Ok("Scheduled every 5 minutes.")
}

#[cfg(any(unix, test))]
fn install_file(path: &std::path::Path, content: &str) -> Result<bool> {
    use std::{fs, io::Write};
    let dir = path.parent().ok_or(BAD_PATH)?;
    fs::create_dir_all(dir).map_err(|_| FAILED)?;
    if path.symlink_metadata().is_ok() {
        if path.is_symlink()
            || !path.is_file()
            || fs::read(path).map_err(|_| FAILED)? != content.as_bytes()
        {
            return Err("A different schedule file already exists. It was left untouched.");
        }
        return Ok(false);
    }
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| FAILED)?;
    file.write_all(content.as_bytes()).map_err(|_| FAILED)?;
    file.as_file().sync_all().map_err(|_| FAILED)?;
    file.persist_noclobber(path).map_err(|_| FAILED)?;
    Ok(true)
}

#[cfg(test)]
#[test]
fn only_reuses_own_identical_schedule_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("schedule");
    assert!(install_file(&path, "job").unwrap());
    assert!(!install_file(&path, "job").unwrap());
    assert!(install_file(&path, "different").is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "job");
}

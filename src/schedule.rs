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

pub const INTERVAL: std::time::Duration = std::time::Duration::from_secs(300);

pub enum Timer {
    System,
    Session,
    Off,
}

impl Timer {
    pub fn message(&self) -> &'static str {
        match self {
            Self::System => "Scheduled every 5 minutes.",
            Self::Session => "Checking every 5 min until exit.",
            Self::Off => "Schedule unchanged.",
        }
    }
}

pub fn offer(ui: &mut impl Wizard, session: &Session) -> Result<Timer> {
    offer_for(ui, session.unattended, session.protection())
}

fn offer_for(ui: &mut impl Wizard, unattended: bool, protection: &str) -> Result<Timer> {
    if !unattended {
        let keep_open = ui.confirm(
            "Keep syncing in this window?",
            &[
                "No persistent key store. Keep this session open for updates every 5 minutes."
                    .into(),
                "Exit to stop. Your next session will need the vault passphrase.".into(),
            ],
        )?;
        return Ok(if keep_open {
            Timer::Session
        } else {
            Timer::Off
        });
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
    if protection == "Passphrase" {
        detail.push("Unlock again after a reboot or kernel key expiry.".into());
    }
    if !ui.confirm("Enable automatic updates?", &detail)? {
        return Ok(Timer::Off);
    }
    native::install(exe)?;
    Ok(Timer::System)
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

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::Zeroizing;

    struct Answer(bool);

    impl Wizard for Answer {
        fn ask(&mut self, _: &'static str, _: &str, _: bool) -> Result<Zeroizing<String>> {
            panic!("a timer must never ask for a secret");
        }
        fn confirm(&mut self, _: &str, _: &[String]) -> Result<bool> {
            Ok(self.0)
        }
        fn progress(&mut self, _: &str) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn password_only_timers_stay_in_the_current_process() {
        assert!(matches!(
            offer_for(&mut Answer(true), false, "Passphrase"),
            Ok(Timer::Session)
        ));
        assert!(matches!(
            offer_for(&mut Answer(false), false, "Passphrase"),
            Ok(Timer::Off)
        ));
        assert!(matches!(
            offer_for(&mut Answer(false), true, "Passphrase"),
            Ok(Timer::Off)
        ));
    }
}

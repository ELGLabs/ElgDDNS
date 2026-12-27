use super::{BAD_PATH, CONFLICT, FAILED, Mode, Result, command, files, old_command};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const TAG: &str = "# org.elglabs.elgddns";
const TIMER: &str = "[Unit]
Description=Check Cloudflare Dynamic DNS once a minute

[Timer]
OnStartupSec=1min
OnUnitActiveSec=1min
AccuracySec=1s

[Install]
WantedBy=timers.target
";
const OLD_TIMER: &str = "[Unit]
Description=Check Cloudflare Dynamic DNS every five minutes

[Timer]
OnStartupSec=1min
OnUnitInactiveSec=5min
AccuracySec=15s

[Install]
WantedBy=timers.target
";

fn systemctl() -> Option<&'static str> {
    [
        "/usr/bin/systemctl",
        "/bin/systemctl",
        "/run/current-system/sw/bin/systemctl",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
}
fn cron_tool() -> Option<&'static str> {
    [
        "/usr/bin/crontab",
        "/bin/crontab",
        "/usr/sbin/crontab",
        "/usr/local/bin/crontab",
        "/run/current-system/sw/bin/crontab",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
}

// A crontab editor can be installed even if no daemon will read the table.
// On BusyBox the init script is also available without procps.
fn cron_running() -> bool {
    if Path::new("/etc/init.d/cron").is_file()
        && Path::new("/sbin/procd").exists()
        && command("/etc/init.d/cron", &["running"]).is_ok()
    {
        return true;
    }
    if Path::new("/run/systemd/system").is_dir()
        && systemctl().is_some_and(|ctl| {
            command(
                ctl,
                &["is-active", "--quiet", "cron.service", "crond.service"],
            )
            .is_ok()
        })
    {
        return true;
    }
    [
        "/usr/bin/pgrep",
        "/bin/pgrep",
        "/run/current-system/sw/bin/pgrep",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
    .is_some_and(|tool| command(tool, &["-x", "cron|crond"]).is_ok())
}

fn service(exe: &str) -> Result<String> {
    if exe.contains(['%', '$', '"', '\\', '\n', '\r']) {
        return Err(BAD_PATH);
    }
    Ok(format!(
        "[Unit]\nDescription=ELGLabs Cloudflare Dynamic DNS\n\n[Service]\nType=oneshot\nExecStart=\"{exe}\" --scheduled\n"
    ))
}
fn unit_dir() -> Result<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|p| p.join(".config")))
        .ok_or(FAILED)?;
    Ok(config.join("systemd/user"))
}

fn unit_state(dir: &Path, exe: &str) -> Result<Option<(bool, String)>> {
    let old_service = files::contents(&dir.join("elgddns.service"))?;
    let old_timer = files::contents(&dir.join("elgddns.timer"))?;
    let (saved, legacy) = match (old_service, old_timer.as_deref()) {
        (None, None) => return Ok(None),
        (Some(s), Some(TIMER)) => (s, false),
        (Some(s), Some(OLD_TIMER)) => (s, true),
        _ => return Err(CONFLICT),
    };
    let previous = old_command(exe);
    for name in [Some(exe), previous.as_deref()].into_iter().flatten() {
        let mut expected = service(name)?;
        if legacy {
            expected = expected.replace(" --scheduled\n", "\n");
        }
        if saved == expected {
            return Ok(Some((legacy, saved)));
        }
    }
    Err(CONFLICT)
}

fn timer(exe: &str, enable: bool) -> Result<()> {
    let dir = unit_dir()?;
    let state = unit_state(&dir, exe)?;
    if !enable && state.is_none() {
        return Ok(());
    }
    let ctl = systemctl().ok_or(FAILED)?;
    let unit = dir.join("elgddns.service");
    let timer = dir.join("elgddns.timer");
    let payload = service(exe)?;
    // Rollback must restore the exact previous path as well as the timer.
    let from = state.as_ref().map(|(_, saved)| saved.as_str());
    let from_timer = state
        .as_ref()
        .map(|(old, _)| if *old { OLD_TIMER } else { TIMER });
    let to = enable.then_some(payload.as_str());
    let to_timer = enable.then_some(TIMER);
    if !enable {
        command(ctl, &["--user", "disable", "--now", "elgddns.timer"])?;
    }
    files::update(&unit, from, to)?;
    if let Err(e) = files::update(&timer, from_timer, to_timer) {
        files::update(&unit, to, from)?;
        return Err(e);
    }
    let activate = || {
        command(ctl, &["--user", "daemon-reload"])?;
        if enable {
            command(ctl, &["--user", "enable", "--now", "elgddns.timer"])?;
            if from_timer == Some(OLD_TIMER) {
                command(ctl, &["--user", "restart", "elgddns.timer"])?;
            }
            command(ctl, &["--user", "is-active", "--quiet", "elgddns.timer"])?;
        }
        Ok(())
    };
    if let Err(e) = activate() {
        if state.is_none() {
            let _ = command(ctl, &["--user", "disable", "--now", "elgddns.timer"]);
        }
        files::update(&timer, to_timer, from_timer)?;
        files::update(&unit, to, from)?;
        let _ = command(ctl, &["--user", "daemon-reload"]);
        return Err(e);
    }
    Ok(())
}

fn cron_state(text: &str, exe: &str) -> Result<Option<bool>> {
    let mut entries = text.lines().filter(|l| l.ends_with(TAG));
    let Some(line) = entries.next() else {
        return Ok(None);
    };
    if entries.next().is_some() {
        return Err(CONFLICT);
    }
    let previous = old_command(exe);
    for name in [Some(exe), previous.as_deref()].into_iter().flatten() {
        if line == format!("* * * * * '{name}' --scheduled >/dev/null 2>&1 {TAG}") {
            return Ok(Some(false));
        }
        if line == format!("*/5 * * * * '{name}' >/dev/null 2>&1 {TAG}") {
            return Ok(Some(true));
        }
    }
    Err(CONFLICT)
}

fn edit(existing: &str, exe: &str, enable: bool) -> Result<Option<String>> {
    if exe.contains(['%', '\'', '\n', '\r']) {
        return Err(BAD_PATH);
    }
    let state = cron_state(existing, exe)?;
    let task = format!("* * * * * '{exe}' --scheduled >/dev/null 2>&1 {TAG}\n");
    if (enable && existing.lines().any(|line| line == task.trim_end()))
        || (!enable && state.is_none())
    {
        return Ok(None);
    }
    let mut result = String::new();
    for line in existing.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']).ends_with(TAG) {
            if enable {
                result.push_str(&task);
            }
        } else {
            result.push_str(line);
        }
    }
    if state.is_none() {
        if !result.is_empty() && !result.ends_with('\n') {
            result.push('\n');
        }
        result.push_str(&task);
    }
    Ok(Some(result))
}

fn read_cron(tool: &str) -> Result<String> {
    let data = Command::new(tool)
        .env("LC_ALL", "C")
        .arg("-l")
        .output()
        .map_err(|_| FAILED)?;
    if !data.status.success() {
        let msg = String::from_utf8_lossy(&data.stderr);
        if !data.stdout.is_empty()
            || !(msg.starts_with("no crontab for ")
                || (msg.starts_with("crontab: can't open")
                    && msg.contains("No such file or directory")))
        {
            return Err(FAILED);
        }
    }
    String::from_utf8(data.stdout).map_err(|_| FAILED)
}

fn cron(exe: &str, enable: bool) -> Result<()> {
    if enable && !cron_running() {
        return Err("The cron daemon is not running. Start cron or use a separate worker.");
    }
    let tool = cron_tool().ok_or(FAILED)?;
    let before = read_cron(tool)?;
    let Some(next) = edit(&before, exe, enable)? else {
        return Ok(());
    };
    if read_cron(tool)? != before {
        return Err("Crontab changed. Try again.");
    }
    let mut child = Command::new(tool)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| FAILED)?;
    let wrote = child.stdin.take().ok_or(FAILED)?.write_all(next.as_bytes());
    let status = child.wait().map_err(|_| FAILED)?;
    if wrote.is_err() || !status.success() || edit(&read_cron(tool)?, exe, enable)?.is_some() {
        return Err(FAILED);
    }
    Ok(())
}

pub(super) fn select(exe: &str) -> Result<(Mode, bool)> {
    let units = unit_state(&unit_dir()?, exe)?;
    let cron = cron_tool().and_then(|tool| read_cron(tool).ok());
    let tagged = cron
        .as_deref()
        .map(|text| cron_state(text, exe))
        .transpose()?
        .flatten();
    if units.is_some() && tagged.is_some() {
        return Err(CONFLICT);
    }
    if let Some(old) = tagged {
        return Ok((Mode::Cron, old));
    }
    if let Some((old, _)) = units {
        return Ok((Mode::Systemd, old));
    }
    let use_cron = cron.is_some() && cron_running();
    if use_cron && std::env::var_os("SSH_CONNECTION").is_some() {
        return Ok((Mode::Cron, false));
    }
    if Path::new("/run/systemd/system").is_dir()
        && systemctl().is_some_and(|ctl| {
            command(ctl, &["--user", "is-active", "--quiet", "timers.target"]).is_ok()
        })
    {
        return Ok((Mode::Systemd, false));
    }
    Ok((if use_cron { Mode::Cron } else { Mode::Worker }, false))
}

pub(super) fn configure(mode: Mode, exe: &str, enable: bool) -> Result<()> {
    match mode {
        Mode::Systemd => timer(exe, enable),
        Mode::Cron => cron(exe, enable),
        _ => Err(CONFLICT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cron_preserves_other_jobs_and_upgrades_only_the_original_line() {
        let existing = "# user\n0 0 * * * backup";
        let exe = "/opt/my app/elgddns";
        let job = edit(existing, exe, true).unwrap().unwrap();
        assert!(job.starts_with(existing));
        assert!(job.contains("* * * * * '/opt/my app/elgddns' --scheduled"));
        assert!(edit(&job, exe, true).unwrap().is_none());
        assert_eq!(
            edit(&job, exe, false).unwrap().unwrap(),
            format!("{existing}\n")
        );
        let old = format!("{existing}\n*/5 * * * * '{exe}' >/dev/null 2>&1 {TAG}\n");
        assert_eq!(edit(&old, exe, true).unwrap().unwrap(), job);
        for before in [&old, &job] {
            let previous = before.replace("/elgddns'", "/elglabs'");
            assert_eq!(edit(&previous, exe, true).unwrap().unwrap(), job);
            assert_eq!(
                edit(&previous, exe, false).unwrap().unwrap(),
                format!("{existing}\n")
            );
            assert!(edit(&previous, "/another/elgddns", true).is_err());
            assert!(edit(&previous.replace("2>&1", "2>&2"), exe, true).is_err());
        }
        assert!(edit(&job, "/other", false).is_err());
        assert!(edit(&format!("{job}{old}"), exe, true).is_err());
        for name in ["bad%path", "bad'path", "bad\npath"] {
            assert!(edit("", name, true).is_err());
        }
    }
    #[test]
    fn owned_systemd_pairs_are_recognized() {
        let dir = tempfile::tempdir().unwrap();
        let exe = "/opt/my app/elgddns";
        let svc = service(exe).unwrap();
        assert!(svc.ends_with("ExecStart=\"/opt/my app/elgddns\" --scheduled\n"));
        assert!(service("/tmp/%i").is_err());
        assert!(service("/tmp/$HOME").is_err());
        let root = dir.path();
        assert_eq!(unit_state(root, exe).unwrap(), None);
        for (timer, body, old) in [
            (TIMER, svc.clone(), false),
            (OLD_TIMER, svc.replace(" --scheduled\n", "\n"), true),
        ] {
            std::fs::write(root.join("elgddns.timer"), timer).unwrap();
            for content in [body.clone(), body.replace("/elgddns", "/elglabs")] {
                std::fs::write(root.join("elgddns.service"), &content).unwrap();
                assert_eq!(unit_state(root, exe).unwrap(), Some((old, content)));
                assert!(unit_state(root, "/another/elgddns").is_err());
            }
        }
    }
}

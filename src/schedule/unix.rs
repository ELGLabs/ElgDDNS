use super::{BAD_PATH, FAILED, Result, command, install_file};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const SYSTEMCTL: &str = "/usr/bin/systemctl";
const TAG: &str = "# org.elglabs.elgddns";
const TIMER: &str = "[Unit]
Description=Check Cloudflare Dynamic DNS every five minutes

[Timer]
OnStartupSec=1min
OnUnitInactiveSec=5min
AccuracySec=15s

[Install]
WantedBy=timers.target
";

pub(super) fn name() -> &'static str {
    if Path::new("/run/systemd/system").is_dir() && Path::new(SYSTEMCTL).is_file() {
        "systemd user timer"
    } else {
        "cron"
    }
}

fn service(exe: &str) -> Result<String> {
    if exe.contains(['%', '$', '"', '\\', '\n', '\r']) {
        return Err(BAD_PATH);
    }
    Ok(format!(
        "[Unit]\nDescription=ELGLabs Cloudflare Dynamic DNS\n\n[Service]\nType=oneshot\nExecStart=\"{exe}\"\n"
    ))
}

fn timer(exe: &str) -> Result<()> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|p| p.join(".config")))
        .ok_or(FAILED)?;
    let dir = config.join("systemd/user");
    let unit = dir.join("elgddns.service");
    let created = install_file(&unit, &service(exe)?)?;
    if let Err(e) = install_file(&dir.join("elgddns.timer"), TIMER) {
        if created {
            let _ = std::fs::remove_file(unit);
        }
        return Err(e);
    }
    command(SYSTEMCTL, &["--user", "daemon-reload"])?;
    command(SYSTEMCTL, &["--user", "enable", "--now", "elgddns.timer"])?;
    command(
        SYSTEMCTL,
        &["--user", "is-active", "--quiet", "elgddns.timer"],
    )
}

fn append(existing: &str, exe: &str) -> Result<Option<String>> {
    if exe.contains(['%', '\'', '\n', '\r']) {
        return Err(BAD_PATH);
    }
    let task = format!("*/5 * * * * '{exe}' >/dev/null 2>&1 {TAG}");
    if let Some(line) = existing.lines().find(|l| l.ends_with(TAG)) {
        if line != task {
            return Err("An elgddns cron entry already exists at a different path.");
        }
        return Ok(None);
    }
    let newline = if existing.is_empty() || existing.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    Ok(Some(format!("{existing}{newline}{task}\n")))
}

fn cron(exe: &str) -> Result<()> {
    let tool = ["/usr/bin/crontab", "/bin/crontab", "/usr/sbin/crontab"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .ok_or(FAILED)?;
    let read = || {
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
    };
    let before = read()?;
    let Some(next) = append(&before, exe)? else {
        return Ok(());
    };
    if read()? != before {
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
    if wrote.is_err() || !status.success() || append(&read()?, exe)?.is_some() {
        return Err(FAILED);
    }
    Ok(())
}

pub(super) fn install(exe: &str) -> Result<()> {
    if name() == "cron" {
        cron(exe)
    } else {
        timer(exe)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_existing_jobs_and_avoids_duplicates() {
        let existing = "# user\n0 0 * * * backup";
        let job = append(existing, "/opt/my app/elglabs").unwrap().unwrap();
        assert!(job.starts_with(existing));
        assert!(append(&job, "/opt/my app/elglabs").unwrap().is_none());
        assert!(append(&job, "/new/file").is_err());
        for unsafe_name in ["bad%path", "bad'path", "bad\npath"] {
            assert!(append("", unsafe_name).is_err());
        }
    }
    #[test]
    fn systemd_payload_uses_one_quoted_path() {
        assert!(
            service("/opt/my app/elglabs")
                .unwrap()
                .ends_with("ExecStart=\"/opt/my app/elglabs\"\n")
        );
        assert!(service("/tmp/%i").is_err());
        assert!(service("/tmp/$HOME").is_err());
    }
}

use super::{CONFLICT, FAILED, Mode, Result, command, files};

const CTL: &str = "/bin/launchctl";
fn domain() -> String {
    // SAFETY: getuid only returns the current account ID.
    format!("gui/{}", unsafe { libc::getuid() })
}

fn plist(exe: &str, legacy: bool) -> String {
    let escaped = exe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let arg = if legacy {
        ""
    } else {
        "<string>--scheduled</string>"
    };
    let seconds = if legacy { 300 } else { 60 };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>Label</key><string>org.elglabs.elgddns</string>
    <key>ProgramArguments</key><array><string>{escaped}</string>{arg}</array>
    <key>StartInterval</key><integer>{seconds}</integer>
    <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
    )
}

fn path() -> Result<std::path::PathBuf> {
    Ok(std::env::home_dir()
        .ok_or(FAILED)?
        .join("Library/LaunchAgents/org.elglabs.elgddns.plist"))
}

fn existing(exe: &str) -> Result<Option<String>> {
    let old = files::contents(&path()?)?;
    if let Some(text) = &old
        && text != &plist(exe, true)
        && text != &plist(exe, false)
    {
        return Err(CONFLICT);
    }
    Ok(old)
}

pub(super) fn select(exe: &str) -> Result<(Mode, bool)> {
    let old = existing(exe)?;
    let legacy = old.as_deref() == Some(plist(exe, true).as_str());
    if old.is_some() || command(CTL, &["print", &domain()]).is_ok() {
        Ok((Mode::Launchd, legacy))
    } else {
        Ok((Mode::Worker, false))
    }
}

pub(super) fn configure(mode: Mode, exe: &str, enable: bool) -> Result<()> {
    if mode != Mode::Launchd {
        return Err(CONFLICT);
    }
    let path = path()?;
    let filename = path.to_str().ok_or(FAILED)?;
    let old = existing(exe)?;
    let domain = domain();
    let job = format!("{domain}/org.elglabs.elgddns");
    let loaded = command(CTL, &["print", &job]).is_ok();
    if loaded && old.is_none() {
        return Err(CONFLICT);
    }
    let new = enable.then(|| plist(exe, false));
    if old == new && loaded == enable {
        return Ok(());
    }
    if loaded {
        command(CTL, &["bootout", &domain, filename])?;
    }
    let changed = files::update(&path, old.as_deref(), new.as_deref());
    if let Err(err) = changed {
        if loaded {
            let _ = command(CTL, &["bootstrap", &domain, filename]);
        }
        return Err(err);
    }
    if enable && command(CTL, &["bootstrap", &domain, filename]).is_err() {
        files::update(&path, new.as_deref(), old.as_deref())?;
        if loaded {
            let _ = command(CTL, &["bootstrap", &domain, filename]);
        }
        return Err(FAILED);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn plist_escapes_paths_and_passes_native_validation() {
    let text = plist("/Applications/Foo & Bar <test>/elglabs", false);
    assert!(text.contains("Foo &amp; Bar &lt;test&gt;"));
    assert!(text.contains("<string>--scheduled</string>"));
    assert!(text.contains("<integer>60</integer>"));
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("test.plist");
    files::update(&file, None, Some(&text)).unwrap();
    command("/usr/bin/plutil", &["-lint", file.to_str().unwrap()]).unwrap();
}

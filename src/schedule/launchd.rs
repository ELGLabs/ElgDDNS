use super::{CONFLICT, FAILED, Mode, Result, command, files, old_command};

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

fn legacy_job(text: &str, exe: &str) -> Result<bool> {
    let previous = old_command(exe);
    for name in [Some(exe), previous.as_deref()].into_iter().flatten() {
        if text == plist(name, false) {
            return Ok(false);
        }
        if text == plist(name, true) {
            return Ok(true);
        }
    }
    Err(CONFLICT)
}

pub(super) fn select(exe: &str) -> Result<(Mode, bool)> {
    let old = files::contents(&path()?)?;
    let legacy = old
        .as_deref()
        .map(|text| legacy_job(text, exe))
        .transpose()?
        .unwrap_or(false);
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
    let old = files::contents(&path)?;
    if let Some(text) = &old {
        legacy_job(text, exe)?;
    }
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
fn accepts_only_matching_launch_agents_after_rename() {
    let exe = "/Applications/Foo & Bar/elgddns";
    for legacy in [true, false] {
        for name in [exe, "/Applications/Foo & Bar/elglabs"] {
            let text = plist(name, legacy);
            assert_eq!(legacy_job(&text, exe), Ok(legacy));
            assert_eq!(legacy_job(&text, "/another/elgddns"), Err(CONFLICT));
            assert_eq!(legacy_job(&format!("{text}edited"), exe), Err(CONFLICT));
        }
    }
    assert_eq!(
        legacy_job(
            &plist("/Applications/Foo & Bar/elglabs", false),
            "/Applications/Foo & Bar/custom"
        ),
        Err(CONFLICT)
    );
}

#[cfg(test)]
#[test]
fn plist_escapes_paths_and_passes_native_validation() {
    let text = plist("/Applications/Foo & Bar <test>/elgddns", false);
    assert!(text.contains("Foo &amp; Bar &lt;test&gt;"));
    assert!(text.contains("<string>--scheduled</string>"));
    assert!(text.contains("<integer>60</integer>"));
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("test.plist");
    files::update(&file, None, Some(&text)).unwrap();
    command("/usr/bin/plutil", &["-lint", file.to_str().unwrap()]).unwrap();
}

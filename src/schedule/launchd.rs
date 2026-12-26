use super::{FAILED, Result, command, install_file};

pub(super) fn name() -> &'static str {
    "launchd at login"
}

fn plist(exe: &str) -> String {
    let escaped = exe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>Label</key><string>org.elglabs.elgddns</string>
    <key>ProgramArguments</key><array><string>{escaped}</string></array>
    <key>StartInterval</key><integer>300</integer>
    <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
    )
}

pub(super) fn install(exe: &str) -> Result<()> {
    let home = std::env::home_dir().ok_or(FAILED)?;
    let path = home.join("Library/LaunchAgents/org.elglabs.elgddns.plist");
    let created = install_file(&path, &plist(exe))?;
    // SAFETY: getuid reads the current process identity.
    let domain = format!("gui/{}", unsafe { libc::getuid() });
    let job = format!("{domain}/org.elglabs.elgddns");
    if !created && command("/bin/launchctl", &["print", &job]).is_ok() {
        return Ok(());
    }
    if command(
        "/bin/launchctl",
        &["bootstrap", &domain, path.to_str().ok_or(FAILED)?],
    )
    .is_err()
    {
        if created {
            let _ = std::fs::remove_file(path);
        }
        return Err(FAILED);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn plist_escapes_paths_and_passes_native_validation() {
    let text = plist("/Applications/Foo & Bar <test>/elglabs");
    assert!(text.contains("Foo &amp; Bar &lt;test&gt;"));
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("test.plist");
    install_file(&file, &text).unwrap();
    command("/usr/bin/plutil", &["-lint", file.to_str().unwrap()]).unwrap();
}

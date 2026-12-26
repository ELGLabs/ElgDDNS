use std::process::{Command, Output, Stdio};

fn run(args: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_elglabs"))
        .args(args)
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .stdin(Stdio::null())
        .output()
        .expect("could not run elglabs");
    assert!(!home.path().join(".elglabs/elgddns/vault.bin").exists());
    output
}

#[test]
fn unattended_first_runs_never_prompt_or_write_credentials() {
    for args in [&[][..], &["tui"][..]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("elglabs:"));
    }
}

#[test]
fn rejects_unknown_or_extra_arguments_without_echoing_them() {
    for args in [&["unexpected"][..], &["tui", "unexpected"][..]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, b"Usage: elglabs [tui]\n");
    }
}

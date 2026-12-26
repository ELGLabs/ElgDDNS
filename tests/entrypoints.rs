use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_elglabs"))
        .args(args)
        .output()
        .expect("could not run elglabs")
}

#[test]
fn routes_only_the_two_documented_invocations() {
    for (args, mode) in [(&[][..], "[CLI]"), (&["tui"][..], "[TUI]")] {
        let output = run(args);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert!(String::from_utf8_lossy(&output.stdout).contains(mode));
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

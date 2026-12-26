use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let mode = match (args.next(), args.next()) {
        (None, None) => "CLI",
        (Some(arg), None) if arg == "tui" => "TUI",
        _ => {
            eprintln!("Usage: elglabs [tui]");
            return ExitCode::from(2);
        }
    };

    println!("ELGLabs / elgddns {} [{mode}]", env!("CARGO_PKG_VERSION"));
    println!("Preview build. The dashboard and DNS sync are not available yet.");
    ExitCode::SUCCESS
}

mod app;
mod cli;
mod container;
mod schedule;
#[cfg(feature = "tui")]
mod tui;

use elgddns::storage::Storage;
use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let tui = match (args.next(), args.next()) {
        (None, None) => false,
        (Some(arg), None) if arg == "tui" => true,
        (Some(arg), None) if arg == "--scheduled" => {
            return finish(Storage::home().and_then(|s| schedule::scheduled(&s)));
        }
        (Some(arg), None) if arg == "--worker" => {
            return finish(Storage::home().and_then(|s| schedule::worker::run(&s)));
        }
        _ => {
            eprintln!("Usage: elgddns [tui]");
            return ExitCode::from(2);
        }
    };
    let result = if tui {
        #[cfg(feature = "tui")]
        {
            tui::run()
        }
        #[cfg(not(feature = "tui"))]
        {
            Err("TUI unavailable in this build. Run elgddns for CLI setup.")
        }
    } else {
        Storage::home().and_then(|storage| cli::run(&storage))
    };
    finish(result)
}

fn finish(result: elgddns::http::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("elgddns: {error}");
            ExitCode::FAILURE
        }
    }
}

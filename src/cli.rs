use crate::app::{Session, Wizard};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal,
};
use elgddns::{http::Result, storage::Storage};
use std::io::{self, IsTerminal, Write};
use zeroize::Zeroizing;

struct Console;

const TERMINAL: &str = "Run elglabs in an interactive terminal to set up or unlock the vault.";

impl Wizard for Console {
    fn ask(&mut self, label: &'static str, hint: &str, secret: bool) -> Result<Zeroizing<String>> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(TERMINAL);
        }
        println!("{hint}");
        if secret {
            return hidden(label).map_err(|_| "Hidden input cancelled or unavailable.");
        }
        print!("{label} > ");
        io::stdout().flush().map_err(|_| TERMINAL)?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line).map_err(|_| TERMINAL)? == 0 {
            return Err("Input cancelled.");
        }
        Ok(Zeroizing::new(line.trim().to_owned()))
    }

    fn unlock(&mut self) -> Result<Zeroizing<String>> {
        if crate::container::active() && !io::stdin().is_terminal() {
            crate::container::unlock()
        } else {
            self.ask(
                "Vault passphrase",
                "Unlock the local vault to continue.",
                true,
            )
        }
    }

    fn confirm(&mut self, title: &str, lines: &[String]) -> Result<bool> {
        for line in lines {
            println!("  {line}");
        }
        let answer = self.ask("Confirm [y/N]", title, false)?;
        Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
    }

    fn progress(&mut self, message: &str) -> Result<()> {
        println!("{message}");
        Ok(())
    }
}

fn sync_once(session: &mut Session, storage: &Storage) -> Result<()> {
    let mut ok = true;
    for outcome in session.sync(storage, false)? {
        let host = &session.profile.hostname;
        let family = outcome.family;
        match outcome.result {
            Ok((ip, status)) => println!("{host}  {family}  {ip}  {}", status.text()),
            Err(e) => {
                eprintln!("{host}  {family}  {e}");
                ok = false;
            }
        }
    }
    if !ok {
        return Err("Some records could not be synchronized.");
    }
    Ok(())
}

pub fn run(storage: &Storage) -> Result<()> {
    use crate::schedule::{self, Timer};
    let mut ui = Console;
    let headless = crate::container::active() && !io::stdin().is_terminal();
    let mut session = match Session::open(storage, &mut ui)? {
        Some(mut saved) => {
            if headless {
                loop {
                    if let Err(error) = sync_once(&mut saved, storage) {
                        eprintln!("{error}");
                    }
                    std::thread::sleep(schedule::INTERVAL);
                }
            }
            sync_once(&mut saved, storage)?;
            if saved.unattended {
                return Ok(());
            }
            saved
        }
        None => {
            if headless {
                return Err(
                    "Run this image with -it and a persistent data volume to complete setup first.",
                );
            }
            let Some(new) = Session::setup(storage, &mut ui, None)? else {
                println!("Cancelled. DNS and settings were left unchanged.");
                return Ok(());
            };
            println!(
                "{} synchronized. Vault protection: {}",
                new.profile.hostname,
                new.protection()
            );
            new
        }
    };
    let timer = schedule::offer(&mut ui, &session)?;
    println!("{}", timer.message());
    if matches!(timer, Timer::Session) {
        println!("Press Ctrl+C to stop.");
        loop {
            std::thread::sleep(schedule::INTERVAL);
            if let Err(error) = sync_once(&mut session, storage) {
                eprintln!("{error}");
            }
        }
    }
    Ok(())
}

fn hidden(label: &str) -> io::Result<Zeroizing<String>> {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = terminal::disable_raw_mode();
            let _ = writeln!(io::stdout());
        }
    }
    // Disable echo before the prompt is visible, including on immediate paste.
    terminal::enable_raw_mode()?;
    let _restore = Restore;
    write!(io::stdout(), "{label} > ")?;
    io::stdout().flush()?;
    let mut input = Zeroizing::new(String::with_capacity(1024));
    loop {
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) || key.code == KeyCode::Esc {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match key.code {
            KeyCode::Enter => return Ok(input),
            KeyCode::Backspace => {
                input.pop();
            }
            KeyCode::Char(ch) if !ch.is_control() && input.len() + ch.len_utf8() <= 1024 => {
                input.push(ch)
            }
            KeyCode::Char(_) => return Err(io::ErrorKind::InvalidInput.into()),
            _ => {}
        }
    }
}

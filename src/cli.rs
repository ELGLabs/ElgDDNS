use crate::app::{CANCEL, HostAction, Input, Session, SyncKind, Wizard, pasted_line};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, terminal,
};
use elgddns::{http::Result, storage::Storage};
use std::io::{self, IsTerminal, Write};
use zeroize::Zeroizing;

struct Console {
    interactive: bool,
}

const TERMINAL: &str = "Run elgddns in an interactive terminal to set up or unlock the vault.";

impl Wizard for Console {
    fn ask(&mut self, label: &'static str, hint: &str, input: Input) -> Result<Zeroizing<String>> {
        if !self.interactive {
            return Err(TERMINAL);
        }
        println!("{hint}");
        if input.hidden() {
            return hidden(label).map_err(|e| match e.kind() {
                io::ErrorKind::InvalidInput => "Paste one non-empty line of at most 1024 bytes.",
                _ => "Hidden input cancelled or unavailable.",
            });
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
        if !self.interactive && (crate::container::active() || crate::container::service()) {
            crate::container::unlock()
        } else {
            self.ask(
                "Vault passphrase",
                "Unlock the local vault to continue.",
                Input::Secret,
            )
        }
    }

    fn confirm(&mut self, title: &str, lines: &[String]) -> Result<bool> {
        for line in lines {
            println!("  {line}");
        }
        let answer = self.ask("Confirm [y/N]", title, Input::Text)?;
        Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
    }

    fn retry(&mut self, prompt: &str, error: &'static str) -> Result<()> {
        let answer = self.ask("Retry [y/N]", &format!("{error}\n{prompt}"), Input::Text)?;
        if answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes") {
            Ok(())
        } else {
            Err(CANCEL)
        }
    }

    fn progress(&mut self, message: &str) -> Result<()> {
        println!("{message}");
        Ok(())
    }
}

fn sync_once(session: &mut Session, storage: &Storage, kind: SyncKind) -> Result<()> {
    let mut ok = true;
    for outcome in session.sync(storage, kind)? {
        let host = &outcome.hostname;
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

pub(crate) fn unattended(store: &Storage) -> Result<Session> {
    Session::open(store, &mut Console { interactive: false })?
        .ok_or("Set up the profile with elgddns first.")
}

fn service(store: &Storage) -> Result<()> {
    let minutes = crate::schedule::service_interval()?;
    let _worker = store
        .worker_lease()?
        .ok_or("A worker already owns this profile.")?;
    crate::schedule::check_service(store)?;
    let mut session = unattended(store)?;
    loop {
        let start = std::time::Instant::now();
        if session.changed(store)? {
            session = unattended(store)?;
        }
        if let Err(error) = sync_once(&mut session, store, SyncKind::Background) {
            eprintln!("{error}");
        }
        std::thread::sleep(
            minutes
                .duration()
                .saturating_sub(start.elapsed())
                .max(std::time::Duration::from_secs(1)),
        );
    }
}

pub fn run(storage: &Storage) -> Result<()> {
    use crate::schedule;
    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal();
    let mut ui = Console { interactive };
    if !interactive && (crate::container::active() || crate::container::service()) {
        return service(storage);
    }
    let Some(mut session) = Session::open(storage, &mut ui)? else {
        if !interactive {
            return Err(TERMINAL);
        }
        let new = match Session::setup(storage, &mut ui, None) {
            Ok(Some(new)) => new,
            Ok(None) | Err(CANCEL) => {
                println!("Cancelled. DNS and settings were left unchanged.");
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        for host in &new.hosts {
            println!("{} synchronized.", host.profile.hostname);
        }
        println!("Vault protection: {}", new.protection());
        println!("{}", schedule::offer(storage, &mut ui, &new)?);
        return Ok(());
    };
    let mut result = sync_once(&mut session, storage, SyncKind::Once);
    if !interactive {
        return result;
    }

    loop {
        let count = session.hosts.len();
        match schedule::status(storage) {
            Ok(status) => println!("\nTimer  {status}"),
            Err(error) => println!("\nTimer  {error}"),
        }
        for (i, host) in session.hosts.iter().enumerate() {
            println!("  {}  {}", i + 1, host.profile.hostname);
        }
        let choice = ui.ask(
            "Settings",
            if !HostAction::Remove.available(count) {
                "A Add names   E Edit name or token   T Timer   Enter Done"
            } else if !HostAction::Add.available(count) {
                "List full   E Edit name or token   R Remove   T Timer   Enter Done"
            } else {
                "A Add names   E Edit name or token   R Remove   T Timer   Enter Done"
            },
            Input::OptionalText,
        )?;
        let action = match choice.to_ascii_lowercase().as_str() {
            "a" => HostAction::Add,
            "e" => HostAction::Edit,
            "r" => HostAction::Remove,
            "t" => {
                println!("{}", schedule::offer(storage, &mut ui, &session)?);
                return result;
            }
            "" | "q" => return result,
            _ => {
                println!("Choose a listed action or press Enter to finish.");
                continue;
            }
        };
        if !action.available(count) {
            if action == HostAction::Remove {
                println!("Keep one hostname. Use E to edit it or T to stop background sync.");
            } else {
                println!("List full. Edit or remove a hostname first.");
            }
            continue;
        }
        let index = if action == HostAction::Add || session.hosts.len() == 1 {
            0
        } else {
            let number = ui.ask(
                "Number",
                "Choose a hostname from the list. Enter cancels.",
                Input::OptionalText,
            )?;
            if number.is_empty() {
                continue;
            }
            let n = number.parse::<usize>().unwrap_or(0);
            if !(1..=session.hosts.len()).contains(&n) {
                println!("Choose a number in the list.");
                continue;
            }
            n - 1
        };
        match Session::setup(storage, &mut ui, Some((&session, action, index))) {
            Ok(Some(new)) => {
                session = new;
                println!("Settings saved.");
                if result.is_err() {
                    result = sync_once(&mut session, storage, SyncKind::Once);
                }
            }
            Ok(None) | Err(CANCEL) => println!("Cancelled. Settings unchanged."),
            Err(error) => return Err(error),
        }
    }
}

fn hidden(label: &str) -> io::Result<Zeroizing<String>> {
    struct Restore {
        bracketed: bool,
    }
    impl Drop for Restore {
        fn drop(&mut self) {
            if self.bracketed {
                let _ = execute!(io::stdout(), event::DisableBracketedPaste);
            }
            let _ = terminal::disable_raw_mode();
            let _ = writeln!(io::stdout());
        }
    }
    // Disable echo before the prompt is visible, including on immediate paste.
    terminal::enable_raw_mode()?;
    let mut restore = Restore { bracketed: false };
    if !matches!(std::env::var("TERM").as_deref(), Ok("dumb" | "")) {
        // Older consoles only send key events. Keep plain input available.
        restore.bracketed = execute!(io::stdout(), event::EnableBracketedPaste).is_ok();
    }
    write!(io::stdout(), "{label} > ")?;
    io::stdout().flush()?;
    let mut input = Zeroizing::new(String::with_capacity(1024));
    loop {
        let key = match event::read()? {
            Event::Key(key) => key,
            Event::Paste(data) => {
                let data = Zeroizing::new(data);
                let line = pasted_line(&data, 1024 - input.len())
                    .map_err(|_| io::ErrorKind::InvalidInput)?;
                input.push_str(line);
                continue;
            }
            _ => continue,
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

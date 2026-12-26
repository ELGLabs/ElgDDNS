//! No UI work on scheduled runs. The event loop blocks while the screen is idle.
mod art;
mod pointer;
mod view;

use crate::app::{Session, Wizard, now};
use crate::schedule::{self, Timer};
use crossterm::{
    cursor::Show,
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use elgddns::{http::Result, storage::Storage};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, IsTerminal};
use std::time::Instant;
use view::{Depth, Page};
use zeroize::Zeroizing;

const CANCEL: &str = "Cancelled.";
const DISPLAY: &str = "Terminal unavailable. Run elglabs for CLI setup.";

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            DisableMouseCapture,
            DisableBracketedPaste,
            Show,
            LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

struct Screen {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    depth: Depth,
    pointer: pointer::Pointer,
}

impl Screen {
    fn input(&mut self) -> Result<Event> {
        loop {
            let event = event::read().map_err(|_| DISPLAY)?;
            if let Event::Key(key) = event {
                if key.kind == KeyEventKind::Release {
                    continue;
                }
                if key.code == KeyCode::Esc
                    || key.modifiers.contains(KeyModifiers::CONTROL)
                        && matches!(key.code, KeyCode::Char('c' | 'd'))
                {
                    return Err(CANCEL);
                }
            }
            match event {
                Event::Key(key) if key.code == KeyCode::F(2) => {
                    if self.pointer.selecting {
                        execute!(io::stdout(), EnableMouseCapture)
                    } else {
                        execute!(io::stdout(), DisableMouseCapture)
                    }
                    .map_err(|_| DISPLAY)?;
                    self.pointer.selecting = !self.pointer.selecting;
                    self.pointer.reset();
                    return Ok(Event::FocusGained);
                }
                Event::Mouse(mouse) => match self.pointer.respond(mouse) {
                    pointer::Response::Activate(KeyCode::Esc) => return Err(CANCEL),
                    pointer::Response::Activate(key) => return Ok(Event::Key(key.into())),
                    pointer::Response::Repaint => return Ok(event),
                    pointer::Response::Ignore => continue,
                },
                _ => {
                    self.pointer.reset();
                    return Ok(event);
                }
            }
        }
    }

    fn present(&mut self, page: Page<'_>, blink: bool) -> Result<bool> {
        let mut fits = false;
        self.terminal
            .draw(|f| {
                let area = f.area();
                fits = view::draw(
                    f.buffer_mut(),
                    area,
                    self.depth,
                    &page,
                    blink,
                    &mut self.pointer,
                );
            })
            .map_err(|_| DISPLAY)?;
        Ok(fits)
    }

    fn error(&mut self, error: &'static str) -> Result<()> {
        loop {
            self.present(
                Page {
                    section: "ATTENTION",
                    title: "Check your setup",
                    lines: &[error.to_string()],
                    field: None,
                    keys: "Enter  Retry     Esc  Cancel",
                    alert: true,
                },
                false,
            )?;
            if let Event::Key(key) = self.input()?
                && key.code == KeyCode::Enter
            {
                return Ok(());
            }
        }
    }
}

impl Wizard for Screen {
    fn ask(&mut self, label: &'static str, hint: &str, secret: bool) -> Result<Zeroizing<String>> {
        let mut value = Zeroizing::new(String::with_capacity(1024));
        loop {
            let field = if secret && !value.is_empty() {
                "********"
            } else if secret {
                ""
            } else {
                value.as_str()
            };
            let fits = self.present(
                Page {
                    section: "CONNECT",
                    title: label,
                    lines: &[hint.into()],
                    field: Some(field),
                    keys: "Enter  Next      Esc  Cancel",
                    alert: false,
                },
                false,
            )?;
            match self.input()? {
                Event::Key(key) => match key.code {
                    KeyCode::Enter if fits && !value.is_empty() => return Ok(value),
                    KeyCode::Backspace => {
                        value.pop();
                    }
                    KeyCode::Char(ch) if !ch.is_control() && (secret || ch.is_ascii()) => {
                        if value.len() + ch.len_utf8() > 1024 {
                            return Err("Input is too long.");
                        }
                        value.push(ch);
                    }
                    _ => {}
                },
                Event::Paste(data) => {
                    let data = Zeroizing::new(data);
                    let part = data.trim_end_matches(['\n', '\r']);
                    if part.chars().any(char::is_control)
                        || (!secret && !part.is_ascii())
                        || value.len() + part.len() > 1024
                    {
                        return Err("Paste one line. Use Punycode for international domain names.");
                    }
                    value.push_str(part);
                }
                _ => {}
            }
        }
    }

    fn confirm(&mut self, title: &str, lines: &[String]) -> Result<bool> {
        loop {
            let fits = self.present(
                Page {
                    section: "REVIEW",
                    title,
                    lines,
                    field: None,
                    keys: "Y  Confirm      N  Cancel",
                    alert: true,
                },
                false,
            )?;
            if let Event::Key(key) = self.input()? {
                match key.code {
                    KeyCode::Char('y' | 'Y') if fits => return Ok(true),
                    KeyCode::Char('n' | 'N') | KeyCode::Enter => return Ok(false),
                    _ => {}
                }
            }
        }
    }

    fn progress(&mut self, message: &str) -> Result<()> {
        self.present(
            Page {
                section: "CLOUDFLARE",
                title: "Working with Cloudflare",
                lines: &[message.into()],
                field: None,
                keys: "Working...",
                alert: false,
            },
            true,
        )?;
        Ok(())
    }
}

fn dashboard(
    screen: &mut Screen,
    store: &Storage,
    mut session: Session,
    first: bool,
) -> Result<()> {
    let mut deadline: Option<Instant> = None;
    let mut message = String::new();
    let mut alert = false;
    if first {
        match crate::schedule::offer(screen, &session) {
            Ok(timer) => {
                if matches!(timer, Timer::Session) {
                    deadline = Some(Instant::now() + schedule::INTERVAL);
                }
                message = timer.message().into();
            }
            Err(CANCEL) => {}
            Err(error) => {
                alert = true;
                message = error.into();
            }
        }
    }
    loop {
        let mut lines = vec![session.profile.hostname.clone(), String::new()];
        for target in &session.profile.targets {
            match session.state.get(&target.id) {
                Some(e) => {
                    lines.push(format!("{:<5}  {}", target.family.kind(), e.ip));
                    let mins = now().saturating_sub(e.verified) / 60;
                    lines.push(format!("Last verified {mins} min ago"));
                }
                None => lines.push(format!("{}   No local verification yet", target.family)),
            }
        }
        lines.push(String::new());
        lines.push(format!("Vault  {}", session.protection()));
        if deadline.is_some() {
            lines.push("Auto  Every 5 min in this window".into());
        } else if !session.unattended {
            lines.push("S  Start automatic updates".into());
        }
        if !message.is_empty() {
            lines.push(String::new());
            lines.push(message.clone());
        }
        screen.present(
            Page {
                section: "OVERVIEW",
                title: "Cloudflare DNS",
                lines: &lines,
                field: None,
                keys: "U Sync  E Edit  S Timer  Q Quit",
                alert,
            },
            false,
        )?;
        let due = if let Some(at) = deadline {
            let wait = at.saturating_duration_since(Instant::now());
            wait.is_zero() || !event::poll(wait).map_err(|_| DISPLAY)?
        } else {
            false
        };
        let code = if due {
            KeyCode::Char('u')
        } else if let Event::Key(key) = screen.input()? {
            key.code
        } else {
            continue;
        };
        match code {
            KeyCode::Char('q' | 'Q') => return Ok(()),
            KeyCode::Char('f' | 'F') => {
                screen.depth = if screen.depth == Depth::Mono {
                    Depth::detect()
                } else {
                    Depth::Mono
                }
            }
            KeyCode::Char('s' | 'S') if deadline.is_some() => {
                deadline = None;
                message = "Automatic updates stopped.".into();
                alert = false;
            }
            KeyCode::Char('s' | 'S') => match crate::schedule::offer(screen, &session) {
                Ok(timer) => {
                    if matches!(timer, Timer::Session) {
                        deadline = Some(Instant::now() + schedule::INTERVAL);
                    }
                    message = timer.message().into();
                    alert = false;
                }
                Err(CANCEL) => {}
                Err(error) => {
                    message = error.into();
                    alert = true;
                }
            },
            KeyCode::Char('u' | 'U') => {
                screen.progress("Checking Cloudflare...")?;
                if deadline.is_some() {
                    deadline = Some(Instant::now() + schedule::INTERVAL);
                }
                match session.sync(store, !due) {
                    Ok(results) => {
                        alert = results.iter().any(|outcome| outcome.result.is_err());
                        message = results
                            .iter()
                            .map(|outcome| {
                                format!(
                                    "{}  {}",
                                    outcome.family,
                                    match outcome.result {
                                        Ok((_, status)) => status.text(),
                                        Err(error) => error,
                                    }
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("   ");
                    }
                    Err(error) => {
                        message = error.into();
                        alert = true;
                    }
                }
            }
            KeyCode::Char('e' | 'E') => match Session::setup(store, screen, Some(&session)) {
                Ok(Some(new)) => {
                    session = new;
                    message = "Settings saved.".into();
                    alert = false;
                }
                Ok(None) | Err(CANCEL) => {}
                Err(error) => {
                    message = error.into();
                    alert = true;
                }
            },
            _ => {}
        }
    }
}

fn wizard(screen: &mut Screen, storage: &Storage) -> Result<()> {
    loop {
        let result = Session::open(storage, screen).and_then(|s| match s {
            Some(session) => Ok(Some((session, false))),
            None => Session::setup(storage, screen, None).map(|v| v.map(|s| (s, true))),
        });
        match result {
            Ok(Some((session, first))) => return dashboard(screen, storage, session, first),
            Ok(None) | Err(CANCEL) => return Ok(()),
            Err(DISPLAY) => return Err(DISPLAY),
            Err(error) => screen.error(error)?,
        }
    }
}

pub fn run() -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("TUI requires an interactive terminal. Run elglabs for scheduled sync.");
    }
    let store = Storage::home()?;
    let term = std::env::var("TERM").unwrap_or_default();
    if term == "dumb" || (cfg!(unix) && term.is_empty()) {
        println!("Basic terminal detected. Using text prompts.");
        return crate::cli::run(&store);
    }
    terminal::enable_raw_mode().map_err(|_| DISPLAY)?;
    let _restore = Restore;
    execute!(
        io::stdout(),
        EnterAlternateScreen,
        EnableBracketedPaste,
        EnableMouseCapture
    )
    .map_err(|_| DISPLAY)?;
    let mut screen = Screen {
        terminal: Terminal::new(CrosstermBackend::new(io::stdout())).map_err(|_| DISPLAY)?,
        depth: Depth::detect(),
        pointer: pointer::Pointer::default(),
    };
    match wizard(&mut screen, &store) {
        Err(CANCEL) => Ok(()),
        result => result,
    }
}

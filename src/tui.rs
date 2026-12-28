//! Fullscreen rendering and input are isolated from CLI and scheduled runs.
mod brand;
mod hosts;
mod pointer;
mod settings;
mod view;

use crate::app::{CANCEL, Input, Session, SyncKind, Wizard, now};
use crate::schedule;
use crossterm::{
    cursor::Show,
    event::{
        self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
        KeyModifiers, MouseEventKind,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use elgddns::{http::Result, storage::Storage};
use ratatui::{Terminal, backend::CrosstermBackend};
use settings::Setting;
use std::io::{self, IsTerminal};
use std::time::{Duration, Instant};
use view::{Controls, Depth, Page};
use zeroize::Zeroizing;

const INTERRUPT: &str = "Interrupted.";
const DISPLAY: &str = "Terminal unavailable. Run elgddns for CLI setup.";

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            DisableFocusChange,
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
    visual: view::Visual,
    focused: bool,
    next_frame: Instant,
    interval: Duration,
    drawable: bool,
    interrupted: bool,
}

enum Wake {
    Input(Event),
    SelectHost(usize),
    Paint,
    Deadline,
}

fn accept_key(key: KeyEvent, drawable: bool, overview: bool) -> Result<bool> {
    if key.kind == KeyEventKind::Release {
        return Ok(false);
    }
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c' | 'C' | 'd' | 'D'))
    {
        return Err(INTERRUPT);
    }
    // Shortcuts are literal keys. In particular Ctrl+Y and Alt+Y must
    // never authorize a DNS write, a local removal or a timer change.
    if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
        return Ok(false);
    }
    Ok(drawable
        || key.code == KeyCode::Esc
        || (overview && matches!(key.code, KeyCode::Char('q' | 'Q'))))
}

impl Screen {
    fn animated(&self) -> bool {
        self.visual.motion
            && self.focused
            && self.drawable
            && !self.pointer.selecting
            && self.depth != Depth::Mono
    }

    fn control(&mut self, code: KeyCode) -> Result<bool> {
        match code {
            KeyCode::F(2) => {
                if self.pointer.selecting {
                    execute!(io::stdout(), EnableMouseCapture)
                } else {
                    execute!(io::stdout(), DisableMouseCapture)
                }
                .map_err(|_| DISPLAY)?;
                self.pointer.selecting = !self.pointer.selecting;
            }
            KeyCode::Up | KeyCode::PageUp | KeyCode::Down | KeyCode::PageDown
                if self.visual.overflow() =>
            {
                self.visual
                    .scroll(matches!(code, KeyCode::Down | KeyCode::PageDown));
            }
            KeyCode::F(3 | 4) if self.depth == Depth::Mono => {}
            KeyCode::F(3) => self.visual.motion = !self.visual.motion,
            KeyCode::F(4) => self.visual.fine = !self.visual.fine,
            _ => return Ok(false),
        }
        self.next_frame = Instant::now() + self.interval;
        self.pointer.reset();
        Ok(true)
    }

    // An absolute deadline keeps worker polling and dashboard refreshes
    // responsive even under continuous keyboard or mouse input.
    fn input(&mut self, deadline: Option<Instant>) -> Result<Wake> {
        if self.interrupted {
            return Err(INTERRUPT);
        }
        loop {
            let now = Instant::now();
            if deadline.is_some_and(|at| at <= now) {
                return Ok(Wake::Deadline);
            }
            let frame = self.animated().then_some(self.next_frame);
            if frame.is_some_and(|at| at <= now) {
                self.visual.tick = self.visual.tick.wrapping_add(1);
                self.next_frame = now + self.interval;
                return Ok(Wake::Paint);
            }
            if let Some(at) = frame.into_iter().chain(deadline).min()
                && !event::poll(at.saturating_duration_since(now)).map_err(|_| DISPLAY)?
            {
                continue;
            }
            let event = event::read().map_err(|_| DISPLAY)?;
            let key = match event {
                Event::FocusLost | Event::FocusGained => {
                    self.focused = matches!(event, Event::FocusGained);
                    self.pointer.reset();
                    self.next_frame = Instant::now() + self.interval;
                    return Ok(Wake::Paint);
                }
                Event::Resize(..) => {
                    self.pointer.reset();
                    return Ok(Wake::Paint);
                }
                Event::Mouse(_) if !self.drawable || self.pointer.selecting => continue,
                Event::Mouse(mouse)
                    if self.visual.in_settings()
                        && matches!(
                            mouse.kind,
                            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                        ) =>
                {
                    if mouse.kind == MouseEventKind::ScrollDown {
                        KeyCode::Down.into()
                    } else {
                        KeyCode::Up.into()
                    }
                }
                Event::Mouse(mouse)
                    if self.visual.overflow()
                        && matches!(
                            mouse.kind,
                            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                        ) =>
                {
                    self.pointer.reset();
                    self.visual.scroll(mouse.kind == MouseEventKind::ScrollDown);
                    return Ok(Wake::Paint);
                }
                Event::Mouse(mouse) => match self.pointer.respond(mouse) {
                    pointer::Response::Activate(pointer::Action::Key(code)) => code.into(),
                    pointer::Response::Activate(pointer::Action::SelectHost(index)) => {
                        return Ok(Wake::SelectHost(index));
                    }
                    pointer::Response::Repaint => return Ok(Wake::Paint),
                    pointer::Response::Ignore => continue,
                },
                Event::Key(key) if !accept_key(key, self.drawable, self.visual.on_overview())? => {
                    continue;
                }
                Event::Key(key) => key,
                Event::Paste(data) if !self.drawable => {
                    drop(Zeroizing::new(data));
                    continue;
                }
                Event::Paste(_) => return Ok(Wake::Input(event)),
            };
            if key.code == KeyCode::Esc && !self.visual.in_settings() {
                return Err(CANCEL);
            }
            if !self.visual.in_settings() && self.control(key.code)? {
                return Ok(Wake::Paint);
            }
            self.pointer.reset();
            return Ok(Wake::Input(Event::Key(key)));
        }
    }

    fn present(&mut self, page: Page<'_>, busy: bool) -> Result<bool> {
        let mut fits = false;
        self.terminal
            .draw(|f| {
                let area = f.area();
                self.drawable = area.width >= 40 && area.height >= 14;
                fits = self.visual.draw(
                    f.buffer_mut(),
                    area,
                    self.depth,
                    &page,
                    busy,
                    &mut self.pointer,
                );
            })
            .map_err(|_| DISPLAY)?;
        Ok(fits)
    }

    fn error(&mut self, prompt: &str, error: &'static str) -> Result<()> {
        self.visual.top();
        loop {
            self.present(
                Page {
                    section: "ATTENTION",
                    title: "Check your setup",
                    lines: &[error.to_string(), prompt.to_string()],
                    field: None,
                    alert: true,
                    controls: Controls::Shortcuts,
                },
                false,
            )?;
            if let Wake::Input(Event::Key(key)) = self.input(None)?
                && key.code == KeyCode::Enter
            {
                return Ok(());
            }
        }
    }
}

impl Wizard for Screen {
    fn retry(&mut self, prompt: &str, error: &'static str) -> Result<()> {
        match error {
            INTERRUPT | DISPLAY | CANCEL => Err(error),
            _ => self.error(prompt, error),
        }
    }

    fn ask(&mut self, label: &'static str, hint: &str, input: Input) -> Result<Zeroizing<String>> {
        let secret = input.hidden();
        let optional = matches!(input, Input::OptionalText | Input::OptionalSecret);
        // Allow a full batch of 253-byte names with trailing dots and separators.
        let limit = if matches!(input, Input::Text) {
            elgddns::vault::MAX_HOSTS * 256
        } else {
            1024
        };
        self.visual.top();
        let mut value = Zeroizing::new(String::with_capacity(1024));
        let mut invalid = None;
        let mut required = false;
        loop {
            if required && !value.is_empty() {
                required = false;
            }
            let feedback = invalid
                .or(required.then_some("This field is required. Type a value or press Esc."));
            let field = if secret && !value.is_empty() {
                "********"
            } else if secret {
                ""
            } else {
                value.as_str()
            };
            let fits = self.present(
                Page {
                    section: if label == schedule::PROMPT {
                        "TIMER"
                    } else {
                        "CONNECT"
                    },
                    title: label,
                    lines: &[feedback.unwrap_or(hint).into()],
                    field: Some(field),
                    alert: feedback.is_some(),
                    controls: if invalid.is_some() {
                        Controls::ClearField
                    } else {
                        Controls::Shortcuts
                    },
                },
                false,
            )?;
            match self.input(None)? {
                Wake::Input(Event::Key(key)) => match key.code {
                    KeyCode::Backspace if invalid.is_some() => {
                        invalid = None;
                        required = false;
                        value = Zeroizing::new(String::with_capacity(1024));
                    }
                    _ if invalid.is_some() => {}
                    KeyCode::Enter if fits && (!value.is_empty() || optional) => {
                        return Ok(value);
                    }
                    KeyCode::Enter if fits => required = true,
                    KeyCode::Backspace => {
                        value.pop();
                    }
                    KeyCode::Char(ch) if !ch.is_control() => {
                        if !secret && !ch.is_ascii() {
                            invalid = Some("Use ASCII or Punycode. Backspace clears this field.");
                        } else if value.len() + ch.len_utf8() > limit {
                            invalid = Some("Input too long. Backspace clears this field.");
                        } else {
                            value.push(ch);
                        }
                    }
                    _ => {}
                },
                Wake::Input(Event::Paste(data)) => {
                    let data = Zeroizing::new(data);
                    if invalid.is_some() {
                        continue;
                    }
                    let part = data.trim_end_matches(['\n', '\r']);
                    if part.chars().any(char::is_control) || part.is_empty() {
                        invalid = Some("Paste one line. Backspace clears this field.");
                    } else if !secret && !part.is_ascii() {
                        invalid = Some("Use ASCII or Punycode. Backspace clears this field.");
                    } else if value.len() + part.len() > limit {
                        invalid = Some("Input too long. Backspace clears this field.");
                    } else {
                        value.push_str(part);
                    }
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
                    alert: true,
                    controls: Controls::Shortcuts,
                },
                false,
            )?;
            if let Wake::Input(Event::Key(key)) = self.input(None)? {
                match key.code {
                    KeyCode::Char('y' | 'Y') if fits && key.kind == KeyEventKind::Press => {
                        return Ok(true);
                    }
                    KeyCode::Char('n' | 'N') | KeyCode::Enter => return Ok(false),
                    _ => {}
                }
            }
        }
    }

    fn working<T: Send>(
        &mut self,
        message: &str,
        job: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        if self.interrupted {
            return Err(INTERRUPT);
        }
        self.progress(message)?;
        std::thread::scope(|scope| {
            // Never detach an in-flight DNS write or accept a key meant for
            // the loading screen as confirmation of the next step.
            let worker = std::thread::Builder::new()
                .stack_size(512 * 1024)
                .spawn_scoped(scope, job)
                .map_err(|_| "Cannot start this task. Try the CLI on this device.")?;
            while !worker.is_finished() {
                let poll_until = Instant::now() + Duration::from_millis(50);
                match self.input(Some(poll_until)) {
                    Ok(Wake::Paint) => {
                        if self.progress(message).is_err() {
                            break;
                        }
                    }
                    Ok(Wake::Input(Event::Paste(data))) => drop(Zeroizing::new(data)),
                    Ok(Wake::Input(_) | Wake::SelectHost(_) | Wake::Deadline) | Err(CANCEL) => {}
                    Err(INTERRUPT) => {
                        // Complete and persist an already approved write before exiting.
                        self.interrupted = true;
                        break;
                    }
                    // Finish an authorized write even if the terminal closes.
                    // The caller must still be able to persist its result.
                    Err(_) => break,
                }
            }
            worker
                .join()
                .map_err(|_| "The operation stopped unexpectedly. Check DNS before retrying.")?
        })
    }

    fn progress(&mut self, message: &str) -> Result<()> {
        self.present(
            Page {
                section: "WORKING",
                title: if message.starts_with("Protecting") {
                    "Local vault"
                } else if message.contains("background") || message.contains("schedule") {
                    "Background updates"
                } else {
                    "Cloudflare DNS"
                },
                lines: &[message.into()],
                field: None,
                alert: false,
                controls: Controls::Shortcuts,
            },
            true,
        )?;
        Ok(())
    }
}

struct TimerInfo {
    state: Option<schedule::State>,
    text: String,
    summary: String,
}

fn timer_info(store: &Storage) -> TimerInfo {
    match schedule::status(store) {
        Ok(status) => TimerInfo {
            state: Some(status.state),
            text: status.to_string(),
            summary: status.summary(),
        },
        Err(error) => TimerInfo {
            state: None,
            text: error.into(),
            summary: "Unavailable".into(),
        },
    }
}

fn age(at: u64, current: u64) -> String {
    match current.checked_sub(at) {
        None => "time unavailable".into(),
        Some(0..=4) => "just now".into(),
        Some(seconds @ 5..=59) => format!("{seconds}s ago"),
        Some(seconds @ 60..=3599) => format!("{} min ago", seconds / 60),
        Some(seconds @ 3600..=86_399) => format!("{}h {}m ago", seconds / 3600, seconds / 60 % 60),
        Some(seconds @ 86_400..=86_399_999) => {
            format!("{}d {}h ago", seconds / 86_400, seconds / 3600 % 24)
        }
        Some(_) => "over 999d ago".into(),
    }
}

fn auto_sync_line(state: Option<schedule::State>, last: Option<u64>, current: u64) -> String {
    use schedule::State;
    match (state, last) {
        (Some(State::Off), _) => String::new(),
        (_, Some(at)) => format!("Last auto sync  {}", age(at, current)),
        (Some(State::Scheduled | State::Running), None) => "Waiting for first auto sync".into(),
        (Some(State::Failed | State::Overdue), None) => "No successful auto sync yet".into(),
        _ => String::new(),
    }
}

fn dashboard(
    screen: &mut Screen,
    store: &Storage,
    mut session: Session,
    first: bool,
) -> Result<()> {
    let mut message = String::new();
    let mut alert = false;
    if first {
        match schedule::offer(store, screen, &session) {
            Ok(note) => message = note,
            Err(CANCEL) => {}
            Err(error @ (INTERRUPT | DISPLAY)) => return Err(error),
            Err(error) => {
                alert = true;
                message = error.into();
            }
        }
    }
    let mut menu = None;
    let mut active = 0;
    let mut timer = timer_info(store);
    let mut refresh = Instant::now() + Duration::from_secs(5);
    let mut notice_until = Instant::now() + Duration::from_secs(8);
    loop {
        let count = session.hosts.len();
        let profile = &session.hosts[active].profile;
        if let Some(selected) = menu {
            let names = if count == 1 {
                profile.hostname.clone()
            } else {
                format!("{count} names")
            };
            screen.present(
                Page {
                    section: "SETTINGS",
                    title: "Settings",
                    lines: &[],
                    field: None,
                    alert: false,
                    controls: Controls::Settings {
                        selected,
                        timer: &timer.summary,
                        hostname: &names,
                    },
                },
                false,
            )?;
        } else {
            let current = now();
            let mut lines = Vec::with_capacity(10);
            lines.push(if count == 1 {
                profile.hostname.clone()
            } else {
                format!(
                    "{}   [{}/{}  Left/Right]",
                    profile.hostname,
                    active + 1,
                    count
                )
            });
            // A previous action must not permanently obscure the live timer.
            lines.push(
                if !message.is_empty() && (alert || Instant::now() < notice_until) {
                    message.clone()
                } else {
                    auto_sync_line(timer.state, session.state.last_background, current)
                },
            );
            for target in &profile.targets {
                let failed = session.state.failed(&profile.zone, &target.id);
                match session.state.get(&profile.zone, &target.id) {
                    Some(e) => {
                        lines.push(format!("{:<5}  {}", target.family.kind(), e.ip));
                        let age = age(e.verified, current);
                        lines.push(if failed {
                            format!("Check failed. Last verified {age}")
                        } else {
                            format!("DNS verified {age}")
                        });
                    }
                    None if failed => lines.push(format!("Check failed for {}", target.family)),
                    None => lines.push(format!("{}   No local verification yet", target.family)),
                }
            }
            if !session.state.failed.is_empty() && count > 1 {
                lines.push("Check failed on one or more names. Press E to see the list.".into());
            }
            lines.push(format!("Vault  {}", session.protection()));
            lines.push(format!("Timer  {}", timer.text));
            screen.present(
                Page {
                    section: "OVERVIEW",
                    title: "Cloudflare DNS",
                    lines: &lines,
                    field: None,
                    alert,
                    controls: Controls::Overview {
                        state: timer.state,
                        multiple: count > 1,
                    },
                },
                false,
            )?;
        }
        let code = match screen.input(Some(refresh))? {
            Wake::Deadline => {
                refresh = Instant::now() + Duration::from_secs(5);
                timer = timer_info(store);
                let previous = session.state.last_background;
                match hosts::refresh_session(store, &mut session, &mut active) {
                    Ok(true) => {
                        menu = None;
                        screen.pointer.reset();
                        screen.visual.top();
                        message = hosts::RELOADED.into();
                        notice_until = Instant::now() + Duration::from_secs(8);
                        alert = false;
                    }
                    Ok(false) if session.state.last_background != previous => {
                        message.clear();
                        alert = false;
                    }
                    Ok(false) => {}
                    Err(error) => {
                        menu = None;
                        message = error.into();
                        alert = true;
                    }
                }
                continue;
            }
            Wake::Input(Event::Key(key)) => key.code,
            _ => continue,
        };
        screen.visual.top();
        let code = if let Some(selected) = &mut menu {
            if matches!(code, KeyCode::Esc | KeyCode::Char('q' | 'Q' | 's' | 'S')) {
                menu = None;
                continue;
            }
            if screen.depth == Depth::Mono
                && matches!(*selected, Setting::Motion | Setting::Pixels)
                && matches!(code, KeyCode::Enter | KeyCode::Char(' '))
            {
                *selected = Setting::Color;
                continue;
            }
            let Some(action) = selected.navigate(code) else {
                continue;
            };
            if screen.control(action)? {
                continue;
            }
            action
        } else {
            code
        };
        match code {
            KeyCode::Char('q' | 'Q') => return Ok(()),
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab if count > 1 => {
                let backwards = matches!(code, KeyCode::Left | KeyCode::BackTab);
                active = (active + if backwards { count - 1 } else { 1 }) % count;
                message.clear();
                alert = false;
            }
            KeyCode::Char('f' | 'F') => {
                screen.depth = if screen.depth == Depth::Mono {
                    Depth::color()
                } else {
                    Depth::Mono
                }
            }
            KeyCode::Char('s' | 'S') => {
                menu = Some(Setting::default());
                timer = timer_info(store);
            }
            KeyCode::Char('t' | 'T') => match schedule::offer(store, screen, &session) {
                Ok(note) => {
                    menu = None;
                    timer = timer_info(store);
                    message = note;
                    alert = false;
                }
                Err(CANCEL) => {}
                Err(error @ (INTERRUPT | DISPLAY)) => return Err(error),
                Err(error) => {
                    menu = None;
                    timer = timer_info(store);
                    message = error.into();
                    alert = true;
                }
            },
            KeyCode::Char('u' | 'U') => {
                let progress = if count > 1 {
                    format!("Checking all {count} hostnames with Cloudflare...")
                } else {
                    "Checking Cloudflare...".into()
                };
                match screen.working(&progress, || session.sync(store, SyncKind::Manual)) {
                    Ok(results) => {
                        let first_error = results.iter().find(|item| item.result.is_err());
                        alert = first_error.is_some();
                        if let Some(failed) = first_error {
                            active = session
                                .hosts
                                .iter()
                                .position(|h| h.profile.hostname == failed.hostname)
                                .unwrap_or(active);
                        }
                        message = results
                            .iter()
                            .filter(|outcome| {
                                outcome.hostname == session.hosts[active].profile.hostname
                            })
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
                        if !alert && count > 1 {
                            message = format!("{count} names synchronized.   {message}");
                        }
                    }
                    Err(error) => {
                        message = error.into();
                        alert = true;
                    }
                }
            }
            KeyCode::Char('e' | 'E') => {
                match hosts::manage(screen, store, &mut session, &mut active) {
                    Ok(hosts::Exit::Back) => {}
                    Err(error @ (CANCEL | INTERRUPT | DISPLAY)) => return Err(error),
                    Ok(exit) => {
                        menu = None;
                        message = match exit {
                            hosts::Exit::Saved => "Settings saved.".into(),
                            hosts::Exit::Reloaded => hosts::RELOADED.into(),
                            _ => String::new(),
                        };
                        alert = false;
                    }
                    Err(error) => {
                        menu = None;
                        timer = timer_info(store);
                        message = error.into();
                        alert = true;
                    }
                }
            }
            _ => {}
        }
        if matches!(code, KeyCode::Char('u' | 'U' | 'e' | 'E' | 't' | 'T')) {
            notice_until = Instant::now() + Duration::from_secs(8);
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
            Err(error @ (DISPLAY | INTERRUPT)) => return Err(error),
            Err(error) => screen.error("", error)?,
        }
    }
}

pub fn run() -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("TUI requires an interactive terminal. Run elgddns for scheduled sync.");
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
        EnableMouseCapture,
        EnableFocusChange
    )
    .map_err(|_| DISPLAY)?;
    let mut screen = Screen {
        terminal: Terminal::new(CrosstermBackend::new(io::stdout())).map_err(|_| DISPLAY)?,
        depth: Depth::detect(),
        pointer: pointer::Pointer::default(),
        visual: view::Visual::detect(),
        focused: true,
        next_frame: Instant::now(),
        drawable: false,
        interrupted: false,
        interval: Duration::from_millis(
            if cfg!(any(target_arch = "mips", target_arch = "mips64")) {
                400
            } else if std::env::var_os("SSH_CONNECTION").is_some() {
                250
            } else {
                125
            },
        ),
    };
    match wizard(&mut screen, &store) {
        Err(CANCEL | INTERRUPT) => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_labels_fit_the_record_list_and_handle_clock_changes() {
        assert_eq!(age(2, 1), "time unavailable");
        for (seconds, expected) in [
            (4, "just now"),
            (5, "5s ago"),
            (600, "10 min ago"),
            (3600, "1h 0m ago"),
            (86_399, "23h 59m ago"),
            (90_000, "1d 1h ago"),
            (u64::MAX, "over 999d ago"),
        ] {
            assert_eq!(age(0, seconds), expected);
            assert!(expected.len() <= 16);
        }
    }

    #[test]
    fn hidden_actions_and_modified_shortcuts_are_not_accepted() {
        for ch in ['u', 't', 'e', 'r', 'y'] {
            let key = KeyCode::Char(ch);
            for modifiers in [
                KeyModifiers::CONTROL,
                KeyModifiers::ALT,
                KeyModifiers::SUPER,
            ] {
                assert!(!accept_key(KeyEvent::new(key, modifiers), true, true).unwrap());
            }
            assert!(!accept_key(key.into(), false, true).unwrap());
            assert!(accept_key(key.into(), true, false).unwrap());
        }
        let quit = KeyCode::Char('q').into();
        assert!(accept_key(quit, false, true).unwrap());
        assert!(!accept_key(quit, false, false).unwrap());
        assert!(accept_key(KeyCode::Esc.into(), false, false).unwrap());
        assert!(
            accept_key(
                KeyEvent::new(KeyCode::Char('Y'), KeyModifiers::SHIFT),
                true,
                false
            )
            .unwrap()
        );
        assert_eq!(
            accept_key(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                false,
                false
            ),
            Err(INTERRUPT)
        );
    }
}

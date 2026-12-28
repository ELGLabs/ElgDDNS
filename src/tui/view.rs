use super::{
    brand,
    pointer::{Action, Hit, Pointer},
    settings::Setting,
};
use crate::{app::HostAction, schedule::State};
use crossterm::event::KeyCode;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    Rgb,
    Indexed,
    Basic,
    Mono,
}

impl Depth {
    pub fn detect() -> Self {
        if std::env::var_os("NO_COLOR").is_some_and(|s| !s.is_empty()) {
            Self::Mono
        } else {
            Self::color()
        }
    }

    pub fn color() -> Self {
        match crossterm::style::available_color_count() {
            u16::MAX => Self::Rgb,
            256.. => Self::Indexed,
            _ => Self::Basic,
        }
    }

    pub fn paint(self, rgb: u32, basic: Color) -> Color {
        let [_, r, g, b] = rgb.to_be_bytes();
        match self {
            Self::Rgb => Color::Rgb(r, g, b),
            Self::Indexed => {
                let channel = |c: u8| match c {
                    0..=47 => 0,
                    48..=114 => 1,
                    115..=154 => 2,
                    155..=194 => 3,
                    195..=234 => 4,
                    _ => 5,
                };
                Color::Indexed(16 + 36 * channel(r) + 6 * channel(g) + channel(b))
            }
            Self::Basic => basic,
            Self::Mono => Color::Reset,
        }
    }
}

pub struct Page<'a> {
    pub section: &'a str,
    pub title: &'a str,
    pub lines: &'a [String],
    pub field: Option<&'a str>,
    pub alert: bool,
    pub controls: Controls<'a>,
}

pub struct HostRow<'a> {
    pub name: &'a str,
    pub families: &'static str,
    pub status: String,
    pub failed: bool,
}

#[derive(Default, Clone, Copy)]
pub enum Controls<'a> {
    #[default]
    Shortcuts,
    ClearField,
    Overview {
        state: Option<State>,
        multiple: bool,
    },
    Hosts {
        selected: usize,
        rows: &'a [HostRow<'a>],
    },
    Settings {
        selected: Setting,
        timer: &'a str,
        hostname: &'a str,
    },
}

fn close_hint(state: Option<State>) -> &'static str {
    match state {
        Some(State::Scheduled) => "Closing the UI keeps the timer on.",
        Some(State::Running) => "Sync continues after you close.",
        Some(State::Off) => "Background sync is off.",
        Some(State::Stopped) => "Background worker stopped.",
        Some(State::Failed) => "Last background check failed.",
        Some(State::Overdue) => "Background check overdue.",
        Some(State::External) => "Check the external service.",
        None => "Cannot read timer status.",
    }
}

#[derive(Default)]
pub struct Visual {
    pub tick: u32,
    pub fine: bool,
    pub motion: bool,
    scroll: usize,
    overflow: usize,
    section: String,
}

impl Visual {
    pub fn on_overview(&self) -> bool {
        self.section == "OVERVIEW"
    }
    pub fn in_settings(&self) -> bool {
        matches!(self.section.as_str(), "SETTINGS" | "HOSTNAMES")
    }
    pub fn overflow(&self) -> bool {
        self.overflow > 0
    }
    pub fn scroll(&mut self, down: bool) {
        self.scroll = if down {
            (self.scroll + 1).min(self.overflow)
        } else {
            self.scroll.saturating_sub(1)
        };
    }
    pub fn top(&mut self) {
        self.scroll = 0;
    }
    pub fn detect() -> Self {
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
            .into_iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        let term = std::env::var("TERM").unwrap_or_default();
        let fine = (cfg!(windows)
            || locale
                .to_ascii_lowercase()
                .replace('-', "")
                .contains("utf8"))
            && !matches!(term.as_str(), "linux" | "vt100" | "dumb");
        Self {
            fine,
            motion: std::env::var_os("NO_MOTION").is_none(),
            ..Self::default()
        }
    }
}

pub(super) struct Palette {
    pub depth: Depth,
    pub bg: Color,
    pub ink: Color,
    pub accent: Color,
    pub orange: Color,
    pub line: Color,
    muted: Color,
    field: Color,
    button: Color,
    hover: Color,
    warning: Color,
    record: Color,
}

impl Palette {
    pub const BACKGROUND: u32 = 0x100f19;
    fn new(depth: Depth) -> Self {
        let color = |rgb, basic, index| match depth {
            Depth::Indexed => Color::Indexed(index),
            _ => depth.paint(rgb, basic),
        };
        Self {
            depth,
            bg: color(Self::BACKGROUND, Color::Black, 233),
            ink: color(0xf4f1ff, Color::White, 231),
            accent: color(0xb7a2ff, Color::LightMagenta, 147),
            orange: color(0xffa552, Color::LightYellow, 215),
            line: color(0x39344e, Color::DarkGray, 239),
            muted: color(0xa7a2bc, Color::Gray, 146),
            field: color(0x211f33, Color::DarkGray, 236),
            button: color(0x6843e9, Color::Blue, 62),
            hover: color(0x8965fb, Color::Magenta, 98),
            warning: color(0xff9eb4, Color::LightRed, 211),
            record: color(0x82e5d2, Color::LightCyan, 116),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Layout {
    brand: Rect,
    panel: Rect,
    footer: Rect,
}

impl Layout {
    fn new(area: Rect, page: &Page<'_>, depth: Depth, fine: bool) -> Self {
        let (w, h) = (area.width, area.height);
        let width = if w >= 92 {
            (w - 4).min((w / 2 + 28).clamp(90, 98))
        } else {
            (w - 4).min((w / 2 + 22).clamp(58, 84))
        };
        let x = area.x + (w - width) / 2;
        let standard = if h >= 26 { 15 } else { 13 };
        let mut desired = standard;
        if let Controls::Hosts { rows, .. } = page.controls {
            desired = standard.max((rows.len() as u16 + 7).min(h.saturating_sub(10)));
        }
        if page.section == "REVIEW" {
            let rows = page
                .lines
                .iter()
                .map(|line| wrap(line, width as usize).count())
                .sum::<usize>();
            desired = standard.max((rows + 9).min(h as usize) as u16);
        }
        // Two rows for the footer and a small margin above the brand.
        let gap = if h >= 34 {
            3
        } else if h >= 23 {
            2
        } else {
            1
        };
        let available = h.saturating_sub(desired + gap + 3);
        // Center on a fixed header slot. Changing the pixel or color mode
        // must not move a different setting under the mouse pointer.
        let slot = brand::height(width, available, Depth::Rgb, true);
        let height = desired.min(h - slot - gap - 2);
        let footer_gap = if h >= 30 { 3 } else { 1 };
        let used = slot + gap + height + footer_gap + 1;
        let top = area.y + h.saturating_sub(used).div_ceil(2);
        let room = (top - area.y + slot).min(available);
        let logo_h = brand::height(width, room, depth, fine);
        let logo_y = top + slot - logo_h - slot.saturating_sub(logo_h) / 2;
        let brand = Rect::new(x, logo_y, width, logo_h);
        let panel = Rect::new(x, top + slot + gap, width, height);
        let footer = Rect::new(
            x,
            (panel.bottom() + footer_gap).min(area.bottom() - 1),
            width,
            1,
        );
        Self {
            brand,
            panel,
            footer,
        }
    }
}

fn fill(buf: &mut Buffer, area: Rect, style: Style) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            cell.reset();
            cell.set_style(style);
        }
    }
}

fn bold(style: Style) -> Style {
    style.add_modifier(Modifier::BOLD)
}

impl Visual {
    pub fn draw(
        &mut self,
        buf: &mut Buffer,
        area: Rect,
        depth: Depth,
        page: &Page<'_>,
        busy: bool,
        pointer: &mut Pointer,
    ) -> bool {
        pointer.hits.clear();
        if self.section != page.section {
            self.section.clear();
            self.section.push_str(page.section);
            self.top();
        }
        self.overflow = 0;
        if area.is_empty() {
            return false;
        }
        let p = Palette::new(depth);
        let base = Style::new().bg(p.bg).fg(p.ink);
        buf.set_style(area, base);
        if area.width < 40 || area.height < 14 {
            buf.set_stringn(
                area.x,
                area.y,
                "Resize to 40x14 or larger",
                area.width as usize,
                base,
            );
            return false;
        }
        let fine = self.fine && depth != Depth::Mono;
        let layout = Layout::new(area, page, depth, fine);
        brand::draw(buf, layout.brand, &p, fine, self.tick);
        let mut ui = Painter {
            buf,
            pointer,
            p,
            layout,
            base,
            fine,
            tick: self.tick,
        };
        match page.controls {
            Controls::Shortcuts | Controls::ClearField => ui.footer(self.motion),
            Controls::Overview { state, .. } => ui.overview_footer(state),
            Controls::Hosts { selected, rows } => {
                ui.heading(page, 0, 0, false);
                ui.hosts(selected, rows);
                return true;
            }
            Controls::Settings {
                selected,
                timer,
                hostname,
            } => {
                ui.heading(page, 0, 0, false);
                ui.settings(selected, timer, hostname, self);
                return true;
            }
        }
        let (fits, overflow) = ui.contents(page, self.scroll, busy);
        self.overflow = overflow;
        self.scroll = self.scroll.min(overflow);
        fits
    }
}

struct Painter<'a> {
    buf: &'a mut Buffer,
    pointer: &'a mut Pointer,
    p: Palette,
    layout: Layout,
    base: Style,
    fine: bool,
    tick: u32,
}
impl Painter<'_> {
    fn hosts(&mut self, selected: usize, rows: &[HostRow<'_>]) {
        let r = self.layout.panel;
        let first = r.y + if r.height >= 13 { 3 } else { 2 };
        let height = if r.height >= 15 { 3 } else { 1 };
        let buttons = r.bottom() - height;
        let capacity = (buttons - first - 1) as usize;
        let start = selected
            .saturating_sub(capacity / 2)
            .min(rows.len().saturating_sub(capacity));
        let compact = r.width < 56;
        for (index, row) in rows.iter().enumerate().skip(start).take(capacity) {
            let key = Action::SelectHost(index);
            let y = first + (index - start) as u16;
            let bounds = Rect::new(r.x, y, r.width, 1);
            let active = index == selected;
            let hover = self.pointer.hover == Some(key);
            let style = match (active, hover, self.p.depth) {
                (true, _, Depth::Mono) | (_, true, Depth::Mono) => {
                    self.base.add_modifier(Modifier::REVERSED)
                }
                (true, _, _) => self.base.bg(self.p.button),
                (_, true, _) => self.base.bg(self.p.field),
                _ => self.base,
            };
            fill(self.buf, bounds, style);
            let muted = if active {
                style
            } else {
                style.fg(self.p.muted)
            };
            self.buf
                .set_string(r.x + 1, y, format!("{:>2}", index + 1), muted);
            let end = r.right() - 1;
            let status = if compact && !row.failed {
                row.families
            } else {
                &row.status
            };
            let status_style = if row.failed && !active {
                style.fg(self.p.warning)
            } else {
                muted
            };
            self.buf
                .set_string(end - status.len() as u16, y, status, status_style);
            let right = if compact {
                end - status.len() as u16 - 2
            } else {
                self.buf.set_string(
                    end - 25,
                    y,
                    row.families,
                    if active {
                        style
                    } else {
                        style.fg(self.p.record)
                    },
                );
                end - 27
            };
            let room = (right - r.x - 5) as usize;
            let name = if active { bold(style) } else { style };
            if row.name.len() <= room {
                self.buf.set_string(r.x + 5, y, row.name, name);
            } else {
                let left = (room - 3) / 2;
                let right = room - 3 - left;
                self.buf.set_string(
                    r.x + 5,
                    y,
                    format!(
                        "{}...{}",
                        &row.name[..left],
                        &row.name[row.name.len() - right..]
                    ),
                    name,
                );
            }
            self.pointer.hits.push(Hit { bounds, key });
        }
        let actions = [
            (HostAction::Add, 'a', "A Add"),
            (HostAction::Edit, 'e', "E Edit"),
            (HostAction::Remove, 'r', "R Remove"),
        ]
        .into_iter()
        .filter(|(action, _, _)| action.available(rows.len()));
        let count = actions.clone().count() as u16;
        let w = (r.width / count).min(18);
        for (i, (_, key, label)) in actions.enumerate() {
            let x = r.x + i as u16 * (r.width - w) / (count - 1);
            self.button(
                Rect::new(x, buttons, w, height),
                KeyCode::Char(key),
                label,
                false,
            );
        }
        self.menu_footer("Enter View");
    }

    fn settings(&mut self, selected: Setting, timer: &str, hostname: &str, visual: &Visual) {
        let r = self.layout.panel;
        let mono = self.p.depth == Depth::Mono;
        let compact = r.width < 54;
        let roomy = r.height >= 13;
        let first = r.y + if roomy { 3 } else { 2 };
        for (i, item) in Setting::ALL.into_iter().enumerate() {
            let (key_label, label) = item.labels();
            let value = match item {
                Setting::Timer => timer,
                Setting::Profile => hostname,
                Setting::Color if mono => "Off",
                Setting::Color => "On",
                Setting::Motion | Setting::Pixels if mono => "Disabled",
                Setting::Motion if visual.motion => "On",
                Setting::Motion => "Off",
                Setting::Pixels if visual.fine => "HD",
                Setting::Pixels => "ASCII",
                Setting::Mouse if self.pointer.selecting => "Text",
                Setting::Mouse => "Controls",
            };
            let key = item.key();
            let active = selected == item;
            let hover = self.pointer.hover == Some(key.into());
            let gap = u16::from(roomy && i >= 2);
            let y = first + i as u16 + gap;
            let bounds = Rect::new(r.x, y, r.width, 1);
            let style = match (active, hover, mono) {
                (true, _, true) | (_, true, true) => self.base.add_modifier(Modifier::REVERSED),
                (true, _, _) => self.base.bg(self.p.button),
                (_, true, _) => self.base.bg(self.p.field),
                _ => self.base,
            };
            fill(self.buf, bounds, style);
            let accent = if active {
                style
            } else {
                style.fg(self.p.accent)
            };
            let label_style = if active { bold(style) } else { style };
            let x = r.x + if compact { 1 } else { 2 };
            self.buf.set_string(x, y, key_label, bold(accent));
            self.buf.set_string(x + 4, y, label, label_style);
            let end = r.right() - if compact { 1 } else { 2 };
            let room = (end - x - 4 - label.len() as u16 - 2) as usize;
            let value_style = if active {
                style
            } else {
                style.fg(self.p.muted)
            };
            if value.len() <= room {
                self.buf
                    .set_string(end - value.len() as u16, y, value, value_style);
            } else {
                // Hostnames and the timer text are ASCII. Reserve space for
                // the ellipsis instead of clipping the setting name.
                self.buf
                    .set_stringn(end - room as u16, y, value, room - 3, value_style);
                self.buf.set_string(end - 3, y, "...", value_style);
            }
            self.pointer.hits.push(Hit {
                bounds,
                key: key.into(),
            });
        }

        if roomy {
            let help = if self.pointer.selecting {
                "Text selection active. Press F2 to restore the mouse."
            } else if mono && matches!(selected, Setting::Motion | Setting::Pixels) {
                "Enable colors to see animation and HD pixels."
            } else {
                selected.help()
            };
            let y = first + Setting::ALL.len() as u16 + 2;
            for (i, line) in wrap(help, r.width as usize).take(2).enumerate() {
                self.buf
                    .set_string(r.x, y + i as u16, line, self.base.fg(self.p.muted));
            }
        }

        if mono && matches!(selected, Setting::Motion | Setting::Pixels) {
            self.menu_footer("Enter Colors");
        } else if selected.opens_page() {
            self.menu_footer("Enter Open");
        } else {
            self.menu_footer("Enter Toggle");
        }
    }

    fn menu_footer(&mut self, enter: &str) {
        let foot = self.layout.footer;
        let keys = if self.pointer.selecting {
            "F2 Mouse"
        } else {
            "Up/Dn Move"
        };
        self.buf
            .set_string(foot.x, foot.y, keys, self.base.fg(self.p.muted));
        let back = "Esc Back";
        for (key, x, label) in [
            (
                KeyCode::Enter,
                foot.x + (foot.width - enter.len() as u16) / 2,
                enter,
            ),
            (KeyCode::Esc, foot.right() - back.len() as u16, back),
        ] {
            let style = if self.pointer.hover == Some(key.into()) {
                bold(self.base.fg(self.p.accent))
            } else {
                self.base.fg(self.p.muted)
            };
            self.buf.set_string(x, foot.y, label, style);
            self.pointer.hits.push(Hit {
                key: key.into(),
                bounds: Rect::new(x, foot.y, label.len() as u16, 1),
            });
        }
    }

    fn overview_footer(&mut self, state: Option<State>) {
        let r = self.layout.footer;
        let color = match state {
            Some(State::Scheduled | State::Running) => self.p.record,
            Some(State::Off | State::External) => self.p.muted,
            _ => self.p.warning,
        };
        let hint = close_hint(state);
        let resume = "F2 Resume mouse";
        if self.pointer.selecting {
            self.buf
                .set_string(r.x, r.y, resume, bold(self.base.fg(self.p.accent)));
            if hint.len() + resume.len() + 2 > r.width as usize {
                return;
            }
        }
        self.buf.set_string(
            r.right() - hint.len() as u16,
            r.y,
            hint,
            self.base.fg(color),
        );
    }

    fn footer(&mut self, motion: bool) {
        let r = self.layout.footer;
        let compact = r.width < 48;
        let select = match (compact, self.pointer.selecting) {
            (true, true) => "F2 Mouse",
            (true, false) => "F2 Copy",
            (_, true) => "F2 Resume mouse",
            _ => "F2 Select text",
        };
        let mut item = |x: u16, n: u8, label: &str| {
            let key = KeyCode::F(n);
            let active =
                self.pointer.hover == Some(key.into()) || (self.pointer.selecting && n == 2);
            let style = if active {
                bold(self.base.fg(self.p.accent))
            } else {
                self.base.fg(self.p.muted)
            };
            self.buf.set_string(x, r.y, label, style);
            self.pointer.hits.push(Hit {
                key: key.into(),
                bounds: Rect::new(x, r.y, label.len() as u16, 1),
            });
        };
        item(r.x, 2, select);
        if self.p.depth != Depth::Mono {
            let anim = if motion { "F3 Pause" } else { "F3 Animate" };
            item(r.x + (r.width - anim.len() as u16) / 2, 3, anim);
            let mode = match (compact, self.fine) {
                (true, true) => "F4 Safe",
                (true, false) => "F4 HD",
                (_, true) => "F4 Safe view",
                (_, false) => "F4 HD pixels",
            };
            item(r.right() - mode.len() as u16, 4, mode);
        }
    }

    fn heading(&mut self, page: &Page<'_>, scroll: usize, overflow: usize, busy: bool) {
        let r = self.layout.panel;
        let p = &self.p;
        let tag = match page.title {
            "Hostname" => "01 / 03",
            "Cloudflare API token" => "02 / 03",
            "Apply DNS and encrypt settings?" => "03 / 03",
            "Vault passphrase" | "Repeat passphrase" => "VAULT",
            _ if page.section == "HOSTNAMES" => page.title,
            _ if page.section == "OVERVIEW" && page.alert => "ATTENTION",
            _ if page.section == "OVERVIEW" && self.layout.brand.height == 4 => "Cloudflare",
            _ => "",
        };
        let head = if r.width < 46 { "DDNS" } else { "Dynamic DNS" };
        let split = r.x + head.len() as u16 + 2;
        self.buf.set_string(r.x, r.y, head, bold(self.base));
        let muted = self.base.fg(p.muted);
        self.buf.set_string(split, r.y, "/", muted);
        self.buf
            .set_string(split + 3, r.y, page.section, bold(self.base.fg(p.accent)));
        let scroll_text;
        let label = if overflow > 0 {
            scroll_text = format!("Up/Dn {}/{}", scroll + 1, overflow + 1);
            &scroll_text
        } else {
            tag
        };
        if !label.is_empty() {
            let x = r.right() - label.len() as u16;
            let style = if page.alert && page.section == "OVERVIEW" {
                bold(self.base.fg(p.warning))
            } else {
                muted
            };
            self.buf.set_string(x, r.y, label, style);
        }
        let span = match tag {
            "01 / 03" => r.width / 3,
            "02 / 03" => r.width * 2 / 3,
            "03 / 03" => r.width,
            _ => 0,
        };
        let head = (self.tick % 32) as u16 * (r.width + 7) / 32;
        for i in 0..r.width {
            let light = i < span || (busy && (i..i + 7).contains(&head));
            let color = if light { p.accent } else { p.line };
            let symbol = if self.fine {
                if light { "━" } else { "─" }
            } else if light {
                "="
            } else {
                "-"
            };
            self.buf[(r.x + i, r.y + 1)]
                .set_symbol(symbol)
                .set_fg(color);
        }
    }

    fn button(&mut self, bounds: Rect, key: KeyCode, label: &str, primary: bool) {
        let hover = self.pointer.hover == Some(key.into());
        let style = if self.p.depth == Depth::Mono {
            if hover || primary {
                bold(self.base.add_modifier(Modifier::REVERSED))
            } else {
                self.base
            }
        } else if hover {
            bold(self.base.bg(self.p.hover))
        } else if primary {
            bold(self.base.bg(self.p.button))
        } else {
            self.base.fg(self.p.muted)
        };
        fill(self.buf, bounds, style);
        let x = bounds.x + bounds.width.saturating_sub(label.len() as u16) / 2;
        self.buf.set_stringn(
            x,
            bounds.y + bounds.height / 2,
            label,
            bounds.width as usize,
            style,
        );
        self.pointer.hits.push(Hit {
            key: key.into(),
            bounds,
        });
    }

    fn actions(&mut self, page: &Page<'_>, fits: bool, y: u16, height: u16) {
        let r = self.layout.panel;
        if page.section == "REVIEW" && !fits {
            self.buf.set_string(
                r.x,
                y,
                "Enlarge window / Esc cancel",
                self.base.fg(self.p.warning),
            );
            return;
        }
        if page.section == "WORKING" {
            return;
        }
        let sync = if matches!(page.controls, Controls::Overview { multiple: true, .. }) {
            "U Sync all"
        } else {
            "U Sync"
        };
        let actions: &[(KeyCode, &str)] = match page.section {
            "OVERVIEW" => &[
                (KeyCode::Char('u'), sync),
                (KeyCode::Char('s'), "S Settings"),
                (KeyCode::Char('q'), "Q Close UI"),
            ],
            "REVIEW" => &[
                (KeyCode::Char('y'), "Y  Confirm"),
                (KeyCode::Char('n'), "N/Enter  Cancel"),
            ],
            "ATTENTION" => &[
                (KeyCode::Enter, "Enter  Retry"),
                (KeyCode::Esc, "Esc  Cancel"),
            ],
            _ if matches!(page.controls, Controls::ClearField) => &[
                (KeyCode::Backspace, "Backspace  Clear"),
                (KeyCode::Esc, "Esc  Cancel"),
            ],
            _ => &[
                (KeyCode::Enter, "Enter  Next"),
                (KeyCode::Esc, "Esc  Cancel"),
            ],
        };
        let w = (r.width / actions.len() as u16).min(18);
        for (i, &(key, label)) in actions.iter().enumerate() {
            let offset = if page.section == "OVERVIEW" {
                i as u16 * (r.width - w) / 2
            } else {
                i as u16 * w
            };
            let primary = if page.section == "REVIEW" {
                i == 1
            } else {
                i == 0
            };
            self.button(Rect::new(r.x + offset, y, w, height), key, label, primary);
        }
    }

    fn contents(&mut self, page: &Page<'_>, scroll: usize, busy: bool) -> (bool, usize) {
        let r = self.layout.panel;
        let p = &self.p;
        let roomy = r.height >= 13;
        let button_h = if r.height >= 15 { 3 } else { 1 };
        let button_y = r.bottom() - button_h;
        let title_y = r.y + if r.height >= 11 { 3 } else { 2 };
        let overview = page.section == "OVERVIEW";
        let mut y = title_y
            + if overview {
                0
            } else if roomy {
                2
            } else {
                1
            };
        let field_h = if roomy { 3 } else { 1 };
        let field_y = button_y - field_h - 1;
        let last = if page.field.is_some() {
            field_y
        } else if busy {
            r.bottom()
        } else {
            button_y
        };
        let capacity = usize::from(last.saturating_sub(y));
        let title_style = if page.alert && page.section != "REVIEW" {
            self.base.fg(p.warning)
        } else {
            self.base
        };
        if !overview {
            self.buf.set_stringn(
                r.x,
                title_y,
                page.title,
                r.width as usize,
                bold(title_style),
            );
        }
        let mut rows = Vec::with_capacity(page.lines.len() + 3);
        let mut lines = page.lines.iter().enumerate().peekable();
        while let Some((index, line)) = lines.next() {
            let record = line.starts_with("A      ") || line.starts_with("AAAA   ");
            let style = if overview && index == 0 {
                bold(self.base)
            } else if overview && index == 1 {
                self.base.fg(if page.alert { p.warning } else { p.accent })
            } else if (overview && line.starts_with("Check failed"))
                || (page.alert && page.field.is_some())
            {
                self.base.fg(p.warning)
            } else if overview && record {
                bold(self.base.fg(p.record))
            } else if page.section == "REVIEW" && index == 0 {
                bold(self.base)
            } else {
                self.base.fg(p.muted)
            };
            if overview && r.height >= 13 && (line.starts_with("Vault  ") || (record && index == 2))
            {
                rows.push(("", style, None));
            }
            // Keep each IP and its verification time together when there
            // is room. On narrow terminals the timestamp gets its own row.
            if overview
                && record
                && let Some((_, stamp)) = lines.peek()
                && stamp.starts_with("DNS verified ")
                && line.len() + stamp.len() + 3 <= usize::from(r.width)
            {
                rows.push((line.as_str(), style, Some(stamp.as_str())));
                lines.next();
                continue;
            }
            for chunk in wrap(line, r.width as usize) {
                rows.push((chunk, style, None));
            }
        }
        let overflow = rows.len().saturating_sub(capacity);
        let offset = scroll.min(overflow);
        for (chunk, style, stamp) in rows.into_iter().skip(offset).take(capacity) {
            self.buf.set_stringn(r.x, y, chunk, r.width as usize, style);
            if let Some(stamp) = stamp {
                self.buf.set_string(
                    r.right() - stamp.len() as u16,
                    y,
                    stamp,
                    self.base.fg(p.muted),
                );
            }
            y += 1;
        }
        if let Some(field) = page.field {
            let style = self.base.bg(p.field);
            fill(self.buf, Rect::new(r.x, field_y, r.width, field_h), style);
            for j in 0..field_h {
                let edge = &mut self.buf[(r.x, field_y + j)];
                if self.fine {
                    edge.set_symbol("▏").set_fg(p.accent);
                } else {
                    edge.set_bg(p.accent);
                }
            }
            let visible = field
                .get(field.len().saturating_sub(r.width as usize - 5)..)
                .unwrap_or("");
            let baseline = field_y + field_h / 2;
            self.buf.set_string(r.x + 2, baseline, visible, bold(style));
            self.buf.set_string(
                r.x + 2 + visible.len() as u16,
                baseline,
                "_",
                bold(style.fg(p.accent)),
            );
        }
        let fits = page.title.len() <= r.width as usize && overflow == 0;
        self.heading(page, offset, overflow, busy);
        self.actions(page, fits, button_y, button_h);
        (fits || page.field.is_some(), overflow)
    }
}

fn wrap(text: &str, width: usize) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let text = rest.take()?;
        let limit = text.floor_char_boundary(width.min(text.len()));
        if limit == 0 || limit == text.len() {
            return Some(text);
        }
        let cut = text[..limit].rfind(' ').filter(|n| *n > 0).unwrap_or(limit);
        rest = Some(text[cut..].trim_start());
        Some(&text[..cut])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hostname_selection_and_all_actions_fit_while_the_list_scrolls() {
        let mut pointer = Pointer::default();
        let mut visual = Visual::default();
        let long = format!("nas.{}example.net", "long.".repeat(45));
        let rows = (0..elgddns::vault::MAX_HOSTS)
            .map(|i| HostRow {
                name: &long,
                families: "A + AAAA",
                status: if i == 15 {
                    "Failed".into()
                } else {
                    "23 min ago".into()
                },
                failed: i == 15,
            })
            .collect::<Vec<_>>();
        for (width, height) in [(40, 14), (55, 17), (63, 19), (80, 24), (105, 27), (192, 54)] {
            let area = Rect::new(0, 0, width, height);
            for depth in [Depth::Mono, Depth::Basic, Depth::Indexed, Depth::Rgb] {
                for selected in [0, 5, 9, 15] {
                    let page = Page {
                        section: "HOSTNAMES",
                        title: "1 / 16",
                        lines: &[],
                        field: None,
                        alert: false,
                        controls: Controls::Hosts {
                            selected,
                            rows: &rows,
                        },
                    };
                    let mut buf = Buffer::empty(area);
                    assert!(visual.draw(&mut buf, area, depth, &page, false, &mut pointer));
                    let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
                    for s in [
                        "E Edit",
                        "R Remove",
                        "Enter View",
                        "Esc Back",
                        "nas.",
                        "...",
                    ] {
                        assert!(text.contains(s), "{s} missing at {width}x{height}");
                    }
                    if selected == 15 {
                        assert!(text.contains("Failed"));
                    }
                    assert!(!text.contains("A Add"));
                    assert!(
                        !pointer
                            .hits
                            .iter()
                            .any(|hit| hit.key == KeyCode::Char('a').into())
                    );
                    assert!(
                        pointer
                            .hits
                            .iter()
                            .any(|hit| hit.key == Action::SelectHost(selected))
                    );
                    for (i, hit) in pointer.hits.iter().enumerate() {
                        assert_eq!(hit.bounds.intersection(area), hit.bounds);
                        assert!(
                            pointer.hits[..i]
                                .iter()
                                .all(|h| !h.bounds.intersects(hit.bounds))
                        );
                    }
                    if height >= 50 {
                        assert_eq!(pointer.hits.len(), rows.len() + 4);
                    }
                }
            }
        }
    }

    #[test]
    fn settings_and_main_actions_fit_and_have_distinct_click_targets() {
        let mut visual = Visual::default();
        let mut pointer = Pointer::default();
        let hostname = "long-name.".repeat(24);
        let timer = "Windows Task Scheduler at login / 1440 min / last check failed";
        for (w, h) in [
            (40, 14),
            (41, 15),
            (56, 19),
            (80, 24),
            (105, 27),
            (128, 38),
            (260, 72),
            (40, 14),
        ] {
            let area = Rect::new(0, 0, w, h);
            for depth in [Depth::Mono, Depth::Basic, Depth::Indexed, Depth::Rgb] {
                let mut buf = Buffer::empty(area);
                let mut page = Page {
                    section: "OVERVIEW",
                    title: "Cloudflare DNS",
                    lines: &[],
                    field: None,
                    alert: false,
                    controls: Controls::Overview {
                        state: Some(State::Scheduled),
                        multiple: true,
                    },
                };
                visual.draw(&mut buf, area, depth, &page, false, &mut pointer);
                let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
                assert!(
                    text.contains("U Sync all")
                        && text.contains("S Settings")
                        && text.contains("Q Close UI")
                );
                assert!(
                    !text.contains("E Edit")
                        && !text.contains("S Timer")
                        && !text.contains("F2 Select")
                );
                assert_eq!(pointer.hits.len(), 3);
                page.section = "SETTINGS";
                for selected in Setting::ALL {
                    buf.reset();
                    page.controls = Controls::Settings {
                        selected,
                        timer,
                        hostname: &hostname,
                    };
                    assert!(visual.draw(&mut buf, area, depth, &page, false, &mut pointer));
                    let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
                    assert!(text.contains("Esc Back"));
                    assert!(text.contains(
                        if depth == Depth::Mono
                            && matches!(selected, Setting::Motion | Setting::Pixels)
                        {
                            "Enter Colors"
                        } else if selected.opens_page() {
                            "Enter Open"
                        } else {
                            "Enter Toggle"
                        }
                    ));
                    for item in Setting::ALL {
                        assert!(text.contains(item.labels().1));
                        assert!(pointer.hits.iter().any(|h| h.key == item.key().into()));
                    }
                    assert_eq!(pointer.hits.len(), Setting::ALL.len() + 2);
                    for (i, hit) in pointer.hits.iter().enumerate() {
                        assert_eq!(hit.bounds.intersection(area), hit.bounds);
                        assert!(pointer.hits[..i].iter().all(|other| {
                            !other.bounds.intersects(hit.bounds) && other.key != hit.key
                        }));
                    }
                    if depth == Depth::Mono {
                        assert!(text.is_ascii());
                    }
                }
            }
        }
    }

    #[test]
    fn close_hints_distinguish_schedules_from_worker_and_error_states() {
        for (state, expected) in [
            (Some(State::Scheduled), "keeps the timer on"),
            (Some(State::Running), "continues"),
            (Some(State::Off), "is off"),
            (Some(State::Stopped), "stopped"),
            (Some(State::Failed), "failed"),
            (Some(State::Overdue), "overdue"),
            (Some(State::External), "external service"),
            (None, "Cannot read"),
        ] {
            assert!(close_hint(state).contains(expected));
            for (w, h) in [(40, 14), (80, 24), (128, 38)] {
                let area = Rect::new(0, 0, w, h);
                let mut buf = Buffer::empty(area);
                let mut pointer = Pointer::default();
                let page = Page {
                    section: "OVERVIEW",
                    title: "Cloudflare DNS",
                    lines: &[],
                    field: None,
                    alert: false,
                    controls: Controls::Overview {
                        state,
                        multiple: false,
                    },
                };
                Visual::default().draw(&mut buf, area, Depth::Mono, &page, false, &mut pointer);
                let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
                assert!(text.contains(close_hint(state)));
                assert!(text.contains("Q Close"));
                assert!(!text.contains("Q Quit"));
                assert!(!text.contains("F3 Pause"));
                assert!(
                    pointer
                        .hits
                        .iter()
                        .any(|h| h.key == KeyCode::Char('q').into())
                );
            }
        }
    }

    fn view(area: Rect, depth: Depth, section: &str, text: &str) -> (bool, String) {
        let mut buf = Buffer::empty(area);
        let page = Page {
            section,
            title: "Hostname",
            lines: &[text.into()],
            field: None,
            alert: false,
            controls: Controls::Shortcuts,
        };
        let ok =
            Visual::default().draw(&mut buf, area, depth, &page, false, &mut Pointer::default());
        let content = buf.content();
        let visible = content.iter().map(|c| c.symbol()).collect::<String>();
        assert!(visible.is_ascii());
        if depth == Depth::Mono {
            assert!(
                content
                    .iter()
                    .all(|c| c.bg == Color::Reset && c.fg == Color::Reset)
            );
        }
        (ok, visible)
    }

    #[test]
    fn indexed_palette_separates_text_fields_and_buttons() {
        let theme = Palette::new(Depth::Indexed);
        assert_ne!(theme.bg, theme.field);
        assert_ne!(theme.bg, theme.button);
        assert_ne!(theme.ink, theme.field);
        assert_ne!(theme.accent, theme.orange);
    }

    #[test]
    fn fits_narrow_ssh_and_wide_terminals_without_special_fonts() {
        for (w, h) in [
            (0, 0),
            (10, 3),
            (39, 13),
            (40, 14),
            (79, 24),
            (80, 24),
            (115, 28),
            (180, 60),
        ] {
            for depth in [Depth::Rgb, Depth::Indexed, Depth::Basic, Depth::Mono] {
                let (ok, text) = view(Rect::new(0, 0, w, h), depth, "CONNECT", "home.example.com");
                assert_eq!(ok, w >= 40 && h >= 14);
                if ok {
                    assert!(text.contains("home.example.com"));
                }
            }
        }
    }

    #[test]
    fn every_setup_control_survives_resizing_and_the_field_stays_usable() {
        let mut visual = Visual {
            fine: true,
            motion: true,
            ..Visual::default()
        };
        let mut pointer = Pointer::default();
        let hint = "Limit it to this zone with Zone Read and DNS Write. Input is hidden.";
        let page = Page {
            section: "CONNECT",
            title: "Cloudflare API token",
            lines: &[hint.into()],
            field: Some("********"),
            alert: false,
            controls: Controls::Shortcuts,
        };
        for (w, h) in [
            (40, 14),
            (50, 19),
            (54, 36),
            (78, 44),
            (79, 21),
            (80, 24),
            (100, 30),
            (128, 42),
            (168, 50),
            (220, 72),
            (320, 96),
            (480, 135),
            (82, 26),
            (40, 14),
        ] {
            let area = Rect::new(0, 0, w, h);
            for fine in [true, false] {
                visual.fine = fine;
                let mut buf = Buffer::empty(area);
                assert!(visual.draw(&mut buf, area, Depth::Rgb, &page, false, &mut pointer));
                let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
                assert!(text.contains("********_"));
                assert!(text.contains("Enter  Next"));
                assert!(text.contains("Esc  Cancel"));
                assert!(text.contains("hidden."), "missing hint at {w}x{h}");
                if !fine {
                    assert!(text.is_ascii());
                }
                for hit in &pointer.hits {
                    assert!(hit.bounds.right() <= w && hit.bounds.bottom() <= h);
                }
                for key in [
                    KeyCode::Enter,
                    KeyCode::Esc,
                    KeyCode::F(2),
                    KeyCode::F(3),
                    KeyCode::F(4),
                ] {
                    assert!(pointer.hits.iter().any(|h| h.key == key.into()));
                }
            }
        }
    }

    #[test]
    fn compact_names_are_bold_and_safe_mode_is_ascii() {
        let page = Page {
            section: "CONNECT",
            title: "Hostname",
            lines: &[],
            field: Some(""),
            alert: false,
            controls: Controls::Shortcuts,
        };
        for (w, h, fine, depth) in [
            (40, 14, true, Depth::Rgb),
            (80, 24, true, Depth::Rgb),
            (80, 24, false, Depth::Basic),
            (140, 44, false, Depth::Indexed),
            (140, 44, true, Depth::Mono),
        ] {
            let area = Rect::new(0, 0, w, h);
            let mut buf = Buffer::empty(area);
            let mut ui = Visual {
                fine,
                ..Visual::default()
            };
            ui.draw(&mut buf, area, depth, &page, false, &mut Pointer::default());
            let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
            if !fine || depth == Depth::Mono {
                assert!(text.is_ascii());
            }
            for name in ["ElgDDNS", "Cloudflare"] {
                let first = text.split_once(name).unwrap().0.chars().count();
                assert!(
                    buf.content[first..first + name.len()]
                        .iter()
                        .all(|c| c.modifier.contains(Modifier::BOLD))
                );
            }
        }
    }

    #[test]
    fn wide_layout_centers_one_column_and_limits_its_width() {
        let page = Page {
            section: "CONNECT",
            title: "Hostname",
            lines: &[],
            field: Some(""),
            alert: false,
            controls: Controls::Shortcuts,
        };
        for (w, h) in [(80, 24), (144, 38), (240, 80), (320, 24), (640, 200)] {
            let l = Layout::new(Rect::new(0, 0, w, h), &page, Depth::Rgb, true);
            assert!(l.panel.x.abs_diff(w - l.panel.right()) <= 1);
            assert_eq!(l.brand.x, l.panel.x);
            assert_eq!(l.panel.x, l.footer.x);
            assert!(l.brand.bottom() < l.panel.y && l.panel.bottom() < l.footer.y);
            assert!(l.panel.width <= 98 && l.footer.y < h);
        }
    }

    #[test]
    fn switching_pages_preserves_the_header_footer_and_primary_action() {
        for (w, h) in [(40, 14), (80, 24), (105, 27), (124, 36), (220, 60)] {
            let area = Rect::new(0, 0, w, h);
            let mut page = Page {
                section: "CONNECT",
                title: "Hostname",
                lines: &["home.example.com".into()],
                field: Some("home.example.com"),
                alert: false,
                controls: Controls::Shortcuts,
            };
            let mut ui = Visual {
                fine: true,
                ..Visual::default()
            };
            let mut pointer = Pointer::default();
            let mut buf = Buffer::empty(area);
            let layout = Layout::new(area, &page, Depth::Rgb, true);
            ui.draw(&mut buf, area, Depth::Rgb, &page, false, &mut pointer);
            let next = pointer
                .hits
                .iter()
                .find(|hit| hit.key == KeyCode::Enter.into())
                .unwrap()
                .bounds;
            page.field = None;
            for section in ["WORKING", "REVIEW", "ATTENTION", "OVERVIEW"] {
                page.section = section;
                let current = Layout::new(area, &page, Depth::Rgb, true);
                assert_eq!(layout.brand, current.brand);
                assert_eq!(layout.footer, current.footer);
                buf.reset();
                ui.draw(
                    &mut buf,
                    area,
                    Depth::Rgb,
                    &page,
                    section == "WORKING",
                    &mut pointer,
                );
                if section == "WORKING" {
                    assert!(
                        pointer
                            .hits
                            .iter()
                            .all(|hit| matches!(hit.key, Action::Key(KeyCode::F(_))))
                    );
                } else {
                    let action = pointer
                        .hits
                        .iter()
                        .find(|hit| !matches!(hit.key, Action::Key(KeyCode::F(_))))
                        .unwrap();
                    assert_eq!(next.y, action.bounds.y);
                }
            }
        }
    }

    #[test]
    fn verification_times_wrap_without_obscuring_the_address() {
        let ip = "AAAA   2001:db8:1234:abcd:1234:abcd:1234:abcd";
        let stamp = "DNS verified just now";
        let lines = [
            "home.example.com".into(),
            "AAAA  Verified".into(),
            ip.into(),
            stamp.into(),
        ];
        let page = Page {
            section: "OVERVIEW",
            title: "Cloudflare DNS",
            lines: &lines,
            field: None,
            alert: false,
            controls: Controls::Shortcuts,
        };
        for w in [60, 120] {
            let area = Rect::new(0, 0, w, 32);
            let mut buf = Buffer::empty(area);
            assert!(Visual::default().draw(
                &mut buf,
                area,
                Depth::Rgb,
                &page,
                false,
                &mut Pointer::default()
            ));
            let rows = buf
                .content
                .chunks(w.into())
                .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
                .collect::<Vec<_>>();
            let index = rows.iter().position(|r| r.contains(ip)).unwrap();
            assert!(rows[index + usize::from(w == 60)].contains(stamp));
        }
    }

    #[test]
    fn long_reviews_grow_before_hiding_the_confirm_button() {
        let area = Rect::new(0, 0, 120, 34);
        let mut page = Page {
            section: "REVIEW",
            title: "Apply DNS and encrypt settings?",
            lines: &["Create A 1.1.1.1 (DNS only, public)".into()],
            field: None,
            alert: true,
            controls: Controls::Shortcuts,
        };
        let short = Layout::new(area, &page, Depth::Rgb, true);
        assert!(short.brand.height > 1);
        let long = vec!["Update AAAA 2001:db8::1 -> 2001:db8::2".to_string(); 11];
        page.lines = &long;
        let expanded = Layout::new(area, &page, Depth::Rgb, true);
        assert!(expanded.brand.bottom() < expanded.panel.y);
        assert!(expanded.panel.height > short.panel.height);
        let mut buf = Buffer::empty(area);
        let mut pointer = Pointer::default();
        assert!(Visual::default().draw(&mut buf, area, Depth::Rgb, &page, false, &mut pointer));
        assert!(
            pointer
                .hits
                .iter()
                .any(|h| h.key == KeyCode::Char('y').into())
        );
    }

    #[test]
    fn idle_motion_only_touches_the_connection_between_the_logos() {
        let area = Rect::new(0, 0, 124, 38);
        let page = Page {
            section: "CONNECT",
            title: "Hostname",
            lines: &["home.example.com".into()],
            field: Some("abc"),
            alert: false,
            controls: Controls::Shortcuts,
        };
        let layout = Layout::new(area, &page, Depth::Rgb, true);
        let mut ui = Visual {
            fine: true,
            motion: true,
            ..Visual::default()
        };
        let mut pointer = Pointer::default();
        let mut first = Buffer::empty(area);
        ui.draw(&mut first, area, Depth::Rgb, &page, false, &mut pointer);
        assert!(first.content.iter().any(|cell| cell.symbol() == "▀"));
        let hits = pointer.hits.clone();
        for tick in [6, 9, 21, 47, 50, u32::MAX] {
            let mut buf = Buffer::empty(area);
            ui.tick = tick;
            ui.draw(&mut buf, area, Depth::Rgb, &page, false, &mut pointer);
            assert!(hits == pointer.hits);
            let changes = first.diff(&buf);
            if tick < 32 {
                assert!(!changes.is_empty());
            }
            assert!(changes.len() <= 5);
            for (x, y, _) in changes {
                assert!(layout.brand.contains((x, y).into()));
                assert_eq!(y, layout.brand.y + 2);
                assert!((layout.brand.x + 62..layout.brand.right() - 20).contains(&x));
            }
        }
        let mut looped = Buffer::empty(area);
        ui.tick = 32;
        ui.draw(&mut looped, area, Depth::Rgb, &page, false, &mut pointer);
        assert!(first.diff(&looped).is_empty());
    }

    #[test]
    fn scrolls_an_overflowing_page_without_moving_the_buttons() {
        let area = Rect::new(0, 0, 40, 14);
        let lines = (0..25).map(|i| format!("Row {i}")).collect::<Vec<_>>();
        let mut visual = Visual::default();
        let mut pointer = Pointer::default();
        let mut page = Page {
            section: "OVERVIEW",
            title: "Cloudflare DNS",
            lines: &lines,
            field: None,
            alert: false,
            controls: Controls::Shortcuts,
        };
        let mut buffer = Buffer::empty(area);
        visual.draw(&mut buffer, area, Depth::Rgb, &page, false, &mut pointer);
        let hits = pointer.hits.clone();
        assert!(visual.overflow());
        for _ in 0..50 {
            visual.scroll(true);
        }
        visual.draw(&mut buffer, area, Depth::Rgb, &page, false, &mut pointer);
        assert!(hits == pointer.hits);
        let text = buffer
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(text.contains("Row 24"));
        page.section = "REVIEW";
        assert!(!visual.draw(&mut buffer, area, Depth::Rgb, &page, false, &mut pointer));
        assert_eq!(visual.scroll, 0);
        assert!(
            !pointer
                .hits
                .iter()
                .any(|h| h.key == KeyCode::Char('y').into())
        );
    }

    #[test]
    fn cannot_approve_a_clipped_plan() {
        let (ok, text) = view(
            Rect::new(0, 0, 40, 14),
            Depth::Rgb,
            "REVIEW",
            &"x".repeat(300),
        );
        assert!(!ok);
        assert!(!text.contains("Y  Confirm"));
        assert!(text.contains("Enlarge window"));
    }
}

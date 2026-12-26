use super::{
    art,
    pointer::{Hit, Pointer},
};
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
            match crossterm::style::available_color_count() {
                u16::MAX => Self::Rgb,
                256.. => Self::Indexed,
                _ => Self::Basic,
            }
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
}

#[derive(Default)]
pub struct Visual {
    background: art::Landscape,
    pub tick: u32,
    pub fine: bool,
    pub motion: bool,
    scroll: usize,
    overflow: usize,
    section: String,
}

impl Visual {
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

#[derive(Debug, Clone, Copy)]
struct Layout {
    hero: Rect,
    panel: Rect,
    roomy: bool,
}

impl Layout {
    fn padding(width: u16) -> u16 {
        if width >= 44 { 4 } else { 3 }
    }

    fn new(size: Rect, page: &Page<'_>, depth: Depth) -> Self {
        let (w, h) = (size.width, size.height);
        let mut hero = Rect::default();
        let mut panel;
        let review = page.section == "REVIEW";
        let side_width = (w / 2 - w / 32).clamp(39, 82);
        let full_width = (w - 4).min(86);
        let review_rows = |width| {
            let cols = usize::from(width - 2 * Self::padding(width));
            page.lines
                .iter()
                .map(|s| wrap(s, cols).count())
                .sum::<usize>()
        };
        let wide =
            w >= 79 && h >= 21 && depth != Depth::Mono && (!review || review_rows(side_width) <= 7);
        let tall = h >= 36 && w >= 54 && !review && depth != Depth::Mono;
        let roomy = h >= 30 && w >= 98;
        let mut height = if page.field.is_some() {
            if roomy {
                if h >= 40 { 24 } else { 21 }
            } else {
                18
            }
        } else if page.section == "OVERVIEW" {
            if roomy { 26 } else { 22 }
        } else {
            15
        };
        if review {
            // Short confirmations can stay next to the artwork. Give long
            // hostnames and IPv6 changes the full available reading width.
            let rows = review_rows(if wide { side_width } else { full_width });
            height = if rows <= 7 {
                if roomy { 18 } else { 15 }
            } else {
                rows.saturating_add(13).min(usize::from(h)) as u16
            };
        }
        height = height.min(h - 3);
        if wide {
            let gutter = (w / 24).clamp(2, 12);
            let width = side_width;
            // Keep the form next to the artwork on panoramic monitors.
            // Growing the gap indefinitely would strand them on either side.
            let art_w = (w - width - gutter * 2).min((h.saturating_mul(5) / 2).clamp(62, 206));
            let left = (w - width - art_w) / 2;
            let right = left + art_w;
            panel = Rect::new(right, (h - height) / 2, width, height);
            let art_h = (h - 6).min(art_w - 1).min(112);
            hero = Rect::new(left, (h - art_h) / 2, art_w - 1, art_h);
        } else if tall {
            let width = (w - 8).min(72);
            height = height.min(h - 18);
            panel = Rect::new((w - width) / 2, h - height - 3, width, height);
            hero = Rect::new(2, 2, w - 4, panel.y - 2);
        } else {
            let width = full_width;
            panel = Rect::new((w - width) / 2, (h - height) / 2, width, height);
        }
        panel.x += size.x;
        panel.y += size.y;
        if !hero.is_empty() {
            hero.x += size.x;
            hero.y += size.y;
        }
        Self { hero, panel, roomy }
    }
}

fn fill(buf: &mut Buffer, bounds: Rect, style: Style) {
    for y in bounds.top()..bounds.bottom() {
        for x in bounds.left()..bounds.right() {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.reset();
                c.set_style(style);
            }
        }
    }
}

// Clip a pixel at each corner. Use the same shape for the lower shadow.
fn slab(buf: &mut Buffer, r: Rect, style: Style) {
    fill(buf, Rect::new(r.x + 2, r.y, r.width - 4, r.height), style);
    fill(buf, Rect::new(r.x, r.y + 1, r.width, r.height - 2), style);
}

fn bold(style: Style) -> Style {
    style.add_modifier(Modifier::BOLD)
}

struct Theme {
    pane: Style,
    ink: Color,
    muted: Color,
    rose: Color,
    mint: Color,
    edge: Color,
    shadow: Color,
    field: Color,
    violet: Color,
}

impl Theme {
    fn new(depth: Depth) -> Self {
        // The nearest 6x6x6 cube entries for the form and the input
        // coincide. Reserve two dark neutral steps for the 256-color UI.
        let c = |rgb, basic, index| match depth {
            Depth::Indexed => Color::Indexed(index),
            _ => depth.paint(rgb, basic),
        };
        let ink = c(0xfff7f0, Color::White, 231);
        Self {
            pane: Style::new().fg(ink).bg(c(0x241847, Color::Black, 235)),
            ink,
            muted: c(0xd5cdec, Color::Gray, 189),
            rose: c(0xffabd9, Color::LightMagenta, 218),
            mint: c(0xa5f6ff, Color::LightCyan, 159),
            edge: c(0x7953c4, Color::Blue, 98),
            shadow: c(0x36196e, Color::Black, 53),
            field: c(0x150e32, Color::Black, 232),
            violet: c(0x6043ef, Color::Blue, 62),
        }
    }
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
        let theme = Theme::new(depth);
        if area.is_empty() {
            return false;
        }
        if area.width < 40 || area.height < 14 {
            buf.set_stringn(
                area.x,
                area.y,
                "Resize to 40x14 or larger",
                area.width as usize,
                theme.pane,
            );
            return false;
        }
        let layout = Layout::new(area, page, depth);
        self.background.paint(
            buf,
            art::Scene {
                area,
                hero: layout.hero,
                fine: self.fine,
            },
            depth,
            self.tick,
            busy,
        );
        let mut ui = Painter {
            buf,
            pointer,
            theme,
            layout,
            depth,
            tick: self.tick,
        };
        ui.frame(area, page, self.motion, self.fine);
        let (fits, overflow) = ui.contents(page, self.scroll);
        self.overflow = overflow;
        self.scroll = self.scroll.min(overflow);
        fits
    }
}

struct Painter<'a> {
    buf: &'a mut Buffer,
    pointer: &'a mut Pointer,
    theme: Theme,
    layout: Layout,
    depth: Depth,
    tick: u32,
}

impl Painter<'_> {
    fn frame(&mut self, area: Rect, page: &Page<'_>, motion: bool, fine: bool) {
        let t = &self.theme;
        let r = self.layout.panel;
        let top = area.y;
        let bottom = area.bottom() - 1;
        let strip = t.pane.bg(t.field);
        fill(self.buf, Rect::new(area.x, top, area.width, 1), strip);
        fill(self.buf, Rect::new(area.x, bottom, area.width, 1), strip);
        let head = if area.width >= 63 {
            "ELGLabs   /   Dynamic DNS"
        } else {
            "ELGLabs / DDNS"
        };
        self.buf
            .set_string(area.x + 2, top, head, bold(strip.fg(t.ink)));
        self.buf.set_string(
            area.right() - 10,
            top,
            concat!("v", env!("CARGO_PKG_VERSION")),
            strip.fg(t.muted),
        );
        if area.width >= 80 {
            self.buf
                .set_string(area.right() - 28, top, "CLOUDFLARE", bold(strip.fg(t.rose)));
        }
        let mini = area.width < 54;
        let mut shortcut = |x: u16, index: u8, label: &str| {
            let key = KeyCode::F(index);
            let style = if self.pointer.hover == Some(key) {
                bold(strip.bg(t.rose).fg(t.field))
            } else {
                strip.fg(t.muted)
            };
            self.buf.set_string(x, bottom, label, style);
            self.pointer.hits.push(Hit {
                key,
                bounds: Rect::new(x, bottom, label.len() as u16, 1),
            });
        };
        shortcut(
            area.x + 1,
            2,
            match (self.pointer.selecting, mini) {
                (true, true) => "F2 Mouse",
                (true, false) => "F2 Resume mouse",
                (false, true) => "F2 Copy",
                _ => "F2 Select text",
            },
        );
        if self.depth != Depth::Mono {
            shortcut(
                area.x + if mini { 12 } else { 21 },
                3,
                if motion { "F3 Pause" } else { "F3 Animate" },
            );
            shortcut(
                area.right() - if mini { 14 } else { 17 },
                4,
                if fine { "F4 Safe view" } else { "F4 HD pixels" },
            );
        }
        if self.pointer.selecting && area.width >= 79 {
            self.buf.set_string(
                area.x + area.width / 2 - 5,
                bottom,
                "SELECT MODE",
                bold(strip.fg(t.mint)),
            );
        }
        slab(
            self.buf,
            Rect::new(r.x + 2, r.y + 1, r.width, r.height),
            t.pane.bg(t.shadow),
        );
        slab(self.buf, r, t.pane.bg(t.edge));
        slab(
            self.buf,
            Rect::new(r.x + 1, r.y, r.width - 2, r.height - 1),
            t.pane,
        );
        let section = page.section;
        self.buf
            .set_string(r.x + 4, r.y + 1, section, bold(t.pane.fg(t.rose)));
        let tag = match page.title {
            "Hostname" => "01 / 03",
            "Cloudflare API token" => "02 / 03",
            "Apply DNS and encrypt settings?" => "03 / 03",
            "Vault passphrase" | "Repeat passphrase" => "VAULT",
            _ => "",
        };
        if !tag.is_empty() {
            self.buf.set_string(
                r.right() - 4 - tag.len() as u16,
                r.y + 1,
                tag,
                t.pane.fg(t.muted),
            );
        }
        let line = t.pane.bg(if tag.is_empty() { t.edge } else { t.rose });
        let track = r.width - 8;
        let span = match tag {
            "01 / 03" => track / 3,
            "02 / 03" => track * 2 / 3,
            _ => track,
        };
        if r.height >= 15 {
            fill(
                self.buf,
                Rect::new(r.x + 4, r.y + 2, track, 1),
                t.pane.bg(t.edge),
            );
            fill(self.buf, Rect::new(r.x + 4, r.y + 2, span, 1), line);
        }
    }

    fn button(&mut self, r: Rect, key: KeyCode, label: &str, primary: bool) {
        let t = &self.theme;
        let hover = self.pointer.hover == Some(key);
        let style = if self.depth == Depth::Mono {
            if hover || primary {
                bold(t.pane.add_modifier(Modifier::REVERSED))
            } else {
                t.pane
            }
        } else if hover {
            bold(t.pane.fg(t.field).bg(t.mint))
        } else if primary {
            bold(t.pane.fg(t.field).bg(t.rose))
        } else {
            t.pane.bg(t.violet)
        };
        if r.height > 1 {
            let shadow = if primary {
                self.depth.paint(0xb5599f, Color::Magenta)
            } else {
                t.shadow
            };
            fill(
                self.buf,
                Rect::new(r.x + 1, r.y + 1, r.width, r.height),
                t.pane.bg(shadow),
            );
        }
        fill(self.buf, r, style);
        let x = r.x + r.width.saturating_sub(label.len() as u16) / 2;
        self.buf.set_stringn(
            x,
            r.y + r.height / 2,
            label,
            usize::from(r.right() - x),
            style,
        );
        self.pointer.hits.push(Hit { bounds: r, key });
    }

    fn actions(&mut self, page: &Page<'_>, fits: bool, y: u16, height: u16, left: u16, width: u16) {
        let r = |x, w| Rect::new(x, y, w, height);
        if !fits && page.section == "REVIEW" {
            self.buf.set_stringn(
                left,
                y,
                "Enlarge window / Esc cancel",
                width as usize,
                self.theme.pane.fg(self.theme.rose),
            );
            return;
        }
        if page.section == "OVERVIEW" {
            let mut x = left;
            let gap = if width >= 40 { 2 } else { 1 };
            let step = (width + gap) / 4;
            for (key, label, small) in [
                ('u', "U Sync", "U Sync"),
                ('e', "E Edit", "E Edit"),
                ('s', "S Timer", "S Time"),
                ('q', "Q Quit", "Q Quit"),
            ] {
                self.button(
                    r(x, step - gap),
                    KeyCode::Char(key),
                    if step - gap < 7 { small } else { label },
                    key == 'u',
                );
                x += step;
            }
        } else if page.section == "WORKING" {
            let t = &self.theme;
            if self.depth == Depth::Mono {
                self.buf.set_string(left, y, "Working...", bold(t.pane));
            } else {
                let pos = u32::from(width - 6);
                let offset = (self.tick.wrapping_mul(2) % (pos * 2)).abs_diff(pos);
                fill(self.buf, Rect::new(left, y, width, 1), t.pane.bg(t.field));
                fill(
                    self.buf,
                    Rect::new(left + offset as u16, y, 6, 1),
                    t.pane.bg(t.rose),
                );
            }
        } else {
            let (key, first, key2, second) = match page.section {
                "REVIEW" => (
                    KeyCode::Char('y'),
                    "Y  Confirm",
                    KeyCode::Char('n'),
                    "N  Cancel",
                ),
                "ATTENTION" => (KeyCode::Enter, "Enter  Retry", KeyCode::Esc, "Esc  Close"),
                _ => (KeyCode::Enter, "Enter  Next", KeyCode::Esc, "Esc  Cancel"),
            };
            let primary = (width / 2).max(13);
            self.button(r(left, primary), key, first, true);
            self.button(
                r(left + primary + 2, width - primary - 2),
                key2,
                second,
                false,
            );
        }
    }

    fn contents(&mut self, page: &Page<'_>, scroll: usize) -> (bool, usize) {
        let t = &self.theme;
        let r = self.layout.panel;
        let pad = Layout::padding(r.width);
        let left = r.x + pad;
        let width = r.width - pad * 2;
        let airy = r.height >= 18;
        let button_height = if self.layout.roomy && r.height >= 18 {
            3
        } else {
            1
        };
        let button_y = r.bottom() - button_height - if r.height >= 21 { 3 } else { 2 };
        let title_y = r.y
            + if r.height >= 21 {
                5
            } else if r.height >= 15 {
                4
            } else {
                2
            };
        let style = bold(t.pane.fg(if page.alert { t.rose } else { t.ink }));
        self.buf
            .set_stringn(left, title_y, page.title, width as usize, style);
        let mut y = title_y + if airy { 2 } else { 1 };
        let field_height = if airy { 3 } else { 1 };
        let field_y = button_y - field_height - if r.height >= 21 { 2 } else { 1 };
        let last = if page.field.is_some() {
            field_y
        } else {
            button_y
        };
        let overview = page.section == "OVERVIEW";
        let capacity = usize::from(last.saturating_sub(y));
        let mut rows = Vec::with_capacity(page.lines.len());
        for (index, line) in page.lines.iter().enumerate() {
            let record = line.starts_with("A      ") || line.starts_with("AAAA   ");
            let style = if overview && index == 0 {
                bold(t.pane.fg(if page.alert { t.rose } else { t.ink }))
            } else if overview && record {
                bold(t.pane.fg(t.mint))
            } else if page.section == "REVIEW" && index == 0 {
                bold(t.pane.fg(t.ink))
            } else {
                t.pane.fg(t.muted)
            };
            if overview && (record || line.starts_with("Vault  ")) && r.height >= 20 {
                rows.push(("", style));
            }
            for chunk in wrap(line, width as usize) {
                rows.push((chunk, style));
            }
        }
        let overflow = rows.len().saturating_sub(capacity);
        let offset = scroll.min(overflow);
        for (chunk, style) in rows.into_iter().skip(offset).take(capacity) {
            self.buf.set_stringn(left, y, chunk, width as usize, style);
            y += 1;
        }
        if overflow > 0 {
            let label = format!("Up/Dn {}/{}", offset + 1, overflow + 1);
            let x = r.right() - 3 - label.len() as u16;
            self.buf
                .set_string(x, r.y + 1, label, bold(t.pane.fg(t.mint)));
        }
        let fits = page.title.len() <= width as usize && overflow == 0;
        if let Some(field) = page.field {
            let style = t.pane.bg(t.field);
            if r.height >= 23 && y < field_y - 2 {
                let note = match page.title {
                    "Hostname" => "FULL DNS NAME",
                    "Cloudflare API token" => "HIDDEN INPUT",
                    _ => "LOCAL VAULT",
                };
                self.buf
                    .set_string(left, field_y - 2, note, bold(t.pane.fg(t.mint)));
            }
            fill(
                self.buf,
                Rect::new(left, field_y, width, field_height),
                style,
            );
            fill(
                self.buf,
                Rect::new(left, field_y, 1, field_height),
                style.bg(t.mint),
            );
            let visible = field
                .get(field.len().saturating_sub(width as usize - 5)..)
                .unwrap_or("");
            self.buf
                .set_string(left + 2, field_y + field_height / 2, visible, bold(style));
            self.buf.set_string(
                left + 2 + visible.len() as u16,
                field_y + field_height / 2,
                "_",
                bold(style.fg(t.mint)),
            );
        }
        self.actions(page, fits, button_y, button_height, left, width);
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
    fn view(area: Rect, depth: Depth, section: &str, text: &str) -> (bool, String) {
        let mut buf = Buffer::empty(area);
        let page = Page {
            section,
            title: "Hostname",
            lines: &[text.into()],
            field: None,
            alert: false,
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
        let theme = Theme::new(Depth::Indexed);
        assert_ne!(theme.pane.bg, Some(theme.field));
        assert_ne!(theme.pane.bg, Some(theme.violet));
        assert_ne!(theme.ink, theme.field);
        assert_ne!(theme.mint, theme.rose);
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
                    assert!(pointer.hits.iter().any(|h| h.key == key));
                }
            }
        }
    }

    #[test]
    fn panoramic_layout_keeps_both_halves_together() {
        let page = Page {
            section: "CONNECT",
            title: "Hostname",
            lines: &[],
            field: Some(""),
            alert: false,
        };
        for (w, h) in [(80, 24), (144, 38), (240, 80), (320, 24), (640, 200)] {
            let l = Layout::new(Rect::new(0, 0, w, h), &page, Depth::Rgb);
            assert!(l.hero.x.abs_diff(w - l.panel.right()) <= 1);
            assert_eq!(l.panel.x, l.hero.right() + 1);
            assert!(l.hero.width < 206 && l.hero.height <= 112);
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
        };
        let short = Layout::new(area, &page, Depth::Rgb);
        assert!(!short.hero.is_empty());
        let long = vec!["Update AAAA 2001:db8::1 -> 2001:db8::2".to_string(); 11];
        page.lines = &long;
        let expanded = Layout::new(area, &page, Depth::Rgb);
        assert!(expanded.hero.is_empty());
        assert!(expanded.panel.width > short.panel.width);
        let mut buf = Buffer::empty(area);
        let mut pointer = Pointer::default();
        assert!(Visual::default().draw(&mut buf, area, Depth::Rgb, &page, false, &mut pointer));
        assert!(pointer.hits.iter().any(|h| h.key == KeyCode::Char('y')));
    }

    #[test]
    fn animation_only_changes_the_scene_and_never_the_form() {
        let area = Rect::new(0, 0, 124, 38);
        let page = Page {
            section: "CONNECT",
            title: "Hostname",
            lines: &["home.example.com".into()],
            field: Some("abc"),
            alert: false,
        };
        let layout = Layout::new(area, &page, Depth::Rgb);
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
        for tick in [1, 9, 21, 34, 50, 99, 160, u32::MAX] {
            let mut buf = Buffer::empty(area);
            ui.tick = tick;
            ui.draw(&mut buf, area, Depth::Rgb, &page, false, &mut pointer);
            assert!(hits == pointer.hits);
            let changes = first.diff(&buf);
            assert!(!changes.is_empty());
            for (x, y, _) in changes {
                assert!(
                    !layout
                        .panel
                        .inner(ratatui::layout::Margin::new(2, 1))
                        .contains((x, y).into())
                );
            }
        }
        let mut looped = Buffer::empty(area);
        ui.tick = 96;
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
        assert!(!pointer.hits.iter().any(|h| h.key == KeyCode::Char('y')));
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

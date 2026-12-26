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
    pub keys: &'a str,
    pub alert: bool,
}

pub fn draw(
    buf: &mut Buffer,
    area: Rect,
    depth: Depth,
    page: &Page<'_>,
    blink: bool,
    pointer: &mut Pointer,
) -> bool {
    pointer.hits.clear();
    if area.is_empty() {
        return false;
    }
    let ink = depth.paint(0xfff2de, Color::White);
    let accent = depth.paint(0xffaccb, Color::LightMagenta);
    let mint = depth.paint(0x8cf0d9, Color::LightCyan);
    let surface = depth.paint(0x2a204f, Color::Black);
    let muted = depth.paint(0xcbbbf4, Color::Gray);
    let shadow = depth.paint(0x0c0920, Color::Black);
    let base = Style::new().fg(ink).bg(surface);
    let bold = |style: Style| style.add_modifier(Modifier::BOLD);
    let w = area.width.min(114);
    let h = area.height.min(27);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    let bg = depth.paint(0x191532, Color::Black);
    buf.set_style(area, base.bg(bg));
    if w < 40 || h < 14 {
        buf.set_stringn(x, y, "Resize to 40x14 or larger", w as usize, base);
        return false;
    }
    let card = Rect::new(x + 1, y + 1, w - 4, h - 3);
    buf.set_style(
        Rect::new(card.x + 2, card.y + 1, card.width, card.height),
        base.bg(shadow),
    );
    buf.set_style(card, base);
    let brand = depth.paint(0x6145c0, Color::Blue);
    let banner = bold(base.bg(brand));
    buf.set_style(Rect::new(card.x, card.y, card.width, 1), banner);
    buf.set_string(card.x + 2, card.y, "ELGLabs  /  DDNS", banner);
    buf.set_stringn(card.right() - 15, card.y, page.section, 14, banner);
    let with_art = w >= 80 && h >= 24 && depth != Depth::Mono && page.section != "REVIEW";
    if with_art {
        art::scene(
            buf,
            Rect::new(card.x, card.y + 1, 36, card.height - 2),
            depth,
            blink,
        );
    }
    let left = card.x + if with_art { 39 } else { 2 };
    let width = card.right() - left - 2;
    let heading = card.y + if h >= 21 { 3 } else { 2 };
    let foot = card.bottom() - 1;
    let title = if page.alert { accent } else { mint };
    buf.set_stringn(
        left,
        heading,
        page.title,
        width as usize,
        bold(base.fg(title)),
    );
    let last = foot - if page.field.is_some() { 2 } else { 0 };
    let mut fits = page.title.len() <= width as usize || page.section != "REVIEW";
    let mut line_y = heading + if h >= 21 { 2 } else { 1 };
    for line in page.lines {
        for chunk in wrap(line, width as usize) {
            if line_y >= last {
                fits = false;
                break;
            }
            buf.set_stringn(left, line_y, chunk, width as usize, base.fg(muted));
            line_y += 1;
        }
    }
    if let Some(field) = page.field {
        let field_style = bold(base.bg(depth.paint(0x493879, Color::Blue)));
        let fy = (line_y + 1).min(last);
        buf.set_style(Rect::new(left, fy, width, 1), field_style);
        let start = field.len().saturating_sub(usize::from(width - 5));
        let visible = field.get(start..).unwrap_or("");
        buf.set_stringn(
            left + 1,
            fy,
            format!("> {visible}_"),
            usize::from(width - 1),
            field_style,
        );
    }
    let keys = bold(if depth == Depth::Mono {
        base.add_modifier(Modifier::REVERSED)
    } else {
        base.fg(ink).bg(depth.paint(0x493879, Color::Blue))
    });
    buf.set_style(Rect::new(card.x, foot, card.width, 1), keys);
    let footer = if !fits && page.section == "REVIEW" {
        "Enlarge window / Esc cancel"
    } else {
        page.keys
    };
    buf.set_stringn(card.x + 2, foot, footer, usize::from(card.width - 3), keys);
    let actions: &[(&str, KeyCode)] = match page.section {
        "CONNECT" | "ATTENTION" => &[("Enter  ", KeyCode::Enter), ("Esc  ", KeyCode::Esc)],
        "REVIEW" if fits => &[("Y ", KeyCode::Char('y')), ("N ", KeyCode::Char('n'))],
        "OVERVIEW" => &[
            ("U ", KeyCode::Char('u')),
            ("E ", KeyCode::Char('e')),
            ("S ", KeyCode::Char('s')),
            ("Q ", KeyCode::Char('q')),
        ],
        _ => &[],
    };
    for &(prefix, key) in actions {
        if let Some(i) = footer.find(prefix) {
            let rest = &footer[i + prefix.len()..];
            let len = prefix.len() + rest.find("  ").unwrap_or(rest.len());
            let bounds = Rect::new(card.x + 2 + i as u16, foot, len as u16, 1);
            pointer.hits.push(Hit { bounds, key });
            if pointer.hover == Some(key) {
                buf.set_style(bounds, keys.add_modifier(Modifier::UNDERLINED));
            }
        }
    }
    if card.width > 55 {
        let label = if pointer.selecting {
            "F2  Resume mouse"
        } else {
            "F2  Select text"
        };
        buf.set_string(card.right() - 18, foot, label, keys);
    }
    fits
}

// UI copy and normalized DNS names are ASCII, regardless of SSH locale.
fn wrap(mut text: &str, width: usize) -> Vec<&str> {
    let mut lines = Vec::new();
    while text.len() > width {
        let limit = text.floor_char_boundary(width);
        let cut = text[..limit].rfind(' ').filter(|n| *n > 0).unwrap_or(limit);
        if cut == 0 {
            break;
        }
        lines.push(&text[..cut]);
        text = text[cut..].trim_start();
    }
    lines.push(text);
    lines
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
            keys: "Y Confirm",
            alert: false,
        };
        let ok = draw(&mut buf, area, depth, &page, false, &mut Pointer::default());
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
    fn cannot_approve_a_clipped_plan() {
        let (ok, text) = view(
            Rect::new(0, 0, 40, 14),
            Depth::Rgb,
            "REVIEW",
            &"x".repeat(300),
        );
        assert!(!ok);
        assert!(!text.contains("Y Confirm"));
        assert!(text.contains("Enlarge window"));
    }
}

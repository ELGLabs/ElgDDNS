//! Small coverage maps for the ELGLabs infinity mark (elglabs.org/vi/)
//! and Cloudflare cloud (cloudflare.com/press/press-kit/). Each byte
//! specifies 0..8 coverage, with a..h for the lighter orange lobe.
//! No runtime image decoding, terminal graphics protocol or icon font.
use super::view::{Depth, Palette};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};

type Mask = &'static [&'static [u8]];

const ELG_COMPACT: [&[u8]; 6] = [
    b" +@#- -#@+ ",
    b"=#::@-@::#=",
    b"#-  +@+  -#",
    b"#-  +@+  -#",
    b"=#::@-@::#=",
    b" +@#- -#@+ ",
];
const CLOUD_COMPACT: [&[u8]; 6] = [
    b"     +@@+    ",
    b"   .+@@@@+   ",
    b"  #@@@@@@@ca ",
    b" -@@@@@@@+hhc",
    b"+@@#*==-: dgg",
    b"@@@@@@@@#ehhh",
];
const ELG_SMALL: [&[u8]; 8] = [
    b" -*@@:  :@@*- ",
    b"-@@--@::@--@@-",
    b"+@.  #@@#  .@+",
    b"#*   -@@-   *#",
    b"#*   -@@-   *#",
    b"+@.  #@@#  .@+",
    b"-@@--@::@--@@-",
    b" -*@@:  :@@*- ",
];
const CLOUD_SMALL: [&[u8]; 8] = [
    b"       -#@#+.     ",
    b"      +@@@@@#.    ",
    b"   :==@@@@@@@+    ",
    b"  :@@@@@@@@@@*dc  ",
    b"  =@@@@@@@@@@=hhga",
    b".#@@@#*+=--:. dche",
    b"*@@@@####***.bfghg",
    b"@@@@@@@@@@@@=hhhhg",
];
const PRODUCT: &str = "ElgDDNS";
// Elg in white, DDNS in lavender.
const WORD: [&[u8]; 8] = [
    b"@@@@@ @@        @@@@-  @@@@-  @@   @@  +@@@#",
    b"@@+++ @@        @@++@* @@++@* @@*  @@ @@+--*",
    b"@@    @@  +@##@ @@  @@ @@  @@ @@@. @@ @@    ",
    b"@@@@  @@ @@ -@@ @@  @@ @@  @@ @@#@ @@ #@@#- ",
    b"@@##  @@ @@  @@ @@  @@ @@  @@ @@ *@#@  :#@@#",
    b"@@    @@  #@*@@ @@  @@ @@  @@ @@ .@@@     @@",
    b"@@+++ @@     @@ @@++@* @@++@* @@  *@@ *--+@@",
    b"@@@@@ @@  #@@#  @@@@-  @@@@-  @@   @@ #@@@+ ",
];

#[derive(Clone, Copy)]
enum Ink {
    Infinity,
    Wordmark,
    Cloud,
}

fn mix(a: u32, b: u32, weight: u32) -> u32 {
    let channel = |s| (((a >> s) & 255u32) * (8 - weight) + ((b >> s) & 255u32) * weight) >> 3;
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

fn icon(buf: &mut Buffer, r: Rect, mask: Mask, ink: Ink, p: &Palette, fine: bool) {
    let width = mask[0].len() as u16;
    let step = if fine { 1 } else { 2 };
    let color = |col: usize, row: usize| {
        let ch = mask[row][col];
        if ch == b' ' {
            return p.bg;
        }
        let (level, target, basic) = if ch.is_ascii_lowercase() {
            (ch - b'a' + 1, 0xfcad32, Color::LightYellow)
        } else {
            let level = b" .:-=+*#@".iter().position(|&c| c == ch).unwrap_or(0) as u8;
            let (target, basic) = match ink {
                Ink::Wordmark if col < 16 => (0xf8f6ff, Color::White),
                Ink::Wordmark => (0xc4afff, Color::LightMagenta),
                Ink::Cloud => (0xf78100, Color::Yellow),
                Ink::Infinity => {
                    let t = (col + row) * 8 / (mask[0].len() + mask.len() - 2);
                    (mix(0xcbadff, 0x7855ff, t as u32), Color::LightMagenta)
                }
            };
            (level, target, basic)
        };
        if p.depth == Depth::Basic && level < 4 {
            return p.bg;
        }
        if p.depth == Depth::Indexed && level < 3 {
            return p.bg;
        }
        p.depth
            .paint(mix(Palette::BACKGROUND, target, level.into()), basic)
    };
    for j in 0..r.height {
        let row = usize::from(j * 2 / step);
        for col in 0..width {
            let top = color(col.into(), row);
            let lower = if fine {
                color(col.into(), row + 1)
            } else {
                top
            };
            for dx in 0..step {
                let cell = &mut buf[(r.x + col * step + dx, r.y + j)];
                cell.set_bg(lower);
                if top != lower {
                    cell.set_symbol("▀").set_fg(top);
                }
            }
        }
    }
}

// Only the connecting line changes on idle frames. Use fractional cell
// positions so the glint also moves smoothly on a short line.
fn connection(buf: &mut Buffer, r: Rect, p: &Palette, fine: bool, tick: u32) {
    let head = (tick % 32) as i32 * (i32::from(r.width) + 8) * 8 / 32 - 16;
    for x in 0..r.width {
        let delta = head - 8 * i32::from(x);
        let strength = match delta {
            -8..=-1 => 8 + delta,
            0..=31 => 8 - delta / 4,
            _ => 0,
        } as u32;
        let hue = mix(0xb294ff, 0xffaa64, u32::from(x) * 8 / u32::from(r.width));
        let color = if strength == 0 {
            p.line
        } else {
            p.depth.paint(
                mix(0x39344e, hue, strength),
                if strength > 4 {
                    Color::White
                } else {
                    Color::LightMagenta
                },
            )
        };
        let glyph = match (fine, strength > 4) {
            (true, true) => "━",
            (true, false) => "─",
            (false, true) => "=",
            (false, false) => "-",
        };
        buf[(r.x + x, r.y)].set_symbol(glyph).set_fg(color);
    }
}

// Text always fits. Short and narrow screens prioritize a readable form.
pub(super) fn height(width: u16, available: u16, depth: Depth, fine: bool) -> u16 {
    match (depth, fine, width, available) {
        (Depth::Mono, ..) => 1,
        (_, true, 88.., 4..) => 4,
        (_, true, 57.., 3..) => 3,
        (_, false, 82.., 6..) => 6,
        _ => 1,
    }
}

pub(super) fn draw(buf: &mut Buffer, r: Rect, p: &Palette, fine: bool, tick: u32) {
    let name = Style::new().fg(p.ink).add_modifier(Modifier::BOLD);
    let y = r.y + r.height / 2;
    let (left, right) = match r.height {
        4 => {
            let word_x = r.x + ELG_SMALL[0].len() as u16 + 2;
            let cloud_x = r.right() - CLOUD_SMALL[0].len() as u16;
            icon(buf, r, &ELG_SMALL, Ink::Infinity, p, true);
            icon(
                buf,
                Rect::new(word_x, r.y, WORD[0].len() as u16, 4),
                &WORD,
                Ink::Wordmark,
                p,
                true,
            );
            icon(
                buf,
                Rect::new(cloud_x, r.y, CLOUD_SMALL[0].len() as u16, 4),
                &CLOUD_SMALL,
                Ink::Cloud,
                p,
                true,
            );
            (word_x + WORD[0].len() as u16, cloud_x)
        }
        3 | 6 => {
            let step = if fine { 1 } else { 2 };
            let cloud_x = r.right() - 12 - CLOUD_COMPACT[0].len() as u16 * step;
            let name_x = r.x + ELG_COMPACT[0].len() as u16 * step + 2;
            icon(buf, r, &ELG_COMPACT, Ink::Infinity, p, fine);
            icon(
                buf,
                Rect::new(cloud_x, r.y, CLOUD_COMPACT[0].len() as u16 * step, r.height),
                &CLOUD_COMPACT,
                Ink::Cloud,
                p,
                fine,
            );
            buf.set_string(name_x, y, PRODUCT, name);
            buf.set_string(r.right() - 10, y, "Cloudflare", name);
            (name_x + PRODUCT.len() as u16, cloud_x)
        }
        _ => {
            buf.set_string(r.x, y, PRODUCT, name.fg(p.accent));
            buf.set_string(r.right() - 10, y, "Cloudflare", name.fg(p.orange));
            (r.x + PRODUCT.len() as u16, r.right() - 10)
        }
    };
    connection(
        buf,
        Rect::new(left + 2, y, right - left - 4, 1),
        p,
        fine,
        tick,
    );
}

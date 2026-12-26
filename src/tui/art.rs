//! Palette-indexed pixel art. Two painted spaces form one square pixel.
//! The tiles contain no glyphs, image protocols or special font characters.
use super::view::Depth;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

// Cream rabbit, coral headphones, lavender laptop and a vinyl pedestal.
const BUNNY: &[&[u8]] = &[
    b"    WW           ",
    b"   WPWS    WWW   ",
    b"   WPPW   WPPPW  ",
    b"    WPW  WPWSWS  ",
    b"    SDDDDDDD     ",
    b"   DDWWWWWWDD    ",
    b"  DDWWWWWWWWDD   ",
    b"  PRWWDWWDWWRP   ",
    b"  BRWPPWWPPWRB   ",
    b"  PRSWWDDWWSRP   ",
    b"   SSSWWWWSSS    ",
    b"   WVVVVVVVDBS   ",
    b"  WSVVWWWWVDBWS  ",
    b"  PWSVVVVVVDDPW  ",
    b" DDSSDDDDDDDSSDD ",
    b"DVVVDDDDDDDDVVVVD",
    b" DDDVVVVVVVVVDDD ",
    b"    DDDDDDDDD    ",
];

const SKY: [u32; 10] = [
    0x5941b1, 0x7654c9, 0x9968d3, 0xc683cf, 0xec9fbe, 0xffc0ac, 0x9f76c0, 0x7557b4, 0x543c9b,
    0x402b80,
];

pub fn scene(buf: &mut Buffer, area: Rect, depth: Depth, blink: bool) {
    if area.width < 34 || area.height < 18 || depth == Depth::Mono {
        return;
    }
    let left = area.x + (area.width - 34) / 2;
    let top = area.y + (area.height - 18) / 2;
    for y in 0..area.height {
        let row = (usize::from(y) * SKY.len() / usize::from(area.height)).min(SKY.len() - 1);
        let sky = depth.paint(SKY[row], if row < 6 { Color::Magenta } else { Color::Blue });
        buf.set_style(
            Rect::new(area.x, area.y + y, area.width, 1),
            Style::new().bg(sky),
        );
    }
    for (x, y) in [
        (2, 3),
        (3, 2),
        (3, 3),
        (4, 3),
        (3, 4),
        (29, 5),
        (6, 7),
        (30, 1),
        (11, 1),
    ] {
        buf.set_style(
            Rect::new(left + x, top + y, 1, 1),
            Style::new().bg(depth.paint(0xffdbbf, Color::White)),
        );
    }
    for (y, row) in BUNNY.iter().enumerate() {
        for (x, &pixel) in row.iter().enumerate() {
            let (rgb, basic) = match pixel {
                b'W' => (0xfff1d9, Color::White),
                b'S' => (0xf3b8b8, Color::Gray),
                b'P' => (0xff859d, Color::LightRed),
                b'R' => (0xa84778, Color::Red),
                b'B' => (0x72e5ec, Color::Cyan),
                b'V' => (0x795cbc, Color::LightBlue),
                b'D' if blink && y == 7 => (0xfff1d9, Color::White),
                b'D' => (0x30204e, Color::Black),
                _ => continue,
            };
            buf.set_style(
                Rect::new(left + 2 * x as u16, top + y as u16, 2, 1),
                Style::new().bg(depth.paint(rgb, basic)),
            );
        }
    }
    buf.set_string(
        left + 13,
        top + 12,
        " (><) ",
        Style::new()
            .fg(depth.paint(0xfff1d9, Color::White))
            .bg(depth.paint(0x795cbc, Color::LightBlue)),
    );
}

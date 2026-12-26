//! Hand-set 5 by 7 display lettering, including its bevel and cast shadow.
use super::{Canvas, blend};

const LETTERS: [[u8; 7]; 7] = [
    [31, 16, 16, 30, 16, 16, 31], // E
    [16, 16, 16, 16, 16, 16, 31], // L
    [14, 17, 16, 23, 17, 17, 14], // G
    [30, 17, 17, 17, 17, 17, 30], // D
    [30, 17, 17, 17, 17, 17, 30], // D
    [17, 25, 25, 21, 19, 19, 17], // N
    [15, 16, 16, 14, 1, 1, 30],   // S
];

pub(super) fn size(w: i32, h: i32) -> i32 {
    if w < 26 || h < 30 {
        return 0;
    }
    if w < 44 {
        return 10;
    }
    let width = (w * 9 / 10).max(42);
    (width * 7 / 42).min(h / 4).clamp(7, 24) + 3
}

pub(super) fn draw(img: &mut Canvas, cx: i32, y: i32, w: i32, h: i32) {
    let glyph_h = h - 3;
    let len = if w < 44 { 4 } else { 7 };
    let size = if len == 4 { 23 } else { 43 };
    let span = (glyph_h * size / 7).min(w - 1);
    let x = cx - span / 2;
    // Letter edges align to integral pixel boundaries even when the space
    // available falls between two exact multiples of the pixel alphabet.
    for layer in (0..=2).rev() {
        for (index, letter) in LETTERS.iter().enumerate().skip(7 - len) {
            let base = (index + len - 7) as i32 * 6 + if index >= 3 && len == 7 { 2 } else { 0 };
            for (j, row) in letter.iter().enumerate() {
                for i in 0..5 {
                    if row & (16 >> i) == 0 {
                        continue;
                    }
                    let colour = match layer {
                        2 => 0x382064,
                        1 => 0xc34da5,
                        _ if index < 3 => blend(0xfffbed, 0xffcfdb, j as f32 / 6.),
                        _ => blend(0xfff0f8, 0xffabdb, j as f32 / 6.),
                    };
                    let x1 = (base + i) * span / size;
                    let x2 = (base + i + 1) * span / size;
                    let y1 = j as i32 * glyph_h / 7;
                    let y2 = (j + 1) as i32 * glyph_h / 7;
                    img.rect(x + x1 + layer / 2, y + y1 + layer, x2 - x1, y2 - y1, colour);
                }
            }
        }
    }
}

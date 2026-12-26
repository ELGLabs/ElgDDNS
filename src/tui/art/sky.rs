//! A dusk skyline, distant ridges and their reflections on a lake.
use super::{Canvas, blend};

fn noise(i: u32) -> i32 {
    let mut n = i.wrapping_mul(0x9e3779b9);
    n ^= n >> 16;
    ((n.wrapping_mul(0x85ebca6b) >> 16) & 0x7fff) as i32
}

fn wave(x: i32, period: i32, seed: u32) -> i32 {
    let a = noise((x / period) as u32 + seed);
    let b = noise((x / period + 1) as u32 + seed);
    a + (b - a) * (x % period) / period
}

pub(super) fn backdrop(img: &mut Canvas, cx: i32, hero_width: i32) {
    let (w, h) = (img.width, img.height);
    let horizon = h * 77 / 100;
    let sun = (cx - hero_width * 44 / 100).clamp(4, w - 1);
    let sy = h * 48 / 100;
    let radius = (h / 15).clamp(2, w / 6);
    for y in 0..h {
        let c = if y < h / 3 {
            blend(0x35227e, 0x694aff, y as f32 / (h / 3).max(1) as f32)
        } else if y < sy {
            blend(
                0x694aff,
                0xcb83f4,
                (y - h / 3) as f32 / (sy - h / 3).max(1) as f32,
            )
        } else if y < horizon {
            blend(
                0xcb83f4,
                0xff9dd1,
                (y - sy) as f32 / (horizon - sy).max(1) as f32,
            )
        } else {
            blend(
                0x9755db,
                0x351c7e,
                (y - horizon) as f32 / (h - horizon).max(1) as f32,
            )
        };
        img.rect(0, y, w, 1, c);
        for x in 0..w {
            let dx = x - x % 3 - sun;
            let dy = y - sy;
            let light = ((dx as f32).powi(2) + (dy as f32).powi(2)) / (radius * radius) as f32;
            let lit = if light <= 1. {
                if dy > 0 && dy % 3 == 0 {
                    blend(c, 0xffbacd, 0.7)
                } else {
                    blend(
                        0xfff4cf,
                        0xffadbf,
                        ((dy + radius) as f32 / (2 * radius) as f32).powi(2),
                    )
                }
            } else if y < horizon {
                blend(c, 0xffb891, 0.88 / (1. + light * 0.08))
            } else {
                blend(c, 0xffb4e1, 0.43 / (1. + (dx * dx) as f32 / (h * 2) as f32))
            };
            let haze = if y < horizon {
                ((x - cx).abs() as f32 / w as f32 * 0.7).min(0.49)
            } else {
                0.
            };
            img.rect(x, y, 1, 1, blend(lit, 0x4a26b0, haze));
        }
    }
    // Broad, broken pink wisps with a bright lower edge.
    for i in 0..(w / 17 + 3) {
        let x = noise(i as u32 + 65) % w;
        let y = h * 37 / 100 + noise(i as u32 + 3) % (h / 5).max(1);
        let len = (noise(i as u32 + 7) % (w / 9).max(1)) + 3;
        let c = blend(img.at(x, y), 0xffc5e6, 0.32);
        img.rect(x, y, len, 1, c);
        if h >= 45 {
            img.rect(x + len / 4, y - 1, len / 2, 1, c);
        }
    }
    for (i, c) in [0xc078cf, 0x9860ce, 0x6b43b5, 0x402589].iter().enumerate() {
        let amplitude = (h / 7).max(3);
        let seed = 2317 + i as u32 * 334;
        let scale = (h / 3).max(4);
        for x in 0..w {
            let signal = wave(x, scale, seed) / 2
                + wave(x, scale / 2, seed + 146) / 3
                + wave(x, (scale / 7).max(2), seed + 299) / 6;
            let valley = ((x - cx).abs() * h / (hero_width.max(2) * 2)).min(h / 4);
            let peak = signal * amplitude / 32768 + valley / 3;
            let level = horizon - ((3 - i as i32) * h / 23 + peak).max(1);
            img.rect(x, level, 1, horizon - level, *c);
        }
    }
    for y in horizon + 1..h {
        let x = sun + (noise(y as u32 + 42) % radius) - radius / 2;
        img.rect(
            x - radius / 2,
            y,
            1 + noise(y as u32 + 150) % radius,
            1,
            blend(img.at(sun, y), 0xffc3d3, 0.44),
        );
    }
    // Small foreground firs give the scene a frame even on very wide screens.
    for i in 0..w / 5 + 1 {
        let border = (w / 8).max(1);
        let side = noise(i as u32 + 682) % border;
        let x = if i % 2 == 0 { side } else { w - 1 - side };
        let base = h - 1 - noise(i as u32 + 501) % (h / 10).max(1);
        let length = (h / 4 + noise(i as u32 + 612) % (h / 3).max(1)) * (border - side) / border;
        if length < 4 {
            continue;
        }
        let tree = if i < w / 10 { 0x442891 } else { 0x241850 };
        img.rect(x, base - length, 1, length + 8, tree);
        img.rect(x - length / 7, base, 2 * (length / 7) + 1, h - base, tree);
        for j in 0..length {
            let tier = (length / 4).max(2);
            let spread = (j + (j % tier) * 3) / 9;
            img.rect(x - spread, base - length + j, spread * 2 + 1, 1, tree);
        }
    }
}

pub(super) fn shimmer(img: &mut Canvas, tick: u32) {
    let (w, h) = (img.width, img.height);
    for i in 1..(w * h / 80).clamp(9, 130) {
        let x = noise(i as u32 * 3) % w;
        let y = noise(i as u32 * 3 + 1) % (h * 49 / 100).max(1);
        let t = (tick % 24 + i as u32 * 7) % 24;
        let light = if t < 7 {
            0.76
        } else if t < 14 {
            0.47
        } else {
            0.27
        };
        let base = img.at(x, y);
        img.rect(x, y, 1, 1, blend(base, 0xffe9dd, light));
        if i % 8 == 0 && t <= 12 {
            let glow = blend(base, 0xffc4e5, 0.55);
            img.rect(x - 1, y, 3, 1, glow);
            img.rect(x, y - 1, 1, 3, glow);
            img.rect(x, y, 1, 1, 0xfff3db);
        }
    }
    // A single shooting star crosses the open sky above the controls.
    let flight = tick % 96;
    if w >= 96 && h >= 56 && (5..21).contains(&flight) {
        let frame = flight as i32 - 5;
        let len = (h / 6).clamp(8, 23);
        let x = w * 9 / 10 - frame * len / 6;
        let y = 2 + frame * len / 24;
        let glow = (15 - frame).min(4) as f32 / 4.;
        for i in 0..len {
            let (x, y) = (x + i, y - i / 4);
            if x < w && y >= 0 {
                let amount = glow * (len - i) as f32 / len as f32;
                img.rect(x, y, 1, 1, blend(img.at(x, y), 0xffcee6, amount));
            }
        }
    }
    for i in 1..w / 9 {
        let x = noise(i as u32 + 628) % w;
        let y = h * 80 / 100 + noise(i as u32 + 550) % (h / 6).max(1);
        let size = 1 + ((i as u32 + tick / 4) % 4) as i32;
        img.rect(x, y, size, 1, blend(img.at(x, y), 0xd5a8ff, 0.42));
    }
}

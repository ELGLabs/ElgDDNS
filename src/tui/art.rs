//! A terminal-sized pixel canvas. Static scenery is cached at the current
//! resolution. Motion only repaints the heart, stars and water highlights.
use super::view::Depth;
use ratatui::{buffer::Buffer, layout::Rect, style::Color};

mod heart;
mod sky;
mod title;

type Ink = u32;
// The top byte is unused by RGB. Mark the foreground so a limited
// terminal can reserve its pinks for the heart and banner.
const FOREGROUND: Ink = 1 << 24;

fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    let t = (t.clamp(0., 1.) * 256.) as u32;
    let channel = |s| (((a >> s) & 255u32) * (256 - t) + ((b >> s) & 255u32) * t) >> 8;
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

#[derive(Default)]
struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<Ink>,
    layer: Ink,
}

impl Canvas {
    fn new(w: i32, h: i32) -> Self {
        Self {
            width: w,
            height: h,
            pixels: vec![0; (w * h) as usize],
            layer: 0,
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Ink) {
        let l = x.max(0);
        let r = (x + w).min(self.width);
        if l >= r {
            return;
        }
        for j in y.max(0)..(y + h).min(self.height) {
            let start = j * self.width;
            self.pixels[(start + l) as usize..(start + r) as usize].fill(color | self.layer);
        }
    }
    fn at(&self, x: i32, y: i32) -> Ink {
        self.pixels[(y * self.width + x) as usize]
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Scene {
    pub area: Rect,
    pub hero: Rect,
    pub fine: bool,
}

#[derive(Default)]
pub struct Landscape {
    scene: Scene,
    base: Canvas,
    working: Canvas,
}

impl Landscape {
    pub fn paint(&mut self, buf: &mut Buffer, scene: Scene, depth: Depth, tick: u32, busy: bool) {
        if scene.area.is_empty() || depth == Depth::Mono {
            return;
        }
        let stride = if scene.fine { 2 } else { 1 };
        let rows = i32::from(scene.area.height) * stride;
        let width = i32::from(scene.area.width);
        // Each coarse pixel spans two columns. A fine pixel is half a cell,
        // so both paths use a square world even on plain ASCII terminals.
        let cols = if scene.fine { width } else { (width + 1) / 2 };
        let hero = scene.hero;
        let x = (i32::from(hero.x) - i32::from(scene.area.x)) * cols / width;
        let y = (i32::from(hero.y) - i32::from(scene.area.y)) * stride;
        let w = i32::from(hero.width) * cols / width;
        let h = i32::from(hero.height) * stride;
        let cx = x + w / 2;
        let banner = title::size(w, h);
        let available = (h - banner - 2).max(0);
        let size = (available * 84 / 100).min(w * 78 / 100).clamp(0, 155);
        let cy = y + banner + available / 2;
        if self.scene != scene {
            self.scene = scene;
            self.base = Canvas::new(cols, rows);
            self.working = Canvas::new(cols, rows);
            sky::backdrop(&mut self.base, cx, w);
        }
        let canvas = &mut self.working;
        canvas.pixels.copy_from_slice(&self.base.pixels);
        canvas.layer = 0;
        sky::shimmer(canvas, tick);
        canvas.layer = FOREGROUND;
        if banner > 0 {
            title::draw(canvas, cx, y + 1, w, banner);
        }
        if size >= 11 {
            heart::draw(canvas, cx, cy, size, tick, busy);
        }
        for (ry, row) in buf.content.chunks_exact_mut(width as usize).enumerate() {
            let py = ry as i32 * stride;
            for (rx, cell) in row.iter_mut().enumerate() {
                let px = if scene.fine { rx as i32 } else { rx as i32 / 2 };
                let top = depth.pixel(canvas.at(px, py));
                let bottom = if scene.fine {
                    depth.pixel(canvas.at(px, py + 1))
                } else {
                    top
                };
                cell.set_bg(bottom);
                if top != bottom {
                    cell.set_symbol("▀").set_fg(top);
                } else {
                    cell.set_char(' ');
                }
            }
        }
    }
}

impl Depth {
    fn pixel(self, rgb: u32) -> Color {
        if self != Depth::Basic {
            return self.paint(rgb, Color::Reset);
        }
        let [layer, r, g, b] = rgb.to_be_bytes();
        if layer == 0 {
            return match (r, g, b) {
                (220.., 166.., _) => Color::White,
                (_, 160.., _) => Color::LightCyan,
                (_, 96.., _) => Color::LightBlue,
                (_, _, 0..=137) => Color::Black,
                _ => Color::Blue,
            };
        }
        match (r, g, b) {
            (224.., 183.., _) => Color::White,
            (225.., ..=102, ..=160) => Color::LightRed,
            (199.., _, _) => Color::LightMagenta,
            (130.., _, _) => Color::Magenta,
            _ => Color::Black,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_palette_distinguishes_the_heart_from_the_sky() {
        let pink = 0xff9ae0;
        assert_ne!(
            Depth::Basic.pixel(pink),
            Depth::Basic.pixel(pink | FOREGROUND)
        );
        for depth in [Depth::Rgb, Depth::Indexed] {
            assert_eq!(depth.pixel(pink), depth.pixel(pink | FOREGROUND));
        }
    }
}

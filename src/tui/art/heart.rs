//! Orthographic projection of an extruded heart, drawn one voxel column
//! at a time. The two back faces are hidden. Visible sides and undersides
//! are projected into vertical spans, using no mesh or depth buffer.
use super::{Canvas, Ink, blend};

const TOP: [i32; 15] = [3, 2, 1, 0, 0, 0, 1, 2, 1, 0, 0, 0, 1, 2, 3];
const BOTTOM: [i32; 15] = [6, 7, 8, 9, 10, 11, 12, 13, 12, 11, 10, 9, 8, 7, 6];

struct Face {
    w: i32,
    h: i32,
    blink: bool,
    glint: i32,
}

impl Face {
    fn pixel(&self, u: i32, v: i32, top: i32, bottom: i32) -> Ink {
        let (w, h) = (self.w, self.h);
        let left = w * 37 / 100;
        let right = w - 1 - left;
        let eye = ((w + 9) / 24).max(1);
        let eyes = h * 43 / 100;
        let cheeks = eyes + (h * 13 / 100).max(2);
        let near = (u - left).abs().min((u - right).abs());
        if self.blink && v == cheeks - 1 && near <= eye {
            return 0x32143e;
        }
        if !self.blink
            && (eyes..cheeks).contains(&v)
            && ((left - eye / 2..left + (eye + 1) / 2).contains(&u)
                || (right - eye / 2..right + (eye + 1) / 2).contains(&u))
        {
            return if v == eyes && near > 0 && h > 35 {
                0x613475
            } else {
                0x241036
            };
        }
        let width = (w / 16).max(1);
        if (cheeks..cheeks + (h / 18).max(1)).contains(&v)
            && ((left - eye - width..left - eye).contains(&u)
                || (right + eye + 1..right + eye + 1 + width).contains(&u))
        {
            return if v == cheeks { 0xe84983 } else { 0xff659c };
        }
        if w >= 26 && v == cheeks && (u - w / 2).abs() <= w / 42 {
            return 0x77236f;
        }
        let mut c = blend(
            0xff9ae0,
            0xc241b6,
            ((v * 2 + u) * 14 / (2 * h + w)) as f32 / 14.,
        );
        if v == top && h > 16 {
            c = blend(c, 0xffe1ea, 0.61);
        }
        if u == 0 || u == w - 1 {
            c = blend(c, 0xb339c9, 0.38);
        }
        // Fine inset steps on the lower half echo the front's silhouette.
        let inset = bottom - v;
        if h > 28 && (inset == 1 || (inset == h / 9 && v > cheeks + 1)) {
            c = blend(c, 0x742184, 0.36);
        }
        if ((u - w / 6).abs() < (w / 44).max(1) && (h / 5..h / 3).contains(&v))
            || (u == w / 4 && v == h / 7)
            || (u == w * 68 / 100 && (h / 12..h / 5).contains(&v))
        {
            c = 0xffcfed;
        }
        if v < h / 3 && (u + v / 2 - self.glint).abs() <= w / 24 {
            c = blend(c, 0xffebf9, 0.32);
        }
        c
    }
}

pub(super) fn draw(img: &mut Canvas, cx: i32, cy: i32, size: i32, tick: u32, busy: bool) {
    let phase = (tick % 96) as f32 * std::f32::consts::TAU / 48.;
    let nod = phase.sin();
    let turn = 0.44 + 0.13 * (phase * 0.5).sin();
    let w = ((size as f32 * turn.cos()).round() as i32).max(10);
    let h = (size * 81 / 100).max(10);
    let length = (size as f32 * turn.sin() * 0.38).round() as i32;
    let rise = (size / 14).max(1);
    let bob = (nod * size as f32 * 0.042).round() as i32;
    let y0 = cy - (h + rise) / 2 + bob;
    let x0 = cx - (w + length) / 2;
    let face = Face {
        w,
        h,
        blink: matches!(tick % 96, 34 | 35 | 76 | 77) || (busy && tick % 16 < 2),
        glint: ((tick % 48) as i32 - 8) * w / 14,
    };
    let sy = cy + size / 2 + 1;
    for i in 0..3 {
        let radius = (size * (8 - i * 2) / 25 + (nod * 1.5).round() as i32).max(1);
        img.rect(
            cx - radius,
            sy + i,
            2 * radius,
            1,
            [0x6333be, 0x391981, 0x5529b0][i as usize],
        );
    }
    // The visible front tilts down to the right. Project each ledge
    // onto the near and far ends of the depth axis before painting it.
    let slope = |x: i32| (x - w / 2) * (size / 11) / w;
    let lift = |z: i32| (rise * z + length / 2) / length.max(1);
    let project = |i: i32| (i * w + 7) / 15;
    let scale = |v: i32| (v * h + 6) / 13;
    let fx = x0 + length;
    // The farthest column lies on the right. Paint toward the viewer.
    for column in (0..15).rev() {
        let l = project(column);
        let r = project(column + 1);
        if r == l {
            continue;
        }
        let i = column as usize;
        let top = scale(TOP[i]);
        let bottom = scale(BOTTOM[i]);
        for x in (l - length)..r {
            let near = x.max(l);
            let far = (x + length).min(r);
            let a = y0 + slope(near) + lift(near - x);
            let b = y0 + slope(far) + lift(far - x);
            let t = (near - x) as f32 / length.max(1) as f32;
            // The unlit underside extends from the front lip to the
            // back lip and joins the next vertical face without gaps.
            img.rect(fx + x, a + bottom, 1, b - a, blend(0x80228b, 0x45145e, t));
            if x < l {
                let edge = blend(0xc75ed0, 0x8637b3, t);
                let previous = if i == 0 { top } else { scale(BOTTOM[i - 1]) };
                let crown = if i == 0 { bottom } else { scale(TOP[i - 1]) };
                img.rect(fx + x, a + top, 1, (crown - top).max(0), edge);
                img.rect(fx + x, a + previous, 1, (bottom - previous).max(0), edge);
            } else {
                for v in top..bottom {
                    img.rect(fx + x, a + v, 1, 1, face.pixel(x, v, top, bottom));
                }
            }
        }
    }
}

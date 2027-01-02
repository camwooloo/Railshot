//! Works out how a layer looks once: where light falls on its slopes, its facets, its bright edge and its soft glow.

use super::{Finish, Layer, shape};
use crate::scene::Rgb;
use egui::{Color32, ColorImage, Pos2, Rect, Vec2, pos2, vec2};
use resvg::tiny_skia;

/// How far the soft glow reaches beyond a shape, in units.
pub const SOFT: f32 = 26.0;

/// What a layer can be made of: the name, its words, and its colours from dark to shining, then those of its edge.
pub const MATERIALS: [(&str, &str, [u32; 6]); 20] = [
    (
        "iron",
        "Iron",
        [0x15181d, 0x464c55, 0x858d98, 0xd9e0e8, 0x9aa3b0, 0xe6edf5],
    ),
    (
        "bronze",
        "Bronze",
        [0x2a0f06, 0x87401c, 0xd9854a, 0xffe2bd, 0xff7a3c, 0xffd9a0],
    ),
    (
        "copper",
        "Copper",
        [0x35100a, 0xa24524, 0xf09a6c, 0xffe7d6, 0xff8f66, 0xffdcc4],
    ),
    (
        "silver",
        "Silver",
        [0x23283a, 0x707b95, 0xbfc9dc, 0xffffff, 0x9db4e0, 0xffffff],
    ),
    (
        "gold",
        "Gold",
        [0x3f1d02, 0xb26a0c, 0xf6bd35, 0xfff8cf, 0xffa21f, 0xfff3b0],
    ),
    (
        "platinum",
        "Platinum",
        [0x2b2f33, 0x8d9698, 0xdfe5e2, 0xffffff, 0xd6efe6, 0xffffff],
    ),
    (
        "steel",
        "Dark steel",
        [0x07090d, 0x1c222c, 0x3c4656, 0x8fa0b8, 0x53627a, 0xa9bcd6],
    ),
    (
        "obsidian",
        "Obsidian",
        [0x040308, 0x120f1b, 0x2b2540, 0x8478ad, 0x5a4b8a, 0xb9a8f0],
    ),
    (
        "emerald",
        "Emerald",
        [0x01231a, 0x06764f, 0x2ad795, 0xd8ffee, 0x18e08f, 0xc8ffe4],
    ),
    (
        "sapphire",
        "Sapphire",
        [0x030f3d, 0x1346b8, 0x4a93ff, 0xe0efff, 0x2f7dff, 0xbfe3ff],
    ),
    (
        "amethyst",
        "Amethyst",
        [0x1c0640, 0x6a21c4, 0xb26bff, 0xf5e6ff, 0xa044ff, 0xf0c9ff],
    ),
    (
        "ruby",
        "Ruby",
        [0x36020f, 0xb00d2f, 0xff4b60, 0xffe1e0, 0xff2c4d, 0xffc3b0],
    ),
    (
        "topaz",
        "Topaz",
        [0x402000, 0xc06a00, 0xffb52e, 0xfff6d5, 0xff9a1a, 0xffeeaa],
    ),
    (
        "diamond",
        "Diamond",
        [0x1b3a58, 0x6fb0dd, 0xc4ecff, 0xffffff, 0x8fd8ff, 0xffffff],
    ),
    (
        "rose",
        "Rose quartz",
        [0x3d0a2b, 0xbd3f86, 0xff8fc6, 0xffeaf6, 0xff6bb5, 0xffdcef],
    ),
    (
        "ember",
        "Ember",
        [0x3a0500, 0xd23400, 0xff8a1f, 0xfff4c8, 0xff4a00, 0xffe27a],
    ),
    (
        "aurora",
        "Aurora",
        [0x04243a, 0x0d8fa6, 0x4fe8d0, 0xf0fff4, 0x6d7bff, 0x9dffd9],
    ),
    (
        "smoke",
        "Smoke",
        [0x0b0d12, 0x262b35, 0x59616f, 0xc6cfdd, 0x6d7686, 0xdfe6f0],
    ),
    (
        "ink",
        "Ink",
        [0x020204, 0x0a0b10, 0x1b1d26, 0x5a6070, 0x2c303c, 0x6d7588],
    ),
    (
        "white",
        "White",
        [0x8d93a3, 0xd9dde6, 0xffffff, 0xffffff, 0xffffff, 0xffffff],
    ),
];

pub type Ramp = [[f32; 3]; 6];

pub fn material(name: &str) -> Option<Ramp> {
    let m = MATERIALS.iter().find(|m| m.0 == name)?;
    Some(m.2.map(|h| [h >> 16 & 255, h >> 8 & 255, h & 255].map(|v| v as f32 / 255.0)))
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The colours of a layer: those of its material, or made from a colour of its own.
pub fn ramp(l: &Layer) -> Ramp {
    match l.color {
        Some(Rgb(c)) => {
            let c = c.map(|v| v as f32 / 255.0);
            let (black, white) = ([0.01, 0.01, 0.03], [1.0; 3]);
            [
                mix(c, black, 0.8),
                mix(c, black, 0.42),
                c,
                mix(c, white, 0.8),
                mix(c, white, 0.2),
                mix(c, white, 0.7),
            ]
        }
        None => material(&l.material).unwrap_or([[0.5; 3]; 6]),
    }
}

/// The colour that glows and sparks of a layer have.
pub fn shine(l: &Layer) -> Color32 {
    let r = ramp(l);
    color(mix(r[2], r[4], 0.5))
}

fn color(c: [f32; 3]) -> Color32 {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}

fn along(r: &Ramp, v: f32) -> [f32; 3] {
    const AT: [f32; 4] = [0.0, 0.38, 0.72, 1.0];
    let v = v.clamp(0.0, 1.0);
    let i = if v < AT[1] {
        0
    } else if v < AT[2] {
        1
    } else {
        2
    };
    mix(r[i], r[i + 1], (v - AT[i]) / (AT[i + 1] - AT[i]))
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn bump(v: f32, wide: f32) -> f32 {
    (-(v / wide) * (v / wide)).exp()
}
pub fn noise(i: u32) -> f32 {
    let i = (i ^ 0x5bd1).wrapping_mul(0x9E37_79B9);
    let i = (i ^ i >> 15).wrapping_mul(0x85EB_CA6B);
    ((i ^ i >> 13) & 0xffff) as f32 / 65535.0
}

/// A layer as pictures, around its own middle and in units.
pub struct Baked {
    pub rect: Rect,
    pub body: ColorImage,
    /// White wherever the shape is, for flashes and shines.
    pub mask: ColorImage,
    pub soft_rect: Rect,
    pub soft: ColorImage,
    pub outlines: Vec<Vec<Pos2>>,
}

/// `fine` is how many pixels a unit has.
pub fn bake(l: &Layer, fine: f32) -> Baked {
    let outlines = shape::outlines(l);
    let bounds = Rect::from_points(&outlines.concat());
    // Whole pixels, with one to spare at the edges.
    let rect = Rect::from_min_max(
        (bounds.min.to_vec2() * fine - Vec2::splat(1.5))
            .floor()
            .to_pos2(),
        (bounds.max.to_vec2() * fine + Vec2::splat(1.5))
            .ceil()
            .to_pos2(),
    );
    let (w, h) = (
        (rect.width() as usize).clamp(1, 4096),
        (rect.height() as usize).clamp(1, 4096),
    );
    let inside = coverage(&outlines, rect.min, fine, (w, h));
    let near = Near::new(&outlines, rect.min, fine, (w, h));

    let r = ramp(l);
    let look = Look::new(l, bounds, r);
    let mut body = vec![Color32::TRANSPARENT; w * h];
    let mut alpha = vec![0.0f32; w * h];
    let solid = l.solid.unwrap_or(1.0);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut cover = inside[i] as f32 / 255.0;
            if cover == 0.0 {
                continue;
            }
            let at = (rect.min.to_vec2() + vec2(x as f32 + 0.5, y as f32 + 0.5)) / fine;
            let (mut d, mut inwards) = near.ask(x, y, at.to_pos2());
            if l.hollow > 0.0 {
                // The second edge, further in.
                cover *= ((l.hollow - d) * fine + 0.5).clamp(0.0, 1.0);
                if cover == 0.0 {
                    continue;
                }
                if d > l.hollow * 0.5 {
                    (d, inwards) = ((l.hollow - d).max(0.0), -inwards);
                }
            }
            alpha[i] = cover;
            let (c, a) = look.at(
                at,
                d,
                inwards,
                1.0 / fine,
                (x as u32).wrapping_mul(7919) ^ (y as u32).wrapping_mul(104_729),
            );
            let a = a * cover * solid;
            let v = c.map(|v| {
                (v.clamp(0.0, 1.0) * a * 255.0 + noise(i as u32) * 0.9).min(a * 255.0) as u8
            });
            body[i] = Color32::from_rgba_premultiplied(v[0], v[1], v[2], (a * 255.0).round() as u8);
        }
    }

    let half = ((w / 2).max(1), (h / 2).max(1));
    let mut mask = vec![Color32::TRANSPARENT; half.0 * half.1];
    for y in 0..half.1 {
        for x in 0..half.0 {
            let sum: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .map(|(a, b)| alpha[(y * 2 + b).min(h - 1) * w + (x * 2 + a).min(w - 1)])
                .sum();
            let v = (sum * 0.25 * 255.0) as u8;
            mask[y * half.0 + x] = Color32::from_rgba_premultiplied(v, v, v, v);
        }
    }
    let units = Rect::from_min_max(
        (rect.min.to_vec2() / fine).to_pos2(),
        (rect.max.to_vec2() / fine).to_pos2(),
    );
    let soft_rect = units.expand(SOFT);
    Baked {
        rect: units,
        soft: soft(&alpha, (w, h), units, soft_rect),
        soft_rect,
        body: ColorImage::new([w, h], body),
        mask: ColorImage::new([half.0, half.1], mask),
        outlines,
    }
}

/// How much of each pixel lies inside, from 0 to 255.
fn coverage(outlines: &[Vec<Pos2>], from: Pos2, fine: f32, (w, h): (usize, usize)) -> Vec<u8> {
    let mut b = tiny_skia::PathBuilder::new();
    for c in outlines {
        for (i, p) in c.iter().enumerate() {
            let (x, y) = (p.x * fine - from.x, p.y * fine - from.y);
            if i == 0 {
                b.move_to(x, y)
            } else {
                b.line_to(x, y)
            }
        }
        b.close();
    }
    let (Some(path), Some(mut m)) = (b.finish(), tiny_skia::Mask::new(w as u32, h as u32)) else {
        return vec![0; w * h];
    };
    m.fill_path(
        &path,
        tiny_skia::FillRule::Winding,
        true,
        tiny_skia::Transform::identity(),
    );
    m.data().to_vec()
}

/// The sides of the outlines, sorted by where they can be the nearest.
struct Near {
    sides: Vec<(Pos2, Pos2)>,
    cells: Vec<Vec<u32>>,
    wide: usize,
}
const CELL: usize = 16;

impl Near {
    fn new(outlines: &[Vec<Pos2>], from: Pos2, fine: f32, (w, h): (usize, usize)) -> Self {
        let sides: Vec<(Pos2, Pos2)> = outlines
            .iter()
            .flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()])))
            .collect();
        let (wide, high) = (w.div_ceil(CELL), h.div_ceil(CELL));
        let reach = CELL as f32 / fine * std::f32::consts::SQRT_2;
        let mut far = vec![0.0; sides.len()];
        let cells = (0..wide * high)
            .map(|i| {
                let c = (from.to_vec2()
                    + vec2((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5) * CELL as f32)
                    / fine;
                let mut least = f32::MAX;
                for (k, s) in sides.iter().enumerate() {
                    far[k] = nearest(c.to_pos2(), *s).1;
                    least = least.min(far[k]);
                }
                (0..sides.len() as u32)
                    .filter(|k| far[*k as usize] <= least + reach)
                    .collect()
            })
            .collect();
        Self { sides, cells, wide }
    }
    /// How far the edge is, and the way from it to here.
    fn ask(&self, x: usize, y: usize, at: Pos2) -> (f32, Vec2) {
        let mut best = (Pos2::ZERO, f32::MAX);
        let mut side = (Pos2::ZERO, Pos2::ZERO);
        for k in &self.cells[y / CELL * self.wide + x / CELL] {
            let s = self.sides[*k as usize];
            let n = nearest(at, s);
            if n.1 < best.1 {
                (best, side) = (n, s);
            }
        }
        let away = at - best.0;
        // Right at the edge the way would be anything.
        let way = if best.1 > 0.02 {
            away / best.1
        } else {
            let d = (side.1 - side.0).normalized();
            vec2(-d.y, d.x)
        };
        (best.1, way)
    }
}

fn nearest(p: Pos2, (a, b): (Pos2, Pos2)) -> (Pos2, f32) {
    let d = b - a;
    let q = a + d * ((p - a).dot(d) / d.length_sq().max(1.0e-9)).clamp(0.0, 1.0);
    (q, p.distance(q))
}

/// How light lies on one layer.
struct Look<'a> {
    l: &'a Layer,
    r: Ramp,
    middle: Pos2,
    half: Vec2,
    depth: f32,
    wedges: f32,
}

impl<'a> Look<'a> {
    fn new(l: &'a Layer, bounds: Rect, r: Ramp) -> Self {
        let half = bounds.size() * 0.5;
        let wedges = match l.shape.as_str() {
            "star" | "polygon" if l.points > 2 => l.points as f32 * 2.0,
            "star" => 10.0,
            "hexagon" => 6.0,
            "diamond" | "spark" | "square" => 4.0,
            _ => 8.0,
        };
        Self {
            l,
            r,
            middle: bounds.center(),
            half: half.max(Vec2::splat(0.5)),
            depth: l.depth.max(0.01),
            wedges,
        }
    }

    /// The colour and how solid it is, at a place that lies `d` from the edge.
    fn at(&self, at: Vec2, d: f32, inwards: Vec2, pixel: f32, seed: u32) -> ([f32; 3], f32) {
        let l = self.l;
        let big = self.half.max_elem();
        let q = (at - self.middle.to_vec2()) / big;
        let to_light = vec2(-0.48, -0.877);
        let out = if l.sunk { inwards } else { -inwards };
        let faces = out.dot(to_light);
        let t = (d / self.depth).min(1.0);
        let slope = if l.depth > 0.0 {
            1.0 - smooth(self.depth - pixel, self.depth + pixel, d)
        } else {
            0.0
        };
        // Left and right half of a folded plate.
        let fold = l.fold * 0.2 * (q.x * big / (pixel * 1.2)).clamp(-1.0, 1.0);
        let lean = q.x * 0.5 + q.y;
        let mut solid = 1.0;
        let mut v;
        let mut white = 0.0;
        match l.finish {
            Finish::Metal | Finish::Brushed => {
                // The sky above, a dark horizon and light from the ground.
                let mut face = 0.47 - 0.26 * q.y - 0.05 * q.x + 0.24 * bump(lean + 0.42, 0.13)
                    - 0.13 * bump(lean + 0.1, 0.16)
                    + 0.16 * bump(lean - 0.5, 0.2);
                if l.finish == Finish::Brushed {
                    let (row, grain) = ((at.y * 5.0) as i32 as u32, 9.0);
                    face += 0.1 * (noise(row) - 0.5)
                        + 0.05
                            * (noise(row.wrapping_mul(31) ^ (at.x / grain).floor() as i32 as u32)
                                - 0.5);
                }
                let side = 0.47
                    + 0.43 * faces
                    + 0.1 * (t - 0.5)
                    + 0.07 * (out.angle() * 3.0 + q.y * 2.0).cos();
                v = face + fold + (side - face) * slope;
                // The ridge between both catches the light.
                if l.depth > 0.0 {
                    v += 0.3 * bump(d - self.depth, 0.55 + pixel) * (0.55 + 0.45 * faces).max(0.0);
                }
            }
            Finish::Smooth => {
                let round = (1.0 - t).powf(1.4);
                v = 0.5 - 0.2 * q.y + 0.42 * faces * round + fold;
                white = 0.4 * smooth(0.1, 0.9, faces) * bump(t - 0.42, 0.2);
            }
            Finish::Gem => {
                let a = (at.y - self.middle.y)
                    .atan2((at.x - self.middle.x) * self.half.y / self.half.x)
                    / std::f32::consts::TAU
                    + 0.25;
                let wedge = (a * self.wedges).floor();
                let mid =
                    Vec2::angled(((wedge + 0.5) / self.wedges - 0.25) * std::f32::consts::TAU);
                let deep = d / self.half.min_elem();
                let table = smooth(0.5 - pixel / big, 0.5 + pixel / big, deep);
                // Light goes in above and comes out of the facets below.
                let facet = 0.5 - 0.3 * mid.dot(to_light)
                    + 0.3 * (noise(wedge.rem_euclid(self.wedges) as u32 + 3) - 0.5)
                    + 0.2 * q.y;
                let side = 0.5
                    + 0.42 * faces
                    + 0.12 * (noise((out.angle() * 4.0).round() as i32 as u32) - 0.5);
                let flat = 0.68 - 0.2 * q.y + 0.25 * bump(lean + 0.15, 0.08);
                v = (facet + (side - facet) * slope) * (1.0 - table) + flat * table + fold;
                let edge = bump(d - self.depth, 0.35 + pixel * 0.7)
                    .max(bump(deep - 0.5, 0.012 + pixel / big));
                v += 0.3 * edge;
            }
            Finish::Glass => {
                v = 0.42 - 0.2 * q.y + 0.38 * faces * slope + fold;
                solid = 0.34 + 0.4 * slope * (0.4 + 0.6 * faces.abs());
                // The sky in the upper half.
                let sky = (1.0 - smooth(-0.1 - pixel, -0.1 + pixel, q.y + 0.16 * q.x * q.x))
                    * smooth(self.depth * 0.9, self.depth * 1.4, d);
                white = 0.13 * sky;
                solid += 0.1 * sky;
            }
            Finish::Flat => v = 0.66 + fold,
        }
        let mut c = along(&self.r, v);
        c = mix(c, [1.0; 3], white.clamp(0.0, 1.0));
        if l.edge > 0.0 {
            // Its colour changes around the shape.
            let k = 1.0 - smooth(l.edge - pixel, l.edge + pixel * 0.5, d);
            let round = 0.5 + 0.5 * (-inwards).dot(vec2(0.5, 0.866));
            let line = mix(
                mix(self.r[4], self.r[5], smooth(0.15, 0.85, round)),
                [1.0; 3],
                0.45 * bump(round - 0.97, 0.12),
            );
            let strong = 0.55 + 0.45 * (round * 2.0 - 1.0).abs();
            c = mix(c, line, k * strong);
            solid += (1.0 - solid) * k * 0.75;
        }
        let b = l.bright.unwrap_or(1.0);
        let c = c.map(|v| v * b + (noise(seed) - 0.5) * 0.006);
        (c, solid.min(1.0))
    }
}

/// The shape as a soft spot of light, small because nobody sees more in it.
fn soft(alpha: &[f32], (w, h): (usize, usize), from: Rect, to: Rect) -> ColorImage {
    const FINE: f32 = 0.5;
    let (sw, sh) = (
        (to.width() * FINE).ceil() as usize,
        (to.height() * FINE).ceil() as usize,
    );
    let step = vec2(to.width() / sw as f32, to.height() / sh as f32);
    let mut v: Vec<f32> = vec![0.0; sw * sh];
    let scale = vec2(w as f32 / from.width(), h as f32 / from.height());
    for y in 0..sh {
        for x in 0..sw {
            let a = (pos2(to.left() + x as f32 * step.x, to.top() + y as f32 * step.y) - from.min)
                * scale;
            let b = a + step * scale;
            let (x0, x1) = (a.x.max(0.0) as usize, (b.x.max(0.0) as usize).min(w));
            let (y0, y1) = (a.y.max(0.0) as usize, (b.y.max(0.0) as usize).min(h));
            // A few places in each are enough.
            let (mut sum, mut n) = (0.0, 0);
            let jump = ((x1.saturating_sub(x0)) / 4).max(1);
            for yy in (y0..y1).step_by(jump) {
                for xx in (x0..x1).step_by(jump) {
                    sum += alpha[yy * w + xx];
                    n += 1;
                }
            }
            v[y * sw + x] = if n > 0 { sum / n as f32 } else { 0.0 };
        }
    }
    let r = (SOFT * FINE * 0.3).round() as usize;
    for _ in 0..3 {
        v = blur(&v, sw, sh, r);
        v = blur(&v, sh, sw, r);
    }
    let pixels = v
        .iter()
        .map(|a| {
            let b = (a * 255.0).round() as u8;
            Color32::from_rgba_premultiplied(b, b, b, b)
        })
        .collect();
    ColorImage::new([sw, sh], pixels)
}

/// The mean of each row, turned on its side so that two of them do both ways.
fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut out = vec![0.0; w * h];
    let all = (2 * r + 1) as f32;
    for y in 0..h {
        let row = &v[y * w..][..w];
        let mut sum: f32 = row[..r.min(w)].iter().sum();
        for x in 0..w {
            sum += row.get(x + r).copied().unwrap_or(0.0);
            out[x * h + y] = sum / all;
            if x >= r {
                sum -= row[x - r];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_solid_inside_and_empty_outside() {
        for (finish, _) in Finish::ALL {
            let l = Layer {
                shape: "hexagon".into(),
                finish: *finish,
                w: 60.0,
                h: 60.0,
                hollow: 0.0,
                ..Default::default()
            };
            let b = bake(&l, 1.0);
            let [w, h] = b.body.resolution();
            assert!((60..66).contains(&h) && w < h);
            let middle = b.body.pixels()[h / 2 * w + w / 2];
            assert!(
                b.body.pixels()[0] == Color32::TRANSPARENT && middle.a() > 60,
                "{finish:?}"
            );
            assert!(
                b.body
                    .pixels()
                    .iter()
                    .all(|c| c.r() <= c.a() && c.g() <= c.a() && c.b() <= c.a())
            );
            let [sw, sh] = b.soft.resolution();
            assert!(b.soft.pixels()[sh / 2 * sw + sw / 2].a() > 100 && b.soft.pixels()[0].a() == 0);
        }
        let ring = bake(
            &Layer {
                shape: "circle".into(),
                w: 60.0,
                h: 60.0,
                hollow: 8.0,
                ..Default::default()
            },
            1.0,
        );
        let [w, h] = ring.body.resolution();
        assert!(
            ring.body.pixels()[h / 2 * w + w / 2].a() == 0
                && ring.body.pixels()[h / 2 * w + 5].a() == 255
        );
    }
}

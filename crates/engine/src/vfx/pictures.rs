//! The small pictures of particles, painted in code. They are made once, when the first effect is needed.
//!
//! Red and green say which way the surface looks there, blue how hot it is, and alpha how much of it there is.

use super::{Chosen, Picture};
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Pixels along each side.
pub const SIDE: usize = 256;
/// So many of them in all.
pub const COUNT: usize = 26;

/// How many different ones there are of a kind.
fn kinds(p: Picture) -> usize {
    match p {
        Picture::Smoke | Picture::Flame => 4,
        Picture::Shard => 3,
        Picture::Leaf | Picture::Flake => 2,
        _ => 1,
    }
}

/// The number of the first picture of a kind, and how many follow.
pub fn place(p: Picture) -> (usize, usize) {
    let before = Picture::ALL[..p.now()].iter().map(|p| kinds(*p)).sum();
    (before, kinds(p))
}

static ALL: OnceLock<Vec<Vec<u8>>> = OnceLock::new();

/// The same, or nothing as long as they aren't made.
pub fn made() -> Option<&'static [Vec<u8>]> {
    ALL.get().map(|a| &**a)
}

/// All pictures, one after the other. The first call takes a moment.
pub fn all() -> &'static [Vec<u8>] {
    ALL.get_or_init(|| {
        let each: Vec<(Picture, usize)> = Picture::ALL
            .iter()
            .flat_map(|p| (0..kinds(*p)).map(move |i| (*p, i)))
            .collect();
        std::thread::scope(|s| {
            let work: Vec<_> = each
                .chunks(each.len().div_ceil(6))
                .map(|c| {
                    s.spawn(move || {
                        c.iter()
                            .map(|(p, i)| picture(*p, *i, SIDE))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            work.into_iter()
                .flat_map(|w| w.join().unwrap_or_default())
                .collect()
        })
    })
}

/// Make them on another thread, so that nobody waits for them later.
pub fn prepare() {
    let _ = std::thread::Builder::new()
        .name("effect pictures".into())
        .spawn(|| all().len());
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(1_597_334_677)
        ^ (y as u32).wrapping_mul(3_812_015_801)
        ^ seed.wrapping_mul(2_654_435_761);
    n = (n ^ (n >> 15)).wrapping_mul(1_597_334_677);
    n = (n ^ (n >> 13)).wrapping_mul(3_266_489_917);
    ((n ^ (n >> 16)) & 0xff_ffff) as f32 / 16_777_215.0
}
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (s(x - i), s(y - j));
    let (i, j) = (i as i32, j as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(hash(i, j, seed), hash(i + 1, j, seed), u),
        mix(hash(i, j + 1, seed), hash(i + 1, j + 1, seed), u),
        v,
    )
}
fn cloud(mut x: f32, mut y: f32, seed: u32, steps: u32) -> f32 {
    let (mut sum, mut part) = (0.0, 0.5);
    for i in 0..steps {
        sum += part * noise(x, y, seed + i);
        (x, y) = (1.6 * x + 1.2 * y + 3.1, 1.6 * y - 1.2 * x + 1.7);
        part *= 0.5;
    }
    sum / (1.0 - part * 2.0 + 1e-6).max(0.5)
}
fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// A line of this half width, with edges that are soft over about a pixel.
fn line(d: f32, half: f32) -> f32 {
    1.0 - step(half - 0.006, half + 0.010, d.abs())
}

/// Height, heat and how much there is, for a place from -1 to 1. Y goes up.
fn spot(p: Picture, kind: usize, x: f32, y: f32) -> (f32, f32, f32) {
    let r = (x * x + y * y).sqrt();
    let turn = y.atan2(x);
    let seed = kind as u32 * 97 + p.now() as u32 * 1013 + 5;
    match p {
        Picture::Soft => {
            let d = (1.0 - r * r).max(0.0);
            (d, d, d * d * d)
        }
        Picture::Spark => {
            let halo = (1.0 - r).max(0.0).powi(3);
            let core = (-r * r * 60.0).exp();
            (halo, core, (halo * 0.45 + core).min(1.0))
        }
        Picture::Smoke => {
            // Many soft balls that grow into each other, with edges that whirls have frayed.
            let (bx, by) = (
                cloud(x * 2.2 + 9.0, y * 2.2, seed, 4) - 0.5,
                cloud(x * 2.2, y * 2.2 + 17.0, seed + 40, 4) - 0.5,
            );
            let (u, v) = (x + bx * 0.34, y + by * 0.34);
            let (mut thick, mut high) = (0.0f32, 0.0f32);
            for i in 0..26 {
                let h = |n: i32| hash(i, n, seed);
                let (a, out) = (h(1) * TAU, h(2).sqrt() * 0.56);
                let wide = 0.16 + 0.20 * h(3) * (1.15 - out);
                let d2 =
                    ((u - a.cos() * out).powi(2) + (v - a.sin() * out).powi(2)) / (wide * wide);
                thick += (-d2 * 1.1).exp() * 0.55;
                high += ((-d2 * 0.9).exp() * wide * (0.6 + 0.8 * h(4)) * 9.0).exp() - 1.0;
            }
            let fine = cloud(u * 5.0 + 20.0, v * 5.0 + 20.0, seed + 9, 4);
            let high = (1.0 + high).ln() / 4.6 + (fine - 0.5) * 0.22;
            let much = (1.0 - (-(thick - 0.10 + (fine - 0.5) * 0.35).max(0.0) * 1.5).exp())
                * step(1.0, 0.78, r);
            (
                high * 0.62,
                step(0.15, 0.95, high) * (0.75 + 0.25 * fine),
                much,
            )
        }
        Picture::Flame => {
            // Its foot is broad and round, and the tip is torn into tongues.
            let up = (y + 1.0) * 0.5;
            let bend = (cloud(x * 1.3 + 3.0, y * 1.5 + kind as f32 * 7.0, seed, 3) - 0.5)
                * (0.25 + 1.15 * up);
            let fine = (cloud(x * 4.0, y * 2.6 + 30.0, seed + 11, 4) - 0.5) * 0.35 * up;
            let u = x + bend + fine;
            let wide = 0.62 * step(-0.02, 0.24, up) * (1.0 - up).max(0.0).powf(0.72) + 0.02;
            let inside = 1.0 - (u / wide).abs();
            let streaks = cloud(u * 5.0 + 50.0, y * 1.7 - 8.0, seed + 23, 4);
            let body = inside * 1.25 - step(0.35, 1.0, up) * (1.0 - streaks) * 0.9;
            let d = step(0.0, 0.55, body)
                * step(1.0, 0.86, up)
                * step(0.0, 0.10, up)
                * step(0.98, 0.8, x.abs());
            let heat = step(
                0.25,
                1.15,
                body * (1.15 - up * 0.75) + (streaks - 0.5) * 0.35,
            );
            (
                d,
                heat,
                d * (0.35 + 0.65 * heat.max(step(0.1, 0.8, streaks) * 0.7)),
            )
        }
        Picture::Ring => {
            let d = (-((r - 0.80) * 13.0).powi(2)).exp()
                + (1.0 - step(0.0, 0.80, 0.80 - r)) * 0.22 * step(0.84, 0.78, r);
            (d, d, d.min(1.0) * step(1.0, 0.94, r))
        }
        Picture::Star => {
            let wedge = (turn - PI * 0.5).rem_euclid(TAU / 5.0) - TAU / 10.0;
            // The sides of a star with five points.
            let point = (r * wedge.abs().cos(), r * wedge.abs().sin());
            let (a, b) = (
                (0.95 * (PI / 5.0).cos(), 0.95 * (PI / 5.0).sin()),
                (0.42, 0.0),
            );
            let side = (a.0 - b.0, a.1 - b.1);
            let out = (side.1 * (point.0 - b.0) - side.0 * (point.1 - b.1)) / side.0.hypot(side.1);
            let d = step(0.02, -0.03, out);
            (d * (0.6 - out).min(1.0), (-out * 2.4).clamp(0.0, 1.0), d)
        }
        Picture::Flare => {
            let ray =
                |a: f32, b: f32| (1.0 - a.abs()).max(0.0).powi(2) / (1.0 + (b * 42.0).powi(2));
            let (c, s) = (0.707 * (x + y), 0.707 * (y - x));
            let halo = (1.0 - r).max(0.0).powi(4);
            let d = ray(x, y)
                + ray(y, x)
                + (ray(c * 1.7, s * 1.5) + ray(s * 1.7, c * 1.5)) * 0.4
                + halo * 0.5;
            (d, (d * 1.2).min(1.0), d.min(1.0) * step(1.0, 0.8, r))
        }
        Picture::Shard => {
            // Three to five cuts through a plate.
            let mut out = r - 0.93;
            let sides = 3 + kind;
            for i in 0..sides {
                let a = (i as f32 + 0.75 * hash(i as i32, 3, seed)) / sides as f32 * TAU;
                out = out.max(x * a.cos() + y * a.sin() - (0.34 + 0.4 * hash(i as i32, 9, seed)));
            }
            let d = step(0.012, -0.012, out);
            let facet = step(-0.01, 0.01, x * 0.4 + y * 0.9 - 0.06) * 0.6
                + step(-0.01, 0.01, x * 0.95 - y * 0.3 + 0.1) * 0.4;
            (facet * 0.05 - out.max(-0.13), 0.35 + 0.65 * facet, d)
        }
        Picture::Leaf => {
            let bend = x - (y * y - 0.3) * (0.16 - 0.3 * kind as f32);
            let wide = 0.44
                * (1.0 - y * y).max(0.0).powf(0.8)
                * (1.0 - 0.35 * y)
                * if kind == 1 {
                    1.0 + 0.10 * (y * 24.0 + bend.abs() * 9.0).sin()
                } else {
                    1.0
                };
            let blade = step(0.02, -0.02, bend.abs() - wide) * step(0.92, 0.86, y.abs());
            let stalk = line(bend, 0.018) * step(-0.97, -0.9, y) * step(0.0, -0.6, y);
            let veins = (1.0 - ((y - bend.abs() * 0.8) * 11.0).sin().abs()).powi(4) * 0.5
                + line(bend, 0.014);
            (
                blade * (0.3 - bend * bend) - veins * 0.02,
                0.75 - 0.45 * veins.min(1.0) + 0.25 * noise(x * 6.0, y * 6.0, seed),
                blade.max(stalk),
            )
        }
        Picture::Petal => {
            let wide = 0.62 * (1.0 - y * y).max(0.0).sqrt() * (0.72 + 0.28 * y);
            let notch = 0.86 - 0.30 * (1.0 - x.abs() * 3.6).max(0.0);
            let d = step(0.02, -0.03, x.abs() - wide) * step(0.02, -0.03, y - notch);
            (
                d * (0.4 - x * x * 0.6),
                0.62 + 0.38 * step(-0.9, 0.6, y)
                    - 0.12 * ((x * 26.0 / (1.3 + y)).sin() * 0.5 + 0.5),
                d,
            )
        }
        Picture::Rune => {
            let r = r * 1.07;
            let mut d = line(r - 0.95, 0.012)
                .max(line(r - 0.88, 0.006))
                .max(line(r - 0.66, 0.008))
                .max(line(r - 0.28, 0.008))
                .max(line(r - 0.24, 0.004));
            // Two triangles, one on its head.
            for flip in [0.0, PI] {
                let w = (turn - PI * 0.5 + flip).rem_euclid(TAU / 3.0) - TAU / 6.0;
                d = d.max(line(r * w.cos() - 0.33, 0.008));
            }
            d = d.max(line((r - 0.10).abs() - 0.0, 0.006));
            // Signs in the band between the circles: a few strokes in a small field each.
            let many = 24.0;
            let cell = (turn / TAU * many).floor();
            let u = ((turn / TAU * many).rem_euclid(1.0) - 0.5) * TAU / many * 0.77;
            let v = r - 0.77;
            let c = cell as i32;
            let mut sign: f32 = 0.0;
            let inside = step(0.080, 0.070, v.abs()) * step(0.070, 0.060, u.abs());
            for k in 0..4 {
                let h = |n: i32| hash(c * 13 + k, n, seed);
                let s = match (h(1) * 4.0) as u32 {
                    0 => line(u - (h(2) - 0.5) * 0.10, 0.006),
                    1 => line(v - (h(2) - 0.5) * 0.11, 0.006),
                    2 => line((u + v) * 0.707 - (h(2) - 0.5) * 0.05, 0.006),
                    _ => line((u * u + v * v).sqrt() - 0.02 - 0.03 * h(2), 0.006),
                };
                sign = sign.max(s);
            }
            d = d.max(sign * inside * 0.9);
            // Small beads where the triangles touch the circle.
            let bead = (turn - PI / 6.0).rem_euclid(TAU / 6.0) - TAU / 12.0;
            let q = ((r * bead.cos() - 0.66).powi(2) + (r * bead.sin()).powi(2)).sqrt();
            d = d.max(step(0.045, 0.030, q));
            let halo =
                (-((r - 0.78) * 5.0).powi(2)).exp() * 0.10 + (1.0 - r).max(0.0).powi(2) * 0.10;
            (d, d, (d + halo).min(1.0) * step(1.0, 0.98, r))
        }
        Picture::Crescent => {
            // Broad in the middle of the swing, with thin ends and a bright outer edge.
            let along = (turn - PI * 0.5 + PI).rem_euclid(TAU) - PI;
            let part = (along / 1.75).abs();
            let wide = 0.44 * (1.0 - part * part).max(0.0).powf(1.2);
            let from_edge = 0.93 - r;
            let t = from_edge / wide.max(1e-3);
            let inside =
                step(-0.03, 0.05, t) * (1.0 - t.clamp(0.0, 1.0)).powf(1.6) * step(1.0, 0.9, part);
            let lines = 0.72 + 0.28 * noise(r * 38.0, along * 1.3, seed);
            (inside, (1.0 - t * 2.4).clamp(0.0, 1.0), inside * lines)
        }
        Picture::Bubble => {
            let rim = step(0.55, 0.90, r).powi(2) * step(0.95, 0.91, r);
            let window = step(
                0.17,
                0.08,
                ((x + 0.40).powi(2) * 1.6 + (y - 0.42).powi(2)).sqrt(),
            ) + step(0.08, 0.03, ((x - 0.36).powi(2) + (y + 0.46).powi(2)).sqrt())
                * 0.6;
            let d = (rim * 0.8 + window + 0.05 * step(0.95, 0.91, r)).min(1.0);
            (
                (1.0 - r * r).max(0.0).sqrt(),
                0.4 + 0.6 * window.min(1.0),
                d,
            )
        }
        Picture::Flake => {
            let w = (turn + PI / 6.0).rem_euclid(PI / 3.0) - PI / 6.0;
            let (u, v) = (r * w.cos(), (r * w.sin()).abs());
            let mut d = line(v, 0.030) * step(0.94, 0.9, u);
            for (at, long) in if kind == 0 {
                [(0.36, 0.26), (0.62, 0.20)]
            } else {
                [(0.28, 0.16), (0.54, 0.32)]
            } {
                // Side arms that point outwards.
                let t = u - at - v * 0.577;
                d = d.max(line(t, 0.030) * step(long, long - 0.03, v));
            }
            d = d.max(line(u - 0.20, 0.022));
            (d, 1.0, d)
        }
        Picture::Drop => {
            let wide = 0.50
                * ((1.0 - y) * 0.5).max(0.0).powf(0.75)
                * (1.0 - ((-y - 0.25).max(0.0) / 0.75).powi(2))
                    .max(0.0)
                    .sqrt()
                * 1.25;
            let t = x.abs() / wide.max(1e-3);
            let d = step(1.05, 0.92, t) * step(0.99, 0.9, y.abs());
            let shine = step(0.13, 0.04, ((x + 0.15).powi(2) + (y + 0.35).powi(2)).sqrt());
            (
                (1.0 - t * t).max(0.0).sqrt() * wide,
                (0.35 + 0.35 * step(0.5, 1.0, t) + shine).min(1.0),
                d * (0.55 + 0.45 * step(0.4, 1.0, t).max(shine)),
            )
        }
        Picture::Heart => {
            let (u, v) = (x.abs() * 1.18, y * 1.12 + 0.12);
            let out = (u * u + (v - 0.78 * u.powf(0.62)).powi(2)).sqrt() - 0.74;
            let d = step(0.02, -0.03, out);
            (
                d * (-out).clamp(0.0, 0.4),
                0.7 + 0.3 * step(0.0, 0.5, -out),
                d,
            )
        }
    }
}

/// For each pixel how steep it is, its heat, and the root of how much there is.
pub fn picture(p: Picture, kind: usize, side: usize) -> Vec<u8> {
    let at = |i: isize| (i as f32 + 0.5) / side as f32 * 2.0 - 1.0;
    // One more on each side, to see how steep it is.
    let wide = side + 2;
    let all: Vec<(f32, f32, f32)> = (0..wide * wide)
        .map(|i| {
            spot(
                p,
                kind,
                at((i % wide) as isize - 1),
                -at((i / wide) as isize - 1),
            )
        })
        .collect();
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 1..=side {
        for x in 1..=side {
            let i = y * wide + x;
            let steep = side as f32 * 0.25 * 0.9;
            let (dx, dy) = (
                (all[i - 1].0 - all[i + 1].0) * steep,
                (all[i + wide].0 - all[i - wide].0) * steep,
            );
            let len = (dx * dx + dy * dy + 1.0).sqrt();
            // Nothing may touch the edge, or it would show as a line.
            let border = x == 1 || y == 1 || x == side || y == side;
            let (_, heat, much) = all[i];
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            out.extend([
                byte(dx / len * 0.5 + 0.5),
                byte(dy / len * 0.5 + 0.5),
                byte(heat),
                if border {
                    0
                } else {
                    byte(much.max(0.0).sqrt())
                },
            ]);
        }
    }
    out
}

/// Half the width and height.
pub fn half(rgba: &[u8], side: usize) -> Vec<u8> {
    let n = side / 2;
    (0..n * n * 4)
        .map(|i| {
            let (x, y, c) = (i / 4 % n * 2, i / 4 / n * 2, i % 4);
            let at = |x: usize, y: usize| rgba[(y * side + x) * 4 + c] as u32;
            let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            if c == 3 {
                (four.iter().map(|a| a * a).sum::<u32>() as f32 / 4.0)
                    .sqrt()
                    .round() as u8
            } else {
                ((four.iter().sum::<u32>() + 2) / 4) as u8
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_shows_something_and_ends_before_its_edge() {
        assert_eq!(Picture::ALL.iter().map(|p| kinds(*p)).sum::<usize>(), COUNT);
        for p in Picture::ALL {
            for k in 0..kinds(*p) {
                let n = 64;
                let i = picture(*p, k, n);
                let much = i.chunks(4).filter(|c| c[3] > 100).count() as f32 / (n * n) as f32;
                assert!((0.02..0.85).contains(&much), "{p:?} {k} fills {much}");
                let edge: u32 = (0..n)
                    .map(|a| i[(n + a) * 4 + 3].max(i[(a * n + 1) * 4 + 3]) as u32)
                    .map(|a| a * a / 255)
                    .sum();
                assert!(edge < 200, "{p:?} {k} is cut off: {edge}");
            }
        }
        if let Ok(folder) = std::env::var("LOOK") {
            let (n, across) = (SIDE, 7);
            let mut sheet =
                image::RgbaImage::new((n * across) as u32, (n * COUNT.div_ceil(across)) as u32);
            for (i, p) in all().iter().enumerate() {
                for (k, c) in p.chunks(4).enumerate() {
                    let v = (c[3] as u32 * c[3] as u32 / 255 * (90 + c[2] as u32 * 165 / 255) / 255)
                        as u8;
                    sheet.put_pixel(
                        (i % across * n + k % n) as u32,
                        (i / across * n + k / n) as u32,
                        image::Rgba([v, v, v, 255]),
                    );
                }
            }
            sheet.save(format!("{folder}/pictures.png")).unwrap();
        }
    }
}

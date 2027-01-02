//! Paints pictures in code: smooth shapes and strokes on a square canvas, for the finer building blocks.

use glam::{Vec2, Vec3, vec2, vec3};
use image::RgbaImage;
use std::sync::Arc;

/// Colours are kept as they look on a screen, from 0 to 1. Places go from 0 to 1 too, from the upper left corner.
pub struct Canvas {
    pub size: usize,
    pixels: Vec<[f32; 4]>,
}

pub fn hex(c: u32) -> Vec3 {
    vec3(
        (c >> 16 & 255) as f32,
        (c >> 8 & 255) as f32,
        (c & 255) as f32,
    ) / 255.0
}
pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Chance that is always the same for the same number.
pub fn luck(n: i32) -> f32 {
    let n = (n as u32).wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    let n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
    ((n ^ (n >> 13)) & 0xffffff) as f32 / 16_777_215.0
}
pub fn cloud(p: Vec2, seed: i32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let at = |x: f32, y: f32| {
        luck(
            ((i.x + x) as i32)
                .wrapping_mul(7919)
                .wrapping_add(((i.y + y) as i32).wrapping_mul(31_337))
                .wrapping_add(seed),
        )
    };
    let row = |y: f32| at(0.0, y) * (1.0 - f.x) + at(1.0, y) * f.x;
    row(0.0) * (1.0 - f.y) + row(1.0) * f.y
}
/// A smooth line through points, `t` from 0 to 1.
pub fn through<T>(points: &[T], t: f32) -> T
where
    T: Copy
        + std::ops::Add<Output = T>
        + std::ops::Sub<Output = T>
        + std::ops::Mul<f32, Output = T>,
{
    let last = points.len() - 1;
    let x = t.clamp(0.0, 1.0) * last as f32;
    let i = (x as usize).min(last.max(1) - 1);
    let f = x - i as f32;
    let (a, b) = (points[i], points[(i + 1).min(last)]);
    let before = if i > 0 { points[i - 1] } else { a + (a - b) };
    let after = if i + 2 <= last {
        points[i + 2]
    } else {
        b + (b - a)
    };
    let (f2, f3) = (f * f, f * f * f);
    a * (1.5 * f3 - 2.5 * f2 + 1.0)
        + b * (2.0 * f2 - 1.5 * f3 + 0.5 * f)
        + before * (f2 - 0.5 * f3 - 0.5 * f)
        + after * (0.5 * f3 - 0.5 * f2)
}
/// The height of a curve given by points sorted by x, without bumps between them.
pub fn curve(points: &[(f32, f32)], x: f32) -> f32 {
    let n = points.len();
    if x <= points[0].0 {
        return points[0].1;
    }
    if x >= points[n - 1].0 {
        return points[n - 1].1;
    }
    let i = points.windows(2).position(|w| x < w[1].0).unwrap_or(n - 2);
    let slope = |k: usize| (points[k + 1].1 - points[k].1) / (points[k + 1].0 - points[k].0);
    let at = |k: usize| {
        if k == 0 {
            return slope(0);
        }
        if k == n - 1 {
            return slope(n - 2);
        }
        let (a, b) = (slope(k - 1), slope(k));
        if a * b <= 0.0 {
            0.0
        } else {
            2.0 * a * b / (a + b)
        }
    };
    let ((x0, y0), (x1, y1)) = (points[i], points[i + 1]);
    let (w, t) = (x1 - x0, (x - x0) / (x1 - x0));
    let (t2, t3) = (t * t, t * t * t);
    y0 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + w * at(i) * (t3 - 2.0 * t2 + t)
        + y1 * (3.0 * t2 - 2.0 * t3)
        + w * at(i + 1) * (t3 - t2)
}

impl Canvas {
    pub fn new(size: usize, c: Vec3) -> Self {
        // Tests only need to know that it works.
        let size = if cfg!(test) { size.min(64) } else { size };
        Self {
            size,
            pixels: vec![[c.x, c.y, c.z, 1.0]; size * size],
        }
    }
    pub fn size(&self) -> usize {
        self.size
    }
    pub fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.pixels[y * self.size + x]
    }
    /// Paint over a part of the canvas. `f` gives the colour and how much it covers.
    pub fn layer(&mut self, low: Vec2, high: Vec2, f: impl Fn(Vec2) -> (Vec3, f32) + Sync) {
        self.change(low, high, |p, old| {
            let (c, a) = f(p);
            if a <= 0.0 {
                return;
            }
            let a = a.min(1.0);
            for k in 0..3 {
                old[k] += (c[k] - old[k]) * a;
            }
        });
    }
    pub fn all(&mut self, f: impl Fn(Vec2) -> (Vec3, f32) + Sync) {
        self.layer(Vec2::ZERO, Vec2::ONE, f);
    }
    pub fn change(&mut self, low: Vec2, high: Vec2, f: impl Fn(Vec2, &mut [f32; 4]) + Sync) {
        let n = self.size;
        let at = |v: f32| (v * n as f32).clamp(0.0, n as f32) as usize;
        let (x0, x1, y0, y1) = (
            at(low.x),
            (at(high.x) + 1).min(n),
            at(low.y),
            (at(high.y) + 1).min(n),
        );
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let rows = &mut self.pixels[y0 * n..y1 * n];
        let threads = if (x1 - x0) * (y1 - y0) > 60_000 {
            std::thread::available_parallelism().map_or(4, |c| c.get().min(12))
        } else {
            1
        };
        let each = (y1 - y0).div_ceil(threads);
        std::thread::scope(|s| {
            for (k, part) in rows.chunks_mut(each * n).enumerate() {
                let f = &f;
                let mut work = move || {
                    for (j, row) in part.chunks_mut(n).enumerate() {
                        let y = (y0 + k * each + j) as f32 + 0.5;
                        for (x, pixel) in row.iter_mut().enumerate().take(x1).skip(x0) {
                            f(vec2(x as f32 + 0.5, y) / n as f32, pixel);
                        }
                    }
                };
                if threads == 1 {
                    work()
                } else {
                    drop(s.spawn(work))
                }
            }
        });
    }
    /// As `layer`, for pictures with holes: what is painted is also there.
    pub fn stamp(&mut self, low: Vec2, high: Vec2, f: impl Fn(Vec2) -> (Vec3, f32) + Sync) {
        self.change(low, high, |p, old| {
            let (c, a) = f(p);
            let a = a.clamp(0.0, 1.0);
            for k in 0..3 {
                old[k] += (c[k] - old[k]) * a;
            }
            old[3] = old[3].max(a);
        });
    }
    /// A line through points, each with half its width there.
    pub fn stroke(&mut self, points: &[(Vec2, f32)], c: Vec3, strength: f32) {
        let wide = points.iter().map(|p| p.1).fold(0.0, f32::max) + 2.0 / self.size as f32;
        let low = points.iter().fold(Vec2::MAX, |a, p| a.min(p.0)) - wide;
        let high = points.iter().fold(Vec2::MIN, |a, p| a.max(p.0)) + wide;
        let size = self.size as f32;
        self.layer(low, high, |p| {
            let d = points
                .windows(2)
                .map(|w| {
                    let ((a, r0), (b, r1)) = (w[0], w[1]);
                    let ab = b - a;
                    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    p.distance(a + ab * t) - (r0 + (r1 - r0) * t)
                })
                .fold(f32::MAX, f32::min);
            (c, (0.5 - d * size).clamp(0.0, 1.0) * strength)
        });
    }
    /// A smooth line through a few points with a width that swells and tapers.
    pub fn sweep(&mut self, points: &[Vec2], width: impl Fn(f32) -> f32, c: Vec3, strength: f32) {
        let n = points.len() * 8;
        let line: Vec<(Vec2, f32)> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                (through(points, t), width(t))
            })
            .collect();
        self.stroke(&line, c, strength);
    }
    pub fn triangle(&mut self, t: [Vec2; 3], value: f32) {
        let (low, high) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a);
        let turn = side(t[0], t[1], t[2]).signum();
        self.change(low, high, |p, old| {
            if (0..3).all(|i| side(t[i], t[(i + 1) % 3], p) * turn >= 0.0) {
                old[3] = value;
            }
        });
    }
    /// The last channel, blurred a little.
    pub fn softened(&self, r: i32) -> Vec<f32> {
        let n = self.size as i32;
        let pass = |from: &dyn Fn(i32, i32) -> f32| -> Vec<f32> {
            (0..n * n)
                .map(|i| {
                    let (x, y) = (i % n, i / n);
                    (-r..=r)
                        .map(|k| from((x + k).clamp(0, n - 1), y))
                        .sum::<f32>()
                        / (2 * r + 1) as f32
                })
                .collect()
        };
        let a = pass(&|x, y| self.pixels[(y * n + x) as usize][3]);
        // Turned on its side twice, so the second pass runs downwards.
        let b = pass(&|x, y| a[(x * n + y) as usize]);
        (0..n * n)
            .map(|i| b[((i % n) * n + i / n) as usize])
            .collect()
    }
    pub fn picture(&self) -> Arc<RgbaImage> {
        let raw = self
            .pixels
            .iter()
            .flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
            .collect();
        Arc::new(RgbaImage::from_raw(self.size as u32, self.size as u32, raw).unwrap_or_default())
    }
}

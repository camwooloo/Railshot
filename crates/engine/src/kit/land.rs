//! Mountains, cliffs and boulders: shapes worn down by water, with a picture of their own painted from that shape.

use super::brush::{Canvas, cloud, hex, luck, smooth};
use super::plants::{mix, once};
use super::*;
use crate::surface::{Info, Surface};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

pub const BLOCKS: &[Block] = &[
    Block {
        name: "mountain",
        theme: "nature",
        about: "Far mountain with worn ridges, gullies and layers of rock, 70 m wide. Variants are grey with snow, red rock, dark with ash, green up to the top, and snow all over. Make it larger with scale",
        make: mountain,
    },
    Block {
        name: "cliff",
        theme: "nature",
        about: "Rock face with ledges, cracks and layers, 8 m wide and 6 m high. Variants are grey, red, dark and mossy. Put them side by side",
        make: cliff,
    },
    Block {
        name: "rock",
        theme: "nature",
        about: "Boulder with broken faces and small stones around it, about 1.5 m. Variants are grey, brown, dark and pale",
        make: rock,
    },
];

/// Heights on a square grid, from 0 to about 1, and how much water ran over each place.
struct Field {
    n: usize,
    high: Vec<f32>,
    water: Vec<f32>,
}

impl Field {
    fn new(n: usize, f: impl Fn(Vec2) -> f32) -> Self {
        let high = (0..n * n)
            .map(|i| f(vec2((i % n) as f32, (i / n) as f32) / (n - 1) as f32))
            .collect();
        Self {
            n,
            high,
            water: vec![0.0; n * n],
        }
    }
    fn look(&self, of: &[f32], p: Vec2) -> f32 {
        let q = (p.clamp(Vec2::ZERO, Vec2::ONE) * (self.n - 1) as f32)
            .min(Vec2::splat(self.n as f32 - 1.001));
        let (x, y) = (q.x as usize, q.y as usize);
        let f = q - q.floor();
        let i = y * self.n + x;
        (of[i] * (1.0 - f.x) + of[i + 1] * f.x) * (1.0 - f.y)
            + (of[i + self.n] * (1.0 - f.x) + of[i + self.n + 1] * f.x) * f.y
    }
    fn at(&self, p: Vec2) -> f32 {
        self.look(&self.high, p)
    }
    fn wet(&self, p: Vec2) -> f32 {
        self.look(&self.water, p)
    }

    /// Drops of rain run downhill, take rock along where they are fast and leave it where they are slow.
    fn rain(&mut self, drops: usize, seed: i32) {
        let n = self.n;
        let around: Vec<(i32, i32, f32)> = (-3..=3i32)
            .flat_map(|y| {
                (-3..=3i32).map(move |x| (x, y, (3.0 - ((x * x + y * y) as f32).sqrt()).max(0.0)))
            })
            .filter(|a| a.2 > 0.0)
            .collect();
        let sum: f32 = around.iter().map(|a| a.2).sum();
        for k in 0..drops as i32 {
            let mut p = vec2(luck(k * 2 + seed), luck(k * 2 + 1 + seed * 7)) * (n - 3) as f32 + 1.0;
            let (mut way, mut speed, mut water, mut load) = (Vec2::ZERO, 1.0f32, 1.0f32, 0.0f32);
            for _ in 0..42 {
                let (x, y) = (p.x as usize, p.y as usize);
                let f = p - p.floor();
                let i = y * n + x;
                let [a, b, c, d] = [
                    self.high[i],
                    self.high[i + 1],
                    self.high[i + n],
                    self.high[i + n + 1],
                ];
                let slope = vec2(
                    (b - a) * (1.0 - f.y) + (d - c) * f.y,
                    (c - a) * (1.0 - f.x) + (d - b) * f.x,
                );
                let here =
                    (a * (1.0 - f.x) + b * f.x) * (1.0 - f.y) + (c * (1.0 - f.x) + d * f.x) * f.y;
                way = (way * 0.08 - slope * 0.92).normalize_or_zero();
                if way == Vec2::ZERO {
                    break;
                }
                p += way;
                if p.x < 3.0 || p.y < 3.0 || p.x >= (n - 4) as f32 || p.y >= (n - 4) as f32 {
                    break;
                }
                self.water[i] += water;
                let fall = self.at(p / (n - 1) as f32) - here;
                let most = (-fall).max(0.0006) * speed * water * 5.0;
                if load > most || fall > 0.0 {
                    let left = if fall > 0.0 {
                        load.min(fall)
                    } else {
                        (load - most) * 0.3
                    };
                    load -= left;
                    for (j, w) in [
                        (i, (1.0 - f.x) * (1.0 - f.y)),
                        (i + 1, f.x * (1.0 - f.y)),
                        (i + n, (1.0 - f.x) * f.y),
                        (i + n + 1, f.x * f.y),
                    ] {
                        self.high[j] += left * w;
                    }
                } else {
                    let taken = ((most - load) * 0.3).min(-fall);
                    for (dx, dy, w) in &around {
                        let (x, y) = (x as i32 + dx, y as i32 + dy);
                        if x >= 0 && y >= 0 && x < n as i32 && y < n as i32 {
                            self.high[y as usize * n + x as usize] -= taken * w / sum;
                        }
                    }
                    load += taken;
                }
                speed = (speed * speed - fall * 4.0).max(0.0).sqrt();
                water *= 0.985;
            }
        }
        let most = self.water.iter().copied().fold(0.0, f32::max).max(1.0);
        for w in &mut self.water {
            *w = (*w / most * 30.0).min(1.0).sqrt();
        }
    }
}

/// Several blocks share one field, and making one takes a moment.
fn field(key: String, make: impl FnOnce() -> Field) -> Arc<Field> {
    type Shared = Arc<OnceLock<Arc<Field>>>;
    static ALL: Mutex<BTreeMap<String, Shared>> = Mutex::new(BTreeMap::new());
    let one = ALL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_default()
        .clone();
    one.get_or_init(|| Arc::new(make())).clone()
}

/// Ridges on top of ridges: sharp crests and round valleys.
fn ridges(p: Vec2, seed: i32, layers: usize) -> f32 {
    let (mut sum, mut size, mut k, mut before) = (0.0, 0.5, 1.0, 1.0);
    for i in 0..layers {
        let r = 1.0 - (cloud(p * k + i as f32 * 17.3, seed + i as i32 * 31) * 2.0 - 1.0).abs();
        let r = r * r * before;
        sum += r * size;
        before = (r * 1.6).min(1.0);
        size *= 0.5;
        k *= 2.07;
    }
    sum
}

/// A bent sheet with its own picture. `at` gives the place for `u` and `v` from 0 to 1, with `v` down the picture.
fn sheet(
    m: &mut Maker,
    surface: Surface,
    across: usize,
    down: usize,
    at: impl Fn(Vec2) -> Option<Vec3>,
) {
    let number = m.sheet(surface);
    let step = vec2(1.0 / across as f32, 1.0 / down as f32);
    let corner = |i: usize, j: usize| {
        let p = vec2(i as f32, j as f32) * step;
        let here = at(p)?;
        let e = step * 0.75;
        let side = |d: Vec2| at((p + d).clamp(Vec2::ZERO, Vec2::ONE)).unwrap_or(here);
        let n = (side(Vec2::X * e.x) - side(-Vec2::X * e.x))
            .cross(side(-Vec2::Y * e.y) - side(Vec2::Y * e.y));
        Some((here, n.normalize_or(Vec3::Y)))
    };
    let all: Vec<Option<(Vec3, Vec3)>> = (0..(across + 1) * (down + 1))
        .map(|k| corner(k % (across + 1), k / (across + 1)))
        .collect();
    for j in 0..down {
        for i in 0..across {
            let k = j * (across + 1) + i;
            let c = [all[k + across + 1], all[k + across + 2], all[k + 1], all[k]];
            if let [Some(a), Some(b), Some(c), Some(d)] = c {
                let low = vec2(i as f32, j as f32) * step;
                m.card(
                    number,
                    [a.0, b.0, c.0, d.0],
                    [a.1, b.1, c.1, d.1],
                    low,
                    low + step,
                );
            }
        }
    }
}

/// The fine picture of a relief: `high` in units of its own width, `gap` how open a place is to the light.
fn relief(
    size: usize,
    strength: f32,
    rough: f32,
    high: impl Fn(Vec2) -> f32 + Sync,
    gap: impl Fn(Vec2) -> f32 + Sync,
) -> Canvas {
    let mut f = Canvas::new(size, vec3(0.5, 0.5, rough));
    let e = 1.0 / f.size() as f32;
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let x = (high(p - Vec2::X * e) - high(p + Vec2::X * e)) / (2.0 * e);
        let y = (high(p - Vec2::Y * e) - high(p + Vec2::Y * e)) / (2.0 * e);
        let n = vec3(x * strength, -y * strength, 1.0).normalize();
        *o = [0.5 + 0.5 * n.x, 0.5 + 0.5 * n.y, rough, gap(p)];
    });
    f
}

fn finish(about: &str, color: Canvas, fine: Canvas) -> Surface {
    Surface {
        info: Info {
            about: about.into(),
            tile: 1.0,
            normal_strength: 1.0,
            ..Default::default()
        },
        color: Some(color.picture()),
        fine: Some(fine.picture()),
        extra: None,
        living: None,
    }
}

const HALF: f32 = 35.0;

struct Rock {
    dark: u32,
    light: u32,
    stain: u32,
    foot: u32,
    top: u32,
    /// Where the snow or ash of the top begins, as a share of the height. Above 1 there is none.
    from: f32,
}
const ROCKS: [Rock; 5] = [
    Rock {
        dark: 0x4a4c56,
        light: 0x8d8c90,
        stain: 0x6a5f58,
        foot: 0x5c6a3c,
        top: 0xf2f5fb,
        from: 0.50,
    },
    Rock {
        dark: 0x5a3028,
        light: 0xb87a58,
        stain: 0x7c4434,
        foot: 0x9a7a44,
        top: 0xd0a078,
        from: 1.2,
    },
    Rock {
        dark: 0x26242c,
        light: 0x5c5862,
        stain: 0x4a2c2c,
        foot: 0x3c3634,
        top: 0x8a8088,
        from: 0.62,
    },
    Rock {
        dark: 0x4c5048,
        light: 0x8c8c7c,
        stain: 0x5c6448,
        foot: 0x4c7034,
        top: 0x6c8c48,
        from: 0.40,
    },
    Rock {
        dark: 0x585e6c,
        light: 0x9aa0ac,
        stain: 0x70747c,
        foot: 0xdfe6f0,
        top: 0xf6f9ff,
        from: 0.12,
    },
];

fn mountain(m: &mut Maker) {
    let kind = m.variant as usize % 100;
    let key = format!("mountain {kind}");
    let seed = kind as i32 * 1013;
    let made = field(key.clone(), || {
        let n = if cfg!(test) { 48 } else { 384 };
        let turn = luck(seed + 5) * TAU;
        let mut f = Field::new(n, |p| {
            let q = p * 2.0 - 1.0;
            let bent =
                q + vec2(cloud(q * 2.3 + 9.0, seed), cloud(q * 2.3 + 31.0, seed + 1)) * 0.42 - 0.21;
            // Longer one way than the other, with a second, lower top beside the first.
            let l = vec2(
                bent.x * turn.cos() + bent.y * turn.sin(),
                bent.y * turn.cos() - bent.x * turn.sin(),
            ) * vec2(0.86, 1.12);
            let one = (1.0 - l.length()).max(0.0).powf(1.08);
            let two = (0.66 - (l - vec2(0.40, 0.10)).length()).max(0.0).powf(1.05) * 1.05;
            let edge = smooth(1.0, 0.80, q.length());
            one.max(two) * (0.72 + 0.62 * ridges(bent * 1.9 + 5.0, seed + 2, 6)) * edge
                + 0.05 * ridges(bent * 5.0, seed + 4, 4) * edge * smooth(0.0, 0.25, one.max(two))
        });
        f.rain(if cfg!(test) { 200 } else { 90_000 }, seed + 3);
        f
    });
    let top = 33.0 + 9.0 * luck(seed + 8);
    let k = &ROCKS[(kind + ROCKS.len() - 1) % ROCKS.len()];
    let size = if cfg!(test) { 32 } else { 1024 };
    let peak = made.high.iter().copied().fold(0.0, f32::max).max(0.01);
    let picture = once(key, || {
        let e = 1.5 / (made.n - 1) as f32;
        let mut c = Canvas::new(size, hex(k.dark));
        c.all(|p| {
            let h = made.at(p) / peak;
            let (dx, dy) = (
                made.at(p + Vec2::X * e) - made.at(p - Vec2::X * e),
                made.at(p + Vec2::Y * e) - made.at(p - Vec2::Y * e),
            );
            let steep = vec2(dx, dy).length() / (2.0 * e) * top / (2.0 * HALF);
            // Above or below the places around it: crests are pale, gullies dark.
            let w = e * 2.6;
            let mean = (made.at(p + Vec2::X * w)
                + made.at(p - Vec2::X * w)
                + made.at(p + Vec2::Y * w)
                + made.at(p - Vec2::Y * w))
                * 0.25;
            let crest = ((made.at(p) - mean) * 55.0).clamp(-1.0, 1.0);
            let small = cloud(p * 260.0, seed + 11);
            // Layers that lie nearly level and are bent a little.
            let level =
                h * 26.0 + 2.4 * cloud(p * 7.0, seed + 12) + 0.7 * cloud(p * 40.0, seed + 13);
            // Water has drawn lines down the slopes.
            let level = level + 2.0 * made.wet(p);
            let layer = cloud(vec2(level, 0.5), seed + 14) * 0.7
                + 0.3 * cloud(vec2(level * 3.1, 0.5), seed + 15);
            let mut o = mix(
                hex(k.dark),
                hex(k.light),
                smooth(
                    0.18,
                    0.85,
                    layer * 0.75 + 0.22 + crest * 0.30 + (small - 0.5) * 0.22,
                ),
            );
            o = mix(
                o,
                hex(k.stain),
                smooth(0.45, 0.75, cloud(p * vec2(23.0, 19.0), seed + 16)) * 0.55,
            );
            o *= 1.0 - 0.38 * smooth(0.0, -0.9, crest);
            // Rubble and growth gather where it is not steep.
            let wild = (cloud(p * 34.0, seed + 17) - 0.5) * 0.5 + (small - 0.5) * 0.25;
            let green = smooth(1.30, 0.80, steep + wild) * smooth(0.52, 0.18, h + wild * 0.35);
            o = mix(o, hex(k.foot) * (0.78 + 0.40 * small), green * 0.92);
            let snow = smooth(k.from - 0.05, k.from + 0.06, h + wild * 0.30 - crest * 0.07)
                * smooth(2.5, 1.5, steep + wild * 1.2 + crest * 0.35);
            (mix(o, hex(k.top) * (0.95 + 0.05 * small), snow), 1.0)
        });
        let f = relief(
            size,
            1.0,
            0.93,
            |p| {
                // The large shape is in the corners already, so only what is finer goes into the picture.
                let w = 0.012;
                let mean = (made.at(p + Vec2::X * w)
                    + made.at(p - Vec2::X * w)
                    + made.at(p + Vec2::Y * w)
                    + made.at(p - Vec2::Y * w))
                    * 0.25;
                (made.at(p) - mean) * top / (2.0 * HALF) * 1.5
                    + 0.0016 * cloud(p * 170.0, seed + 21)
                    + 0.0009 * cloud(p * 390.0, seed + 22)
            },
            |p| {
                let w = 0.010;
                let mean = (made.at(p + Vec2::X * w)
                    + made.at(p - Vec2::X * w)
                    + made.at(p + Vec2::Y * w)
                    + made.at(p - Vec2::Y * w))
                    * 0.25;
                1.0 - 0.55 * smooth(0.0, 0.020, mean - made.at(p)) - 0.12 * made.wet(p)
            },
        );
        finish("Mountain", c, f)
    });
    sheet(
        m,
        picture,
        if cfg!(test) { 12 } else { 150 },
        if cfg!(test) { 12 } else { 150 },
        |p| {
            let q = p * 2.0 - 1.0;
            (q.length() < 0.99)
                .then(|| vec3(q.x * HALF, made.at(p) * top / peak * 1.0 - 0.6, q.y * HALF))
        },
    );
}

/// Broken rock: flat faces that lean every way and meet in sharp edges. The second number is how near a joint between two of them is.
fn broken(p: Vec2, seed: i32) -> (f32, f32) {
    let home = p.floor();
    let (mut best, mut next) = (f32::MIN, f32::MIN);
    for y in -1..=1 {
        for x in -1..=1 {
            let c = home + vec2(x as f32, y as f32);
            let r = |k: i32| {
                luck(
                    (c.x as i32).wrapping_mul(7919)
                        ^ (c.y as i32).wrapping_mul(104_729)
                        ^ (seed + k * 1013),
                )
            };
            let d = p - c - vec2(0.12 + 0.76 * r(1), 0.12 + 0.76 * r(2));
            // Most faces lean back a little, as rock does where it has broken away.
            let lean = vec2(r(3) - 0.5, r(4) - 0.70) * 0.95;
            let far = (d.x.abs() + d.y.abs() * 0.8).max(d.length());
            let own = 0.30 + 0.60 * r(5) + d.dot(lean) - far * far * 0.42;
            if own > best {
                (next, best) = (best, own)
            } else {
                next = next.max(own)
            }
        }
    }
    (best, smooth(0.075, 0.0, best - next))
}

/// How far a rock face stands out, from 0 to 1, and how deep the joints are. `p.y` runs down.
fn face(p: Vec2, seed: i32) -> (f32, f32) {
    let bent = p + vec2(cloud(p * 7.0, seed), cloud(p * 7.0 + 40.0, seed + 1)) * 0.016;
    let (large, a) = broken(bent * vec2(3.2, 2.3), seed + 2);
    let (middle, b) = broken(bent * vec2(7.0, 8.0) + 7.0, seed + 3);
    let (small, c) = broken(bent * vec2(17.0, 23.0) + 13.0, seed + 4);
    // Where the rock is sound there are only large faces, elsewhere it is shattered.
    let loose = smooth(0.35, 0.65, cloud(p * 3.1, seed + 8));
    // Thin layers that stick out by chance and end somewhere.
    let y = bent.y * 11.0 + 0.9 * cloud(bent * vec2(1.6, 1.0), seed + 5);
    let layer = luck(y.floor() as i32 * 37 + seed)
        * smooth(
            0.45,
            0.60,
            cloud(vec2(bent.x * 4.0, y.floor() * 7.7), seed + 6),
        )
        * smooth(0.0, 0.06, y.fract())
        * smooth(1.0, 0.94, y.fract());
    // Joints open up here and close there.
    let open = 0.25 + 0.75 * smooth(0.35, 0.70, cloud(p * vec2(6.0, 5.0), seed + 9));
    let joint = (a * 0.85 * open)
        .max(b * (0.12 + 0.50 * loose) * open)
        .max(c * 0.30 * loose);
    let high = 0.03
        + 0.56 * large
        + middle * (0.10 + 0.14 * loose)
        + small * 0.055 * loose
        + 0.085 * layer
        + 0.10 * cloud(p * 1.9, seed + 7)
        - joint * 0.060;
    (high.clamp(0.0, 1.2), joint)
}

fn cliff(m: &mut Maker) {
    let kind = m.variant as usize % 100;
    let seed = kind as i32 * 733 + 17;
    let key = format!("cliff {kind}");
    let k = &ROCKS[[0, 1, 2, 3][(kind + 3) % 4]];
    let mossy = kind % 4 == 0;
    let made = field(key.clone(), || {
        Field::new(if cfg!(test) { 48 } else { 1024 }, |p| face(p, seed).0)
    });
    let size = if cfg!(test) { 32 } else { 2048 };
    let mean = |p: Vec2, w: f32| {
        (made.at(p + Vec2::X * w)
            + made.at(p - Vec2::X * w)
            + made.at(p + Vec2::Y * w)
            + made.at(p - Vec2::Y * w))
            * 0.25
    };
    let picture = once(key, || {
        let mut c = Canvas::new(size, hex(k.dark));
        c.all(|p| {
            let crest = ((made.at(p) - mean(p, 0.012)) * 14.0).clamp(-1.0, 1.0);
            let small = cloud(p * 230.0, seed + 31) * 0.6 + cloud(p * 90.0, seed + 32) * 0.4;
            let layer = cloud(
                vec2(p.x * 1.5, p.y * 22.0 + 1.6 * cloud(p * 5.0, seed + 33)),
                seed + 34,
            );
            let joint = face(p, seed).1;
            let mut o = mix(
                hex(k.dark),
                hex(k.light),
                smooth(
                    0.10,
                    0.90,
                    layer * 0.42 + small * 0.26 + 0.24 + crest * 0.42,
                ),
            );
            // Water has left dark streaks below every ledge.
            let streak = smooth(0.52, 0.80, cloud(vec2(p.x * 46.0, p.y * 3.0), seed + 35))
                * smooth(0.30, 0.70, cloud(p * 4.0, seed + 36));
            o = mix(o, hex(k.stain) * 0.8, streak * 0.55);
            o *= (1.0 - 0.45 * smooth(0.0, -0.9, crest)) * (1.0 - 0.48 * joint);
            // What faces up is overgrown.
            let up = smooth(
                0.006,
                0.040,
                made.at(p + Vec2::Y * 0.010) - made.at(p - Vec2::Y * 0.010),
            );
            let moss =
                up * smooth(
                    0.30,
                    0.60,
                    cloud(p * 17.0, seed + 37) + if mossy { 0.35 } else { 0.0 },
                ) + if mossy {
                    smooth(0.58, 0.78, cloud(p * 8.0, seed + 38) * 0.7 + small * 0.3)
                } else {
                    0.0
                };
            (
                mix(o, hex(k.foot) * (0.55 + 0.75 * small), moss.min(1.0) * 0.85),
                1.0,
            )
        });
        let f = relief(
            size,
            1.0,
            0.90,
            |p| {
                (made.at(p) - mean(p, 0.012)) * 0.26
                    + 0.0009 * cloud(p * 120.0, seed + 41)
                    + 0.0007 * cloud(p * 330.0, seed + 42)
                    + 0.0004 * cloud(p * 800.0, seed + 43)
            },
            |p| 1.0 - 0.75 * smooth(0.0, 0.07, mean(p, 0.016) - made.at(p)),
        );
        finish("Cliff", c, f)
    });
    let (across, down) = if cfg!(test) { (12, 10) } else { (150, 114) };
    // It leans back, and its sides and its top run into the ground behind it.
    sheet(m, picture, across, down, |p| {
        let q = p.x * 2.0 - 1.0;
        let back = 1.7 * smooth(0.72, 1.0, q.abs()).powi(2) + 2.4 * smooth(0.12, 0.0, p.y).powi(2);
        // The upper edge goes up and down as on a real slope.
        let tall = 6.6
            * (0.74
                + 0.34 * cloud(vec2(p.x * 3.4, 0.5), seed + 51)
                + 0.10 * cloud(vec2(p.x * 11.0, 0.5), seed + 52));
        Some(vec3(
            q * 4.2,
            tall * (1.0 - p.y) - 0.3 - 0.25 * back,
            made.at(p) * 1.35 - 0.9 - 1.5 * (1.0 - p.y) - back,
        ))
    });
}

/// Large rock in layers, each broken into rounded blocks that stand out by chance, with ledges between them. It narrows step by step.
pub fn mesa(m: &mut Maker) {
    let kind = m.variant as i32;
    let seed = kind * 911 + 5;
    let s = vec3(luck(seed), luck(seed + 1), luck(seed + 2)) * 90.0;
    let high = 22.0 + 8.0 * luck(seed + 3);
    let round = |u: f32| vec3((u * TAU).cos(), 0.0, (u * TAU).sin());
    // How high the rock is above a place on its rim.
    let own = |d: Vec3| high * (0.68 + 0.46 * noise(d * 1.6 + s) + 0.18 * noise(d * 6.0 + s));
    // How far blocks of one size stand out of their layer, in metres.
    let blocks = |u: f32, y: f32, thick: f32, wide: f32, depth: f32, soft: f32, k: i32| {
        let q = y / thick;
        let (i, f) = (q.floor() as i32, q - q.floor());
        let n = (150.0 / wide * (0.75 + 0.5 * luck(i * 31 + seed + k)))
            .round()
            .max(3.0);
        let a = u * n + luck(i * 47 + seed + k) * 9.0;
        let (c, g) = ((a.floor() as i32).rem_euclid(n as i32), a - a.floor());
        let edge = |far: f32, over: f32| (1.0 - far / over).max(0.0).powi(2);
        // Some joints have opened wide, others are hardly there.
        let joint = |c: i32, far: f32| {
            edge(far * 150.0 / n, soft * 1.1)
                * smooth(
                    0.30,
                    0.75,
                    luck(i * 613 + c.rem_euclid(n as i32) * 379 + seed + k),
                )
        };
        luck(i * 7919 + c * 131 + seed + k) * depth
            - soft
                * (joint(c, g)
                    + joint(c + 1, 1.0 - g)
                    + edge((1.0 - f) * thick, soft * 1.2)
                    + 0.8 * edge(f * thick, soft * 0.6))
                .min(1.5)
    };
    let thick = 4.4;
    // Layers dip and swell, and some are twice as thick as others.
    let layers = |d: Vec3, y: f32| {
        y + 3.2 * noise(d * 1.4 + s)
            + 0.7 * noise(d * 7.0 + s)
            + 4.6 * noise(vec3(0.0, y * 0.21, 0.0) + d * 0.7 + s * 2.0)
    };
    let shape = move |p: Vec2| {
        let d = round(p.x);
        let y = (1.0 - p.y) * own(d);
        let u = p.x
            + (noise(d * 2.3 + s) - 0.5) * 0.10
            + (noise(d * 9.0 + Vec3::Y * y * 0.15 + s) - 0.5) * 0.012;
        let bent = layers(d, y);
        // Every layer lies further back than the one below, so its top is a ledge.
        let steps = ((bent / thick).floor() * thick / high).clamp(0.0, 1.2);
        let sound = smooth(0.35, 0.65, noise(d * 5.0 + Vec3::Y * y * 0.12 + s));
        let gully = 1.0 - (noise(d * 4.2 + s + Vec3::Y * y * 0.015) * 2.0 - 1.0).abs();
        24.0 * (0.74 + 0.5 * noise(d * 1.3 + s * 2.0)) * (1.0 - 0.40 * steps.powf(0.85))
            + blocks(u, bent, thick, 13.0, 3.0, 0.85, 100)
            + blocks(u, bent, 1.83, 5.6, 1.1, 0.40, 300) * (1.2 - 0.7 * sound)
            + blocks(u, bent, 0.71, 2.3, 0.42, 0.20, 500) * (1.0 - sound)
            - gully.powi(6) * 3.0
            + 0.5 * noise(d * 30.0 + Vec3::Y * y * 0.9 + s)
            + 6.0 * smooth(0.20, 0.0, 1.0 - p.y)
    };
    let key = format!("mesa {kind}");
    let made = field(key.clone(), || {
        Field::new(if cfg!(test) { 48 } else { 1024 }, shape)
    });
    let at = |p: Vec2| made.at(vec2(p.x - p.x.floor(), p.y));
    let size = if cfg!(test) { 32 } else { 2048 };
    // Widths of the picture in metres, for places that lie as far apart to the side as up and down.
    let (across, up) = (Vec2::X / 150.0, Vec2::Y / high);
    let mean = |p: Vec2, w: f32| {
        (at(p + across * w) + at(p - across * w) + at(p + up * w) + at(p - up * w)) * 0.25
    };
    let picture = once(key, || {
        let mut c = Canvas::new(size, hex(0x74686a));
        c.all(|p| {
            let d = round(p.x);
            let y = (1.0 - p.y) * own(d);
            let over = smooth(0.09, 0.0, p.y);
            let on = d * at(p) * (1.0 - over) + Vec3::Y * y;
            let crest = ((at(p) - mean(p, 0.7)) * 1.8).clamp(-1.0, 1.0) * (1.0 - over);
            let layer = noise(vec3(0.0, layers(d, y) * 0.55, 0.0) + d * 0.8 + s);
            let brush = noise(on * vec3(0.5, 1.7, 0.5) + s) * 0.45
                + noise(on * vec3(1.7, 4.0, 1.7) + s) * 0.30
                + noise(on * vec3(4.4, 8.0, 4.4) + s) * 0.25;
            let mut o = mix(
                hex(0x564b52),
                hex(0x9c8c8a),
                smooth(
                    0.15,
                    0.90,
                    layer * 0.40 + brush * 0.42 + 0.12 + crest * 0.42,
                ),
            );
            o = mix(
                o,
                hex(0x84605a),
                smooth(0.50, 0.75, layer * 0.5 + 0.5 * noise(on * 0.16 + s * 3.0)) * 0.55,
            );
            // Red dust lies on whatever faces the sky.
            let ledge = smooth(0.5, 1.6, at(p + up * 0.35) - at(p - up * 0.35)).max(over);
            o = mix(
                o,
                hex(0xa47a6e) * (0.80 + 0.4 * brush),
                ledge * (0.55 + 0.45 * smooth(0.3, 0.6, noise(on * 0.35 + s))),
            );
            (o * (1.0 - 0.52 * smooth(-0.10, -1.0, crest)), 1.0)
        });
        let mut f = Canvas::new(size, vec3(0.5, 0.5, 0.92));
        f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
            let fine = |p: Vec2| {
                let on = round(p.x) * at(p) + Vec3::Y * (1.0 - p.y) * high;
                (at(p) - mean(p, 0.9)) * smooth(0.0, 0.10, p.y)
                    + 0.10 * noise(on * vec3(2.0, 4.0, 2.0) + s)
            };
            let e = 0.12;
            let slope = vec2(
                fine(p - across * e) - fine(p + across * e),
                fine(p - up * e) - fine(p + up * e),
            ) / (2.0 * e);
            let n = vec3(slope.x, -slope.y, 1.0).normalize();
            *o = [
                0.5 + 0.5 * n.x,
                0.5 + 0.5 * n.y,
                0.92,
                1.0 - 0.7 * smooth(0.0, 1.0, mean(p, 1.1) - at(p)),
            ];
        });
        finish("Layered rock", c, f)
    });
    let sheet = m.sheet(picture);
    let (nu, nv) = if cfg!(test) { (24, 10) } else { (150, 62) };
    // The picture ends where the rock turns over to its flat top.
    let point = |i: i32, j: i32| {
        let p = vec2(i as f32 / nu as f32, (j as f32 / nv as f32).clamp(0.0, 1.0));
        let d = round(p.x);
        let over = smooth(0.09, 0.0, p.y);
        d * at(p) * (1.0 - over)
            + Vec3::Y
                * ((1.0 - p.y) * own(d) * (1.0 - over * over) + high * 0.90 * over * over - 1.5)
    };
    let normal = |i: i32, j: i32| {
        (point(i, j - 1) - point(i, j + 1))
            .cross(point(i + 1, j) - point(i - 1, j))
            .normalize_or(Vec3::Y)
    };
    for j in 0..nv {
        for i in 0..nu {
            let c = [(i + 1, j + 1), (i, j + 1), (i, j), (i + 1, j)];
            let k = |x: i32, y: i32| vec2(x as f32 / nu as f32, y as f32 / nv as f32);
            // Seen from outside, the way around runs to the left.
            m.card(
                sheet,
                c.map(|(x, y)| point(x, y)),
                c.map(|(x, y)| normal(x, y)),
                vec2(k(i + 1, j).x, k(i, j).y),
                vec2(k(i, j).x, k(i, j + 1).y),
            );
        }
    }
}

/// A stone broken along flat faces, whose edges have worn round.
fn boulder(m: &mut Maker, c: Vec3, r: Vec3, detail: usize) {
    let planes: Vec<(Vec3, f32)> = (0..15)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 15.0;
            let (a, s) = (i as f32 * 2.399_963 + m.r(-0.7, 0.7), (1.0 - y * y).sqrt());
            (vec3(a.cos() * s, y, a.sin() * s), m.r(0.72, 1.0))
        })
        .collect();
    let shift = vec3(m.r(0.0, 50.0), m.r(0.0, 50.0), m.r(0.0, 50.0));
    let point = |d: Vec3| {
        // The nearest face, blended with those beside it.
        let sum: f32 = planes
            .iter()
            .map(|(n, far)| {
                let k = d.dot(*n) / far;
                if k > 0.0 { k.powi(22) } else { 0.0 }
            })
            .sum();
        let far = 1.0 / sum.powf(1.0 / 22.0).max(0.4);
        c + d
            * r
            * far
            * (1.0 + (noise(d * 3.0 + shift) - 0.5) * 0.13 + (noise(d * 8.0 + shift) - 0.5) * 0.05)
    };
    for t in ball(detail) {
        let n = t.map(|d| {
            let (u, v) = d.any_orthonormal_pair();
            let e = 0.045;
            (point((d + u * e).normalize()) - point((d - u * e).normalize()))
                .cross(point((d + v * e).normalize()) - point((d - v * e).normalize()))
        });
        m.tri(t.map(point), n);
    }
}

fn rock(m: &mut Maker) {
    let c = m.choose(&[0x86837f, 0x8a7763, 0x5c5a60, 0xb0a48e]);
    for i in 0..7 {
        let big = i == 0;
        let r = if big {
            m.r(0.72, 0.92)
        } else {
            m.r(0.10, 0.34)
        };
        let p = if big {
            Vec3::Y * r * 0.42
        } else {
            polar(m.r(0.75, 1.15), i as f32 * 1.13) + Vec3::Y * r * 0.30
        };
        m.paint(Material::Stone, c);
        m.vary(0.07);
        let size = vec3(m.r(0.95, 1.35), m.r(0.72, 1.0), m.r(0.85, 1.15)) * r;
        let turn = Quat::from_euler(
            glam::EulerRot::YXZ,
            m.r(0.0, TAU),
            m.r(-0.25, 0.25),
            m.r(-0.25, 0.25),
        );
        m.turned(p, turn, |m| {
            boulder(m, Vec3::ZERO, size, if big { 4 } else { 2 })
        });
    }
}

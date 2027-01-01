//! Whole lands out of a few numbers: hills, mountains, valleys, canyons, dunes and plains, worn by rain.

use glam::Vec2;
use serde_json::Value;

/// The names of the shapes, and what each looks like.
pub const SHAPES: [(&str, &str); 7] = [
    ("flat", "Level ground to sculpt by hand"),
    ("plains", "Wide, gentle ground with a few low rises"),
    ("hills", "Round green hills and hollows"),
    ("mountains", "High ridges with snow on top and valleys between them"),
    ("valley", "An open valley in the middle with mountains all around, which also end the world in a natural way"),
    ("canyon", "A high, dry plain with a winding canyon that has steps of rock"),
    ("dunes", "A desert of long, curved dunes"),
];

#[derive(Clone, Debug)]
pub struct Plan {
    pub shape: String,
    /// Metres from the lowest to the highest place, about.
    pub height: f32,
    /// Metres from one rise to the next, about.
    pub width: f32,
    /// How much rain has worn it, from 0 to 1.
    pub erosion: f32,
    pub seed: u32,
}

impl Default for Plan {
    fn default() -> Self {
        Self { shape: "hills".into(), height: 38.0, width: 240.0, erosion: 0.12, seed: 1 }
    }
}

impl Plan {
    /// What suits a shape when nothing else is said.
    pub fn usual(shape: &str) -> Self {
        let (height, width, erosion) = match shape {
            "plains" => (14.0, 260.0, 0.2),
            "mountains" => (190.0, 420.0, 0.7),
            "valley" => (160.0, 340.0, 0.7),
            "canyon" => (70.0, 300.0, 0.4),
            "dunes" => (22.0, 120.0, 0.0),
            _ => (38.0, 240.0, 0.12),
        };
        Self { shape: shape.into(), height, width, erosion, seed: 1 }
    }
    pub fn read(v: &Value) -> Result<Self, String> {
        let shape = v["shape"].as_str().unwrap_or("hills");
        if !SHAPES.iter().any(|s| s.0 == shape) {
            let all: Vec<_> = SHAPES.iter().map(|s| format!("{}: {}", s.0, s.1)).collect();
            return Err(format!("there is no shape '{shape}' for land. There are: {}", all.join("; ")));
        }
        let mut p = Self::usual(shape);
        for (k, to, low, high) in [("height", &mut p.height, 0.0, 2000.0), ("width", &mut p.width, 10.0, 20000.0), ("erosion", &mut p.erosion, 0.0, 1.0)] {
            if let Some(n) = v[k].as_f64() {
                *to = n as f32;
                if !(low..=high).contains(to) {
                    return Err(format!("'{k}' must be from {low} to {high}"));
                }
            }
        }
        p.seed = v["seed"].as_u64().unwrap_or(1) as u32;
        Ok(p)
    }
}

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// Smooth chance from about -1 to 1: a slope at every corner of a grid, and a soft change between them.
fn noise(p: Vec2, seed: u32) -> f32 {
    let c = p.floor();
    let f = p - c;
    let (x, y) = (c.x as i32, c.y as i32);
    let corner = |i: i32, j: i32| {
        let a = hash(x + i, y + j, seed) as f32 * (std::f32::consts::TAU / u32::MAX as f32);
        Vec2::from_angle(a).dot(f - Vec2::new(i as f32, j as f32))
    };
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(corner(0, 0), corner(1, 0), u.x), mix(corner(0, 1), corner(1, 1), u.x), u.y) * 1.5
}

/// Several sizes of bumps on top of each other.
pub fn layered(p: Vec2, seed: u32, times: u32) -> f32 {
    let (mut sum, mut size, mut q) = (0.0, 0.5, p);
    for i in 0..times {
        sum += noise(q, seed.wrapping_add(i * 31)) * size;
        // Turned a little each time, or the grid would show.
        q = Vec2::new(q.x * 1.6 - q.y * 1.2, q.x * 1.2 + q.y * 1.6) + 17.3;
        size *= 0.5;
    }
    sum
}

/// Sharp ridges that branch out, with calm valleys between them, from 0 to 1.
fn ridges(p: Vec2, seed: u32, times: u32) -> f32 {
    let (mut sum, mut size, mut q, mut before, mut most) = (0.0, 0.5, p, 1.0f32, 0.0);
    for i in 0..times {
        let r = 1.0 - (noise(q, seed.wrapping_add(i * 57)) * 1.25).abs().min(1.0);
        let r = r * r * before.min(1.0);
        before = r * 1.6 + 0.15;
        sum += r * size;
        most += size;
        q = Vec2::new(q.x * 1.6 - q.y * 1.2, q.x * 1.2 + q.y * 1.6) + 9.1;
        size *= 0.48;
    }
    sum / most
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    super::smoothstep(low, high, v)
}

/// The height at a place from 0 to 1, before the rain. `half` is half the width of the land.
fn raw(plan: &Plan, at: Vec2, half: f32) -> f32 {
    let (s, p) = (plan.seed, at / plan.width);
    // Bend the whole plan, so that nothing runs straight.
    let bent = p + Vec2::new(layered(p * 1.1 + 5.2, s ^ 91, 3), layered(p * 1.1 + 31.7, s ^ 17, 3)) * 0.55;
    let hills = || {
        let big = layered(p.lerp(bent, 0.4) * 0.9, s, 5) * 0.9 + 0.45;
        big.clamp(0.0, 1.2).powf(1.25)
    };
    let mountains = || {
        let mask = smoothstep(-0.28, 0.35, layered(p * 0.55 + 2.0, s ^ 5, 2));
        let r = ridges(bent * 0.9, s, 7);
        (0.10 + 0.90 * mask) * (r * 1.15) + 0.06 * (layered(bent * 2.0, s ^ 3, 4) + 0.5)
    };
    match plan.shape.as_str() {
        "flat" => 0.0,
        "plains" => (layered(bent * 0.8, s, 4) + 0.5).clamp(0.0, 1.1) * 0.75 + layered(at / 34.0, s ^ 8, 3) * 0.06,
        "mountains" => mountains(),
        "valley" => {
            let round = at.length() / half + layered(p * 0.9, s ^ 77, 3) * 0.22;
            let wall = smoothstep(0.34, 0.86, round);
            hills() * 0.10 * (1.0 - wall) + wall * (0.25 + 0.75 * ridges(bent * 0.9, s, 7)) * 1.05
        }
        "canyon" => {
            let bend = |z: f32| layered(Vec2::new(z / plan.width * 0.8, 3.3), s, 3) * plan.width * 0.9;
            let side = layered(at / (plan.width * 0.16), s ^ 9, 4) * plan.width * 0.10;
            let d = (at.x - bend(at.y)).abs() + side;
            let depth = smoothstep(plan.width * 0.06, plan.width * 0.42, d);
            // Hard and soft rock in turn make steps.
            let steps = 5.0;
            let k = depth * steps;
            let stepped = (k.floor() + smoothstep(0.55, 1.0, k.fract())) / steps;
            (stepped * 0.8 + depth * 0.2) * 0.88 + layered(bent * 1.3, s ^ 21, 4) * 0.10 + 0.04
        }
        "dunes" => {
            let wind = Vec2::from_angle(s as f32 * 1.7);
            let bow = layered(p * 0.6, s, 3) * 1.5;
            let along = (at.dot(wind) / plan.width + bow).rem_euclid(1.0);
            // A long rise with the wind, and a short, steep fall behind it.
            let form = if along < 0.72 { smoothstep(0.0, 0.72, along) } else { 1.0 - smoothstep(0.72, 1.0, along) };
            let tall = (layered(p * 0.5 + 8.0, s ^ 40, 2) + 0.62).clamp(0.12, 1.1);
            form * tall * 0.85 + (layered(p * 0.3, s ^ 2, 2) + 0.4) * 0.3
        }
        _ => hills(),
    }
}

type Made = (Vec<f32>, Vec<[u8; 4]>);

/// Heights and paint for a land of `n` by `n` points.
pub fn make(n: usize, step: f32, plan: &Plan) -> Result<Made, String> {
    let half = n as f32 * step * 0.5;
    // Rain is worked out on a grid of a fixed size, so that large lands don't take minutes. Small things are added after it.
    let coarse = n.min(512);
    let big = n as f32 * step / coarse as f32;
    let mut worn = rows(coarse, |x, z| raw(plan, Vec2::new(x as f32, z as f32) * big - half, half) * plan.height);
    let before = worn.clone();
    if plan.erosion > 0.0 && plan.shape != "flat" {
        rain(&mut worn, (coarse, coarse), big, (plan.erosion * 420_000.0 * (coarse as f32 / 512.0).powi(2)) as usize, plan.seed);
    }
    let hold = match plan.shape.as_str() {
        "canyon" => 2.6,
        "dunes" => 0.8,
        "hills" | "plains" => 0.9,
        _ => 1.5,
    };
    // Hard and soft rock hold differently, or every mountain would be a pyramid.
    let holds = rows(coarse, |x, z| {
        let at = Vec2::new(x as f32, z as f32) * big;
        hold * big * (1.0 + 1.1 * layered(at / 70.0, plan.seed ^ 700, 4)).clamp(0.45, 1.6)
    });
    slide(&mut worn, coarse, &holds);
    let gone: Vec<f32> = worn.iter().zip(&before).map(|(a, b)| a - b).collect();
    let craggy = matches!(plan.shape.as_str(), "mountains" | "valley");
    let steep = rows(if craggy { coarse } else { 0 }, |x, z| {
        let near = |x: usize, z: usize| worn[z.min(coarse - 1) * coarse + x.min(coarse - 1)];
        Vec2::new(near(x + 2, z) - near(x.saturating_sub(2), z), near(x, z + 2) - near(x, z.saturating_sub(2))).length() / (4.0 * big)
    });
    let bumps = match plan.shape.as_str() {
        "flat" => 0.0,
        "dunes" => 0.08,
        "plains" => 0.25,
        _ => 0.5,
    };
    let heights = rows(n, |x, z| {
        let at = Vec2::new(x as f32, z as f32) * step - half;
        let q = Vec2::new(x as f32, z as f32) * step / big;
        let h = raw(plan, at, half) * plan.height + between(&gone, coarse, q) + layered(at / 11.0, plan.seed ^ 300, 3) * bumps;
        let rock = if craggy { smoothstep(0.55, 1.2, between(&steep, coarse, q)) } else { 0.0 };
        // Bare rock is broken into ribs and ledges.
        if rock > 0.0 { h + rock * (ridges(at / 62.0, plan.seed ^ 900, 5) - 0.35) * 11.0 } else { h }
    });
    let paint = rows(n, |x, z| {
        let at = Vec2::new(x as f32, z as f32) * step - half;
        let h = heights[z * n + x] / plan.height.max(1.0);
        let near = |x: usize, z: usize| heights[z.min(n - 1) * n + x.min(n - 1)];
        let slope = Vec2::new(near(x + 1, z) - near(x.saturating_sub(1), z), near(x, z + 1) - near(x, z.saturating_sub(1))).length() / (2.0 * step);
        let patch = layered(at / 38.0, plan.seed ^ 500, 4);
        // Where the rain has left earth or taken much away, nothing grows.
        let bare = between(&gone, coarse, Vec2::new(x as f32, z as f32) * step / big);
        let (mut earth, mut sand, mut snow) = (0.0, 0.0, 0.0);
        match plan.shape.as_str() {
            "flat" => {}
            "dunes" => sand = 1.0,
            "canyon" => {
                sand = 1.0;
                earth = smoothstep(0.05, 0.3, patch + 0.1) * 0.5;
            }
            shape => {
                earth = smoothstep(0.20, 0.34, patch) * 0.8 + smoothstep(0.32, 0.55, slope + patch * 0.25);
                earth += smoothstep(0.5, 2.5, -bare) * 0.6;
                if matches!(shape, "mountains" | "valley") {
                    snow = smoothstep(0.50, 0.60, h + patch * 0.16) * (1.0 - smoothstep(0.75, 1.15, slope));
                }
            }
        }
        let earth = f32::clamp(earth, 0.0, 1.0);
        let left = 1.0 - snow;
        let sand = sand * left * (1.0 - earth);
        [earth * left, 0.0, sand, snow].map(|v| (v * 255.0) as u8)
    });
    Ok((heights, paint))
}

/// Ground that is steeper than it can hold comes down and piles up below. `hold` is the most from each point to the next.
fn slide(h: &mut [f32], n: usize, holds: &[f32]) {
    for round in 0..24 {
        // Every other time from the other end, so that nothing is pushed one way.
        for k in 0..n * n {
            let i = if round % 2 == 0 { k } else { n * n - 1 - k };
            let (x, z, hold) = (i % n, i / n, holds[i]);
            for (j, inside) in [(i + 1, x + 1 < n), (i + n, z + 1 < n)] {
                if inside {
                    let over = h[i] - h[j];
                    if over.abs() > hold {
                        let by = (over - hold * over.signum()) * 0.4;
                        h[i] -= by;
                        h[j] += by;
                    }
                }
            }
        }
    }
}

/// Work out a square of numbers on all cores.
fn rows<T: Send + Clone + Default>(n: usize, f: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let mut all = vec![T::default(); n * n];
    if n == 0 {
        return all;
    }
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(16);
    std::thread::scope(|t| {
        for (i, part) in all.chunks_mut(n * n.div_ceil(cores)).enumerate() {
            let f = &f;
            t.spawn(move || {
                for (k, v) in part.iter_mut().enumerate() {
                    *v = f(k % n, i * n.div_ceil(cores) + k / n);
                }
            });
        }
    });
    all
}

/// A smooth curve through the points of a coarse grid.
fn between(h: &[f32], n: usize, q: Vec2) -> f32 {
    let (c, f) = (q.floor(), q.fract());
    let at = |x: i64, z: i64| h[z.clamp(0, n as i64 - 1) as usize * n + x.clamp(0, n as i64 - 1) as usize];
    let (x, z) = (c.x as i64, c.y as i64);
    let row = |z: i64| super::curve([at(x - 1, z), at(x, z), at(x + 1, z), at(x + 2, z)], f.x);
    super::curve([row(z - 1), row(z), row(z + 1), row(z + 2)], f.y)
}

/// Let drops of rain run down. Each takes earth along where it is quick, and leaves it where it is slow.
pub fn rain(h: &mut [f32], (w, d): (usize, usize), step: f32, drops: usize, seed: u32) {
    if w < 4 || d < 4 {
        return;
    }
    let mut state = (seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut chance = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 40) as f32 / (1u64 << 24) as f32
    };
    // Heights in steps of the grid, so that slopes are the same however fine it is.
    let to = 1.0 / step;
    h.iter_mut().for_each(|v| *v *= to);
    let limit = Vec2::new(w as f32 - 2.01, d as f32 - 2.01);
    for _ in 0..drops {
        let mut p = Vec2::new(chance(), chance()) * limit;
        let (mut way, mut speed, mut water, mut load) = (Vec2::ZERO, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..48 {
            let c = p.floor();
            let (f, i) = (p - c, c.y as usize * w + c.x as usize);
            let near = [h[i], h[i + 1], h[i + w], h[i + w + 1]];
            let slope = Vec2::new((near[1] - near[0]) * (1.0 - f.y) + (near[3] - near[2]) * f.y, (near[2] - near[0]) * (1.0 - f.x) + (near[3] - near[1]) * f.x);
            let here = near[0] * (1.0 - f.x) * (1.0 - f.y) + near[1] * f.x * (1.0 - f.y) + near[2] * (1.0 - f.x) * f.y + near[3] * f.x * f.y;
            way = (way * 0.08 - slope * 0.92).normalize_or_zero();
            if way == Vec2::ZERO {
                break;
            }
            let next = p + way;
            if next.cmplt(Vec2::ZERO).any() || next.cmpge(limit).any() {
                break;
            }
            let n = next.floor();
            let (g, j) = (next - n, n.y as usize * w + n.x as usize);
            let there = h[j] * (1.0 - g.x) * (1.0 - g.y) + h[j + 1] * g.x * (1.0 - g.y) + h[j + w] * (1.0 - g.x) * g.y + h[j + w + 1] * g.x * g.y;
            let fall = there - here;
            let carries = (-fall).max(0.02) * speed * water * 5.0;
            let change = if load > carries || fall > 0.0 {
                // Leave something, but never build a hill.
                let leave = if fall > 0.0 { fall.min(load) } else { (load - carries) * 0.25 };
                load -= leave;
                leave
            } else {
                let take = ((carries - load) * 0.22).min(-fall);
                load += take;
                -take
            };
            let k = change * 0.9;
            h[i] += k * (1.0 - f.x) * (1.0 - f.y);
            h[i + 1] += k * f.x * (1.0 - f.y);
            h[i + w] += k * (1.0 - f.x) * f.y;
            h[i + w + 1] += k * f.x * f.y;
            speed = (speed * speed - fall * 3.0).max(0.0).sqrt().min(4.0);
            water *= 0.975;
            p = next;
        }
    }
    // Earth slides from slopes that are too steep to hold it, which also takes away single spikes.
    for _ in 0..2 {
        for z in 1..d - 1 {
            for x in 1..w - 1 {
                let i = z * w + x;
                let mean = (h[i - 1] + h[i + 1] + h[i - w] + h[i + w]) * 0.25;
                let over = h[i] - mean;
                if over.abs() > 0.25 {
                    h[i] -= (over - 0.25 * over.signum()) * 0.5;
                }
            }
        }
    }
    h.iter_mut().for_each(|v| *v *= step);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_is_about_as_high_as_asked_and_has_no_spikes() {
        for (name, _) in SHAPES {
            let plan = Plan::usual(name);
            let n = 512;
            let (h, paint) = make(n, 2.0, &plan).unwrap();
            assert!(h.iter().all(|v| v.is_finite()) && paint.len() == n * n);
            let (low, high) = h.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            if name != "flat" {
                assert!((plan.height * 0.4..plan.height * 1.6).contains(&(high - low)), "{name}: {low} to {high}");
            }
            let steepest = (0..n * n).filter(|i| i % n > 0).map(|i| (h[i] - h[i - 1]).abs() / 2.0).fold(0.0, f32::max);
            assert!(steepest < 6.0, "{name}: {steepest}");
            let (again, _) = make(n, 2.0, &plan).unwrap();
            assert!(h == again, "{name} is another one each time");
        }
    }

    #[test]
    fn zz_pictures() {
        for (name, _) in SHAPES {
            let plan = Plan::usual(name);
            let n = 1024;
            let t = std::time::Instant::now();
            let (h, paint) = make(n, 1.0, &plan).unwrap();
            let g: Vec<f32> = (0..n * n).filter(|i| i % n > 0).map(|i| (h[i] - h[i - 1]).abs()).collect();
            let (lo, hi) = h.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            println!("{name} {:?} {lo}..{hi} steep {}", t.elapsed(), g.iter().cloned().fold(0.0, f32::max));
            let im = image::RgbaImage::from_fn(n as u32, n as u32, |x, z| {
                let (x, z) = (x as usize, z as usize);
                let p = |x: usize, z: usize| h[z.min(n - 1) * n + x.min(n - 1)];
                let nn = glam::Vec3::new(p(x, z) - p(x + 1, z), 1.0, p(x, z) - p(x, z + 1)).normalize();
                let l = nn.dot(glam::Vec3::new(-0.6, 0.6, -0.5).normalize()).max(0.0);
                let w = paint[z * n + x].map(|v| v as f32 / 255.0);
                let bare = 1.0 - smoothstep(0.72, 0.83, nn.y);
                let mut c = glam::Vec3::new(0.3, 0.45, 0.2) * (1.0 - w.iter().sum::<f32>()) + glam::Vec3::new(0.42, 0.32, 0.22) * w[0] + glam::Vec3::new(0.8, 0.7, 0.5) * w[2] + glam::Vec3::splat(0.95) * w[3];
                c = c.lerp(glam::Vec3::splat(0.47), bare) * (0.25 + l);
                image::Rgba([(c.x * 255.0).min(255.0) as u8, (c.y * 255.0).min(255.0) as u8, (c.z * 255.0).min(255.0) as u8, 255])
            });
            im.save(format!("/tmp/land-{name}.png")).unwrap();
        }
    }
}

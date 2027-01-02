//! The light stored in the air of a map: it says how much light, and of which color, reaches a weapon or a person at each place.
use crate::math::*;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub pos: Vec3,
    pub radius: f32,
    pub color: Vec3,
}

/// The built-in rooms have no stored light: they use what the game gives in the sun of Ascent.
pub const OPEN_AIR: f32 = 1.45;
/// Where the light of a person and of what they hold is taken, above the feet and below the eyes. Measured on the same picture as the
/// light of the air when painting: the light at the height of the eyes is less blue than what the game shows.
pub const ABOVE_FEET: f32 = 40.0;
pub const BELOW_EYES: f32 = 135.0;

#[derive(Clone, Debug)]
pub struct AirLight {
    samples: Vec<Sample>,
    /// How much the map multiplies its indirect light.
    pub scale: Vec3,
    /// The samples that reach each cube of the map, in their order. Those of the widest ones are in no cube, and always count.
    cubes: Cubes,
}

#[derive(Clone, Debug, Default)]
struct Cubes {
    /// cm
    side: f32,
    low: Vec3,
    n: [usize; 3],
    start: Vec<u32>,
    inside: Vec<u32>,
    wide: Vec<u32>,
}

/// From this radius on, a sample is in no cube.
const WIDE: f32 = 1200.0;
const MOST_CUBES: f64 = 2e6;

impl Cubes {
    fn new(samples: &[Sample]) -> Self {
        let mut c = Self::default();
        if samples.is_empty() {
            return c;
        }
        // what is no number is wide too
        let small = |s: &Sample| s.radius <= WIDE;
        let (mut low, mut high) = ([1e9f32; 3], [-1e9f32; 3]);
        let at = |v: Vec3| [v.x, v.y, v.z];
        for s in samples.iter().filter(|s| small(s)) {
            for (k, p) in at(s.pos).into_iter().enumerate() {
                low[k] = low[k].min(p - s.radius);
                high[k] = high[k].max(p + s.radius);
            }
        }
        if low[0] > high[0] {
            (low, high) = ([0.0; 3], [0.0; 3]);
        }
        let size: [f32; 3] = std::array::from_fn(|k| high[k] - low[k]);
        c.side = 400.0;
        while (size.iter())
            .map(|s| f64::from(*s) / f64::from(c.side) + 1.0)
            .product::<f64>()
            > MOST_CUBES
        {
            c.side *= 1.5;
        }
        c.low = vec3(low[0], low[1], low[2]);
        c.n = size.map(|s| (s / c.side) as usize + 1);
        let (n, side) = (c.n, c.side);
        let each = |f: &mut dyn FnMut(usize, u32)| {
            for (i, s) in samples.iter().enumerate().filter(|(_, s)| small(s)) {
                let p = at(s.pos);
                let to = |k: usize, r: f32| (((p[k] + r - low[k]) / side) as usize).min(n[k] - 1);
                for z in to(2, -s.radius)..=to(2, s.radius) {
                    for y in to(1, -s.radius)..=to(1, s.radius) {
                        for x in to(0, -s.radius)..=to(0, s.radius) {
                            f((z * n[1] + y) * n[0] + x, i as u32);
                        }
                    }
                }
            }
        };
        c.wide = (0..samples.len() as u32)
            .filter(|i| !small(&samples[*i as usize]))
            .collect();
        c.start = vec![0; n.iter().product::<usize>() + 1];
        each(&mut |k, _| c.start[k + 1] += 1);
        for k in 1..c.start.len() {
            c.start[k] += c.start[k - 1];
        }
        let mut next = c.start.clone();
        c.inside = vec![0; c.start.last().copied().unwrap_or(0) as usize];
        each(&mut |k, i| {
            c.inside[next[k] as usize] = i;
            next[k] += 1;
        });
        c
    }

    /// Those that reach a place, besides the wide ones.
    fn of(&self, p: Vec3) -> &[u32] {
        let cube = |v: f32, low: f32, n: usize| {
            let k = ((v - low) / self.side).floor();
            // the last ones also hold what is past them
            (k >= 0.0).then(|| (k as usize).min(n - 1))
        };
        let (l, n) = (self.low, self.n);
        let (Some(x), Some(y), Some(z)) = (
            cube(p.x, l.x, n[0]),
            cube(p.y, l.y, n[1]),
            cube(p.z, l.z, n[2]),
        ) else {
            return &[];
        };
        let c = (z * n[1] + y) * n[0] + x;
        &self.inside[self.start[c] as usize..self.start[c + 1] as usize]
    }
}

impl Default for AirLight {
    fn default() -> Self {
        Self::new(Vec::new(), vec3(1.0, 1.0, 1.0))
    }
}

impl AirLight {
    pub fn new(samples: Vec<Sample>, scale: Vec3) -> Self {
        let cubes = Cubes::new(&samples);
        Self {
            samples,
            scale,
            cubes,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// False: there is none, or it is broken.
    pub fn load(&mut self, file: &Path) -> bool {
        const SIZE: usize = 28;
        *self = Self::new(Vec::new(), self.scale);
        let Ok(bytes) = std::fs::read(file) else {
            return false;
        };
        let Some(rest) = bytes.strip_prefix(b"TRL1") else {
            return false;
        };
        let Some((n, rest)) = rest.split_first_chunk::<4>() else {
            return false;
        };
        let n = u32::from_le_bytes(*n) as usize;
        let Some(rest) = (n <= 1_000_000).then(|| rest.get(..n * SIZE)).flatten() else {
            return false;
        };
        let samples = rest
            .as_chunks::<SIZE>()
            .0
            .iter()
            .map(|b| {
                let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                Sample {
                    pos: vec3(f(0), f(4), f(8)),
                    radius: f(12),
                    color: vec3(f(16), f(20), f(24)),
                }
            })
            .collect();
        *self = Self::new(samples, self.scale);
        true
    }

    /// Unreal's average: each point weighs by how close it is inside its own radius, and small radii weigh more.
    pub fn at(&self, p: Vec3) -> Vec3 {
        if self.samples.is_empty() {
            return vec3(OPEN_AIR, OPEN_AIR, OPEN_AIR);
        }
        let (mut sum, mut total) = (Vec3::default(), 0.0);
        for i in self.cubes.wide.iter().chain(self.cubes.of(p)) {
            let s = &self.samples[*i as usize];
            let d = s.pos - p;
            let inverse = 1.0 / (s.radius * s.radius);
            let w = (1.0 - dot(d, d) * inverse) * inverse;
            if w > 0.0 {
                sum = sum + s.color * w;
                total += w;
            }
        }
        let c = if total > 0.0 {
            sum * (1.0 / total)
        } else {
            let mut closest = (f32::MAX, self.samples[0].color);
            for s in &self.samples {
                let d = s.pos - p;
                let dd = dot(d, d);
                if dd < closest.0 {
                    closest = (dd, s.color);
                }
            }
            closest.1
        };
        vec3(c.x * self.scale.x, c.y * self.scale.y, c.z * self.scale.z)
    }
}

pub fn brightness(c: Vec3) -> f32 {
    c.x * 0.3 + c.y * 0.59 + c.z * 0.11
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cubes only leave out what does not reach the place.
    #[test]
    fn the_cubes_change_nothing() {
        let dice = |k: u32| (k.wrapping_mul(2654435761) >> 8) as f32 / (1u32 << 24) as f32;
        let place = |k: u32| {
            vec3(
                dice(k * 7 + 1) * 9000.0 - 4000.0,
                dice(k * 7 + 2) * 9000.0,
                dice(k * 7 + 3) * 900.0,
            )
        };
        let samples: Vec<_> = (0..500)
            .map(|k| Sample {
                pos: place(k),
                radius: 100.0 + dice(k * 7 + 4) * 1300.0,
                color: vec3(dice(k * 7 + 5), dice(k * 7 + 6), 1.0),
            })
            .collect();
        let air = AirLight::new(samples.clone(), vec3(1.0, 1.0, 1.0));
        assert!(!air.cubes.wide.is_empty());
        for k in 1000..1300 {
            let p = place(k);
            let (mut sum, mut total) = (Vec3::default(), 0.0);
            for s in &samples {
                let (d, i) = (s.pos - p, 1.0 / (s.radius * s.radius));
                let w = (1.0 - dot(d, d) * i) * i;
                if w > 0.0 {
                    (sum, total) = (sum + s.color * w, total + w);
                }
            }
            if total > 0.0 {
                let d = air.at(p) - sum * (1.0 / total);
                assert!(dot(d, d) < 1e-6, "{k}");
            }
        }
    }
}

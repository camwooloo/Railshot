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
}

impl Default for AirLight {
    fn default() -> Self {
        Self::new(Vec::new(), vec3(1.0, 1.0, 1.0))
    }
}

impl AirLight {
    pub fn new(samples: Vec<Sample>, scale: Vec3) -> Self {
        Self { samples, scale }
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// False: there is none, or it is broken.
    pub fn load(&mut self, file: &Path) -> bool {
        const SIZE: usize = 28;
        self.samples.clear();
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
        self.samples = rest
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
        true
    }

    /// Unreal's average: each point weighs by how close it is inside its own radius, and small radii weigh more.
    pub fn at(&self, p: Vec3) -> Vec3 {
        let (mut sum, mut total) = (Vec3::default(), 0.0);
        let (mut nearest, mut closest) = (f32::MAX, vec3(OPEN_AIR, OPEN_AIR, OPEN_AIR));
        if self.samples.is_empty() {
            return closest;
        }
        for s in &self.samples {
            let d = s.pos - p;
            let dd = dot(d, d);
            let inverse = 1.0 / (s.radius * s.radius);
            if dd < nearest {
                nearest = dd;
                closest = s.color;
            }
            let w = (1.0 - dd * inverse) * inverse;
            if w > 0.0 {
                sum = sum + s.color * w;
                total += w;
            }
        }
        let c = if total > 0.0 {
            sum * (1.0 / total)
        } else {
            closest
        };
        vec3(c.x * self.scale.x, c.y * self.scale.y, c.z * self.scale.z)
    }
}

pub fn brightness(c: Vec3) -> f32 {
    c.x * 0.3 + c.y * 0.59 + c.z * 0.11
}

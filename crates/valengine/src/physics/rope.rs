//! A rope of the map, which one climbs or slides along (BP_RopeAscender).
use crate::math::*;

/// A box turned in any way: each side goes from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurnedZone {
    pub axis: [Vec3; 3],
    pub offset: Vec3,
}

impl TurnedZone {
    fn along(&self, k: usize, p: Vec3) -> f32 {
        let offset = [self.offset.x, self.offset.y, self.offset.z];
        dot(self.axis[k], p) + offset[k]
    }

    pub fn holds(&self, p: Vec3) -> bool {
        (0..3).all(|k| self.along(k, p).abs() <= 1.0)
    }

    /// A standing body, as a stack of balls.
    pub fn touches(&self, feet: Vec3, radius: f32, height: f32) -> bool {
        let mut z = radius;
        loop {
            let p = feet + up(z.min(height - radius));
            let near = |k: usize| {
                let axis = self.axis[k];
                self.along(k, p).abs() <= 1.0 + radius * dot(axis, axis).sqrt()
            };
            if (0..3).all(near) {
                return true;
            }
            if z >= height - radius {
                return false;
            }
            z += radius;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub at: Vec3,
    /// The way the line goes there.
    pub ahead: Vec3,
    /// How far along it, one for each stretch.
    pub key: f32,
    pub away: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Rope {
    /// `STEPS` for each stretch.
    pub points: Vec<Vec3>,
    /// Of the line.
    pub up: Vec3,
    /// Of the plane that says which way one wants to go.
    pub plane: Vec3,
    /// cm/s and cm/s2.
    pub run: f32,
    pub walk: f32,
    pub acceleration: f32,
    pub braking: f32,
    pub sideways: f32,
    /// Seconds without it before holding it again, and on it before letting go.
    pub holds_after: f32,
    pub leaves_after: f32,
    /// Goes by itself to the end.
    pub automatic: bool,
    /// Where one can hold it.
    pub zone: TurnedZone,
    pub piece: Option<usize>,
}

impl Rope {
    pub const STEPS: f32 = 32.0;

    pub fn last(&self) -> f32 {
        (self.points.len() - 1) as f32 / Self::STEPS
    }

    pub fn nearest(&self, p: Vec3) -> Place {
        let (mut best, mut least) = (Place::default(), f32::MAX);
        for (k, pair) in self.points.windows(2).enumerate() {
            let (way, d) = (pair[1] - pair[0], p - pair[0]);
            let size = dot(way, way);
            let t = if size > 0.0 {
                (dot(d, way) / size).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let at = pair[0] + way * t;
            let away = dot(p - at, p - at);
            if away < least {
                least = away;
                best = Place {
                    at,
                    ahead: way * (1.0 / size.max(1e-6).sqrt()),
                    key: (k as f32 + t) / Self::STEPS,
                    away: 0.0,
                };
            }
        }
        best.away = least.sqrt();
        best
    }
}

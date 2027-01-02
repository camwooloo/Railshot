//! A clear view for whoever aims. A skin can stand higher than the weapon that it is on.

use crate::assets::Model;
use glam::{Vec3, vec3};

/// Lines from the eye that have to be free: how far they go to the side and up on the way of one metre.
/// They begin a little above the middle, where a dot or the post of a sight may stand.
const SEEN: [(f32, f32); 5] = [(0.0, 0.006), (0.006, 0.008), (-0.006, 0.008), (0.0, 0.01), (0.0, 0.014)];
/// The eye never goes up further than this, in metres.
const MOST: f32 = 0.045;

type Faces = Vec<[Vec3; 3]>;

fn near<'a>(parts: impl Iterator<Item = &'a Model>, eye: Vec3, sight: f32) -> Faces {
    // The sight itself may stand there: a post or a bead is what one aims with.
    let other = |t: &[Vec3; 3]| t.iter().any(|p| (p.z - sight).abs() > 0.025);
    let all = parts.flat_map(|m| m.mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| Vec3::from(m.mesh.vertices[i as usize].pos) * m.size + m.centre)));
    all.filter(|t| other(t) && t.iter().any(|p| p.y > eye.y) && t.iter().any(|p| p.z > eye.z) && t.iter().any(|p| p.x < 0.01) && t.iter().any(|p| p.x > -0.01)).collect()
}

#[cfg(test)]
pub(super) fn free<'a>(parts: impl Iterator<Item = &'a Model>, eye: Vec3, sight: f32) -> bool {
    !near(parts, eye, sight).iter().any(|t| in_the_way(t, eye))
}

/// How much higher the eye has to be to see past a weapon, in metres. `sight` is how far ahead its front sight stands.
pub(super) fn lift<'a>(parts: impl Iterator<Item = &'a Model>, eye: Vec3, sight: f32) -> f32 {
    let near = near(parts, eye, sight);
    let steps = (MOST * 1000.0) as u32;
    (0..=steps).map(|k| k as f32 * 0.001).find(|up| !near.iter().any(|t| in_the_way(t, eye + Vec3::Y * *up))).unwrap_or(0.0)
}

fn in_the_way(t: &[Vec3; 3], eye: Vec3) -> bool {
    let (a, b, from) = (t[1] - t[0], t[2] - t[0], eye - t[0]);
    SEEN.iter().any(|&(x, y)| {
        let way = vec3(x, y, 1.0);
        let p = way.cross(b);
        let d = a.dot(p);
        if d.abs() < 1e-12 {
            return false;
        }
        let q = from.cross(a);
        let (u, w) = (from.dot(p) / d, way.dot(q) / d);
        u >= 0.0 && w >= 0.0 && u + w <= 1.0 && b.dot(q) / d > 0.01
    })
}

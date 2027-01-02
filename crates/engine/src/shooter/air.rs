//! The light in the shade of one of our own maps: how much of the sky each place sees, and what the sun throws back at it from walls
//! and floors. It is worked out once, when the map is written, so the shooter only reads a picture of it: nothing is looked for per frame.

use glam::{Mat3, UVec3, Vec3, vec3};
use image::{Rgba, RgbaImage};
use rapier3d::parry::query::{Ray, RayCast};
use rapier3d::parry::shape::{FeatureId, TriMesh};
use rayon::prelude::*;

/// Width of a cell in metres. Walls of our maps stand on lines half a metre apart, so that no cell lies on both sides of one.
const CELL: f32 = 0.5;
const MOST: u32 = 6_000_000;
/// The brightest that fits into the picture, which holds roots.
pub const BRIGHTEST: f32 = 4.0;
const RAYS: usize = 40;

/// Everything that gives shade, in metres, Z up, and what colour it throws back.
#[derive(Default)]
pub struct Walls {
    pub points: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
    pub colors: Vec<Vec3>,
}

pub struct Sun {
    /// To the sun.
    pub way: Vec3,
    pub color: Vec3,
    pub above: Vec3,
    pub horizon: Vec3,
}

pub struct Air {
    pub low: Vec3,
    pub cell: f32,
    pub n: UVec3,
    pub light: Vec<Vec3>,
}

/// Ways evenly spread over a ball.
fn ball(n: usize) -> Vec<Vec3> {
    (0..n).map(|i| {
        let z = 1.0 - (2 * i + 1) as f32 / n as f32;
        let (s, c) = (i as f32 * 2.399_963).sin_cos();
        let r = (1.0 - z * z).sqrt();
        vec3(r * c, r * s, z)
    }).collect()
}

fn hit(t: &TriMesh, from: Vec3, way: Vec3, far: f32) -> Option<(f32, usize, Vec3)> {
    let h = t.cast_local_ray_and_get_normal(&Ray::new(from, way), far, false)?;
    let FeatureId::Face(f) = h.feature else { return None };
    let f = f as usize;
    Some((h.time_of_impact, f % t.num_triangles(), h.normal))
}

/// The light between `low` and `high`.
pub fn fill(walls: &Walls, sun: &Sun, low: Vec3, high: Vec3) -> Option<Air> {
    let solid = TriMesh::new(walls.points.clone(), walls.faces.clone()).ok()?;
    let mut cell = CELL;
    let low = (low / 2.0).floor() * 2.0;
    let count = |cell: f32| ((high - low) / cell).ceil().max(Vec3::ONE).as_uvec3();
    while count(cell).as_u64vec3().element_product() > u64::from(MOST) {
        cell *= 1.25;
    }
    let n = count(cell);
    let index = |c: UVec3| ((c.z * n.y + c.y) * n.x + c.x) as usize;
    // Only what is next to something is ever read.
    let mut near = vec![false; n.element_product() as usize];
    for f in &walls.faces {
        let [a, b, c] = f.map(|i| (walls.points[i as usize] - low) / cell);
        let steps = ((b - a).length().max((c - a).length()).max((c - b).length()) * 1.5).ceil().clamp(1.0, 2000.0) as i32;
        for i in 0..=steps {
            for j in 0..=steps - i {
                let p = a + (b - a) * (i as f32 / steps as f32) + (c - a) * (j as f32 / steps as f32);
                if p.cmplt(Vec3::splat(-1.0)).any() || p.cmpgt(n.as_vec3() + 1.0).any() {
                    continue;
                }
                let from = (p - 1.3).max(Vec3::ZERO).as_uvec3();
                let to = (p + 1.3).max(Vec3::ZERO).as_uvec3().min(n - 1);
                for z in from.z..=to.z {
                    for y in from.y..=to.y {
                        for x in from.x..=to.x {
                            near[index(UVec3::new(x, y, z))] = true;
                        }
                    }
                }
            }
        }
    }
    let ways = ball(RAYS);
    let sky = |w: Vec3| sun.horizon.lerp(sun.above, w.z.clamp(0.0, 1.0).sqrt()) * if w.z < 0.0 { 0.4 } else { 1.0 };
    // What the shade around a place that throws light back is taken to be.
    let shade = sun.above.lerp(sun.horizon, 0.5) * 0.45;
    let mut light: Vec<Option<Vec3>> = near.par_iter().enumerate().map(|(i, near)| {
        if !near {
            return None;
        }
        let i = i as u32;
        let at = low + (vec3((i % n.x) as f32, (i / n.x % n.y) as f32, (i / n.x / n.y) as f32) + 0.5) * cell;
        let (mut sum, mut inside) = (Vec3::ZERO, 0);
        for w in &ways {
            let Some((far, face, normal)) = hit(&solid, at, *w, 60.0) else {
                sum += sky(*w);
                continue;
            };
            let [a, b, c] = walls.faces[face].map(|i| walls.points[i as usize]);
            if (b - a).cross(c - a).dot(*w) > 0.0 && far < 1.0 {
                inside += 1;
            }
            let lit = normal.dot(sun.way).max(0.0);
            let p = at + *w * far + normal * 0.03;
            let lit = if lit > 0.0 && solid.cast_local_ray(&Ray::new(p, sun.way), 200.0, false).is_none() { lit } else { 0.0 };
            sum += walls.colors[face] * (sun.color * lit + shade);
        }
        (inside * 3 < RAYS).then(|| sum / RAYS as f32)
    }).collect();
    // Cells within something, and those far from everything, take the light of their neighbours.
    for _ in 0..3 {
        let old = light.clone();
        light.par_iter_mut().enumerate().filter(|(_, l)| l.is_none()).for_each(|(i, l)| {
            let c = UVec3::new(i as u32 % n.x, i as u32 / n.x % n.y, i as u32 / n.x / n.y);
            let (mut sum, mut all) = (Vec3::ZERO, 0.0);
            for axis in [UVec3::X, UVec3::Y, UVec3::Z] {
                for to in [c.checked_sub(axis), Some(c + axis)].into_iter().flatten().filter(|q| q.cmplt(n).all()) {
                    if let Some(v) = old[index(to)] {
                        (sum, all) = (sum + v, all + 1.0);
                    }
                }
            }
            if all > 0.0 {
                *l = Some(sum / all);
            }
        });
    }
    let open = (0..32).map(|i| sky(ways[i * RAYS / 32])).sum::<Vec3>() / 32.0;
    Some(Air { low, cell, n, light: light.into_iter().map(|l| l.unwrap_or(open)).collect() })
}

impl Air {
    /// The layers next to each other in one picture, and how many stand in a row.
    pub fn picture(&self) -> (RgbaImage, u32) {
        let n = self.n;
        let row = ((n.z as f32 * n.y as f32 / n.x as f32).sqrt().ceil() as u32).clamp(1, n.z);
        let image = RgbaImage::from_fn(row * n.x, n.z.div_ceil(row) * n.y, |x, y| {
            let z = y / n.y * row + x / n.x;
            let l = if z < n.z { self.light[((z * n.y + y % n.y) * n.x + x % n.x) as usize] } else { Vec3::ZERO };
            let [r, g, b] = (l / BRIGHTEST).clamp(Vec3::ZERO, Vec3::ONE).powf(0.5).to_array().map(|v| (v * 255.0).round() as u8);
            Rgba([r, g, b, 255])
        });
        (image, row)
    }

    /// The same as a file for what moves through it: people, and what they hold. Places in centimetres.
    pub fn samples(&self, strength: f32) -> Vec<u8> {
        let every = (2.0 / self.cell).round().max(1.0) as u32;
        let high = (1.0 / self.cell).round().max(1.0) as u32;
        let mut all: Vec<[f32; 7]> = vec![];
        for z in (high / 2..self.n.z).step_by(high as usize) {
            for y in (every / 2..self.n.y).step_by(every as usize) {
                for x in (every / 2..self.n.x).step_by(every as usize) {
                    let p = (self.low + (vec3(x as f32, y as f32, z as f32) + 0.5) * self.cell) * 100.0;
                    let l = self.light[((z * self.n.y + y) * self.n.x + x) as usize] * strength;
                    all.push([p.x, p.y, p.z, 290.0, l.x, l.y, l.z]);
                }
            }
        }
        let mut file = b"TRL1".to_vec();
        file.extend((all.len() as u32).to_le_bytes());
        file.extend(all.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
        file
    }
}

/// How much of what is around it each corner of a shape sees, without what is further away than `reach`. Only where triangles are small:
/// a corner would darken a whole wall otherwise. `within` says which.
pub fn hollows(points: &[Vec3], normals: &[Vec3], within: &[bool], faces: &[[u32; 3]], reach: f32) -> Vec<f32> {
    let mut out = vec![1.0; points.len()];
    let Ok(solid) = TriMesh::new(points.to_vec(), faces.to_vec()) else { return out };
    let ways: Vec<Vec3> = ball(56).into_iter().filter(|w| w.z > 0.1).collect();
    out.par_iter_mut().enumerate().filter(|(i, _)| within[*i]).for_each(|(i, o)| {
        let n = normals[i];
        let x = n.any_orthonormal_vector();
        let turn = Mat3::from_cols(x, n.cross(x), n);
        let from = points[i] + n * 0.004;
        let (mut open, mut all) = (0.0, 0.0);
        for w in &ways {
            let seen = solid.cast_local_ray(&Ray::new(from, turn * *w), reach, false).map_or(1.0, |t| (t / reach).sqrt());
            (open, all) = (open + seen * w.z, all + w.z);
        }
        *o = open / all;
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor with a roof over its left half, which stands on a wall to the far left.
    #[test]
    fn a_place_under_a_roof_is_darker_and_gets_the_colour_of_the_floor() {
        let mut w = Walls::default();
        let mut flat = |a: Vec3, b: Vec3, c: Vec3, color: Vec3| {
            let k = w.points.len() as u32;
            w.points.extend([a, a + b, a + b + c, a + c]);
            w.faces.extend([[k, k + 1, k + 2], [k, k + 2, k + 3]]);
            w.colors.extend([color; 2]);
        };
        flat(vec3(-10.0, -10.0, 0.0), Vec3::X * 20.0, Vec3::Y * 20.0, vec3(0.8, 0.3, 0.1));
        flat(vec3(-10.0, -10.0, 3.0), Vec3::Y * 20.0, Vec3::X * 10.0, Vec3::splat(0.5));
        let sun = Sun { way: vec3(0.5, 0.0, 1.0).normalize(), color: Vec3::splat(2.0), above: Vec3::splat(1.0), horizon: Vec3::splat(1.0) };
        let a = fill(&w, &sun, vec3(-10.0, -10.0, 0.0), vec3(10.0, 10.0, 4.0)).unwrap();
        let at = |p: Vec3| { let c = ((p - a.low) / a.cell).as_uvec3(); a.light[((c.z * a.n.y + c.y) * a.n.x + c.x) as usize] };
        let (under, open) = (at(vec3(-5.2, 0.2, 0.3)), at(vec3(5.2, 0.2, 0.3)));
        assert!(under.length() < open.length() * 0.75, "{under} {open}");
        // The sunlit floor throws its red upwards.
        let below_roof = at(vec3(-0.8, 0.2, 2.7));
        assert!(below_roof.x > below_roof.z * 1.5, "{below_roof}");
        let (image, row) = a.picture();
        assert_eq!((image.width(), image.height()), (row * a.n.x, a.n.z.div_ceil(row) * a.n.y));
        assert_eq!(&a.samples(1.0)[..4], b"TRL1");
    }
}

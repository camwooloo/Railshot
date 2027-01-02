//! The basic shapes. Every shape fits in a cube of one metre around the origin.

use crate::scene::Shape;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 3],
    pub uv: [f32; 2],
    /// For imported models: material and colour of this part. 0 means the object decides.
    pub part: u32,
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// For models with pictures: which stretch of the indices has which of the model's materials.
    pub groups: Vec<(std::ops::Range<u32>, usize)>,
    /// Versions for when it is far away, worked out when first needed.
    pub simpler: std::sync::OnceLock<crate::levels::Simpler>,
    /// Where it is solid, for finding what it hides.
    pub solid: std::sync::OnceLock<Vec<crate::solid::Block>>,
    /// What things bump into, without leaves. None if nothing is left.
    pub bumps: std::sync::OnceLock<Option<rapier3d::prelude::SharedShape>>,
}

/// Draw order of the shapes in the shared buffers.
pub const DRAWN: [Shape; 5] = [
    Shape::Box,
    Shape::Sphere,
    Shape::Cylinder,
    Shape::Crystal,
    Shape::Rock,
];

pub fn tangent_for(n: Vec3) -> Vec3 {
    let a = n.abs();
    let t = if a.x > a.y && a.x > a.z {
        Vec3::new(0.0, 0.0, -n.x.signum())
    } else {
        Vec3::X
    };
    (t - n * n.dot(t)).normalize()
}

impl Mesh {
    /// A flat face with corners counter-clockwise as seen from outside.
    fn face(&mut self, points: &[Vec3]) {
        let n = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize();
        let t = tangent_for(n);
        let b = n.cross(t);
        let base = self.vertices.len() as u32;
        for p in points {
            self.vertices.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                tangent: t.to_array(),
                uv: [p.dot(t), p.dot(b)],
                part: 0,
            });
        }
        for i in 1..points.len() as u32 - 1 {
            self.indices.extend([base, base + i, base + i + 1]);
        }
    }

    pub fn of(shape: Shape) -> Mesh {
        match shape {
            Shape::None | Shape::Model => Mesh::default(),
            Shape::Box => cube(),
            Shape::Sphere => sphere(20),
            Shape::Cylinder => cylinder(48),
            Shape::Crystal => crystal(),
            Shape::Rock => rock(),
        }
    }
}

const AXES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::Z),
    (Vec3::Z, Vec3::Y),
    (Vec3::NEG_Z, Vec3::Y),
];

fn cube() -> Mesh {
    let mut m = Mesh::default();
    for (n, up) in AXES {
        let r = up.cross(n);
        m.face(&[
            (n - r - up) * 0.5,
            (n + r - up) * 0.5,
            (n + r + up) * 0.5,
            (n - r + up) * 0.5,
        ]);
    }
    m
}

fn sphere(steps: u32) -> Mesh {
    let mut m = Mesh::default();
    for (n, up) in AXES {
        let r = up.cross(n);
        let base = m.vertices.len() as u32;
        for y in 0..=steps {
            for x in 0..=steps {
                let c = Vec2::new(x as f32, y as f32) / steps as f32 * 2.0 - 1.0;
                // Even spacing over the sphere instead of bunching at the corners.
                let a = c * std::f32::consts::FRAC_PI_4;
                let d = (n + r * a.x.tan() + up * a.y.tan()).normalize();
                let t = (r - d * d.dot(r)).normalize();
                m.vertices.push(Vertex {
                    pos: (d * 0.5).to_array(),
                    normal: d.to_array(),
                    tangent: t.to_array(),
                    uv: (a * 0.5).to_array(),
                    part: 0,
                });
            }
        }
        for y in 0..steps {
            for x in 0..steps {
                let i = base + y * (steps + 1) + x;
                let j = i + steps + 1;
                m.indices.extend([i, i + 1, j + 1, i, j + 1, j]);
            }
        }
    }
    m
}

fn cylinder(sides: u32) -> Mesh {
    let mut m = Mesh::default();
    let ring = |i: u32| {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        (a, Vec3::new(a.cos(), 0.0, -a.sin()))
    };
    for i in 0..=sides {
        let (a, d) = ring(i);
        let t = Vec3::new(-a.sin(), 0.0, -a.cos());
        for y in [-0.5, 0.5] {
            m.vertices.push(Vertex {
                pos: (d * 0.5 + Vec3::Y * y).to_array(),
                normal: d.to_array(),
                tangent: t.to_array(),
                uv: [a * 0.5, y],
                part: 0,
            });
        }
    }
    for i in 0..sides {
        let b = i * 2;
        m.indices.extend([b, b + 2, b + 3, b, b + 3, b + 1]);
    }
    let top: Vec<Vec3> = (0..sides)
        .map(|i| ring(i).1 * 0.5 + Vec3::Y * 0.5)
        .collect();
    let bottom: Vec<Vec3> = (0..sides)
        .rev()
        .map(|i| ring(i).1 * 0.5 - Vec3::Y * 0.5)
        .collect();
    m.face(&top);
    m.face(&bottom);
    m
}

fn crystal() -> Mesh {
    let mut m = Mesh::default();
    const N: usize = 6;
    let ring = |y: f32, r: f32, twist: f32| -> Vec<Vec3> {
        (0..N)
            .map(|i| {
                let a = (i as f32 + twist) / N as f32 * std::f32::consts::TAU;
                let r = r * (0.86 + 0.14 * ((i * 7 + 3) % 5) as f32 / 4.0);
                Vec3::new(a.cos() * r, y + 0.035 * ((i * 3) % 4) as f32, -a.sin() * r)
            })
            .collect()
    };
    let rings = [
        ring(-0.24, 0.40, 0.0),
        ring(0.10, 0.5, 0.12),
        ring(0.27, 0.36, 0.3),
    ];
    let (low, high) = (Vec3::new(0.05, -0.5, 0.02), Vec3::new(-0.06, 0.5, 0.03));
    for i in 0..N {
        let j = (i + 1) % N;
        m.face(&[low, rings[0][j], rings[0][i]]);
        for k in 0..2 {
            let (a, b) = (&rings[k], &rings[k + 1]);
            m.face(&[a[i], a[j], b[j]]);
            m.face(&[a[i], b[j], b[i]]);
        }
        m.face(&[rings[2][i], rings[2][j], high]);
    }
    m
}

fn rock() -> Mesh {
    let g = (1.0 + 5f32.sqrt()) / 2.0;
    let mut p: Vec<Vec3> = [
        (-1.0, g, 0.0),
        (1.0, g, 0.0),
        (-1.0, -g, 0.0),
        (1.0, -g, 0.0),
        (0.0, -1.0, g),
        (0.0, 1.0, g),
        (0.0, -1.0, -g),
        (0.0, 1.0, -g),
        (g, 0.0, -1.0),
        (g, 0.0, 1.0),
        (-g, 0.0, -1.0),
        (-g, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let faces: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for (i, v) in p.iter_mut().enumerate() {
        *v *= 0.36 + 0.14 * ((i * 5 + 2) % 7) as f32 / 6.0;
    }
    let mut m = Mesh::default();
    for f in faces {
        m.face(&f.map(|i| p[i]));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_point_outwards_and_shapes_fit() {
        for shape in DRAWN {
            let m = Mesh::of(shape);
            for t in m.indices.chunks(3) {
                let v = |i: usize| Vec3::from(m.vertices[t[i] as usize].pos);
                let n = (v(1) - v(0)).cross(v(2) - v(0));
                assert!(
                    n.dot(v(0) + v(1) + v(2)) > 0.0,
                    "{shape:?} has a face turned inwards"
                );
            }
            assert!(
                m.vertices
                    .iter()
                    .all(|v| v.pos.iter().all(|c| c.abs() <= 0.501)),
                "{shape:?}"
            );
        }
    }
}

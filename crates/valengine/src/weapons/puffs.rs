//! Our own dust, splinters and sparks where something is hit, for files that bring no particles of their own. Where each bit of it is
//! follows from its number and the time alone, so there is nothing to move and nothing to send besides one line for each hit. It costs
//! nothing while nobody hits anything.
use crate::math::*;
use crate::render::gpu::{self, ADDED, Look, WORLD};
use crate::render::renderer::{Camera, Renderer, camera_matrix};
use bytemuck::{Pod, Zeroable};
use std::collections::VecDeque;
use wgpu::*;

/// Bits in each puff, as in `puffs.wgsl`.
const BITS: u32 = 46;
/// The longest that one lasts, in seconds.
const LASTS: f32 = 1.3;
const MOST: usize = 48;

/// What was hit, as numbered in `puffs.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hits {
    Stone = 0,
    Metal = 1,
    Wood = 2,
    Earth = 3,
    Body = 4,
    Head = 5,
    Kill = 6,
    Blade = 7,
}

impl Hits {
    pub fn surface(number: i32) -> Self {
        match number {
            5 => Self::Metal,
            6 => Self::Wood,
            3 => Self::Earth,
            _ => Self::Stone,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Puff {
    p: [f32; 3],
    t: f32,
    n: [f32; 3],
    kind: f32,
    dir: [f32; 3],
    /// Whole: which one. After the point: how much of it there is.
    seed: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    vp: [f32; 16],
    /// How much light there is on the dust.
    right: [f32; 4],
    /// The smallest width that still fills a point of the image, for each unit of distance.
    up: [f32; 4],
    sun: [f32; 4],
}

struct Drawn {
    look: RenderPipeline,
    numbers: BindGroup,
}

#[derive(Default)]
pub struct Puffs {
    all: VecDeque<Puff>,
    count: u32,
    drawn: Option<Drawn>,
}

impl Puffs {
    pub fn clear(&mut self) {
        self.all.clear();
    }

    pub fn count(&self) -> usize {
        self.all.len()
    }

    /// `n`: away from what was hit. `dir`: where the bullet flew. `strength` from 0 to 1.
    pub fn add(&mut self, hits: Hits, p: Vec3, n: Vec3, dir: Vec3, strength: f32) {
        if self.all.len() >= MOST {
            self.all.pop_front();
        }
        self.count = (self.count + 1) % 997;
        self.all.push_back(Puff {
            p: [p.x, p.y, p.z],
            t: 0.0,
            n: [n.x, n.y, n.z],
            kind: hits as i32 as f32,
            dir: [dir.x, dir.y, dir.z],
            seed: self.count as f32 + clamp(strength, 0.0, 0.99),
        });
    }

    pub fn draw(&mut self, v: &mut Renderer, cam: &Camera, light: f32, sun: Vec3, dt: f32) {
        if self.all.is_empty() {
            return;
        }
        for p in &mut self.all {
            p.t += dt;
        }
        self.all.retain(|p| p.t < LASTS);
        if self.all.is_empty() {
            return;
        }
        let drawn = self.drawn.get_or_insert_with(|| Drawn::new(v));
        let near = Camera {
            eye: Vec3::default(),
            ..*cam
        };
        let (sy, cy) = cam.yaw.sin_cos();
        let (sp, cp) = cam.tilt.sin_cos();
        let (_, height) = v.size();
        let numbers = v.put(&Numbers {
            vp: camera_matrix(&near, v.aspect()),
            right: [-sy, cy, 0.0, light],
            up: [
                -cy * sp,
                -sy * sp,
                cp,
                1.4 * (cam.fov_h * 0.5 * DEGREES).tan() / height,
            ],
            sun: [sun.x, sun.y, sun.z, 0.0],
        });
        let eye = cam.eye;
        let all: Vec<Puff> = self
            .all
            .iter()
            .map(|p| Puff {
                p: [p.p[0] - eye.x, p.p[1] - eye.y, p.p[2] - eye.z],
                ..*p
            })
            .collect();
        let at = v.put_corners(&all);
        let corners = v.frame_corners().clone();
        let pass = v.pass();
        pass.set_pipeline(&drawn.look);
        pass.set_bind_group(0, &drawn.numbers, &[numbers]);
        let size = (all.len() * size_of::<Puff>()) as u64;
        pass.set_vertex_buffer(0, corners.slice(at..at + size));
        pass.draw(0..BITS * 6, 0..all.len() as u32);
    }
}

impl Drawn {
    fn new(v: &mut Renderer) -> Self {
        let (layout, numbers) = v.moving(size_of::<Numbers>() as u64);
        let d = &v.device;
        let look = gpu::pipeline(
            d,
            &Look {
                name: "dust and sparks",
                shader: &gpu::shader(d, "dust and sparks", include_str!("puffs.wgsl")),
                vertex: "vs",
                pixel: Some("ps"),
                groups: &[&layout],
                buffers: &[VertexBufferLayout {
                    array_stride: size_of::<Puff>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
                }],
                targets: &[(WORLD, Some(ADDED))],
                depth: gpu::depth(false, CompareFunction::GreaterEqual),
                strip: false,
                cull: None,
                unclipped: false,
            },
        );
        Self { look, numbers }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bits_are_as_many_as_in_the_shader() {
        let text = include_str!("puffs.wgsl");
        let all = format!("const SPARKS = {}u;", BITS - 1);
        assert!(text.contains(&all));
        let kinds = text.split("const KINDS").nth(1).unwrap();
        let kinds = kinds.split(");\n").next().unwrap();
        assert_eq!(kinds.matches("    Kind(").count(), Hits::Blade as usize + 1);
    }

    #[test]
    fn only_so_many_at_once() {
        let mut p = Puffs::default();
        for _ in 0..MOST * 2 {
            let n = vec3(1.0, 0.0, 0.0);
            p.add(Hits::surface(5), Vec3::default(), n, n * -1.0, 2.0);
        }
        assert_eq!(p.count(), MOST);
        assert!(p.all.iter().all(|p| p.kind == 1.0 && p.seed.fract() < 1.0));
        p.clear();
        assert_eq!(p.count(), 0);
    }
}

//! Clear glass over a scene already drawn. It reflects what is on the screen, taken as very far away, so it is meant for a sky.
use crate::math::{Box3, Vec3};
use crate::render::gpu::{self, Look, Reads, see};
use crate::render::renderer::{Camera, Renderer, Target, camera_matrix};
use bytemuck::{Pod, Zeroable};
use wgpu::*;

/// A box of clear glass.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlassBox {
    pub shape: Box3,
    /// Distance between the lines where its sheets meet, 0 for a single sheet.
    pub joints: f32,
    /// How much white it has.
    pub milk: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    vp: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    lo: [f32; 4],
    hi: [f32; 4],
}

pub struct Glass {
    /// In the order they are drawn: the farthest first.
    pub boxes: Vec<GlassBox>,
    pipeline: RenderPipeline,
    numbers: BindGroup,
    reads: BindGroupLayout,
}

impl Glass {
    pub fn new(v: &mut Renderer, boxes: Vec<GlassBox>) -> Self {
        let (layout, numbers) = v.moving(size_of::<Numbers>() as u64);
        let d = &v.device;
        let reads = gpu::layout(d, "glass", &[Reads::Picture, Reads::Mixes]);
        let pipeline = gpu::pipeline(
            d,
            &Look {
                name: "glass",
                shader: &gpu::shader(d, "glass", include_str!("glass.wgsl")),
                vertex: "vs",
                pixel: Some("ps"),
                groups: &[&layout, &reads],
                buffers: &[],
                targets: &[(gpu::WORLD, Some(gpu::ADDED))],
                depth: gpu::depth(true, CompareFunction::Greater),
                strip: false,
                cull: None,
                unclipped: false,
            },
        );
        Self {
            boxes,
            pipeline,
            numbers,
            reads,
        }
    }

    pub fn draw(&self, v: &mut Renderer, cam: &Camera, sun: Vec3) {
        if self.boxes.is_empty() {
            return;
        }
        let scene = v.copy_scene();
        let with = [see(&scene), BindingResource::Sampler(&v.shared.edge)];
        let reads = gpu::group(&v.device, "glass", &self.reads, &with);
        let wide = |p: Vec3, w| [p.x, p.y, p.z, w];
        let vp = camera_matrix(cam, v.aspect());
        v.draw_on(Target::World);
        for b in &self.boxes {
            let at = v.put(&Numbers {
                vp,
                eye: wide(cam.eye, 0.0),
                sun: wide(sun, 0.0),
                lo: wide(b.shape.min, b.joints),
                hi: wide(b.shape.max, b.milk),
            });
            let pass = v.pass();
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.numbers, &[at]);
            pass.set_bind_group(1, &reads, &[]);
            pass.draw(0..36, 0..1);
        }
    }
}

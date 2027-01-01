//! Two flat 16:9 screens in the world, facing -x. The canvas is a normal 2D image drawn every frame, see-through where nothing was
//! drawn. The image, such as a video, goes farther away: what is in front hides it and its edges fade into what is behind.
use crate::math::Vec3;
use crate::render::gpu::{self, Look, Reads, see};
use crate::render::renderer::{Camera, Renderer, Target, camera_matrix};
use bytemuck::{Pod, Zeroable};
use wgpu::*;

pub const WIDTH: u32 = 2560;
pub const HEIGHT: u32 = 1440;
/// Of the canvas. What is drawn on it is blended as the monitor shows it.
pub const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    pub center: Vec3,
    pub width: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    vp: [f32; 16],
    corner: [f32; 4],
    right: [f32; 4],
    down: [f32; 4],
    q: [f32; 4],
}

pub struct Screen {
    canvas_place: Place,
    image_place: Place,
    over: RenderPipeline,
    image: RenderPipeline,
    halves: RenderPipeline,
    numbers: BindGroup,
    reads: BindGroupLayout,
    /// The canvas in every size, and what reads each of them.
    sizes: Vec<(TextureView, BindGroup)>,
    canvas: BindGroup,
    sampler: Sampler,
}

impl Screen {
    pub fn new(v: &mut Renderer, canvas_place: Place, image_place: Place) -> Self {
        let (layout, numbers) = v.moving(size_of::<Numbers>() as u64);
        let d = &v.device;
        let reads = gpu::layout(d, "screen", &[Reads::Picture, Reads::Mixes]);
        let text = [include_str!("tone.wgsl"), include_str!("screen.wgsl")].concat();
        let shader = gpu::shader(d, "screen", &text);
        // the canvas is never hidden
        let over = Look {
            name: "canvas",
            shader: &shader,
            vertex: "vs",
            pixel: Some("ps"),
            groups: &[&layout, &reads],
            buffers: &[],
            targets: &[(gpu::WORLD, Some(gpu::ADDED))],
            depth: gpu::depth(false, CompareFunction::Always),
            strip: true,
            cull: None,
            unclipped: false,
        };
        let image = Look {
            name: "screen",
            depth: gpu::depth(false, CompareFunction::Greater),
            ..over.clone()
        };
        let halves = Look {
            name: "canvas sizes",
            vertex: "vs_half",
            pixel: Some("ps_half"),
            groups: &[&reads],
            targets: &[(FORMAT, None)],
            depth: None,
            strip: false,
            ..over.clone()
        };
        let levels = WIDTH.max(HEIGHT).ilog2() + 1;
        let canvas = d.create_texture(&TextureDescriptor {
            label: Some("canvas"),
            size: Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            label: Some("screen"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let group = |view: &TextureView, sampler: &Sampler| {
            let with = [see(view), BindingResource::Sampler(sampler)];
            gpu::group(d, "screen", &reads, &with)
        };
        let sizes = (0..levels)
            .map(|k| {
                let view = canvas.create_view(&TextureViewDescriptor {
                    base_mip_level: k,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
                let reads = group(&view, &v.shared.edge);
                (view, reads)
            })
            .collect();
        Self {
            canvas_place,
            image_place,
            over: gpu::pipeline(d, &over),
            image: gpu::pipeline(d, &image),
            halves: gpu::pipeline(d, &halves),
            numbers,
            canvas: group(&canvas.create_view(&Default::default()), &sampler),
            reads,
            sizes,
            sampler,
        }
    }

    /// Clears the canvas. What goes on it is drawn in the pass that comes back.
    pub fn open_canvas(&self, v: &mut Renderer) -> RenderPass<'static> {
        let color = [Self::onto(&self.sizes[0].0)];
        let pass = v.encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("canvas"),
            color_attachments: &color,
            ..Default::default()
        });
        pass.forget_lifetime()
    }

    /// To be called when nothing more is drawn on the canvas, with its pass already gone.
    pub fn close_canvas(&self, v: &mut Renderer) {
        for two in self.sizes.windows(2) {
            let color = [Self::onto(&two[1].0)];
            let mut pass = v.encoder().begin_render_pass(&RenderPassDescriptor {
                label: Some("canvas sizes"),
                color_attachments: &color,
                ..Default::default()
            });
            pass.set_pipeline(&self.halves);
            pass.set_bind_group(0, &two[0].1, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn onto(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
        Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Color::TRANSPARENT),
                store: StoreOp::Store,
            },
        })
    }

    /// `cut`: part of the image left out at each side, from 0 to 1.
    pub fn draw_image(
        &self,
        v: &mut Renderer,
        cam: &Camera,
        exposure: f32,
        image: &TextureView,
        cut: [f32; 2],
    ) {
        let with = [see(image), BindingResource::Sampler(&self.sampler)];
        let reads = gpu::group(&v.device, "screen", &self.reads, &with);
        let put = Self::numbers(v, cam, exposure, self.image_place, Some(cut));
        self.draw(v, &self.image, put, &reads);
    }

    pub fn draw_canvas(&self, v: &mut Renderer, cam: &Camera, exposure: f32) {
        let put = Self::numbers(v, cam, exposure, self.canvas_place, None);
        self.draw(v, &self.over, put, &self.canvas);
    }

    fn numbers(
        v: &mut Renderer,
        cam: &Camera,
        exposure: f32,
        place: Place,
        image: Option<[f32; 2]>,
    ) -> u32 {
        let (center, width) = (place.center, place.width);
        let height = width * HEIGHT as f32 / WIDTH as f32;
        let [x, y] = image.unwrap_or_default();
        v.put(&Numbers {
            vp: camera_matrix(cam, v.aspect()),
            // seen from the front, +y is to the right
            corner: [
                center.x,
                center.y - width / 2.0,
                center.z + height / 2.0,
                0.0,
            ],
            right: [0.0, width, 0.0, 0.0],
            down: [0.0, 0.0, -height, 0.0],
            q: [
                exposure.max(0.05),
                if image.is_some() { 1.0 } else { 0.0 },
                x,
                y,
            ],
        })
    }

    fn draw(&self, v: &mut Renderer, how: &RenderPipeline, at: u32, reads: &BindGroup) {
        v.draw_on(Target::World);
        let pass = v.pass();
        pass.set_pipeline(how);
        pass.set_bind_group(0, &self.numbers, &[at]);
        pass.set_bind_group(1, reads, &[]);
        pass.draw(0..4, 0..1);
    }
}

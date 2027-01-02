//! The open place of the rhythm mode: a night sky with a galaxy, the platform where the player stands and the orbs, all made by the
//! graphics card from formulas. The sky is painted once; each frame only reads it.
use crate::maps::level::WallScreen;
use crate::math::{Vec3, vec3};
use crate::render::gpu::{self, Look, Reads, see};
use crate::render::renderer::{Camera, Renderer, Target, camera_matrix};
use crate::rhythm::spectrum::Levels;
use bytemuck::{Pod, Zeroable};
use wgpu::*;

pub const MOST_BALLS: usize = 24;
/// Seconds.
pub const BREAK_LASTS: f32 = 0.6;

const SKY: u32 = 512;
const SKY_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const STILL: (u32, u32) = (1600, 900);
const ROCKS: u32 = 70;
const PIECES: u32 = 48;
const BARS: u32 = 220;

/// How one orb looks at this instant.
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub center: Vec3,
    pub radius: f32,
    pub hold: bool,
    pub held: bool,
    /// By shots.
    pub covered: bool,
    pub missed: bool,
    pub opacity: f32,
    /// The timing ring: 1 when the orb appears, 0 at its timing.
    pub ring: Option<f32>,
    /// How much of the hold, from 0 to 1.
    pub left: f32,
    /// Seconds.
    pub broken_for: Option<f32>,
}

impl Default for Ball {
    fn default() -> Self {
        Self {
            center: Vec3::default(),
            radius: 0.0,
            hold: false,
            held: false,
            covered: false,
            missed: false,
            opacity: 1.0,
            ring: None,
            left: 1.0,
            broken_for: None,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    vp: [f32; 16],
    eye: [f32; 4],
    ahead: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    area: [f32; 4],
    balls: [[f32; 12]; MOST_BALLS],
    music: Levels,
}

/// What draws the place, for one kind of image.
struct Programs {
    sky: RenderPipeline,
    music: RenderPipeline,
    rocks: RenderPipeline,
    floor: RenderPipeline,
    walls: RenderPipeline,
}

impl Programs {
    fn place(&self, pass: &mut RenderPass) {
        for (how, corners, copies) in [
            (&self.sky, 3, 1),
            (&self.music, 12, BARS),
            (&self.rocks, 36, ROCKS),
            (&self.floor, 6, 1),
            (&self.walls, 18, 1),
        ] {
            pass.set_pipeline(how);
            pass.draw(0..corners, 0..copies);
        }
    }
}

pub struct SpaceScene {
    wall: WallScreen,
    shader: ShaderModule,
    layout: BindGroupLayout,
    numbers: BindGroup,
    reads_sky: BindGroupLayout,
    sky: BindGroup,
    world: Programs,
    balls: RenderPipeline,
    pieces: RenderPipeline,
    still: Option<TextureView>,
}

fn with(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn onto(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::BLACK),
            store: StoreOp::Store,
        },
    })
}

impl SpaceScene {
    pub fn new(v: &mut Renderer, wall: WallScreen) -> Self {
        let (layout, numbers) = v.moving(size_of::<Numbers>() as u64);
        let d = v.device.clone();
        let text = [include_str!("tone.wgsl"), include_str!("space.wgsl")].concat();
        let shader = gpu::shader(&d, "space", &text);
        let reads_sky = gpu::layout(&d, "space", &[Reads::Cube, Reads::Mixes]);
        let cube = d.create_texture(&TextureDescriptor {
            label: Some("space"),
            size: Extent3d {
                width: SKY,
                height: SKY,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: SKY_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = cube.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            label: Some("space"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let sky = [see(&view), BindingResource::Sampler(&sampler)];
        let sky = gpu::group(&d, "space", &reads_sky, &sky);
        let groups = [&layout, &reads_sky];
        let make = |vertex, pixel, format, depth, blends| {
            Self::program(&d, &shader, &groups, (vertex, pixel), format, depth, blends)
        };
        // over the floor even where it would hide them: every orb can always be seen and shot
        let ignores = gpu::depth(false, CompareFunction::Always);
        let s = Self {
            world: Self::programs(&d, &shader, &groups, gpu::WORLD),
            balls: make("vs_balls", "ps_balls", gpu::WORLD, ignores.clone(), true),
            pieces: make("vs_pieces", "ps_pieces", gpu::WORLD, ignores, true),
            wall,
            sky,
            still: None,
            numbers,
            layout,
            reads_sky,
            shader,
        };
        s.paint_sky(v, &cube);
        s
    }

    fn program(
        d: &Device,
        shader: &ShaderModule,
        groups: &[&BindGroupLayout],
        (vertex, pixel): (&str, &str),
        format: TextureFormat,
        depth: Option<DepthStencilState>,
        blends: bool,
    ) -> RenderPipeline {
        let look = Look {
            name: pixel,
            shader,
            vertex,
            pixel: Some(pixel),
            groups,
            buffers: &[],
            targets: &[(format, blends.then_some(gpu::ADDED))],
            depth,
            strip: false,
            cull: None,
            unclipped: false,
        };
        gpu::pipeline(d, &look)
    }

    fn programs(
        d: &Device,
        shader: &ShaderModule,
        groups: &[&BindGroupLayout],
        format: TextureFormat,
    ) -> Programs {
        let make =
            |names, depth, blends| Self::program(d, shader, groups, names, format, depth, blends);
        let ignores = gpu::depth(false, CompareFunction::Always);
        let writes = gpu::depth(true, CompareFunction::Greater);
        let reads = gpu::depth(false, CompareFunction::Greater);
        Programs {
            sky: make(("vs_full", "ps_sky"), ignores.clone(), false),
            music: make(("vs_music", "ps_music"), ignores, true),
            rocks: make(("vs_rocks", "ps_rocks"), writes.clone(), false),
            floor: make(("vs_floor", "ps_floor"), writes, false),
            walls: make(("vs_walls", "ps_walls"), reads, true),
        }
    }

    fn paint_sky(&self, v: &mut Renderer, cube: &wgpu::Texture) {
        let d = v.device.clone();
        let names = ("vs_full", "ps_paint");
        let paint = Self::program(
            &d,
            &self.shader,
            &[&self.layout],
            names,
            SKY_FORMAT,
            None,
            false,
        );
        for face in 0..6 {
            let mut n = Numbers::zeroed();
            n.right[3] = face as f32;
            let at = v.put(&n);
            let view = cube.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: face,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let mut pass = v.encoder().begin_render_pass(&RenderPassDescriptor {
                label: Some("sky of space"),
                color_attachments: &[onto(&view)],
                ..Default::default()
            });
            pass.set_pipeline(&paint);
            pass.set_bind_group(0, &self.numbers, &[at]);
            pass.draw(0..3, 0..1);
        }
    }

    fn numbers_for(&self, cam: &Camera, aspect: f32, exposure: f32, time: f64) -> Numbers {
        let (sy, cy) = cam.yaw.sin_cos();
        let (sp, cp) = cam.tilt.sin_cos();
        // as in camera_matrix
        let ty = (cam.fov_h * 0.008_726_646).tan() * 9.0 / 16.0;
        let tx = ty * aspect;
        let (a, b) = (self.wall.ground.min, self.wall.ground.max);
        Numbers {
            vp: camera_matrix(cam, aspect),
            eye: with(cam.eye, (time % 3600.0) as f32),
            ahead: with(vec3(cy * cp, sy * cp, sp), exposure),
            right: with(vec3(-sy, cy, 0.0) * tx, 0.0),
            up: with(vec3(-cy * sp, -sy * sp, cp) * ty, self.wall.area.center.x),
            area: [a.x, a.y, b.x, b.y],
            ..Numbers::zeroed()
        }
    }

    /// `music`: how strong the sound is now, for the equalizer on the horizon.
    pub fn draw_place(
        &self,
        v: &mut Renderer,
        cam: &Camera,
        exposure: f32,
        time: f64,
        music: &Levels,
    ) {
        let n = self.numbers_for(cam, v.aspect(), exposure, time);
        let at = v.put(&Numbers { music: *music, ..n });
        v.draw_on(Target::World);
        let pass = v.pass();
        pass.set_bind_group(0, &self.numbers, &[at]);
        pass.set_bind_group(1, &self.sky, &[]);
        self.world.place(pass);
    }

    /// The last one on top.
    pub fn draw_balls(
        &self,
        v: &mut Renderer,
        cam: &Camera,
        exposure: f32,
        time: f64,
        balls: &[Ball],
    ) {
        if balls.is_empty() {
            return;
        }
        let one = |b: bool| f32::from(u8::from(b));
        let mut n = self.numbers_for(cam, v.aspect(), exposure, time);
        for (to, b) in n.balls.iter_mut().zip(balls) {
            *to = [
                b.center.x,
                b.center.y,
                b.center.z,
                b.radius,
                one(b.hold),
                b.opacity,
                b.ring.unwrap_or(-1.0),
                b.left,
                one(b.held),
                one(b.covered),
                b.broken_for.unwrap_or(-1.0),
                one(b.missed),
            ];
        }
        let count = balls.len().min(MOST_BALLS) as u32;
        let at = v.put(&n);
        v.draw_on(Target::World);
        let pass = v.pass();
        pass.set_bind_group(0, &self.numbers, &[at]);
        pass.set_bind_group(1, &self.sky, &[]);
        pass.set_pipeline(&self.balls);
        pass.draw(0..6, 0..count);
        pass.set_pipeline(&self.pieces);
        pass.draw(0..PIECES * 3, 0..count);
    }

    /// The place seen straight ahead, cut exactly where the orbs can be: the background of the editor. Painted the first time.
    pub fn still(&mut self, v: &mut Renderer) -> TextureView {
        if let Some(s) = &self.still {
            return s.clone();
        }
        let d = v.device.clone();
        let (w, h) = STILL;
        let make = |name, format| {
            let t = gpu::target(&d, name, format, w, h);
            t.create_view(&Default::default())
        };
        let work = make("still of space", gpu::SCREEN);
        let depth = make("depth of the still", gpu::DEPTH);
        let image = make("background of the editor", TextureFormat::Rgba8Unorm);
        let groups = [&self.layout, &self.reads_sky];
        let programs = Self::programs(&d, &self.shader, &groups, gpu::SCREEN);
        let area = self.wall.area;
        let cam = Camera {
            eye: vec3(0.0, area.center.y, area.center.z),
            yaw: 0.0,
            tilt: 0.0,
            fov_h: 2.0 * (area.width / 2.0 / area.center.x).atan() * 57.295_78,
            ..Default::default()
        };
        let at = v.put(&self.numbers_for(&cam, w as f32 / h as f32, 1.0, 0.0));
        let mut pass = v.encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("still of space"),
            color_attachments: &[onto(&work)],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(0.0),
                    store: StoreOp::Discard,
                }),
                stencil_ops: Some(Operations {
                    load: LoadOp::Clear(0),
                    store: StoreOp::Discard,
                }),
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.numbers, &[at]);
        pass.set_bind_group(1, &self.sky, &[]);
        programs.place(&mut pass);
        drop(pass);
        let reads = gpu::layout(&d, "still", &[Reads::Points]);
        let names = ("vs_full", "ps_still");
        let show = Self::program(
            &d,
            &self.shader,
            &[&reads],
            names,
            TextureFormat::Rgba8Unorm,
            None,
            false,
        );
        let mut pass = v.encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("background of the editor"),
            color_attachments: &[onto(&image)],
            ..Default::default()
        });
        pass.set_pipeline(&show);
        pass.set_bind_group(0, &gpu::group(&d, "still", &reads, &[see(&work)]), &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.still.insert(image).clone()
    }
}

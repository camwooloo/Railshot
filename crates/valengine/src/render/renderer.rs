//! The image: the light of the world, its depth, the tone curve, the halo around bright things, and what ends in the window.
use crate::math::*;
use crate::render::gpu::{self, DEPTH, Look, Reads, SCREEN, Shared, WORLD, group, layout, see};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use wgpu::*;

/// `line`: how much the grid lightens (or darkens) the color; GLOWS: no grid, the block shines with its color.
pub const GLOWS: f32 = -2.0;

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub shape: Box3,
    pub color: Vec3,
    pub line: f32,
    /// What it is made of (EAresSurfaceType); 1: concrete.
    pub surface: u8,
}

impl Block {
    pub fn new(shape: Box3, color: Vec3) -> Self {
        Self {
            shape,
            color,
            line: -0.35,
            surface: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub yaw: f32,
    pub tilt: f32,
    pub fov_h: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Vec3::default(),
            yaw: 0.0,
            tilt: 0.0,
            fov_h: 103.0,
        }
    }
}

/// The numbers that repeat the light of the game. Nobody changes them: they are not in the settings.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub sun: f32,
    pub ambient: f32,
    pub exposure: f32,
    pub bloom: f32,
    /// 1 is a map as it was baked; above it, more light from the sky, and what was baked black is lit too.
    pub open: f32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            sun: 1.0,
            ambient: 1.0,
            exposure: 1.0,
            bloom: 1.0,
            open: 1.0,
        }
    }
}

/// View and projection matrix with reversed depth (1 near, 0 far), row by row.
pub fn camera_matrix(cam: &Camera, aspect: f32) -> [f32; 16] {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.tilt.sin_cos();
    let f = vec3(cy * cp, sy * cp, sp);
    let r = vec3(-sy, cy, 0.0);
    let u = vec3(-cy * sp, -sy * sp, cp);
    // The horizontal FOV applies to 16:9; wider screens see more.
    #[allow(clippy::excessive_precision)]
    let ty = (cam.fov_h * 0.00872664626).tan() * 9.0 / 16.0;
    let (tx, nearby, o) = (ty * aspect, 5.0, cam.eye);
    #[rustfmt::skip]
    let m = [
        r.x / tx, r.y / tx, r.z / tx, -dot(r, o) / tx,
        u.x / ty, u.y / ty, u.z / ty, -dot(u, o) / ty,
        0.0, 0.0, 0.0, nearby,
        f.x, f.y, f.z, -dot(f, o),
    ];
    m
}

/// The tone curve: of the game, none (studies) or the long one of the rhythm mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Finish {
    #[default]
    Game,
    Raw,
    Soft,
}

/// The room of the Collection, over everything that was drawn; what comes later is in it.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    /// Behind the skin.
    pub picture: Option<&'a TextureView>,
    /// How much of the picture, from 0 to 1.
    pub seen: f32,
    /// How far to the right of the middle, in units of a screen of 1080 lines.
    pub aside: f32,
    /// The dark sides and the lines on the floor, from 0 to 1.
    pub panels: f32,
    pub platform: f32,
    /// 1: the world is not seen behind it.
    pub cover: f32,
    pub time: f32,
}

impl Default for Room<'_> {
    fn default() -> Self {
        Self {
            picture: None,
            seen: 1.0,
            aside: 0.0,
            panels: 0.0,
            platform: 0.0,
            cover: 1.0,
            time: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Numbers {
    vp: [f32; 16],
    bmin: [f32; 4],
    bmax: [f32; 4],
    color: [f32; 4],
    sun: [f32; 4],
    light: [f32; 4],
}

const FLASHES: usize = 6;

/// An image with what it is drawn on and read by.
struct Image {
    texture: Texture,
    view: TextureView,
}

impl Image {
    fn new(device: &Device, name: &str, format: TextureFormat, w: u32, h: u32) -> Self {
        let texture = gpu::target(device, name, format, w, h);
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }
}

/// Everything that has the size of the screen.
struct Images {
    world: Image,
    copy: Image,
    screen: Image,
    no_halo: Image,
    depth: Image,
    depth_copy: Image,
    /// Only the depth, and only the mask, to read.
    depth_reads: TextureView,
    copy_reads: TextureView,
    mark_reads: TextureView,
    flash: Vec<[Image; 3]>,
    /// The screen, to be stretched; none when it has the size of the window.
    shown: Option<Image>,
    down: Vec<BindGroup>,
    /// Of the first step, with what has no halo.
    down_masked: BindGroup,
    blur: Vec<[BindGroup; 2]>,
    finish: BindGroup,
    stretch: Option<BindGroup>,
}

/// Where the next thing is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// Only its depth, before its colors: what ends up covered costs no light.
    Depth,
    World,
    /// The same, and the depth can be read by what is drawn. Nothing can write it.
    WorldReads,
    /// Colors as the screen shows them, over the depth of the world.
    Screen,
}

/// Numbers and corners that only count for one frame. They are all sent together, before the frame is drawn.
struct Pool {
    buffer: Buffer,
    data: Vec<u8>,
    align: usize,
}

impl Pool {
    fn new(device: &Device, name: &str, size: u64, align: usize, usage: BufferUsages) -> Self {
        Self {
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some(name),
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            data: Vec::new(),
            align,
        }
    }

    /// Where it ends up. What no longer fits lands on the first place: a wrong picture for one frame, which never happens in practice.
    fn put(&mut self, bytes: &[u8]) -> u32 {
        let at = self.data.len().next_multiple_of(self.align);
        if (at + bytes.len().next_multiple_of(self.align)) as u64 > self.buffer.size() {
            debug_assert!(false, "too much for one frame");
            return 0;
        }
        self.data.resize(at, 0);
        self.data.extend_from_slice(bytes);
        at as u32
    }

    fn send(&mut self, queue: &Queue) {
        let whole = self.data.len().next_multiple_of(4);
        self.data.resize(whole, 0);
        if whole > 0 {
            queue.write_buffer(&self.buffer, 0, &self.data);
        }
        self.data.clear();
    }
}

struct Looks {
    layout: BindGroupLayout,
    block: RenderPipeline,
    to_screen: RenderPipeline,
    from_screen: RenderPipeline,
    room: RenderPipeline,
    downscale: RenderPipeline,
    blur: RenderPipeline,
    finish: RenderPipeline,
    stretch: RenderPipeline,
}

pub struct Renderer {
    /// Background color, in linear light.
    pub sky: [f64; 4],
    pub device: Device,
    pub queue: Queue,
    pub shared: Shared,
    /// Of what the window shows.
    pub format: TextureFormat,
    looks: Looks,
    images: Images,
    numbers: Pool,
    corners: Pool,
    moving: HashMap<u64, (BindGroupLayout, BindGroup)>,
    encoder: Option<CommandEncoder>,
    pass: Option<(Target, RenderPass<'static>)>,
    target: Target,
    clear_color: bool,
    clear_depth: bool,
    w: u32,
    h: u32,
    screen: (u32, u32),
    window: (u32, u32),
    asked: (u32, u32),
    scale: f32,
    stretches_world: bool,
    /// This frame has something without halo.
    no_halo: bool,
}

impl Renderer {
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat, w: u32, h: u32) -> Self {
        let text = concat!(include_str!("tone.wgsl"), include_str!("renderer.wgsl"));
        let shader = gpu::shader(device, "renderer", text);
        let size = size_of::<Numbers>() as u64;
        let reads = layout(
            device,
            "renderer",
            &[
                Reads::Moving(size),
                Reads::Picture,
                Reads::Picture,
                Reads::Mixes,
            ],
        );
        let moving = layout(device, "block", &[Reads::Moving(size)]);
        let block = Look {
            name: "block",
            shader: &shader,
            vertex: "vs",
            pixel: Some("ps"),
            groups: &[&moving],
            buffers: &[],
            targets: &[(WORLD, None)],
            depth: gpu::depth(true, CompareFunction::Greater),
            strip: false,
            cull: None,
            unclipped: false,
        };
        let whole = |name: &str, pixel: &str, targets: &[(TextureFormat, Option<BlendState>)]| {
            gpu::pipeline(
                device,
                &Look {
                    name,
                    vertex: "vs_whole",
                    pixel: Some(pixel),
                    groups: &[&reads],
                    targets,
                    depth: None,
                    ..block.clone()
                },
            )
        };
        let looks = Looks {
            block: gpu::pipeline(device, &block),
            to_screen: whole("to screen", "ps_to_screen", &[(SCREEN, None)]),
            from_screen: whole(
                "from screen",
                "ps_from_screen",
                &[(WORLD, None), (TextureFormat::R8Unorm, None)],
            ),
            room: whole("room", "ps_room", &[(WORLD, None)]),
            downscale: whole("downscale", "ps_downscale", &[(WORLD, None)]),
            blur: whole("blur", "ps_blur", &[(WORLD, None)]),
            finish: whole("finish", "ps_finish", &[(format, None)]),
            stretch: whole("stretch", "ps_stretch", &[(format, None)]),
            layout: reads,
        };
        let shared = Shared::new(device);
        let limits = device.limits();
        let align = limits
            .min_uniform_buffer_offset_alignment
            .max(limits.min_storage_buffer_offset_alignment) as usize;
        let numbers = Pool::new(
            device,
            "numbers of the frame",
            4 << 20,
            align,
            BufferUsages::UNIFORM | BufferUsages::STORAGE,
        );
        let corners = Pool::new(
            device,
            "corners of the frame",
            16 << 20,
            align,
            BufferUsages::VERTEX | BufferUsages::INDEX | BufferUsages::STORAGE,
        );
        let window = (w.max(1), h.max(1));
        let images = Images::new(
            device,
            &shared,
            &looks.layout,
            &numbers.buffer,
            format,
            window,
            window,
            window,
        );
        Self {
            sky: [0.45, 0.6, 0.78, 1.0],
            device: device.clone(),
            queue: queue.clone(),
            shared,
            format,
            looks,
            images,
            numbers,
            corners,
            moving: HashMap::new(),
            encoder: None,
            pass: None,
            target: Target::World,
            clear_color: false,
            clear_depth: false,
            w: window.0,
            h: window.1,
            screen: window,
            window,
            asked: (0, 0),
            scale: 1.0,
            stretches_world: false,
            no_halo: false,
        }
    }

    /// The size of the window.
    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 || (w, h) == self.window {
            return;
        }
        self.window = (w, h);
        self.renew();
    }

    /// The image has three sizes. The interface is drawn on the screen, which is what the person chose, and then stretched to the
    /// window; the world has as many pixels as the screen times `scale`. `stretches_world`: the world is stretched with the interface;
    /// without it, only the interface is, and the world keeps its shape and all that is seen of it. 0 x 0: the size of the window.
    pub fn show(&mut self, w: u32, h: u32, scale: f32, stretches_world: bool) {
        self.stretches_world = stretches_world;
        if (w, h) == self.asked && scale == self.scale {
            return;
        }
        self.asked = (w, h);
        self.scale = scale;
        self.renew();
    }

    fn renew(&mut self) {
        self.screen = if self.asked.0 > 0 && self.asked.1 > 0 {
            self.asked
        } else {
            self.window
        };
        self.w = ((self.screen.0 as f32 * self.scale).round() as u32).max(1);
        self.h = ((self.screen.1 as f32 * self.scale).round() as u32).max(1);
        self.images = Images::new(
            &self.device,
            &self.shared,
            &self.looks.layout,
            &self.numbers.buffer,
            self.format,
            (self.w, self.h),
            self.screen,
            self.window,
        );
    }

    pub fn screen_size(&self) -> (f32, f32) {
        (self.screen.0 as f32, self.screen.1 as f32)
    }

    pub fn window_size(&self) -> (f32, f32) {
        (self.window.0 as f32, self.window.1 as f32)
    }

    /// Of the image of the world, in pixels.
    pub fn size(&self) -> (f32, f32) {
        (self.w as f32, self.h as f32)
    }

    pub fn is_stretched(&self) -> bool {
        self.screen != self.window
    }

    /// The shape of what is seen of the world, which is not always the one of its pixels.
    pub fn aspect(&self) -> f32 {
        let (w, h) = if self.stretches_world {
            self.screen_size()
        } else {
            self.window_size()
        };
        w / h.max(1.0)
    }

    // ---- What is drawn on, and with which numbers

    pub fn encoder(&mut self) -> &mut CommandEncoder {
        self.pass = None;
        self.encoder
            .get_or_insert_with(|| self.device.create_command_encoder(&Default::default()))
    }

    /// For the numbers of every draw: they change place in one buffer, which costs less than a buffer for each.
    pub fn moving(&mut self, size: u64) -> (BindGroupLayout, BindGroup) {
        self.moving
            .entry(size)
            .or_insert_with(|| {
                let l = layout(&self.device, "moving", &[Reads::Moving(size)]);
                let b = BindingResource::Buffer(BufferBinding {
                    buffer: &self.numbers.buffer,
                    offset: 0,
                    size: std::num::NonZeroU64::new(size),
                });
                let g = group(&self.device, "moving", &l, &[b]);
                (l, g)
            })
            .clone()
    }

    /// Numbers for the shaders, for this frame. Gives back where they are.
    pub fn put<T: Pod>(&mut self, numbers: &T) -> u32 {
        self.numbers.put(bytemuck::bytes_of(numbers))
    }

    /// Corners, places or lists for this frame, in the buffer `frame_corners`.
    pub fn put_corners<T: Pod>(&mut self, all: &[T]) -> u64 {
        u64::from(self.corners.put(bytemuck::cast_slice(all)))
    }

    pub fn frame_corners(&self) -> &Buffer {
        &self.corners.buffer
    }

    pub fn frame_numbers(&self) -> &Buffer {
        &self.numbers.buffer
    }

    pub fn target(&self) -> Target {
        self.target
    }

    pub fn draw_on(&mut self, target: Target) {
        self.target = target;
    }

    /// What is drawn now. It goes on for as long as the target stays the same.
    pub fn pass(&mut self) -> &mut RenderPass<'static> {
        let colors = self.target != Target::Depth;
        let fresh = self.clear_color && colors || self.clear_depth;
        if fresh || self.pass.as_ref().is_none_or(|p| p.0 != self.target) {
            self.pass = None;
            let encoder = self
                .encoder
                .get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
            let [r, g, b, a] = self.sky;
            let i = &self.images;
            let load = if colors && std::mem::take(&mut self.clear_color) {
                LoadOp::Clear(Color { r, g, b, a })
            } else {
                LoadOp::Load
            };
            let fresh = std::mem::take(&mut self.clear_depth);
            let reads = self.target == Target::WorldReads;
            let color = [Some(RenderPassColorAttachment {
                view: if self.target == Target::Screen {
                    &i.screen.view
                } else {
                    &i.world.view
                },
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load,
                    store: StoreOp::Store,
                },
            })];
            let pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("world"),
                color_attachments: if colors { &color } else { &[] },
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &i.depth.view,
                    depth_ops: (!reads).then_some(Operations {
                        load: if fresh {
                            LoadOp::Clear(0.0)
                        } else {
                            LoadOp::Load
                        },
                        store: StoreOp::Store,
                    }),
                    stencil_ops: (!reads).then_some(Operations {
                        load: if fresh {
                            LoadOp::Clear(0)
                        } else {
                            LoadOp::Load
                        },
                        store: StoreOp::Store,
                    }),
                }),
                ..Default::default()
            });
            self.pass = Some((self.target, pass.forget_lifetime()));
        }
        &mut self.pass.as_mut().unwrap().1
    }

    /// Clears the image of the world and its depth, and draws on them from now on.
    pub fn targets(&mut self) {
        self.no_halo = false;
        self.clear_color = true;
        self.clear_depth = true;
        self.target = Target::World;
        self.pass = None;
    }

    pub fn clear_depth(&mut self) {
        self.clear_depth = true;
    }

    /// The depth of the world, for what is drawn on `Target::WorldReads`.
    pub fn depth(&self) -> &TextureView {
        &self.images.depth_reads
    }

    /// Copy of what was already drawn this frame, for the materials that distort the background.
    pub fn copy_scene(&mut self) -> TextureView {
        self.pass();
        let (from, to) = (
            self.images.world.texture.clone(),
            self.images.copy.texture.clone(),
        );
        self.encoder().copy_texture_to_texture(
            from.as_image_copy(),
            to.as_image_copy(),
            from.size(),
        );
        self.images.copy.view.clone()
    }

    /// The depth and the mask (weapon or hands) of what was already drawn, for the effects.
    pub fn copy_depth(&mut self) -> (TextureView, TextureView) {
        self.pass();
        let (from, to) = (
            self.images.depth.texture.clone(),
            self.images.depth_copy.texture.clone(),
        );
        self.encoder().copy_texture_to_texture(
            from.as_image_copy(),
            to.as_image_copy(),
            from.size(),
        );
        (
            self.images.copy_reads.clone(),
            self.images.mark_reads.clone(),
        )
    }

    // ---- What happens to the whole image

    fn step(
        &mut self,
        name: &str,
        pipeline: &RenderPipeline,
        group: &BindGroup,
        targets: &[(&TextureView, bool)],
        numbers: &Numbers,
    ) {
        let at = self.put(numbers);
        let colors: Vec<_> = targets
            .iter()
            .map(|&(view, whole)| {
                Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        // everything is drawn over: what was there does not need to be read
                        load: if whole {
                            LoadOp::Clear(Color::TRANSPARENT)
                        } else {
                            LoadOp::Load
                        },
                        store: StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = self.encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some(name),
            color_attachments: &colors,
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[at]);
        pass.draw(0..3, 0..1);
    }

    fn reads(&self, a: Option<&TextureView>, b: Option<&TextureView>) -> BindGroup {
        reads(
            &self.device,
            &self.shared,
            &self.looks.layout,
            &self.numbers.buffer,
            a,
            b,
        )
    }

    /// Intensity 1.25 and threshold -0.5: read from the Ascent image volume. Sizes, tints and scale 4 are Unreal's default values,
    /// which Ascent does not change.
    fn flash(&mut self, exposure: f32) {
        const SIZE: [f32; FLASHES] = [0.3, 1.0, 2.0, 10.0, 30.0, 64.0];
        const TINT: [f32; FLASHES] = [0.3465, 0.138, 0.1176, 0.066, 0.066, 0.061];
        let (down, blur) = (self.looks.downscale.clone(), self.looks.blur.clone());
        let size = |n: usize| {
            [
                1.0 / (self.w >> (n + 1)).max(1) as f32,
                1.0 / (self.h >> (n + 1)).max(1) as f32,
                0.0,
                0.0,
            ]
        };
        let sizes: [_; FLASHES] = std::array::from_fn(size);
        for (n, bmin) in sizes.into_iter().enumerate() {
            let c = Numbers {
                bmin,
                light: [if n == 0 { 1.0 } else { 0.0 }, 0.0, exposure, 0.0],
                ..Default::default()
            };
            let from = if n == 0 && self.no_halo {
                self.images.down_masked.clone()
            } else {
                self.images.down[n].clone()
            };
            let to = self.images.flash[n][0].view.clone();
            self.step("halo", &down, &from, &[(&to, true)], &c);
        }
        for n in (0..FLASHES).rev() {
            let bmin = sizes[n];
            let wide = clamp(
                SIZE[n] * 4.0 * 0.005 * self.w as f32 / (2 << n) as f32,
                1.0,
                32.0,
            );
            let mut c = Numbers {
                bmin,
                bmax: [bmin[0], 0.0, wide, 0.0],
                color: [1.0; 4],
                ..Default::default()
            };
            let [across, down] = self.images.blur[n].clone();
            let to = self.images.flash[n][1].view.clone();
            self.step("halo", &blur, &across, &[(&to, true)], &c);
            c.bmax = [0.0, bmin[1], wide, 0.0];
            c.color = [TINT[n] * 1.25 / FLASHES as f32; 4];
            c.sun[0] = if n + 1 < FLASHES { 1.0 } else { 0.0 };
            let to = self.images.flash[n][2].view.clone();
            self.step("halo", &blur, &down, &[(&to, true)], &c);
        }
    }

    /// Where the interface is drawn, after `close`: the window, or the screen that will be stretched to it.
    pub fn shown<'a>(&'a self, window: &'a TextureView) -> &'a TextureView {
        self.images.shown.as_ref().map_or(window, |s| &s.view)
    }

    /// Draws the interface over what `close` left.
    pub fn interface(&mut self, window: &TextureView) -> RenderPass<'static> {
        let to = self.shown(window).clone();
        let pass = self.encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("interface"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &to,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.forget_lifetime()
    }

    /// The tone curve and copy to the window; after this, only the interface.
    pub fn close(&mut self, window: &TextureView, exposure: f32, finish: Finish, glow: f32) {
        self.pass();
        let glow = if finish == Finish::Raw {
            0.0
        } else {
            glow.max(0.0)
        };
        if glow > 0.0 {
            self.flash(exposure);
        }
        let other = (self.w, self.h) != self.screen;
        let c = Numbers {
            bmin: [
                1.0 / self.screen.0 as f32,
                1.0 / self.screen.1 as f32,
                0.0,
                0.0,
            ],
            bmax: [
                self.w as f32,
                self.h as f32,
                f32::from(u8::from(other)),
                0.0,
            ],
            light: [0.0, glow, exposure, finish as u8 as f32],
            ..Default::default()
        };
        let (pipeline, group) = (self.looks.finish.clone(), self.images.finish.clone());
        let to = self.shown(window).clone();
        self.step("finish", &pipeline, &group, &[(&to, true)], &c);
    }

    fn whole_numbers(&self, exposure: f32) -> Numbers {
        Numbers {
            bmin: [1.0 / self.w as f32, 1.0 / self.h as f32, 0.0, 0.0],
            sun: [0.0, 1.0, 0.0, 0.0],
            light: [0.0, 0.0, exposure, 0.0],
            ..Default::default()
        }
    }

    /// Between this and `end_screen_colors`, what is drawn shows its own color on the screen, cut at white: the tone curve does not
    /// touch it and it has no halo. Whatever comes later still goes over it.
    pub fn begin_screen_colors(&mut self, exposure: f32) {
        let copy = self.copy_scene();
        let group = self.reads(Some(&copy), None);
        let (pipeline, to) = (
            self.looks.to_screen.clone(),
            self.images.screen.view.clone(),
        );
        let c = self.whole_numbers(exposure);
        self.step("to screen", &pipeline, &group, &[(&to, true)], &c);
        self.target = Target::Screen;
    }

    pub fn end_screen_colors(&mut self, exposure: f32) {
        self.no_halo = true;
        let i = &self.images;
        let group = self.reads(Some(&i.screen.view), Some(&i.copy.view));
        let (world, mask) = (i.world.view.clone(), i.no_halo.view.clone());
        let pipeline = self.looks.from_screen.clone();
        let c = self.whole_numbers(exposure);
        self.step(
            "from screen",
            &pipeline,
            &group,
            &[(&world, false), (&mask, true)],
            &c,
        );
        self.target = Target::World;
    }

    pub fn room(&mut self, r: &Room, exposure: f32) {
        let behind = (r.cover < 1.0).then(|| self.copy_scene());
        let group = self.reads(r.picture, behind.as_ref());
        let mut c = self.whole_numbers(exposure);
        c.color = [
            if r.picture.is_some() { r.seen } else { 0.0 },
            r.aside,
            r.panels,
            r.platform,
        ];
        c.sun = [r.time, r.cover, 0.0, 0.0];
        let (pipeline, to) = (self.looks.room.clone(), self.images.world.view.clone());
        self.step("room", &pipeline, &group, &[(&to, true)], &c);
        self.clear_color = false;
        self.clear_depth = true;
        self.target = Target::World;
    }

    pub fn draw(&mut self, blocks: &[Block], cam: &Camera, light: &Light) {
        self.targets();
        self.draw_more(blocks, cam, light);
    }

    /// Blocks in a world that is already drawn.
    pub fn draw_more(&mut self, blocks: &[Block], cam: &Camera, light: &Light) {
        let (_, group) = self.moving(size_of::<Numbers>() as u64);
        let pipeline = self.looks.block.clone();
        self.pass().set_pipeline(&pipeline);
        let of = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let mut c = Numbers {
            vp: camera_matrix(cam, self.aspect()),
            sun: [-0.5, 0.35, 0.8, 0.0],
            light: [light.sun, light.ambient, 0.0, 0.0],
            ..Default::default()
        };
        for b in blocks {
            c.bmin = of(b.shape.min, 0.0);
            c.bmax = of(b.shape.max, 0.0);
            c.color = of(b.color, b.line);
            let at = self.put(&c);
            let pass = self.pass();
            pass.set_bind_group(0, &group, &[at]);
            pass.draw(0..36, 0..1);
        }
    }

    /// The last thing of the frame, with the interface already on the screen. Sends everything to the graphics card.
    pub fn end(&mut self, window: &TextureView) {
        if let Some(group) = self.images.stretch.clone() {
            let c = Numbers {
                bmin: [
                    1.0 / self.window.0 as f32,
                    1.0 / self.window.1 as f32,
                    0.0,
                    0.0,
                ],
                ..Default::default()
            };
            let pipeline = self.looks.stretch.clone();
            self.step("stretch", &pipeline, &group, &[(window, true)], &c);
        }
        self.pass = None;
        self.numbers.send(&self.queue);
        self.corners.send(&self.queue);
        if let Some(e) = self.encoder.take() {
            self.queue.submit([e.finish()]);
        }
    }
}

fn reads(
    device: &Device,
    shared: &Shared,
    layout: &BindGroupLayout,
    numbers: &Buffer,
    a: Option<&TextureView>,
    b: Option<&TextureView>,
) -> BindGroup {
    let c = BindingResource::Buffer(BufferBinding {
        buffer: numbers,
        offset: 0,
        size: std::num::NonZeroU64::new(size_of::<Numbers>() as u64),
    });
    let see_or = |v: Option<_>| see(v.unwrap_or(&shared.nothing));
    let with = [
        c,
        see_or(a),
        see_or(b),
        BindingResource::Sampler(&shared.edge),
    ];
    group(device, "renderer", layout, &with)
}

impl Images {
    fn new(
        device: &Device,
        shared: &Shared,
        layout: &BindGroupLayout,
        numbers: &Buffer,
        format: TextureFormat,
        (w, h): (u32, u32),
        screen: (u32, u32),
        window: (u32, u32),
    ) -> Self {
        let image = |name, format| Image::new(device, name, format, w, h);
        let only = |i: &Image, aspect| {
            i.texture.create_view(&TextureViewDescriptor {
                aspect,
                ..Default::default()
            })
        };
        let bind = |a: &Image, b: Option<&Image>| {
            reads(
                device,
                shared,
                layout,
                numbers,
                Some(&a.view),
                b.map(|b| &b.view),
            )
        };
        let world = image("world", WORLD);
        let no_halo = image("without halo", TextureFormat::R8Unorm);
        let (depth, depth_copy) = (image("depth", DEPTH), image("depth copy", DEPTH));
        let flash: Vec<[Image; 3]> = (0..FLASHES)
            .map(|n| {
                std::array::from_fn(|_| {
                    Image::new(
                        device,
                        "halo",
                        WORLD,
                        (w >> (n + 1)).max(1),
                        (h >> (n + 1)).max(1),
                    )
                })
            })
            .collect();
        let shown =
            (screen != window).then(|| Image::new(device, "shown", format, screen.0, screen.1));
        Self {
            down: (0..FLASHES)
                .map(|n| bind(if n == 0 { &world } else { &flash[n - 1][0] }, None))
                .collect(),
            down_masked: bind(&world, Some(&no_halo)),
            blur: (0..FLASHES)
                .map(|n| {
                    [
                        bind(&flash[n][0], None),
                        bind(&flash[n][1], flash.get(n + 1).map(|f| &f[2])),
                    ]
                })
                .collect(),
            finish: bind(&world, Some(&flash[0][2])),
            stretch: shown.as_ref().map(|s| bind(s, None)),
            depth_reads: only(&depth, TextureAspect::DepthOnly),
            copy_reads: only(&depth_copy, TextureAspect::DepthOnly),
            mark_reads: only(&depth_copy, TextureAspect::StencilOnly),
            copy: image("copy of the world", WORLD),
            screen: image("screen colors", SCREEN),
            world,
            no_halo,
            depth,
            depth_copy,
            flash,
            shown,
        }
    }
}

/// What a picture of the window holds, line by line, red, green, blue and opacity. Waits for the graphics card.
pub fn read_picture(device: &Device, queue: &Queue, texture: &Texture) -> Vec<u8> {
    let (w, h) = (texture.width(), texture.height());
    let line = (w * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("picture"),
        size: u64::from(line * h),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = device.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(line),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([e.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |_| {});
    let _ = device.poll(PollType::wait_indefinitely());
    let Ok(bytes) = buffer.slice(..).get_mapped_range() else {
        return vec![0; (w * h * 4) as usize];
    };
    let mut all = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let at = (y * line) as usize;
        all.extend_from_slice(&bytes[at..at + (w * 4) as usize]);
    }
    if texture.format().remove_srgb_suffix() == TextureFormat::Bgra8Unorm {
        for p in all.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
    }
    all
}

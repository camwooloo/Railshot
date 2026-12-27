//! Our renderer: one forward pass with everything lit in place, then glow and film look.
//!
//! What keeps it fast:
//! - materials are painted into textures once at startup (`bake.wgsl`)
//! - the shadow map is redrawn only when something in the scene has moved
//! - objects with the same shape go to the graphics card as one draw call
//! - embers and dust are worked out on the graphics card, with nothing to update

use crate::assets::Style;
use crate::mesh::{DRAWN, Mesh, Vertex};
use crate::scene::{Environment, LightKind, Material, Rgb};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{Arc, mpsc};
use std::time::Instant;
use wgpu::util::DeviceExt;
use winit::window::Window;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rg11b10Ufloat;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const TEXTURE_SIZE: u32 = 1024;
const SHADOW_SIZE: u32 = 2048;
const BLOOM_LEVELS: usize = 5;
pub const MAX_LIGHTS: usize = 16;
const MAX_GLOWS: usize = 8;
pub const MAX_ELEMENTS: usize = 16;
const PARTICLES: u32 = 1500;
/// The graphics card is timed on one frame in this many, to keep the cost of measuring low.
const GPU_TIME_EVERY: u64 = 32;
pub const NEAR: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub backend: wgpu::Backends,
    pub msaa: u32,
    pub vsync: bool,
    pub latency: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            backend: wgpu::Backends::VULKAN,
            msaa: 4,
            vsync: false,
            latency: 2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrawItem {
    /// Place in the list of basic shapes, followed by the imported models.
    pub mesh: usize,
    pub material: Material,
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
    pub glow: f32,
    pub element: usize,
    pub tint: Option<Rgb>,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct LightItem {
    pub kind: LightKind,
    pub pos: Vec3,
    pub dir: Vec3,
    pub color: Vec3,
    pub range: f32,
    pub angle: f32,
    pub shadows: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub rot: Quat,
    /// Vertical field of view in radians.
    pub fov: f32,
}

impl View {
    pub fn matrix(&self, aspect: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective_infinite_reverse(self.fov, aspect, NEAR)
            * Mat4::from_rotation_translation(self.rot, self.eye).inverse()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuInstance {
    pos: [f32; 4],
    rot: [f32; 4],
    scale_glow: [f32; 4],
    tag: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuLight {
    pos_range: [f32; 4],
    color_kind: [f32; 4],
    dir_cos: [f32; 4],
    extra: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameData {
    view_proj: [[f32; 4]; 4],
    shadow_proj: [[f32; 4]; 4],
    cam: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    ambient: [f32; 4],
    mist: [f32; 4],
    misc: [f32; 4],
    room_min: [f32; 4],
    room_max: [f32; 4],
    lights: [GpuLight; MAX_LIGHTS],
    glows: [[f32; 4]; MAX_GLOWS],
    materials: [[f32; 4]; 16],
    detail: [[f32; 4]; 16],
    elements: [[f32; 4]; MAX_ELEMENTS * 3],
}

/// Tile size in metres, how metallic, how much edges wear, strength of the bumps.
const MATERIALS: [[f32; 4]; Material::ALL.len()] = [
    [3.2, 0.0, 0.35, 1.0],  // stone
    [3.6, 0.0, 0.45, 1.0],  // flagstone
    [1.25, 0.0, 0.0, 1.0],  // ember basalt
    [1.4, 1.0, 1.0, 1.0],   // steel
    [1.1, 0.85, 1.0, 1.0],  // iron
    [0.9, 1.0, 0.5, 1.0],   // gold
    [1.3, 0.0, 0.7, 1.0],   // ceramic
    [1.3, 0.0, 0.25, 1.0],  // walnut
    [0.8, 0.0, 0.3, 1.0],   // polymer
];

/// Average brightness of each material's texture, so that recolouring keeps its detail.
const BRIGHTNESS: [f32; Material::ALL.len()] = [0.055, 0.075, 0.085, 0.33, 0.085, 0.42, 0.46, 0.065, 0.5];

struct Batch {
    mesh: usize,
    instances: Range<u32>,
}

struct Targets {
    color: Option<wgpu::TextureView>,
    resolved: wgpu::TextureView,
    depth: wgpu::TextureView,
    bloom: Vec<wgpu::TextureView>,
    down_groups: Vec<wgpu::BindGroup>,
    up_groups: Vec<wgpu::BindGroup>,
    final_group: wgpu::BindGroup,
}

/// Average graphics card time in milliseconds for each part of a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct GpuTimes {
    pub scene: f32,
    pub bloom: f32,
    pub finish: f32,
}

struct GpuTimer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    period: f32,
    /// Set while a measurement is on its way back.
    waiting: Option<mpsc::Receiver<bool>>,
}

/// The interface drawn on top of the game. It is kept and redrawn until it is replaced.
pub struct Ui {
    renderer: egui_wgpu::Renderer,
    jobs: Vec<egui::ClippedPrimitive>,
    screen: egui_wgpu::ScreenDescriptor,
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// Half the width and height.
    pub fn half(&self) -> Self {
        let (w, h) = (self.width / 2, self.height / 2);
        let at = |x: u32, y: u32, c: u32| self.rgba[((y * self.width + x) * 4 + c) as usize] as u32;
        let rgba = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| (0..4).map(move |c| (x * 2, y * 2, c))))
            .map(|(x, y, c)| ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4) as u8)
            .collect();
        Self { width: w, height: h, rgba }
    }
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, self.width, self.height);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Fast);
        let mut w = e.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&self.rgba).map_err(|e| e.to_string())?;
        w.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }
}

struct Offscreen {
    target: wgpu::TextureView,
    /// Frames that the graphics card may still be working on.
    sent: VecDeque<wgpu::SubmissionIndex>,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Where frames go while there is no window to show them in.
    offscreen: Option<Offscreen>,
    pub adapter_name: String,
    pub backend: String,
    /// Seconds the last frame spent waiting for the graphics card and the screen.
    pub waited: f32,
    pub options: Options,

    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    meshes: Vec<(Range<u32>, i32)>,
    instances: wgpu::Buffer,
    instance_capacity: usize,
    batches: Vec<Batch>,
    frame_buffer: wgpu::Buffer,
    frame_layout: wgpu::BindGroupLayout,
    frame_group: wgpu::BindGroup,
    material_group: wgpu::BindGroup,
    post_buffer: wgpu::Buffer,
    post_layout: wgpu::BindGroupLayout,
    linear: wgpu::Sampler,

    scene_pipeline: wgpu::RenderPipeline,
    particle_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    bright_pipeline: wgpu::RenderPipeline,
    down_pipeline: wgpu::RenderPipeline,
    up_pipeline: wgpu::RenderPipeline,
    final_pipeline: wgpu::RenderPipeline,

    shadow_view: wgpu::TextureView,
    shadow_dirty: bool,
    has_shadow: bool,
    targets: Targets,
    data: FrameData,
    timer: Option<GpuTimer>,
    pub gpu_times: GpuTimes,
    frame: u64,
    pub ui: Ui,
    pub triangles: u32,
    pub draw_calls: u32,
    pub shadow_redraws: u64,
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
    sampled: bool,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if sampled {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

struct PipelineInfo<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    vs: &'a str,
    fs: Option<&'a str>,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    targets: &'a [Option<wgpu::ColorTargetState>],
    depth: Option<wgpu::DepthStencilState>,
    samples: u32,
    topology: wgpu::PrimitiveTopology,
    cull: Option<wgpu::Face>,
}

fn pipeline(device: &wgpu::Device, p: PipelineInfo) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(p.label),
        layout: Some(p.layout),
        vertex: wgpu::VertexState {
            module: p.module,
            entry_point: Some(p.vs),
            compilation_options: Default::default(),
            buffers: p.buffers,
        },
        primitive: wgpu::PrimitiveState { topology: p.topology, cull_mode: p.cull, ..Default::default() },
        depth_stencil: p.depth,
        multisample: wgpu::MultisampleState { count: p.samples, ..Default::default() },
        fragment: p.fs.map(|fs| wgpu::FragmentState {
            module: p.module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: p.targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn color(view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
    })
}

fn shader(device: &wgpu::Device, label: &str, code: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    })
}

fn tex_entry(binding: u32, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32, ty: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    }
}

fn buffer_entry(binding: u32, vis: wgpu::ShaderStages, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

impl Renderer {
    pub fn new(window: Arc<Window>, options: Options) -> Result<Self, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = options.backend;
        desc.flags = if cfg!(debug_assertions) { wgpu::InstanceFlags::debugging() } else { wgpu::InstanceFlags::empty() };
        let instance = wgpu::Instance::new(desc);
        let size = window.inner_size();
        let surface = instance.create_surface(window).map_err(|e| format!("no drawing surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("no graphics card found: {e}"))?;
        let info = adapter.get_info();
        let (adapter_name, backend) = (info.name.clone(), info.backend.to_string());

        let timing = wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("railshot"),
            // The light buffer is half the size of the usual format. Every desktop card can draw to it.
            required_features: adapter.features() & timing | wgpu::Features::RG11B10UFLOAT_RENDERABLE,
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| format!("the graphics card refused to start: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm]
            .into_iter()
            .find(|f| caps.formats.contains(f))
            .ok_or("this screen offers no plain 8-bit picture format")?;
        let uncapped = [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::Fifo);
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the graphics card can't draw to this window")?;
        config.format = format;
        config.present_mode = if options.vsync { wgpu::PresentMode::Fifo } else { uncapped };
        config.desired_maximum_frame_latency = options.latency;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        surface.configure(&device, &config);

        // Shapes.
        let (vertices, indices, meshes) = Self::geometry(&device, &[]);

        let uniform = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frame_buffer = uniform("frame", size_of::<FrameData>() as u64);
        let post_buffer = uniform("post", 16);
        let instance_capacity = 256;
        let instances = Self::instance_buffer(&device, instance_capacity);

        use wgpu::ShaderStages as S;
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                buffer_entry(0, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                buffer_entry(1, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Storage { read_only: true }),
            ],
        });
        let frame_group = Self::frame_group(&device, &frame_layout, &frame_buffer, &instances);

        let (tex_a, tex_b) = bake_materials(&device, &queue);
        let shadow_view = texture(&device, "shadow", (SHADOW_SIZE, SHADOW_SIZE), DEPTH, 1, true);
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("materials"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2Array),
                tex_entry(1, wgpu::TextureViewDimension::D2Array),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: S::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                sampler_entry(4, wgpu::SamplerBindingType::Comparison),
            ],
        });
        let surface_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        use wgpu::BindingResource as R;
        let material_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("materials"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: R::TextureView(&tex_a) },
                wgpu::BindGroupEntry { binding: 1, resource: R::TextureView(&tex_b) },
                wgpu::BindGroupEntry { binding: 2, resource: R::Sampler(&surface_sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: R::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 4, resource: R::Sampler(&compare) },
            ],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
                tex_entry(2, wgpu::TextureViewDimension::D2),
                buffer_entry(3, S::FRAGMENT, wgpu::BufferBindingType::Uniform),
            ],
        });

        // Pipelines.
        let common = include_str!("shaders/common.wgsl");
        let scene_shader = shader(&device, "scene", &[common, include_str!("shaders/scene.wgsl")].concat());
        let particle_shader = shader(&device, "particles", &[common, include_str!("shaders/particles.wgsl")].concat());
        let post_shader = shader(&device, "post", include_str!("shaders/post.wgsl"));
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let scene_layout = layout(&[Some(&frame_layout), Some(&material_layout)]);
        let frame_only = layout(&[Some(&frame_layout)]);
        let post_only = layout(&[Some(&post_layout)]);
        let vertex_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Uint32],
        })];
        let depth = |write, compare, bias| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias,
        };
        let samples = options.msaa;
        let hdr = [Some(wgpu::ColorTargetState::from(HDR))];
        let add = [Some(wgpu::ColorTargetState {
            format: HDR,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        })];
        let out = [Some(wgpu::ColorTargetState::from(format))];
        use wgpu::PrimitiveTopology::{TriangleList, TriangleStrip};
        let scene_pipeline = pipeline(&device, PipelineInfo {
            label: "scene", layout: &scene_layout, module: &scene_shader, vs: "vs", fs: Some("fs"),
            buffers: &vertex_layout, targets: &hdr,
            depth: Some(depth(true, wgpu::CompareFunction::GreaterEqual, Default::default())),
            samples, topology: TriangleList, cull: Some(wgpu::Face::Back),
        });
        let shadow_pipeline = pipeline(&device, PipelineInfo {
            label: "shadow", layout: &frame_only, module: &scene_shader, vs: "vs_shadow", fs: None,
            buffers: &vertex_layout, targets: &[],
            depth: Some(depth(true, wgpu::CompareFunction::LessEqual,
                wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 })),
            samples: 1, topology: TriangleList, cull: Some(wgpu::Face::Back),
        });
        let particle_pipeline = pipeline(&device, PipelineInfo {
            label: "particles", layout: &frame_only, module: &particle_shader, vs: "vs", fs: Some("fs"),
            buffers: &[], targets: &add,
            depth: Some(depth(false, wgpu::CompareFunction::GreaterEqual, Default::default())),
            samples, topology: TriangleStrip, cull: None,
        });
        let post = |label, fs, targets| pipeline(&device, PipelineInfo {
            label, layout: &post_only, module: &post_shader, vs: "vs", fs: Some(fs),
            buffers: &[], targets, depth: None, samples: 1, topology: TriangleList, cull: None,
        });
        let bright_pipeline = post("bright", "fs_bright", &hdr);
        let down_pipeline = post("down", "fs_down", &hdr);
        let up_pipeline = post("up", "fs_up", &add);
        let final_pipeline = post("final", "fs_final", &out);

        let targets = Self::make_targets(&device, &post_layout, &post_buffer, &linear, &config, samples);
        let timer = device.features().contains(timing).then(|| {
            let bytes = 6 * 8;
            GpuTimer {
                queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("timer"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 6,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("timer"),
                    size: bytes,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                read: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("timer read"),
                    size: bytes,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                period: queue.get_timestamp_period(),
                waiting: None,
            }
        });
        let ui = Ui {
            renderer: egui_wgpu::Renderer::new(&device, format, Default::default()),
            jobs: vec![],
            screen: egui_wgpu::ScreenDescriptor { size_in_pixels: [config.width, config.height], pixels_per_point: 1.0 },
        };
        let mut data = FrameData::zeroed();
        data.materials[..MATERIALS.len()].copy_from_slice(&MATERIALS);
        for (d, b) in data.detail.iter_mut().zip(BRIGHTNESS) {
            d[0] = 1.0 / b;
        }

        Ok(Self {
            surface, device, queue, config, offscreen: None, adapter_name, backend, waited: 0.0, options,
            vertices, indices, meshes, instances, instance_capacity, batches: vec![],
            frame_buffer, frame_layout, frame_group, material_group, post_buffer, post_layout, linear,
            scene_pipeline, particle_pipeline, shadow_pipeline, bright_pipeline, down_pipeline, up_pipeline, final_pipeline,
            shadow_view, shadow_dirty: true, has_shadow: false, targets, data, timer,
            gpu_times: GpuTimes::default(), frame: 0, ui, triangles: 0, draw_calls: 0, shadow_redraws: 0,
        })
    }

    fn geometry(device: &wgpu::Device, models: &[&Mesh]) -> (wgpu::Buffer, wgpu::Buffer, Vec<(Range<u32>, i32)>) {
        let basic = DRAWN.map(Mesh::of);
        let (mut vertices, mut indices, mut meshes) = (Vec::<Vertex>::new(), Vec::<u32>::new(), vec![]);
        for m in basic.iter().chain(models.iter().copied()) {
            let start = indices.len() as u32;
            meshes.push((start..start + m.indices.len() as u32, vertices.len() as i32));
            vertices.extend(&m.vertices);
            indices.extend(&m.indices);
        }
        let init = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        (
            init("vertices", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
            init("indices", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            meshes,
        )
    }

    /// Load imported models onto the graphics card. They are numbered after the basic shapes.
    pub fn set_models(&mut self, models: &[&Mesh]) {
        (self.vertices, self.indices, self.meshes) = Self::geometry(&self.device, models);
        self.batches.clear();
    }

    pub fn set_style(&mut self, style: &Style) {
        for (i, e) in style.elements.iter().take(MAX_ELEMENTS).enumerate() {
            for (j, c) in [e.deep, e.mid, e.hot].into_iter().enumerate() {
                self.data.elements[i * 3 + j] = c.linear().extend(0.0).to_array();
            }
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (capacity * size_of::<GpuInstance>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn frame_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, frame: &wgpu::Buffer, instances: &wgpu::Buffer) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: instances.as_entire_binding() },
            ],
        })
    }

    fn make_targets(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        post: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        config: &wgpu::SurfaceConfiguration,
        samples: u32,
    ) -> Targets {
        let size = (config.width, config.height);
        let color = (samples > 1).then(|| texture(device, "scene msaa", size, HDR, samples, false));
        let resolved = texture(device, "scene", size, HDR, 1, true);
        let depth = texture(device, "depth", size, DEPTH, samples, false);
        let bloom: Vec<_> = (0..BLOOM_LEVELS)
            .map(|i| texture(device, "bloom", (size.0 >> (i + 1), size.1 >> (i + 1)), HDR, 1, true))
            .collect();
        let group = |src: &wgpu::TextureView, glow: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(glow) },
                    wgpu::BindGroupEntry { binding: 3, resource: post.as_entire_binding() },
                ],
            })
        };
        // The second slot is unused on the way down and up, so any texture not being drawn to will do.
        let down_groups = (0..BLOOM_LEVELS)
            .map(|i| if i == 0 { group(&resolved, &resolved) } else { group(&bloom[i - 1], &bloom[i - 1]) })
            .collect();
        let up_groups = (1..BLOOM_LEVELS).map(|i| group(&bloom[i], &bloom[i])).collect();
        let final_group = group(&resolved, &bloom[0]);
        Targets { color, resolved, depth, bloom, down_groups, up_groups, final_group }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }
    pub fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height as f32
    }
    pub fn present_mode(&self) -> String {
        if self.offscreen.is_some() { "Offscreen".into() } else { format!("{:?}", self.config.present_mode) }
    }

    /// Draw into a picture that nobody sees, instead of the window.
    pub fn set_offscreen(&mut self, on: bool) {
        self.offscreen = on.then(|| {
            let target = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("offscreen"),
                size: wgpu::Extent3d { width: self.config.width, height: self.config.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            Offscreen { target: target.create_view(&Default::default()), sent: VecDeque::new() }
        });
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.size() {
            return;
        }
        (self.config.width, self.config.height) = (width, height);
        self.surface.configure(&self.device, &self.config);
        self.targets = Self::make_targets(&self.device, &self.post_layout, &self.post_buffer, &self.linear, &self.config, self.options.msaa);
        if self.offscreen.is_some() {
            self.set_offscreen(true);
        }
    }

    /// Replace everything that is drawn. Only call this when something has changed.
    pub fn set_items(&mut self, items: &[DrawItem]) {
        // Large pieces such as walls go last, so that whatever hides them is already in place.
        const BOX: usize = 0;
        const CYLINDER: usize = 2;
        let big = |d: &DrawItem| d.mesh == BOX && d.scale.max_element() > 5.0;
        let mut all: Vec<GpuInstance> = Vec::with_capacity(items.len());
        self.batches.clear();
        (self.triangles, self.draw_calls) = (PARTICLES * 2, 1);
        for large in [false, true] {
            for mesh in 0..self.meshes.len() {
                let start = all.len() as u32;
                all.extend(items.iter().filter(|d| d.mesh == mesh && big(d) == large).map(|d| GpuInstance {
                    pos: d.pos.extend((d.seed.wrapping_mul(2654435761) >> 22) as f32 / 97.0).to_array(),
                    rot: d.rot.to_array(),
                    scale_glow: d.scale.extend(d.glow).to_array(),
                    tag: [
                        d.material as u32,
                        match mesh {
                            BOX if !large => 1,
                            CYLINDER => 2,
                            _ => 0,
                        },
                        d.element.min(MAX_ELEMENTS - 1) as u32,
                        d.tint.map_or(0, |Rgb([r, g, b])| 1 << 31 | (r as u32) << 16 | (g as u32) << 8 | b as u32),
                    ],
                }));
                let end = all.len() as u32;
                if end > start {
                    self.batches.push(Batch { mesh, instances: start..end });
                    self.triangles += (end - start) * self.meshes[mesh].0.len() as u32 / 3;
                    self.draw_calls += 1;
                }
            }
        }
        if all.len() > self.instance_capacity {
            self.instance_capacity = all.len().next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.instance_capacity);
            self.frame_group = Self::frame_group(&self.device, &self.frame_layout, &self.frame_buffer, &self.instances);
        }
        if !all.is_empty() {
            self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&all));
        }
        self.shadow_dirty = true;

        // Glowing stone throws embers.
        let mut glows: Vec<[f32; 4]> = items
            .iter()
            .filter(|d| d.material == Material::EmberBasalt && d.glow > 0.05)
            .map(|d| d.pos.extend(d.scale.max_element().min(90.0) * 0.5 + 100.0 * d.element.min(MAX_ELEMENTS - 1) as f32).to_array())
            .collect();
        glows.sort_by(|a, b| (b[3] % 100.0).total_cmp(&(a[3] % 100.0)));
        glows.truncate(MAX_GLOWS);
        self.data.misc[2] = glows.len() as f32;
        self.data.glows[..glows.len()].copy_from_slice(&glows);
    }

    pub fn set_lights(&mut self, lights: &[LightItem]) {
        let shadow = lights.iter().take(MAX_LIGHTS).position(|l| l.shadows && l.kind == LightKind::Spot);
        for (i, l) in lights.iter().take(MAX_LIGHTS).enumerate() {
            let outer = (l.angle.to_radians() * 0.5).cos();
            let inner = (l.angle.to_radians() * 0.5 * 0.55).cos();
            self.data.lights[i] = GpuLight {
                pos_range: l.pos.extend(l.range).to_array(),
                color_kind: l.color.extend((l.kind == LightKind::Spot) as u32 as f32).to_array(),
                dir_cos: l.dir.extend(outer).to_array(),
                extra: [inner, (Some(i) == shadow) as u32 as f32, 0.0, 0.0],
            };
        }
        self.data.misc[1] = lights.len().min(MAX_LIGHTS) as f32;
        self.data.misc[3] = 1.0 / SHADOW_SIZE as f32;
        self.has_shadow = shadow.is_some();
        if let Some(l) = shadow.map(|i| &lights[i]) {
            let up = if l.dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
            let proj = glam::camera::rh::proj::directx::perspective((l.angle + 2.0).to_radians().min(2.9), 1.0, 0.35, l.range);
            self.data.shadow_proj = (proj * glam::camera::rh::view::look_to_mat4(l.pos, l.dir, up)).to_cols_array_2d();
        }
        self.shadow_dirty = true;
    }

    pub fn set_environment(&mut self, e: &Environment, room: (Vec3, Vec3)) {
        self.data.ambient = (e.ambient.linear() * e.ambient_strength).extend(0.0).to_array();
        self.data.mist = e.mist.linear().extend(e.mist_density).to_array();
        self.data.misc[0] = e.dust;
        self.data.room_min = room.0.extend(0.0).to_array();
        self.data.room_max = room.1.extend(0.0).to_array();
    }

    /// Swap in a new interface picture.
    pub fn set_ui(&mut self, mut textures: egui::TexturesDelta, jobs: Vec<egui::ClippedPrimitive>, pixels_per_point: f32) {
        for (id, deltas) in std::mem::take(&mut textures.set) {
            for delta in deltas {
                self.ui.renderer.update_texture(&self.device, &self.queue, id, &delta);
            }
        }
        for id in std::mem::take(&mut textures.free) {
            self.ui.renderer.free_texture(&id);
        }
        self.ui.screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point,
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let extra = self.ui.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &self.ui.screen);
        self.queue.submit(extra.into_iter().chain([encoder.finish()]));
        self.ui.jobs = jobs;
    }

    /// Draw and show one frame. Returns false if the window can't be drawn to right now.
    pub fn render(&mut self, view: &View, time: f32, exposure: f32) -> Result<bool, String> {
        use wgpu::CurrentSurfaceTexture as C;
        let before = Instant::now();
        let (output, target) = if let Some(o) = &mut self.offscreen {
            // The same number of frames may wait in line as with a window.
            while o.sent.len() >= self.options.latency as usize {
                let wait = wgpu::PollType::Wait { submission_index: o.sent.pop_front(), timeout: None };
                self.device.poll(wait).map_err(|e| e.to_string())?;
            }
            self.waited = before.elapsed().as_secs_f32();
            (None, o.target.clone())
        } else {
            let next = self.surface.get_current_texture();
            self.waited = before.elapsed().as_secs_f32();
            let output = match next {
                // When suboptimal, the resize event that follows sets the right size.
                C::Success(t) | C::Suboptimal(t) => t,
                C::Outdated | C::Lost => {
                    self.surface.configure(&self.device, &self.config);
                    return Ok(false);
                }
                C::Timeout | C::Occluded => return Ok(false),
                C::Validation => return Err("the graphics card refused the frame".into()),
            };
            let view = output.texture.create_view(&Default::default());
            (Some(output), view)
        };

        self.data.view_proj = view.matrix(self.aspect()).to_cols_array_2d();
        self.data.cam = view.eye.extend(time).to_array();
        self.data.right = (view.rot * Vec3::X).extend(0.0).to_array();
        self.data.up = (view.rot * Vec3::Y).extend(0.0).to_array();
        self.queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&self.data));
        self.queue.write_buffer(&self.post_buffer, 0, bytemuck::cast_slice(&[exposure, time, 0.16f32, 0.75]));

        self.read_timer();
        let timed = self.frame % GPU_TIME_EVERY == 0 && self.timer.as_ref().is_some_and(|t| t.waiting.is_none());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.draw_shadow(&mut encoder);
        self.draw_scene(&mut encoder, timed);
        self.draw_bloom(&mut encoder, timed);
        self.draw_final(&mut encoder, &target, true, timed);
        if let (true, Some(t)) = (timed, &self.timer) {
            encoder.resolve_query_set(&t.queries, 0..6, &t.resolve, 0);
            encoder.copy_buffer_to_buffer(&t.resolve, 0, &t.read, 0, 48);
        }
        let sent = self.queue.submit([encoder.finish()]);
        if let (true, Some(t)) = (timed, &mut self.timer) {
            let (tx, rx) = mpsc::channel();
            t.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r.is_ok());
            });
            t.waiting = Some(rx);
        }
        if let Some(output) = output {
            self.queue.present(output);
        } else if let Some(o) = &mut self.offscreen {
            o.sent.push_back(sent);
        }
        self.frame += 1;
        Ok(true)
    }

    fn read_timer(&mut self) {
        let Some(t) = &mut self.timer else { return };
        let Some(rx) = &t.waiting else { return };
        let _ = self.device.poll(wgpu::PollType::Poll);
        match rx.try_recv() {
            Ok(true) => {
                {
                    let bytes = t.read.slice(..).get_mapped_range().expect("the timer buffer is mapped");
                    let v: Vec<u64> = bytes.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
                    let ms = |a: usize| v[a + 1].saturating_sub(v[a]) as f32 * t.period / 1.0e6;
                    let mix = |old: f32, new: f32| if old == 0.0 { new } else { old * 0.9 + new * 0.1 };
                    let g = &mut self.gpu_times;
                    (g.scene, g.bloom, g.finish) = (mix(g.scene, ms(0)), mix(g.bloom, ms(2)), mix(g.finish, ms(4)));
                }
                t.read.unmap();
                t.waiting = None;
            }
            Ok(false) | Err(mpsc::TryRecvError::Disconnected) => t.waiting = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn stamps(&self, on: bool, begin: Option<u32>, end: Option<u32>) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.timer.as_ref().filter(|_| on).map(|t| wgpu::RenderPassTimestampWrites {
            query_set: &t.queries,
            beginning_of_pass_write_index: begin,
            end_of_pass_write_index: end,
        })
    }

    fn draw_batches(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for b in &self.batches {
            let (range, base) = &self.meshes[b.mesh];
            pass.draw_indexed(range.clone(), *base, b.instances.clone());
        }
    }

    fn draw_shadow(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !std::mem::take(&mut self.shadow_dirty) || !self.has_shadow {
            return;
        }
        self.shadow_redraws += 1;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.shadow_pipeline);
        pass.set_bind_group(0, &self.frame_group, &[]);
        self.draw_batches(&mut pass);
    }

    fn draw_scene(&self, encoder: &mut wgpu::CommandEncoder, timed: bool) {
        let t = &self.targets;
        let (view, resolve) = match &t.color {
            Some(c) => (c, Some(&t.resolved)),
            None => (&t.resolved, None),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: if resolve.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: self.stamps(timed, Some(0), Some(1)),
            ..Default::default()
        });
        pass.set_pipeline(&self.scene_pipeline);
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, &self.material_group, &[]);
        self.draw_batches(&mut pass);
        pass.set_pipeline(&self.particle_pipeline);
        pass.draw(0..4, 0..PARTICLES);
    }

    fn draw_bloom(&self, encoder: &mut wgpu::CommandEncoder, timed: bool) {
        let t = &self.targets;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        for i in 0..BLOOM_LEVELS {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom down"),
                color_attachments: &[color(&t.bloom[i], clear)],
                timestamp_writes: if i == 0 { self.stamps(timed, Some(2), None) } else { None },
                ..Default::default()
            });
            pass.set_pipeline(if i == 0 { &self.bright_pipeline } else { &self.down_pipeline });
            pass.set_bind_group(0, &t.down_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
        for i in (0..BLOOM_LEVELS - 1).rev() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom up"),
                color_attachments: &[color(&t.bloom[i], wgpu::LoadOp::Load)],
                timestamp_writes: if i == 0 { self.stamps(timed, None, Some(3)) } else { None },
                ..Default::default()
            });
            pass.set_pipeline(&self.up_pipeline);
            pass.set_bind_group(0, &t.up_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn draw_final(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, ui: bool, timed: bool) {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("final"),
                color_attachments: &[color(target, wgpu::LoadOp::Clear(wgpu::Color::BLACK))],
                timestamp_writes: self.stamps(timed, Some(4), Some(5)),
                ..Default::default()
            })
            .forget_lifetime();
        pass.set_pipeline(&self.final_pipeline);
        pass.set_bind_group(0, &self.targets.final_group, &[]);
        pass.draw(0..3, 0..1);
        if ui && !self.ui.jobs.is_empty() {
            self.ui.renderer.render(&mut pass, &self.ui.jobs, &self.ui.screen);
        }
    }

    /// Read back the last frame that was drawn.
    pub fn screenshot(&mut self, with_ui: bool) -> Result<Image, String> {
        let (width, height) = self.size();
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("screenshot"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot"),
            size: stride as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.draw_final(&mut encoder, &tex.create_view(&Default::default()), with_ui, false);
        encoder.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        let (tx, rx) = mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let bytes = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        let swap = self.config.format == wgpu::TextureFormat::Bgra8Unorm;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in bytes.chunks_exact(stride as usize) {
            for p in row[..width as usize * 4].chunks_exact(4) {
                rgba.extend(if swap { [p[2], p[1], p[0], 255] } else { [p[0], p[1], p[2], 255] });
            }
        }
        Ok(Image { width, height, rgba })
    }
}

/// Paint all materials into two texture arrays with smaller copies for distance.
fn bake_materials(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::TextureView, wgpu::TextureView) {
    let layers = Material::ALL.len() as u32;
    let mips = TEXTURE_SIZE.ilog2() + 1;
    let formats = [wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm];
    let textures = formats.map(|format| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("materials"),
            size: wgpu::Extent3d { width: TEXTURE_SIZE, height: TEXTURE_SIZE, depth_or_array_layers: layers },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    });
    let part = |t: usize, layer, mip| {
        textures[t].create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: mip,
            mip_level_count: Some(1),
            base_array_layer: layer,
            array_layer_count: Some(1),
            ..Default::default()
        })
    };
    let module = shader(device, "bake", include_str!("shaders/bake.wgsl"));
    let frag = wgpu::ShaderStages::FRAGMENT;
    let paint_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[buffer_entry(0, frag, wgpu::BufferBindingType::Uniform)],
    });
    let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[tex_entry(1, wgpu::TextureViewDimension::D2), sampler_entry(2, wgpu::SamplerBindingType::Filtering)],
    });
    let make = |group: &wgpu::BindGroupLayout, fs, targets: &[Option<wgpu::ColorTargetState>]| {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(group)],
            immediate_size: 0,
        });
        pipeline(device, PipelineInfo {
            label: "bake", layout: &layout, module: &module, vs: "vs", fs: Some(fs), buffers: &[], targets,
            depth: None, samples: 1, topology: wgpu::PrimitiveTopology::TriangleList, cull: None,
        })
    };
    let paint = make(&paint_layout, "fs", &formats.map(|f| Some(f.into())));
    let shrink = formats.map(|f| make(&mip_layout, "fs_mip", &[Some(f.into())]));
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
    for layer in 0..layers {
        let info = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[layer, TEXTURE_SIZE, 0, 0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &paint_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: info.as_entire_binding() }],
        });
        {
            let (a, b) = (part(0, layer, 0), part(1, layer, 0));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[color(&a, clear), color(&b, clear)],
                ..Default::default()
            });
            pass.set_pipeline(&paint);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        for t in 0..2 {
            for mip in 1..mips {
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &mip_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&part(t, layer, mip - 1)) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                });
                let target = part(t, layer, mip);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[color(&target, clear)],
                    ..Default::default()
                });
                pass.set_pipeline(&shrink[t]);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
    queue.submit([encoder.finish()]);
    let full = |t: usize| {
        textures[t].create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    };
    (full(0), full(1))
}

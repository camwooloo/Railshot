//! Original paints: the material programs that are in the installed game, read into this PC's data folder, and the data they expect
//! from the engine.
use crate::assets::materials::Texture;
use crate::assets::reader::{FileReader, Result};
use crate::math::*;
use crate::render::air_light;
use crate::render::dxbc::{self, Between, Binding, Bindings, Kind, Program, Shape, Source};
use crate::render::gpu::{self, Reads, see};
use crate::render::renderer::{Camera, Renderer, Target};
use crate::skeleton::{
    IDENTITY, MAX_BONES, Matrix, is_mirrored, rigid_inverse, times, transform_point,
};
use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::*;

// ---- As they are in the files

const LOOSE: i32 = 0;
const CAMERA: i32 = 1;
const PIECE: i32 = 2;
const SUN: i32 = 3;
const INDIRECT_LIGHT: i32 = 4;
const MATERIAL: i32 = 5;
const VERTICES: i32 = 6;
const OTHER: i32 = 7;
const SHEET: i32 = 8;
const MESH: i32 = 9;
const GLOBAL: i32 = 10;
const BLOCKS: i32 = GLOBAL + 4;
const RIBBON: i32 = 20;

/// In the same block: the scene depth and the mask of who drew each point.
const SCENE_DEPTH: i32 = 24;
const MARK: i32 = 47;
/// Item of the transparent pass texture block: the scene already drawn. Left empty, materials that distort the background came out black
/// (Neptune flash).
const SCENE_COLOR: i32 = 45;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Resource {
    pub sample: i32,
    pub pos: i32,
    pub block: i32,
    pub index: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProgramCpu {
    pub code: Vec<u8>,
    pub blocks: Vec<[i32; 2]>,
    pub resources: Vec<Resource>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct PaintTexture {
    pub id: i32,
    pub kind: i32,
    /// 1 and 2 clamp in x and y, 4 no blending, 8 and 16 mirror.
    pub attaches: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintCpu {
    pub blend: i32,
    pub two_sided: bool,
    pub priority: i32,
    pub object: bool,
    pub vs: ProgramCpu,
    pub ps: ProgramCpu,
    pub stats: Vec<f32>,
    pub globals: Vec<Vec<f32>>,
    pub textures: Vec<PaintTexture>,
}

pub fn read_paints(
    l: &mut FileReader,
    materials: usize,
    textures: usize,
) -> Result<Vec<Option<PaintCpu>>> {
    if l.count(4)? != materials {
        return Err("wrong number of materials".into());
    }
    let program = |l: &mut FileReader| -> Result<ProgramCpu> {
        let p = ProgramCpu {
            code: l.list()?,
            blocks: l.list()?,
            resources: l.list()?,
        };
        let blocks = p
            .blocks
            .iter()
            .all(|&[at, b]| (0..14).contains(&at) && ((0..BLOCKS).contains(&b) || b == RIBBON));
        let resources = p.resources.iter().all(|r| {
            (0..if r.sample != 0 { 16 } else { 32 }).contains(&r.pos)
                && (0..BLOCKS).contains(&r.block)
                && r.index >= 0
        });
        if blocks && resources {
            Ok(p)
        } else {
            Err("bad material".into())
        }
    };
    let mut all = Vec::with_capacity(materials);
    for _ in 0..materials {
        if !l.flag()? {
            all.push(None);
            continue;
        }
        // low byte: blend mode; bit 8: object; high half: priority
        let mode = l.int()?;
        let two_sided = l.flag()?;
        if mode & 255 > 5 {
            return Err("bad blend mode".into());
        }
        let (vs, ps) = (program(l)?, program(l)?);
        let stats = l.list()?;
        let n = l.count(4)?;
        if n > 4 {
            return Err("too many global values".into());
        }
        let p = PaintCpu {
            blend: mode & 255,
            two_sided,
            priority: mode >> 16,
            object: mode & 256 != 0,
            vs,
            ps,
            stats,
            globals: (0..n).map(|_| l.list()).collect::<Result<_>>()?,
            textures: l.list()?,
        };
        if p.textures
            .iter()
            .any(|t| t.id < -1 || t.id >= textures as i32)
        {
            return Err("bad material texture".into());
        }
        all.push(Some(p));
    }
    Ok(all)
}

/// Gradients of a few points, stretched by the materials over a whole effect: the video card blends neighboring points in few steps, and
/// the effect came out in bands. Redraws them bigger, already blended.
pub fn smooth_gradients(ts: &mut [Texture], ps: &[Option<PaintCpu>]) {
    const SIDE: usize = 256;
    const SMALL: u32 = 8;
    let mut attaches = vec![-1; ts.len()];
    for t in ps.iter().flatten().flat_map(|p| &p.textures) {
        if let Some(a) = usize::try_from(t.id).ok().and_then(|k| attaches.get_mut(k)) {
            *a = t.attaches.max(*a);
        }
    }
    for (t, a) in ts.iter_mut().zip(attaches) {
        // 4: point by point on purpose
        if a < 0
            || a & 4 != 0
            || t.format != 61
            || t.w > SMALL
            || t.h > SMALL
            || t.w * t.h < 2
            || t.mips.is_empty()
        {
            continue;
        }
        let edge = |k: i32, n: u32, clamps: bool| {
            let n = n as i32;
            (if clamps {
                k.clamp(0, n - 1)
            } else {
                (k + n) % n
            }) as usize
        };
        let at = |x: i32, y: i32| {
            let place =
                edge(y, t.h, a & (2 | 16) != 0) * t.w as usize + edge(x, t.w, a & (1 | 8) != 0);
            f32::from(t.mips[0][place])
        };
        let mut r = Vec::with_capacity(SIDE * SIDE * 2);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let u = (x as f32 + 0.5) / SIDE as f32 * t.w as f32 - 0.5;
                let v = (y as f32 + 0.5) / SIDE as f32 * t.h as f32 - 0.5;
                let (x0, y0) = (u.floor() as i32, v.floor() as i32);
                let (fx, fy) = (u - x0 as f32, v - y0 as f32);
                let c = (at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx) * (1.0 - fy)
                    + (at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx) * fy;
                r.extend(((c * 257.0).round() as u16).to_le_bytes());
            }
        }
        *t = Texture {
            format: 56,
            srgb: false,
            w: SIDE as u32,
            h: SIDE as u32,
            mips: vec![r],
        };
    }
}

// ---- What the engine gives them

/// Mask recorded along with the depth. The game's fake light and pulse materials only paint where the number (shifted one bit) has the 4
/// and is not 5 or 6. Assumption: 4 is the weapon and 5 the hands, because the meaning is in the game's code.
pub const MARK_WEAPON: u32 = 4 << 1;
pub const MARK_HANDS: u32 = 5 << 1;

/// How much Ascent multiplies the light it stored. The programs do it by themselves, on the brightness and on the color.
const MAP_SCALE: Vec3 = vec3(1.5, 1.434, 1.32);

/// What changes per frame: camera, local light and reflection.
#[derive(Clone, Debug)]
pub struct PaintFrame {
    pub cam: Camera,
    pub aspect: f32,
    /// 0: the one of the camera.
    pub fov: f32,
    pub width: f32,
    pub height: f32,
    pub brightness: f32,
    pub sun: Vec3,
    pub sun_color: Vec3,
    pub light_color: Vec3,
    pub reflection: Option<TextureView>,
    /// Since the program started, and since the frame before.
    pub time: f32,
    pub dt: f32,
}

impl Default for PaintFrame {
    fn default() -> Self {
        Self {
            cam: Camera::default(),
            aspect: 1.0,
            fov: 0.0,
            width: 1920.0,
            height: 1080.0,
            brightness: 1.0,
            sun: vec3(0.0, 0.0, 1.0),
            sun_color: vec3(1.0, 1.0, 1.0),
            light_color: vec3(1.0, 1.0, 1.0),
            reflection: None,
            time: 0.0,
            dt: 0.0,
        }
    }
}

impl PaintFrame {
    /// `light`: the light in the air there. The game's programs want the brightness and the color apart.
    pub fn air(&mut self, light: Vec3) {
        let stored = vec3(
            light.x / MAP_SCALE.x,
            light.y / MAP_SCALE.y,
            light.z / MAP_SCALE.z,
        );
        let average = air_light::brightness(stored).max(0.001);
        self.light_color = stored * (1.0 / average);
        // They take what reaches a surface, pi times the average of all sides. Checked against a picture of the game on Low, taken at a
        // known place of Ascent: color and reflection of the weapon come out within 10%.
        #[allow(clippy::approx_constant)]
        {
            self.brightness = average * 3.14159265;
        }
    }
}

type Line = [f32; 4];

/// The blocks that stay for a whole frame, one behind the other.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameBlock {
    loose: [Line; 4],
    camera: [Line; 256],
    sun: [Line; 16],
    open_sun: [Line; 16],
    indirect: [Line; 32],
}

/// The blocks that change from one piece to the next.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PieceBlock {
    piece: [Line; 64],
    sheet: [Line; 16],
    mesh: [Line; 16],
    search: [Line; 16],
}

type BoneBlock = [[Line; 3]; MAX_BONES];

const LINE: usize = size_of::<Line>();
const FRAME_LINES: usize = size_of::<FrameBlock>() / LINE;
const PIECE_LINES: usize = size_of::<PieceBlock>() / LINE;

const fn place(group: u32, binding: u32) -> Binding {
    Binding { group, binding }
}

const fn block(at: Binding, from: usize, lines: usize, all: usize) -> dxbc::Block {
    dxbc::Block {
        at,
        from,
        lines,
        all,
    }
}

/// Where one of the engine's blocks is, or none when it is all zero.
fn engine_block(kind: i32, pixel: bool, shaded: bool, rigid: bool) -> Option<dxbc::Block> {
    let frame = |from, lines| Some(block(place(0, 0), from, lines, FRAME_LINES));
    let piece = |from, lines| Some(block(place(0, 1), from, lines, PIECE_LINES));
    match kind {
        LOOSE if pixel => frame(0, 4),
        CAMERA => frame(4, 256),
        SUN if shaded => frame(260, 16),
        SUN => frame(276, 16),
        INDIRECT_LIGHT => frame(292, 32),
        PIECE => piece(0, 64),
        SHEET => piece(64, 16),
        MESH => piece(80, 16),
        VERTICES if !pixel && rigid => piece(96, 16),
        _ => None,
    }
}

// ---- The paints

/// What the corners of a program hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Corners {
    /// In three parts: ours (52 bytes), the extra (64 bytes) and one of zeros for what the weapon lacks.
    Model,
    /// Flat particle: sheet corner and one record per particle.
    Sheet,
    /// Particle with model: model vertex and one record per particle.
    Mesh,
    /// Vertices already placed in the world.
    Ribbon,
}

impl Corners {
    /// Buffer, place and format of an attribute.
    fn find(self, at: u32, kind: Kind) -> Option<(usize, u64, VertexFormat)> {
        use VertexFormat::{Float32x2 as F2, Float32x3 as F3, Float32x4 as F4, Sint32x4, Uint32x4};
        let nothing = match kind {
            Kind::Float => F4,
            Kind::Int => Sint32x4,
            Kind::Uint => Uint32x4,
        };
        Some(match (self, at) {
            (Corners::Model, 0) => (0, 0, F3),
            (Corners::Model, 3) => (0, 32, VertexFormat::Uint8x4),
            (Corners::Model, 4) => (0, 36, F4),
            (Corners::Model, 1) => (1, 0, F3),
            (Corners::Model, 2) => (1, 12, F4),
            (Corners::Model, 5) => (1, 28, F4),
            (Corners::Model, 6) => (1, 44, F4),
            (Corners::Model, 13) => (1, 60, VertexFormat::Unorm8x4Bgra),
            (Corners::Model, 7..=10 | 14 | 15) => (2, 0, nothing),
            (Corners::Sheet, 4) => (0, 0, F2),
            (Corners::Sheet, 0..=3) => (1, u64::from(at) * 16, F4),
            (Corners::Sheet, 5) => (1, 64, F4),
            (Corners::Mesh, 0) => (0, 0, F3),
            (Corners::Mesh, 1) => (0, 12, F3),
            (Corners::Mesh, 2) => (0, 24, F4),
            (Corners::Mesh, 3) => (0, 72, VertexFormat::Unorm8x4Bgra),
            (Corners::Mesh, 4..=7) => (0, u64::from(at - 4) * 8 + 40, F2),
            (Corners::Mesh, 8..=10) => (1, u64::from(at - 8) * 16, F4),
            (Corners::Mesh, 14 | 15) => (1, u64::from(at - 14) * 16 + 48, F4),
            (Corners::Mesh, 11) => (1, 80, Sint32x4),
            (Corners::Mesh, 12) => (1, 96, F2),
            (Corners::Mesh, 13) => (1, 112, F4),
            (Corners::Ribbon, 0..=5) => (0, u64::from(at) * 16, F4),
            _ => return None,
        })
    }

    /// Size of each buffer and whether it goes on with each copy.
    fn buffers(self) -> &'static [(u64, VertexStepMode)] {
        use VertexStepMode::{Instance, Vertex};
        match self {
            Corners::Model => &[(52, Vertex), (64, Vertex), (0, Vertex)],
            Corners::Sheet => &[(8, Vertex), (80, Instance)],
            Corners::Mesh => &[(76, Vertex), (128, Instance)],
            Corners::Ribbon => &[(96, Vertex)],
        }
    }

    fn strip(self) -> bool {
        matches!(self, Corners::Sheet | Corners::Ribbon)
    }
}

/// What a texture of a material is when it is not one of its own.
fn nothing_for(shape: Shape) -> usize {
    match shape {
        Shape::Cube => 1,
        Shape::Solid => 2,
        Shape::Layers => 3,
        _ => 0,
    }
}

/// Everything that all paints share, for as long as the program runs. Paints are made with it on any thread.
pub struct Kit {
    device: Device,
    queue: Queue,
    /// The blocks of the engine and the bones.
    engine: BindGroupLayout,
    /// Reflection, scene, its depth and its mask.
    around: BindGroupLayout,
    /// uv, tangents and color of a boneless mesh.
    search: BindGroupLayout,
    samplers: Vec<Sampler>,
    /// Flat, cube, solid, layers.
    nothing: [TextureView; 4],
    empty: Buffer,
    no_depth: TextureView,
    no_mark: TextureView,
    zero: Buffer,
    modules: Mutex<HashMap<String, ShaderModule>>,
    layouts: Mutex<HashMap<String, BindGroupLayout>>,
    looks: Mutex<HashMap<(String, Key), RenderPipeline>>,
    /// Weapons are held in the left hand, mirrored: what is read from now on is made ready for that too.
    pub mirrored: AtomicBool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    corners: Corners,
    blend: i32,
    object: bool,
    /// 0: one side, 1: both, 2: the other one; 3 more on `Target::Screen`.
    side: usize,
    vs: usize,
    ps: usize,
}

impl Kit {
    pub fn new(device: &Device, queue: &Queue) -> Arc<Self> {
        let entry = |binding, ty, size| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer {
                ty,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(size as u64),
            },
            count: None,
        };
        let engine = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("paint: engine"),
            entries: &[
                entry(0, BufferBindingType::Uniform, size_of::<FrameBlock>()),
                entry(1, BufferBindingType::Uniform, size_of::<PieceBlock>()),
                entry(
                    2,
                    BufferBindingType::Storage { read_only: true },
                    size_of::<BoneBlock>(),
                ),
            ],
        });
        let sampler = |k: usize| {
            let way = |clamps, mirrors| {
                if k & clamps != 0 {
                    AddressMode::ClampToEdge
                } else if k & mirrors != 0 {
                    AddressMode::MirrorRepeat
                } else {
                    AddressMode::Repeat
                }
            };
            let filter = if k & 4 != 0 {
                FilterMode::Nearest
            } else {
                FilterMode::Linear
            };
            device.create_sampler(&SamplerDescriptor {
                label: Some("paint"),
                address_mode_u: way(1, 8),
                address_mode_v: way(2, 16),
                address_mode_w: way(1, 8),
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: if k & 4 != 0 {
                    MipmapFilterMode::Nearest
                } else {
                    MipmapFilterMode::Linear
                },
                lod_max_clamp: 1000.0,
                anisotropy_clamp: if k & 4 != 0 { 1 } else { 16 },
                ..Default::default()
            })
        };
        let nothing = |name, format, layers, dimension, seen| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some(name),
                    size: Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: layers,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor {
                    dimension: Some(seen),
                    ..Default::default()
                })
        };
        use TextureDimension::{D2, D3};
        use TextureViewDimension as See;
        let color = TextureFormat::Rgba8Unorm;
        Arc::new(Self {
            device: device.clone(),
            queue: queue.clone(),
            engine,
            around: gpu::layout(
                device,
                "paint: around",
                &[Reads::Cube, Reads::Picture, Reads::Depth, Reads::Marks],
            ),
            search: gpu::layout(device, "paint: rigid", &[Reads::List; 3]),
            samplers: (0..32).map(sampler).collect(),
            nothing: [
                nothing("no texture", color, 1, D2, See::D2),
                nothing("no cube", color, 6, D2, See::Cube),
                nothing("no solid", color, 1, D3, See::D3),
                nothing("no layers", color, 1, D2, See::D2Array),
            ],
            empty: gpu::buffer(device, "no list", &[0; 16], BufferUsages::STORAGE),
            no_depth: nothing("no depth", TextureFormat::Depth32Float, 1, D2, See::D2),
            no_mark: nothing("no mark", TextureFormat::R8Uint, 1, D2, See::D2),
            zero: gpu::buffer(device, "zeros", &[0; 256], BufferUsages::VERTEX),
            modules: Mutex::default(),
            layouts: Mutex::default(),
            looks: Mutex::default(),
            mirrored: AtomicBool::new(false),
        })
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The same text is only compiled once.
    fn module(&self, text: &str) -> ShaderModule {
        let mut all = self.modules.lock().unwrap();
        if let Some(m) = all.get(text) {
            return m.clone();
        }
        let m = gpu::shader(&self.device, "material", text);
        all.insert(text.into(), m.clone());
        m
    }

    fn layout(&self, entries: &[BindGroupLayoutEntry]) -> (String, BindGroupLayout) {
        let name = format!("{entries:?}");
        let mut all = self.layouts.lock().unwrap();
        let l = all.entry(name.clone()).or_insert_with(|| {
            self.device
                .create_bind_group_layout(&BindGroupLayoutDescriptor {
                    label: Some("paint: material"),
                    entries,
                })
        });
        (name, l.clone())
    }

    /// The buffers that a boneless mesh program reads.
    pub fn search_group(&self, lists: &[Buffer; 3]) -> BindGroup {
        gpu::group(
            &self.device,
            "rigid",
            &self.search,
            &lists.each_ref().map(|b| b.as_entire_binding()),
        )
    }
}

/// One of the paint's own textures, or what stands in for it.
#[derive(Clone, Copy)]
struct Own {
    binding: u32,
    texture: Option<usize>,
    shape: Shape,
}

/// The programs and how they are bound.
struct Form {
    corners: Corners,
    vs: ShaderModule,
    ps: ShaderModule,
    /// Numbers that tell programs apart.
    names: (usize, usize),
    attributes: Vec<(u32, Kind)>,
    /// Which of the numbers they read.
    used: [bool; 5],
    layout_name: String,
    layout: BindGroupLayout,
}

pub struct Paint {
    pub blend: i32,
    /// The transparent materials with the lowest number are drawn first, model and effects together.
    pub priority: i32,
    /// Glass that, once drawn, hides what is drawn later behind it (the glow inside the barrel of the Popmonz Sheriff).
    pub object: bool,
    pub two_sided: bool,
    /// Boneless mesh program, which fetches uv, tangents and color from buffers.
    pub rigid: bool,
    /// It bends what is behind it: it has to come after everything it can bend, with a copy of the screen that already has it.
    pub bends: bool,
    /// Numbers of the material and then of its four global blocks.
    pub normal: [Vec<f32>; 5],
    /// Which of them are not the normal ones now.
    /// What was written over the normal numbers of each block; empty: nothing.
    changed: [Mutex<Vec<f32>>; 5],
    at: [u64; 5],
    numbers: Buffer,
    /// Its textures, and how many places each of its two programs has for them.
    worn: Mutex<(Vec<Own>, BindGroup)>,
    places: [usize; 2],
    mixes: Vec<(u32, usize)>,
    form: Form,
    looks: [OnceLock<RenderPipeline>; 6],
}

/// A future that is ready at once, as all of them are outside of the web.
fn now<T>(f: impl Future<Output = T>) -> Option<T> {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

const NUMBERS: u32 = 0;
const TEXTURES: [u32; 2] = [16, 48];
const SAMPLERS: [u32; 2] = [80, 96];

impl Paint {
    /// None where the graphics card, or the translation, does not take the programs: our own paint is used there.
    fn new(kit: &Kit, o: &PaintCpu, tex: &[Option<TextureView>]) -> Option<Self> {
        let errors = kit.device.push_error_scope(ErrorFilter::Validation);
        let made = Self::make(kit, o, tex);
        let error = now(errors.pop()).flatten();
        match (made, error) {
            (Ok(p), None) => Some(p),
            (made, e) => {
                // helps whoever works on the translation; players see our paint instead
                if std::env::var_os("VAL_PAINTS").is_some() {
                    eprintln!(
                        "a material of the game can't be used: {:?} {:?}",
                        made.err(),
                        e.map(|e| e.to_string())
                    );
                }
                None
            }
        }
    }

    fn make(kit: &Kit, o: &PaintCpu, tex: &[Option<TextureView>]) -> Result<Self> {
        let programs = [Program::read(&o.vs.code)?, Program::read(&o.ps.code)?];
        if programs[0].pixel || !programs[1].pixel {
            return Err("the programs are the wrong way around".into());
        }
        let has = |k| o.vs.blocks.iter().any(|b| b[1] == k);
        let corners = match () {
            () if has(RIBBON) => Corners::Ribbon,
            () if has(MESH) => Corners::Mesh,
            () if has(SHEET) => Corners::Sheet,
            () => Corners::Model,
        };
        let attributes = programs[0].attributes();
        for &(at, kind) in &attributes {
            let (_, _, format) = corners
                .find(at, kind)
                .ok_or("a program that wants corners we don't have")?;
            let have = match format {
                VertexFormat::Uint8x4 | VertexFormat::Uint32x4 => Kind::Uint,
                VertexFormat::Sint32x4 => Kind::Int,
                _ => Kind::Float,
            };
            if have != kind {
                return Err("a program that wants other kinds of corners".into());
            }
        }
        // whole lines, at least one
        let whole = |v: &[f32]| {
            let mut v = v.to_vec();
            v.resize(v.len().max(4).next_multiple_of(4), 0.0);
            v
        };
        let mut normal: [Vec<f32>; 5] = Default::default();
        normal[0] = whole(&o.stats);
        for (to, from) in normal[1..].iter_mut().zip(&o.globals) {
            *to = whole(from);
        }
        let align = kit.device.limits().min_uniform_buffer_offset_alignment as usize;
        let (mut data, mut at) = (Vec::<u8>::new(), [0; 5]);
        for (v, at) in normal.iter().zip(&mut at) {
            data.resize(data.len().next_multiple_of(align), 0);
            *at = data.len() as u64;
            data.extend_from_slice(bytemuck::cast_slice(v));
        }
        let numbers = gpu::buffer(
            &kit.device,
            "numbers of a material",
            &data,
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        );

        let rigid =
            o.vs.resources
                .iter()
                .any(|r| r.sample == 0 && r.block == VERTICES && matches!(r.index, 0 | 3));
        let (mut bends, mut used) = (false, [false; 5]);
        let (mut own, mut mixes, mut entries) = (Vec::new(), Vec::new(), Vec::new());
        let mut places: [Bindings; 2] = Default::default();
        for (k, (side, program)) in [&o.vs, &o.ps].into_iter().zip(&programs).enumerate() {
            let pixel = k == 1;
            let stage = if pixel {
                ShaderStages::FRAGMENT
            } else {
                ShaderStages::VERTEX
            };
            let shaded = side.blocks.iter().any(|b| b[1] == INDIRECT_LIGHT);
            for &[at, b] in &side.blocks {
                let found = if b == MATERIAL || b >= GLOBAL && b < BLOCKS {
                    let n = if b == MATERIAL {
                        0
                    } else {
                        (b - GLOBAL) as usize + 1
                    };
                    let lines = normal[n].len() / 4;
                    used[n] |= lines > 0;
                    (lines > 0).then(|| block(place(1, NUMBERS + n as u32), 0, lines, lines))
                } else {
                    engine_block(b, pixel, shaded, rigid)
                };
                if let Some(b) = found {
                    places[k].blocks.insert(at as usize, b);
                }
            }
            let texture = |r: &Resource| {
                let t = (r.block == MATERIAL)
                    .then(|| o.textures.get((r.index / 2) as usize))
                    .flatten()?;
                Some(*t)
            };
            // the last one counts where a program names a place twice
            let named = |sample: bool, pos: usize| {
                side.resources
                    .iter()
                    .rev()
                    .find(|r| (r.sample != 0) == sample && r.pos as usize == pos)
            };
            let last = |f: &dyn Fn(&Resource) -> bool| {
                side.resources
                    .iter()
                    .rev()
                    .find(|r| r.sample == 0 && f(r))
                    .map(|r| r.pos as usize)
            };
            let of_loose = last(&|r| r.block == LOOSE);
            let depth = last(&|r| r.block == OTHER && r.index == SCENE_DEPTH);
            let scene = last(&|r| r.block == OTHER && r.index == SCENE_COLOR).filter(|_| pixel);
            let mark = last(&|r| r.block == OTHER && r.index == MARK).filter(|_| pixel);
            let list = |index| {
                last(&|r| r.block == VERTICES && r.index == index).filter(|_| !pixel && rigid)
            };
            let lists = [list(0), list(3), list(4)];
            bends |= scene.is_some();
            for r in &program.resources {
                let here = Some(r.at);
                let fixed = match r.shape {
                    Shape::List if !pixel && here == of_loose => Some((place(0, 2), Source::Usual)),
                    Shape::List => lists
                        .iter()
                        .position(|l| *l == here)
                        .map(|n| (place(3, n as u32), Source::Usual)),
                    Shape::Cube if pixel && here == of_loose => Some((place(2, 0), Source::Usual)),
                    Shape::Flat | Shape::Points if here == mark => {
                        Some((place(2, 3), Source::Mask))
                    }
                    Shape::Flat | Shape::Points if here == depth => {
                        Some((place(2, 2), Source::Depth))
                    }
                    Shape::Flat if here == scene => Some((place(2, 1), Source::Usual)),
                    _ => None,
                };
                if let Some(f) = fixed {
                    places[k].textures.insert(r.at, f);
                    continue;
                }
                if r.kind != Kind::Float {
                    return Err("a texture of whole numbers".into());
                }
                let binding = TEXTURES[k] + r.at as u32;
                places[k]
                    .textures
                    .insert(r.at, (place(1, binding), Source::Usual));
                let id = named(false, r.at)
                    .filter(|q| q.index & 1 == 0)
                    .and_then(texture)
                    .and_then(|t| usize::try_from(t.id).ok())
                    .filter(|_| matches!(r.shape, Shape::Flat | Shape::Cube));
                own.push(Own {
                    binding,
                    texture: id,
                    shape: r.shape,
                });
                entries.push(BindGroupLayoutEntry {
                    binding,
                    visibility: stage,
                    ty: if r.shape == Shape::List {
                        BindingType::Buffer {
                            ty: BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        }
                    } else {
                        BindingType::Texture {
                            sample_type: TextureSampleType::Float { filterable: true },
                            view_dimension: match r.shape {
                                Shape::Cube => TextureViewDimension::Cube,
                                Shape::Solid => TextureViewDimension::D3,
                                Shape::Layers => TextureViewDimension::D2Array,
                                _ => TextureViewDimension::D2,
                            },
                            multisampled: false,
                        }
                    },
                    count: None,
                });
            }
            for &s in &program.samplers {
                let binding = SAMPLERS[k] + s as u32;
                let how = named(true, s).map_or(0, |q| match texture(q) {
                    Some(t) => (t.attaches & 31) as usize,
                    None if q.block == MATERIAL && q.index as usize == o.textures.len() * 2 + 1 => {
                        3
                    }
                    None if q.block == LOOSE || q.block == CAMERA && q.index == 1 => 3,
                    None => 0,
                });
                places[k].samplers.insert(s, place(1, binding));
                mixes.push((binding, how));
                entries.push(BindGroupLayoutEntry {
                    binding,
                    visibility: stage,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                });
            }
        }
        for (n, _) in used.iter().enumerate().filter(|u| *u.1) {
            entries.push(BindGroupLayoutEntry {
                binding: NUMBERS + n as u32,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });
        }
        entries.sort_by_key(|e| e.binding);
        let (layout_name, layout) = kit.layout(&entries);
        let takes: BTreeMap<u32, Between> = programs[1].takes();
        let texts = [
            programs[0].wgsl(&places[0], &takes)?,
            programs[1].wgsl(&places[1], &takes)?,
        ];
        let [vs, ps] = texts.each_ref().map(|t| kit.module(t));
        let name = |t: &str| {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            t.hash(&mut h);
            h.finish() as usize
        };
        let paint = Self {
            blend: o.blend,
            priority: o.priority,
            object: o.object,
            two_sided: o.two_sided,
            rigid,
            bends,
            normal,
            changed: Default::default(),
            at,
            worn: {
                let g = Self::tie(kit, &layout, &numbers, &at, &used, &own, &mixes, tex);
                Mutex::new((own, g))
            },
            places: [&o.vs, &o.ps].map(|side| {
                let of = side.resources.iter().filter(|r| r.sample == 0);
                of.map(|r| r.pos as usize + 1).max().unwrap_or(0)
            }),
            numbers,
            mixes,
            form: Form {
                corners,
                vs,
                ps,
                names: (name(&texts[0]), name(&texts[1])),
                attributes,
                used,
                layout_name,
                layout,
            },
            looks: Default::default(),
        };
        // what it needs for sure, so that nothing waits for it in the middle of a fight
        if paint.two_sided || corners.strip() {
            paint.look(kit, 1);
        } else {
            paint.look(kit, 0);
            if kit.mirrored.load(Relaxed) {
                paint.look(kit, 2);
            }
        }
        Ok(paint)
    }

    #[allow(clippy::too_many_arguments)]
    fn tie(
        kit: &Kit,
        layout: &BindGroupLayout,
        numbers: &Buffer,
        at: &[u64; 5],
        used: &[bool; 5],
        own: &[Own],
        mixes: &[(u32, usize)],
        tex: &[Option<TextureView>],
    ) -> BindGroup {
        let mut with = Vec::new();
        for (n, _) in used.iter().enumerate().filter(|u| *u.1) {
            let end = at.get(n + 1).copied().unwrap_or(numbers.size());
            with.push(BindGroupEntry {
                binding: NUMBERS + n as u32,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: numbers,
                    offset: at[n],
                    size: NonZeroU64::new(end - at[n]),
                }),
            });
        }
        for o in own {
            let view = o.texture.and_then(|k| tex.get(k)).and_then(Option::as_ref);
            with.push(BindGroupEntry {
                binding: o.binding,
                resource: match (o.shape, view) {
                    (Shape::List, _) => kit.empty.as_entire_binding(),
                    (_, Some(v)) => see(v),
                    (shape, None) => see(&kit.nothing[nothing_for(shape)]),
                },
            });
        }
        for &(binding, how) in mixes {
            with.push(BindGroupEntry {
                binding,
                resource: BindingResource::Sampler(&kit.samplers[how]),
            });
        }
        kit.device.create_bind_group(&BindGroupDescriptor {
            label: Some("paint"),
            layout,
            entries: &with,
        })
    }

    fn tie_again(&self, kit: &Kit, worn: &mut (Vec<Own>, BindGroup), tex: &[Option<TextureView>]) {
        worn.1 = Self::tie(
            kit,
            &self.form.layout,
            &self.numbers,
            &self.at,
            &self.form.used,
            &worn.0,
            &self.mixes,
            tex,
        );
    }

    /// One of the textures became another one (the portrait of who died).
    pub fn replaced(&self, kit: &Kit, which: usize, tex: &[Option<TextureView>]) {
        let mut worn = self.worn.lock().unwrap();
        if worn.0.iter().any(|o| o.texture == Some(which)) {
            self.tie_again(kit, &mut worn, tex);
        }
    }

    /// Takes the textures of another material with the same program, and keeps its own numbers (the phrases of a sign).
    pub fn wear(&self, kit: &Kit, other: &Paint, tex: &[Option<TextureView>]) {
        if std::ptr::eq(self, other) {
            return;
        }
        let theirs = other.worn.lock().unwrap().0.clone();
        let mut worn = self.worn.lock().unwrap();
        for o in &mut worn.0 {
            let side = usize::from(o.binding >= TEXTURES[1]);
            if self.places[side] == other.places[side]
                && let Some(t) = theirs.iter().find(|t| t.binding == o.binding)
            {
                o.texture = t.texture;
            }
        }
        self.tie_again(kit, &mut worn, tex);
    }

    /// Numbers that an action changes: `which` is 0 for the material, then its global blocks. None: the normal ones again. What is said
    /// last before the frame ends counts for the whole frame.
    pub fn change(&self, kit: &Kit, which: usize, numbers: Option<&[f32]>) {
        let normal = &self.normal[which];
        let mut said = self.changed[which].lock().unwrap();
        let n = match numbers {
            Some(n) => {
                let n = &n[..n.len().min(normal.len())];
                if *said == n {
                    return;
                }
                said.clear();
                said.extend(n);
                n
            }
            None if said.is_empty() => return,
            None => {
                said.clear();
                normal
            }
        };
        kit.queue
            .write_buffer(&self.numbers, self.at[which], bytemuck::cast_slice(n));
    }

    /// It is also going to be drawn on `Target::Screen`.
    pub fn for_screen(&self, kit: &Kit) {
        let both = self.two_sided || self.form.corners.strip();
        self.look(kit, if both { 4 } else { 3 });
    }

    fn look(&self, kit: &Kit, side: usize) -> &RenderPipeline {
        self.looks[side].get_or_init(|| {
            let key = Key {
                corners: self.form.corners,
                blend: self.blend.max(1),
                object: self.object && self.blend > 1,
                side,
                vs: self.form.names.0,
                ps: self.form.names.1,
            };
            let name = (self.form.layout_name.clone(), key);
            if let Some(l) = kit.looks.lock().unwrap().get(&name) {
                return l.clone();
            }
            let l = self.pipeline(kit, side);
            kit.looks.lock().unwrap().insert(name, l.clone());
            l
        })
    }

    fn pipeline(&self, kit: &Kit, side: usize) -> RenderPipeline {
        let sizes = self.form.corners.buffers();
        let mut attributes = vec![Vec::new(); sizes.len()];
        for &(at, kind) in &self.form.attributes {
            if let Some((b, offset, format)) = self.form.corners.find(at, kind) {
                attributes[b].push(VertexAttribute {
                    format,
                    offset,
                    shader_location: at,
                });
            }
        }
        let buffers: Vec<_> = sizes
            .iter()
            .zip(&attributes)
            .map(|(&(array_stride, step_mode), attributes)| {
                Some(VertexBufferLayout {
                    array_stride,
                    step_mode,
                    attributes,
                })
            })
            .collect();
        self.pipeline_of(
            kit,
            side,
            &self.form.vs,
            &buffers,
            self.form.corners.strip(),
        )
    }

    /// The same paint on a rectangle in the middle of the screen: the lines of a reticle. `code`: its program of points.
    pub fn on_screen(&self, kit: &Kit, code: &[u8]) -> Option<RenderPipeline> {
        let vs = kit.module(&Program::read(code).ok()?.on_screen());
        let size = Some(VertexBufferLayout {
            array_stride: 16,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4],
        });
        let errors = kit.device.push_error_scope(ErrorFilter::Validation);
        let made = self.pipeline_of(kit, 1, &vs, &[size], true);
        now(errors.pop()).flatten().is_none().then_some(made)
    }

    fn pipeline_of(
        &self,
        kit: &Kit,
        side: usize,
        vs: &ShaderModule,
        buffers: &[Option<VertexBufferLayout>],
        strip: bool,
    ) -> RenderPipeline {
        let mut groups = vec![
            Some(&kit.engine),
            Some(&self.form.layout),
            Some(&kit.around),
        ];
        if self.rigid {
            groups.push(Some(&kit.search));
        }
        let layout = kit
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("paint"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
        // Opaque, masked, translucent, additive, modulated and alpha composite: Unreal's blend modes.
        let blend = |src_factor, dst_factor| {
            Some(BlendState {
                color: BlendComponent {
                    src_factor,
                    dst_factor,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent::REPLACE,
            })
        };
        let blend = match self.blend {
            2 => blend(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
            3 => blend(BlendFactor::One, BlendFactor::One),
            4 => blend(BlendFactor::Dst, BlendFactor::Zero),
            5 => blend(BlendFactor::One, BlendFactor::OneMinusSrcAlpha),
            _ => None,
        };
        let mut depth = gpu::depth(
            self.blend <= 1 || self.object,
            CompareFunction::GreaterEqual,
        );
        if let Some(d) = depth.as_mut().filter(|_| self.blend <= 1) {
            d.stencil = gpu::marks();
        }
        kit.device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("paint"),
                layout: Some(&layout),
                vertex: VertexState {
                    module: vs,
                    entry_point: None,
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: PrimitiveState {
                    topology: if strip {
                        PrimitiveTopology::TriangleStrip
                    } else {
                        PrimitiveTopology::TriangleList
                    },
                    front_face: FrontFace::Ccw,
                    cull_mode: [Some(Face::Back), None, Some(Face::Front)][side % 3],
                    ..Default::default()
                },
                depth_stencil: depth,
                multisample: MultisampleState::default(),
                fragment: Some(FragmentState {
                    module: &self.form.ps,
                    entry_point: None,
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: if side < 3 { gpu::WORLD } else { gpu::SCREEN },
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
    }
}

/// Binds paints, with what they expect from the engine.
pub struct Paints {
    pub kit: Arc<Kit>,
    /// What is written in the mask from now on.
    pub mark: u32,
    /// What comes next shows the other side of its triangles; `piece` finds it out by itself.
    pub mirrored: bool,
    frame: Box<FrameBlock>,
    piece: Box<PieceBlock>,
    bones: Box<BoneBlock>,
    /// Where they are in the numbers of this frame; none when they have changed.
    frame_at: Option<u32>,
    piece_at: Option<u32>,
    bones_at: Option<u32>,
    engine: Option<BindGroup>,
    reflection: Option<TextureView>,
    scene: Option<TextureView>,
    depth: Option<TextureView>,
    marks: Option<TextureView>,
    around: Option<BindGroup>,
    groups: HashMap<[Option<TextureView>; 4], BindGroup>,
}

/// Piece option that tells the vertex program to add the material's displacement (World Position Offset). Without it the mesh stays
/// still, and the Kuronami water shell becomes a black strip instead of shrinking.
const MOVE_VERTEX: u32 = 0x8000;
/// And the one that tells it that the piece is mirrored.
const MIRRORED: u32 = 64;

fn rows(m: &Matrix) -> [Line; 4] {
    bytemuck::cast(*m)
}

fn vector(a: Vec3, e: f32) -> Line {
    [a.x, a.y, a.z, e]
}

impl Paints {
    pub fn new(kit: &Arc<Kit>) -> Self {
        let mut piece = Box::new(PieceBlock::zeroed());
        piece.search[0] = bytemuck::cast([-1i32, 4, 0, 0]);
        Self {
            kit: kit.clone(),
            mark: 0,
            mirrored: false,
            frame: Box::new(FrameBlock::zeroed()),
            piece,
            bones: Box::new(BoneBlock::zeroed()),
            frame_at: None,
            piece_at: None,
            bones_at: None,
            engine: None,
            reflection: None,
            scene: None,
            depth: None,
            marks: None,
            around: None,
            groups: HashMap::new(),
        }
    }

    pub fn create(
        kit: &Kit,
        ps: &[Option<PaintCpu>],
        tex: &[Option<TextureView>],
    ) -> Vec<Option<Paint>> {
        ps.iter()
            .map(|p| Paint::new(kit, p.as_ref()?, tex))
            .collect()
    }

    /// Once in every frame, before anything is drawn.
    pub fn frame(&mut self, q: &PaintFrame) {
        let (cy, sy) = (q.cam.yaw.cos(), q.cam.yaw.sin());
        let (cp, sp) = (q.cam.tilt.cos(), q.cam.tilt.sin());
        let fov = if q.fov > 0.0 { q.fov } else { q.cam.fov_h };
        #[allow(clippy::excessive_precision)]
        let ty = (fov * 0.00872664626).tan() * 9.0 / 16.0;
        let tx = ty * q.aspect;
        let f = vec3(cy * cp, sy * cp, sp);
        let r = vec3(-sy, cy, 0.0);
        let u = vec3(-cy * sp, -sy * sp, cp);
        let o = q.cam.eye;
        let (ff, rr, uu) = ([f.x, f.y, f.z], [r.x, r.y, r.z], [u.x, u.y, u.z]);
        *self.frame = Zeroable::zeroed();
        let v = &mut self.frame.camera;
        // World seen from the camera to the screen, in the three copies the programs read; then the way back from the pixel.
        for b in [0, 4, 8] {
            for k in 0..3 {
                v[b + k] = [rr[k] / tx, uu[k] / ty, 0.0, ff[k]];
            }
            v[b + 3] = [0.0, 0.0, 5.0, 0.0];
        }
        // To the view and back, then to the camera and back: outside of shadows the two are the same. The sheets that widen toward the
        // screen (vines of Gaia's Vengeance, on the equip) read the second pair; with zeros they had no width.
        for b in [28, 36] {
            for k in 0..3 {
                v[b + k] = [rr[k], uu[k], ff[k], 0.0];
            }
            v[b + 3] = [0.0, 0.0, 0.0, 1.0];
            v[b + 4] = vector(r, 0.0);
            v[b + 5] = vector(u, 0.0);
            v[b + 6] = vector(f, 0.0);
            v[b + 7] = [0.0, 0.0, 0.0, 1.0];
        }
        let (w, h) = (q.width, q.height);
        for b in [60, 64] {
            v[b] = vector(r * (tx * 2.0 / w), 0.0);
            v[b + 1] = vector(u * (-ty * 2.0 / h), 0.0);
            v[b + 2] = [0.0, 0.0, 0.0, 0.2];
            v[b + 3] = vector(f - r * tx + u * ty, 0.0);
        }
        v[82] = vector(f, 0.0);
        v[83] = vector(u, 0.0);
        v[84] = vector(r, 0.0);
        v[85] = vector(u, 0.0);
        v[86] = vector(r, 0.0);
        v[87] = [0.0, 0.0, 0.2, 0.0];
        v[88] = [0.5, -0.5, 0.5, 0.5];
        v[89] = vector(o, 0.0);
        v[91] = vector(o, 0.0);
        v[92] = vector(o * -1.0, 0.0);
        v[145] = [w, h, 1.0 / w, 1.0 / h];
        v[148] = v[145];
        v[149] = [0.5 / w, 0.5 / h, 1.0 - 0.5 / w, 1.0 - 0.5 / h];
        v[152] = [1.0; 4];
        v[153..156].fill([0.0, 0.0, 0.0, 1.0]);
        v[156] = [0.0, 1.0, 0.0, 0.0];
        v[158] = [0.0, 0.0, 0.0, 1.0];
        v[159] = [0.0, q.time, q.time, q.dt];
        v[174] = vector(MAP_SCALE, 1.0);
        v[212] = [0.0, 0.0, 8.0, 0.0];
        self.frame.sun[0] = vector(q.sun_color, 0.0);
        self.frame.sun[1] = vector(q.sun, 0.0);
        // Most Low programs of what others hold have the sun as their only light, without shadows: the sun of Ascent (color of the file x
        // intensity 7 / pi) reaches them in the shade too.
        self.frame.open_sun[0] = [2.228, 1.454, 0.704, 0.0];
        self.frame.open_sun[1] = vector(q.sun, 0.0);
        for k in [13, 14, 16] {
            self.frame.indirect[k] = [q.brightness; 4];
        }
        self.frame.indirect[15] = vector(q.light_color, 0.0);
        self.frame.loose[0] = [1.0, 0.0, 0.0, 0.0];
        // what was sent for the frame before is gone
        (self.frame_at, self.piece_at, self.bones_at) = (None, None, None);
        if self.reflection != q.reflection {
            self.reflection = q.reflection.clone();
            self.around = None;
        }
    }

    /// Without them, these layers were invisible (the pulse of the Kuronami reload).
    pub fn depth(&mut self, of: Option<(TextureView, TextureView)>) {
        (self.depth, self.marks) = of.unzip();
        self.around = None;
    }

    /// Image already drawn behind the transparencies; none outside first person.
    pub fn scene(&mut self, image: Option<TextureView>) {
        self.scene = image;
        self.around = None;
    }

    pub fn piece(&mut self, bones: &[Matrix], root: &Matrix, smallest: Vec3, largest: Vec3) {
        let recovery = rigid_inverse(root);
        for (to, b) in self.bones.iter_mut().zip(bones) {
            let m = times(b, &recovery);
            *to = std::array::from_fn(|k| std::array::from_fn(|j| m[j * 4 + k]));
        }
        self.bones[bones.len().min(MAX_BONES)..].fill(Zeroable::zeroed());
        self.bones_at = None;
        let p = &mut self.piece.piece;
        *p = Zeroable::zeroed();
        self.mirrored = is_mirrored(root);
        p[0][0] = f32::from_bits(MOVE_VERTEX | if self.mirrored { MIRRORED } else { 0 });
        p[2..6].copy_from_slice(&rows(root));
        p[6..10].copy_from_slice(&rows(&recovery));
        p[22] = [1.0, 1.0, 1.0, 0.0];
        let middle = transform_point((smallest + largest) * 0.5, root);
        p[23] = vector(middle, 0.0);
        for k in [27, 29] {
            p[k] = vector(smallest, 0.0);
            p[k + 1] = vector(largest, 0.0);
        }
        p[48][3] = 1.0;
        p[49][3] = 1.0;
        // Half box of the piece on the world axes (ObjectBounds) and its radius: it is the height that fills the SplashX water tanks. With
        // zero here, everything above the middle would be empty.
        let side = (largest - smallest) * 0.5;
        let half = [side.x, side.y, side.z];
        let mut radius = 0.0;
        for e in 0..3 {
            let mut s = 0.0;
            for k in 0..3 {
                s += root[k * 4 + e].abs() * half[k];
            }
            p[28 + e][3] = s;
            radius += s * s;
        }
        p[23][3] = radius.sqrt();
        self.piece_at = None;
    }

    /// Particles: the piece stays at the world origin. `owner`: matrix of the effect when the emitter lives in its space. The material
    /// rotates the sheet around this piece's axes (the Phaseguard screen tilts up 32 degrees this way); with the identity it came out lying
    /// down. `place`: even out of its own space, the game tells the material where the effect is. The Spectrum lines take their color from
    /// it; with zero they stayed green forever.
    pub fn released(&mut self, owner: Option<&Matrix>, place: Vec3) {
        let p = &mut self.piece.piece;
        *p = Zeroable::zeroed();
        self.mirrored = owner.is_some_and(is_mirrored);
        p[0][0] = f32::from_bits(MOVE_VERTEX | if self.mirrored { MIRRORED } else { 0 });
        let (there, back) = owner.map_or((IDENTITY, IDENTITY), |m| (*m, rigid_inverse(m)));
        p[2..6].copy_from_slice(&rows(&there));
        p[6..10].copy_from_slice(&rows(&back));
        p[23] = vector(place, 0.0);
        p[22] = [1.0, 1.0, 1.0, 0.0];
        p[48][3] = 1.0;
        p[49][3] = 1.0;
        self.piece.mesh = Zeroable::zeroed();
        self.piece_at = None;
    }

    /// How the image of a particle with model is split. When zeroed, every model with a flipbook image always read its corner: the flame of
    /// the Elderflame equip did not appear.
    pub fn mesh(&mut self, columns: i32, lines: i32) {
        self.piece.mesh = Zeroable::zeroed();
        self.piece.mesh[0] = [
            1.0 / columns.max(1) as f32,
            1.0 / lines.max(1) as f32,
            0.0,
            0.0,
        ];
        self.piece_at = None;
    }

    /// Where the flat particles face and how the image is split.
    pub fn sheet(&mut self, c: &[Line]) {
        self.piece.sheet = Zeroable::zeroed();
        self.piece.sheet[..c.len()].copy_from_slice(c);
        self.piece_at = None;
    }

    /// After this, the corners and the draw. `search`: where a boneless mesh takes uv, tangents and color from.
    pub fn bind(
        &mut self,
        v: &mut Renderer,
        p: &Paint,
        two_sided: bool,
        search: Option<&BindGroup>,
    ) {
        let side = if p.two_sided || two_sided {
            1
        } else if self.mirrored {
            2
        } else {
            0
        };
        let at = [
            *self.frame_at.get_or_insert_with(|| v.put(&*self.frame)),
            *self.piece_at.get_or_insert_with(|| v.put(&*self.piece)),
            *self.bones_at.get_or_insert_with(|| v.put(&*self.bones)),
        ];
        let kit = &self.kit;
        let engine = self.engine.get_or_insert_with(|| {
            let part = |size: usize| {
                BindingResource::Buffer(BufferBinding {
                    buffer: v.frame_numbers(),
                    offset: 0,
                    size: NonZeroU64::new(size as u64),
                })
            };
            let all = [
                part(size_of::<FrameBlock>()),
                part(size_of::<PieceBlock>()),
                part(size_of::<BoneBlock>()),
            ];
            gpu::group(&kit.device, "paint: engine", &kit.engine, &all)
        });
        if self.around.is_none() {
            if self.groups.len() > 32 {
                self.groups.clear();
            }
            let all = [&self.reflection, &self.scene, &self.depth, &self.marks].map(Clone::clone);
            let made =
                self.groups
                    .entry(all)
                    .or_insert_with_key(|[reflection, scene, depth, marks]| {
                        let with = [
                            see(reflection.as_ref().unwrap_or(&kit.nothing[1])),
                            see(scene.as_ref().unwrap_or(&kit.nothing[0])),
                            see(depth.as_ref().unwrap_or(&kit.no_depth)),
                            see(marks.as_ref().unwrap_or(&kit.no_mark)),
                        ];
                        gpu::group(&kit.device, "paint: around", &kit.around, &with)
                    });
            self.around = Some(made.clone());
        }
        let on_screen = if v.target() == Target::Screen { 3 } else { 0 };
        let look = p.look(kit, side + on_screen);
        let pass = v.pass();
        pass.set_pipeline(look);
        pass.set_stencil_reference(self.mark);
        pass.set_bind_group(0, &*engine, &at);
        pass.set_bind_group(1, &p.worn.lock().unwrap().1, &[]);
        pass.set_bind_group(2, self.around.as_ref(), &[]);
        if p.rigid {
            pass.set_bind_group(3, search, &[]);
        }
        if p.form.corners == Corners::Model {
            pass.set_vertex_buffer(2, kit.zero.slice(..));
        }
    }
    /// A rectangle in the middle of the screen, with what `Paint::on_screen` made. `size`: half of the screen is 1.
    pub fn on_screen(
        &mut self,
        v: &mut Renderer,
        p: &Paint,
        look: &RenderPipeline,
        size: [f32; 2],
    ) {
        self.bind(v, p, true, None);
        let at = v.put_corners(&[[size[0], size[1], 0.0, 0.0]]);
        let data = v.frame_corners().clone();
        let pass = v.pass();
        pass.set_pipeline(look);
        pass.set_vertex_buffer(0, data.slice(at..));
        pass.draw(0..4, 0..1);
    }
}

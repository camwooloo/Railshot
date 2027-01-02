//! Our renderer: one forward pass with everything lit in place, then glow and the style's colours.
//!
//! Bounced light and reflections come from small pictures that are taken all over the scene when it
//! changes (`surround.rs`). While nothing changes, they cost no more than reading a texture.
//!
//! What keeps it fast:
//! - materials are painted into textures once at startup (`bake.wgsl`)
//! - the shadow map is redrawn only when something in the scene has moved
//! - objects with the same shape go to the graphics card as one draw call
//! - embers and dust are worked out on the graphics card, with nothing to update

use crate::assets::{Model, Style};
use crate::dlss::{self, Dlss};
use crate::drawn::Drawn;
use crate::figures::Figures;
use crate::ground::Ground;
use crate::hidden::Hidden;
use crate::land::Land;
use crate::levels::{self, LEVELS, Levels};
use crate::look::Tone;
use crate::meadow::{self, Meadow};
use crate::mesh::{DRAWN, Mesh, Vertex};
use crate::rays::Rays;
use crate::reflex::{Reflex, Timing};
use crate::rig::Figure;
use crate::scene::{Environment, LightKind, Material, Rgb};
use crate::solid::Block;
use crate::surface::{Surface, ToonKind};
use crate::surround::Surround;
use crate::vfx::{self, draw::Vfx};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;
use winit::window::Window;

pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rg11b10Ufloat;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const TEXTURE_SIZE: u32 = 1024;
/// Shadow maps: three for the sun, one for a spot, six for a lamp that shines all around.
const MAX_SHADOWS: usize = 16;
const SUN_MAPS: usize = 3;
/// Seconds between pictures of what moves in each of them. Nobody sees that shadows far away are this much behind.
const SUN_EVERY: [f32; SUN_MAPS] = [0.0, 1.0 / 60.0, 1.0 / 30.0];
/// Half the width in metres of the two sharper maps around the camera.
const SUN_NEAR: [f32; 2] = [9.0, 36.0];
/// How long the first picture of a scene may wait for bounced light.
const LIGHT_WAIT: Duration = Duration::from_secs(1);
/// Looking at one thing for a probe takes about as long as drawing this many triangles.
const PROBE_LOOK: usize = 50;
const BLOOM_LEVELS: usize = 5;
pub const MAX_LIGHTS: usize = 32;
/// The space around all lamps is cut into this many cells. Each cell knows which lamps reach it.
const NEAR_CELLS: glam::UVec3 = glam::UVec3::new(32, 8, 32);
const MAX_GLOWS: usize = 8;
pub const MAX_ELEMENTS: usize = 16;
const PARTICLES: u32 = 1500;
const RAIN: u32 = 9000;
/// The graphics card is timed on one frame in this many, to keep the cost of measuring low.
const GPU_TIME_EVERY: u64 = 32;
pub const NEAR: f32 = 0.05;
/// Views that a frame may need besides the player's: shadow maps, then probes.
const EYE_STRIDE: u64 = 256;
/// The view from above that shows where grass grows.
const GROUND_EYE: usize = FIRST_PROBE_EYE + crate::surround::EYES;
pub const FIRST_PROBE_EYE: usize = 1 + MAX_SHADOWS;

/// How much the graphics card may do for the picture. A setting of the computer, not of the scene.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra];
    pub fn label(self) -> &'static str {
        ["Low", "Medium", "High", "Ultra"][self as usize]
    }
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|q| q.label().eq_ignore_ascii_case(text))
    }
    fn shadow_size(self) -> u32 {
        [1024, 2048, 2048, 3072][self as usize]
    }
    /// Blades of grass in a patch at the camera, at most.
    fn grass(self) -> u32 {
        [1600, 3200, 5200, 8000][self as usize]
    }
    fn shadow_taps(self) -> i32 {
        [5, 8, 16, 28][self as usize]
    }
    /// Directions and steps for hidden light near surfaces.
    fn occlusion(self) -> Option<(i32, i32)> {
        [None, Some((1, 4)), Some((2, 4)), Some((3, 8))][self as usize]
    }
    fn mirror_steps(self) -> i32 {
        [0, 0, 16, 40][self as usize]
    }
    fn shaft_steps(self) -> i32 {
        [0, 0, 12, 24][self as usize]
    }
    /// Widest pictures on models, in pixels.
    fn picture_size(self) -> u32 {
        [512, 1024, 2048, 4096][self as usize]
    }
    pub fn probes(self) -> usize {
        [400, 800, 1600, 3200][self as usize]
    }
    pub fn cube_size(self) -> u32 {
        [128, 128, 256, 256][self as usize]
    }
}

/// Draw the scene smaller and make a large picture out of several frames. Works on every graphics card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Upscale {
    /// Every pixel is drawn, and edges are smoothed within the frame.
    #[default]
    Off,
    /// Drawn at full size, and smoothed over several frames.
    Native,
    Quality,
    Balanced,
    Performance,
}

impl Upscale {
    pub const ALL: [Upscale; 5] = [
        Upscale::Off,
        Upscale::Native,
        Upscale::Quality,
        Upscale::Balanced,
        Upscale::Performance,
    ];
    pub fn label(self) -> &'static str {
        ["Off", "Native", "Quality", "Balanced", "Performance"][self as usize]
    }
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|u| u.label().eq_ignore_ascii_case(text))
    }
    /// Size of the scene as it is drawn, for a picture of this size.
    fn drawn(self, whole: (u32, u32)) -> (u32, u32) {
        let smaller = |n: u32| ((n as f32 * self.scale()).round() as u32).max(1);
        (smaller(whole.0), smaller(whole.1))
    }
    /// Part of the width and height that is drawn.
    pub fn scale(self) -> f32 {
        [1.0, 1.0, 1.0 / 1.5, 0.58, 0.5][self as usize]
    }
}

/// Points spread evenly over a pixel (Halton), from -0.5 to 0.5.
fn spread(i: u32) -> Vec2 {
    let halton = |base: u32| {
        let (mut f, mut r, mut n) = (1.0, 0.0, i + 1);
        while n > 0 {
            f /= base as f32;
            r += f * (n % base) as f32;
            n /= base;
        }
        r - 0.5
    };
    Vec2::new(halton(2), halton(3))
}

/// Which parts of the scene shader are switched on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Variant {
    occlusion: bool,
    shafts: bool,
    mirror: i32,
    taps: i32,
    soft: bool,
    samples: u32,
    /// Rays for the shadow of each lamp, 0 without ray tracing.
    rays: i32,
    /// Tall painted clouds.
    towers: bool,
    /// Grass that grows by itself.
    grass: bool,
    /// A fire behind the horizon.
    fire: bool,
}

impl Variant {
    /// The same for the shaders.
    fn constants(self, capture: bool) -> [(&'static str, f64); 11] {
        let on = |b: bool| b as u32 as f64;
        [
            ("OCCLUSION", on(self.occlusion)),
            ("SHAFTS", on(self.shafts)),
            ("MIRROR_STEPS", self.mirror as f64),
            ("SHADOW_TAPS", self.taps as f64),
            ("SOFT_SHADOWS", on(self.soft)),
            ("RAYS", on(self.rays > 0)),
            ("SHADOW_RAYS", self.rays.max(1) as f64),
            ("CAPTURE", on(capture)),
            ("TOWERS", on(self.towers)),
            ("GRASS_GROWS", on(self.grass)),
            ("FIRE_SKY", on(self.fire || capture)),
        ]
    }
    /// Land is never drawn with rays, because they don't know it.
    fn without_rays(self) -> (u64, Self) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let plain = Self {
            rays: 0,
            mirror: if self.rays > 0 { 0 } else { self.mirror },
            ..self
        };
        let mut h = DefaultHasher::new();
        plain.hash(&mut h);
        (h.finish(), plain)
    }
}

struct ScenePipelines {
    variant: Variant,
    /// Depth only, drawn before, so that the costly light is only worked out for what is in front.
    first: wgpu::RenderPipeline,
    solid: Solid,
    /// For surfaces that move, once there are some.
    living: Option<wgpu::RenderPipeline>,
    /// Ink lines around things drawn as in an anime, whole ones and those with parts cut away.
    lines: Option<[wgpu::RenderPipeline; 2]>,
    sky: wgpu::RenderPipeline,
}

/// Pipelines for the kinds of surfaces: painted at the start, with pictures, with parts cut away, and the last three drawn as in an anime: whole, cut away, and leaves.
type Solid = [wgpu::RenderPipeline; 6];
/// The kind of surfaces that move and shine by themselves. Their pipeline is only made when one is there, and passes without it draw them as painted.
const LIVING: usize = 6;
/// Whether parts of this kind are cut away.
fn is_cut(kind: usize) -> bool {
    matches!(kind, 2 | 4 | 5)
}

/// A material made from pictures, on the graphics card.
pub struct Skin {
    group: wgpu::BindGroup,
    pub cutout: bool,
    pub tile: f32,
    toon: bool,
    leaf: bool,
    /// Has an ink line around it.
    line: bool,
    /// Moves and shines by itself.
    pub living: bool,
    color: wgpu::TextureView,
}

impl Skin {
    fn kind(&self) -> usize {
        if self.living {
            LIVING
        } else if self.leaf {
            5
        } else {
            1 + self.cutout as usize + 2 * self.toon as usize
        }
    }
}

/// Corners and triangles of every shape.
pub struct Vertices {
    pub corners: wgpu::Buffer,
    pub order: wgpu::Buffer,
}

/// One object as it was last put in its place.
pub struct Placed {
    pub gpu: GpuInstance,
    pub mesh: usize,
    pub skin: Option<usize>,
}

/// One stretch of a mesh with one material. No skin means the object decides.
pub struct Part {
    pub range: Range<u32>,
    pub base: i32,
    pub skin: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub backend: wgpu::Backends,
    pub msaa: u32,
    pub vsync: bool,
    pub latency: u32,
    pub quality: Quality,
    pub upscale: Upscale,
    /// Let NVIDIA's DLSS do the upscaling. Asked for. It only happens in builds and on cards that have it.
    pub dlss: bool,
    /// Asked for. It only happens on cards that can do it.
    pub rays: bool,
    pub reflex: Reflex,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            backend: wgpu::Backends::VULKAN,
            msaa: 4,
            vsync: false,
            latency: 2,
            quality: Quality::High,
            upscale: Upscale::Off,
            // It looks better in motion, but the engine's own way is a lot faster.
            dlss: false,
            rays: false,
            reflex: Reflex::default(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrawItem {
    /// Place in the list of basic shapes, followed by the imported models.
    pub mesh: usize,
    pub material: Material,
    /// Place in the list of materials made from pictures, which then takes the place of `material`.
    pub skin: Option<usize>,
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
    pub glow: f32,
    pub element: usize,
    pub tint: Option<Rgb>,
    pub seed: u32,
    /// Which of its faces a drawn figure shows.
    pub face: u8,
    /// Its place in the list of poses, for models that move.
    pub pose: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightItem {
    pub kind: LightKind,
    pub pos: Vec3,
    pub dir: Vec3,
    pub color: Vec3,
    pub range: f32,
    pub angle: f32,
    pub shadows: bool,
    /// Counts for bounced light.
    pub bounce: bool,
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

/// What needs drawing, apart from the pipeline.
struct Draws<'a> {
    vertices: &'a wgpu::Buffer,
    indices: &'a wgpu::Buffer,
    skins: &'a [Skin],
    no_skin: &'a Skin,
    batches: &'a [Batch],
    /// Which entries of `order` each group of the same things uses.
    order: &'a wgpu::Buffer,
    /// All things of a group, or those of each level apart.
    seen: &'a [Range<u32>],
    leveled: bool,
    minor: bool,
    /// How many bytes further the places of figures in the last picture are, where motion is drawn.
    before: Option<u64>,
}

impl Draws<'_> {
    fn any(&self, b: &Batch) -> bool {
        if self.leveled {
            self.seen[b.group * LEVELS..][..LEVELS]
                .iter()
                .any(|s| !s.is_empty())
        } else {
            !self.seen[b.group].is_empty()
        }
    }
    fn draw_batch(&self, pass: &mut wgpu::RenderPass, b: &Batch) {
        if !self.leveled {
            return pass.draw_indexed(b.range.clone(), b.base, self.seen[b.group].clone());
        }
        for (range, seen) in b.levels.iter().zip(&self.seen[b.group * LEVELS..]) {
            if !seen.is_empty() && !range.is_empty() {
                pass.draw_indexed(range.clone(), b.base, seen.clone());
            }
        }
    }
    /// Only how far away things are, without those that have parts cut away.
    fn draw_depth(&self, pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.order.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_bind_group(3, &self.no_skin.group, &[]);
        pass.set_pipeline(pipeline);
        for b in self.batches.iter().filter(|b| {
            self.any(b)
                && b.skin
                    .and_then(|i| self.skins.get(i))
                    .is_none_or(|s| !s.cutout)
        }) {
            self.draw_batch(pass, b);
        }
    }
    /// Shadows and the first pass need `pictures` only for what is cut away.
    /// Seen from above for the grass: what may be grass itself, or what may lie on it.
    fn draw_ground(&self, pass: &mut wgpu::RenderPass, cover: bool) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.order.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for b in self
            .batches
            .iter()
            .filter(|b| self.any(b) && !b.figure && (cover || !b.minor))
        {
            let skin = b.skin.and_then(|i| self.skins.get(i));
            if if cover {
                skin.is_none_or(|s| !s.cutout)
            } else {
                skin.is_none()
            } {
                self.draw_batch(pass, b);
            }
        }
    }
    fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        pipelines: &Solid,
        living: Option<&wgpu::RenderPipeline>,
        pictures: bool,
    ) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.order.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut set = (usize::MAX, usize::MAX);
        let mut moving = None;
        if pictures {
            // The pipelines ask for one, also where nothing reads it.
            pass.set_bind_group(3, &self.no_skin.group, &[]);
        }
        for b in self
            .batches
            .iter()
            .filter(|b| (self.minor || !b.minor) && self.any(b))
        {
            if let Some(before) = self.before.filter(|_| moving != Some(b.figure)) {
                // Everything but figures keeps its shape.
                pass.set_vertex_buffer(2, self.vertices.slice(if b.figure { before } else { 0 }..));
                moving = Some(b.figure);
            }
            let skin = b.skin.and_then(|i| Some((i, self.skins.get(i)?)));
            let kind = skin.map_or(0, |(_, s)| s.kind());
            if set.0 != kind {
                pass.set_pipeline(if kind == LIVING {
                    living.unwrap_or(&pipelines[0])
                } else {
                    &pipelines[kind]
                });
                set = (kind, usize::MAX);
            }
            if let Some((i, s)) = skin.filter(|s| (pictures || is_cut(kind)) && s.0 != set.1) {
                pass.set_bind_group(3, &s.group, &[]);
                set.1 = i;
            }
            self.draw_batch(pass, b);
        }
    }
    /// The backs of slightly larger copies, which show as a line around everything drawn as in an anime.
    fn draw_lines(&self, pass: &mut wgpu::RenderPass, pipelines: &[wgpu::RenderPipeline; 2]) {
        let mut set = None;
        for b in self.batches.iter().filter(|b| self.any(b)) {
            let Some(s) = b.skin.and_then(|i| self.skins.get(i)).filter(|s| s.line) else {
                continue;
            };
            if set != Some(s.cutout) {
                pass.set_pipeline(&pipelines[s.cutout as usize]);
                set = Some(s.cutout);
            }
            pass.set_bind_group(3, &s.group, &[]);
            self.draw_batch(pass, b);
        }
    }
}

/// One shadow map: where it looks from, and whether it has to be drawn again.
struct Shadow {
    eye: Eye,
    info: [f32; 4],
    dirty: bool,
    /// Something moved in it that only shows in a sharper map for now.
    stale: bool,
    /// Something moved far away. It is drawn again soon, but not for every picture.
    later: bool,
    drawn: Option<Instant>,
}

/// What can be seen from somewhere: six planes, and the size below which nothing shows.
#[derive(Clone, Copy)]
pub struct Volume {
    planes: [Vec4; 6],
    from: Vec3,
    /// The smallest radius that shows, in metres, and how much larger it gets with each metre of distance.
    least: (f32, f32),
    /// The same for how far a simpler shape may be off.
    allowed: (f32, f32),
}

impl Volume {
    fn new(m: &[[f32; 4]; 4], from: Vec3, least: (f32, f32), allowed: (f32, f32)) -> Self {
        let m = Mat4::from_cols_array_2d(m);
        let [x, y, z, w] = [m.row(0), m.row(1), m.row(2), m.row(3)];
        let planes = [w + x, w - x, w + y, w - y, z, w - z].map(|p| {
            let length = p.truncate().length();
            // An endless view has no plane at the far end.
            if length > 1e-6 { p / length } else { Vec4::W }
        });
        Self {
            planes,
            from,
            least,
            allowed,
        }
    }
    /// `ball` is a middle and a radius.
    fn sees(&self, ball: Vec4) -> bool {
        let at = ball.truncate().extend(1.0);
        self.planes.iter().all(|p| p.dot(at) >= -ball.w)
            && (self.least == (0.0, 0.0)
                || ball.w
                    >= self.least.0 + self.least.1 * (ball.truncate().distance(self.from) - ball.w))
    }
    /// How far the shape of something may be off without showing.
    fn allowed(&self, ball: Vec4) -> f32 {
        self.allowed.0 + self.allowed.1 * (ball.truncate().distance(self.from) - ball.w).max(0.0)
    }
    /// The same for a box that lies along the axes, which fits wide flat things better than a ball.
    pub fn sees_box(&self, middle: Vec3, half: Vec3) -> bool {
        self.planes
            .iter()
            .all(|p| p.dot(middle.extend(1.0)) >= -p.truncate().abs().dot(half))
    }
    /// How near the closest point of a box is.
    pub fn near(&self, middle: Vec3, half: Vec3) -> f32 {
        ((self.from - middle).abs() - half).max(Vec3::ZERO).length()
    }
    pub fn allowed_box(&self, middle: Vec3, half: Vec3) -> f32 {
        self.allowed.0 + self.allowed.1 * self.near(middle, half)
    }
    /// Whether something is well within the four sides, whatever its height.
    fn holds(&self, ball: Vec4, edge: f32) -> bool {
        let at = ball.truncate().extend(1.0);
        self.planes[..4].iter().all(|p| p.dot(at) > ball.w + edge)
    }
}

impl Shadow {
    fn volume(&self, texels: u32) -> Volume {
        let flat = self.info[1] == 0.0;
        // Things smaller than a dot of the map leave no shadow worth drawing.
        let dot = if flat {
            self.info[2] / texels as f32
        } else {
            0.0
        };
        Volume::new(
            &self.eye.view_proj,
            Vec3::ZERO,
            (dot * 0.75, 0.0),
            (dot * 0.5, 0.0),
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuInstance {
    pub pos: [f32; 4],
    pub rot: [f32; 4],
    pub scale_glow: [f32; 4],
    pub tag: [u32; 4],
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
    inv_view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    right: [f32; 4],
    up: [f32; 4],
    ambient: [f32; 4],
    mist: [f32; 4],
    misc: [f32; 4],
    room_min: [f32; 4],
    room_max: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    sky_top: [f32; 4],
    sky_horizon: [f32; 4],
    sky_ground: [f32; 4],
    shading: [f32; 4],
    effects: [f32; 4],
    weather: [f32; 4],
    screen: [f32; 4],
    shift: [f32; 4],
    grid_min: [f32; 4],
    grid_size: [f32; 4],
    cube_at: [f32; 4],
    near_min: [f32; 4],
    near_size: [f32; 4],
    drawn: [f32; 4],
    figures: [f32; 4],
    fire: [f32; 4],
    air: [f32; 4],
    shadow_proj: [[[f32; 4]; 4]; MAX_SHADOWS],
    shadow_info: [[f32; 4]; MAX_SHADOWS],
    lights: [GpuLight; MAX_LIGHTS],
    glows: [[f32; 4]; MAX_GLOWS],
    materials: [[f32; 4]; 16],
    detail: [[f32; 4]; 16],
    elements: [[f32; 4]; MAX_ELEMENTS * 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostData {
    exposure: f32,
    time: f32,
    bloom: f32,
    vignette: f32,
    contrast: f32,
    saturation: f32,
    warmth: f32,
    grain: f32,
    tone: f32,
    pixel: f32,
    levels: f32,
    outline: f32,
    outline_color: [f32; 4],
    dark_tint: [f32; 4],
    light_tint: [f32; 4],
    focus: f32,
    blur: f32,
    paint: f32,
    fringe: f32,
    size: [f32; 4],
    adapt: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UpscaleData {
    reproject: [[f32; 4]; 4],
    small: [f32; 4],
    large: [f32; 4],
    jitter: [f32; 2],
    exposure: f32,
    fresh: f32,
}

/// One view of the scene: its matrix and where it is taken from.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Eye {
    pub view_proj: [[f32; 4]; 4],
    pub at: [f32; 4],
}

/// Tile size in metres, how metallic, how much edges wear, strength of the bumps.
pub const MATERIALS: [[f32; 4]; Material::ALL.len()] = [
    [3.2, 0.0, 0.35, 1.0], // stone
    [3.6, 0.0, 0.45, 1.0], // flagstone
    [1.25, 0.0, 0.0, 1.0], // ember basalt
    [1.4, 1.0, 1.0, 1.0],  // steel
    [1.1, 0.85, 1.0, 1.0], // iron
    [0.9, 1.0, 0.5, 1.0],  // gold
    [1.3, 0.0, 0.7, 1.0],  // ceramic
    [1.3, 0.0, 0.25, 1.0], // walnut
    [0.8, 0.0, 0.3, 1.0],  // polymer
    [1.0, 0.0, 0.0, 0.0],  // plain
    [2.4, 0.0, 0.2, 1.0],  // plaster
    [1.0, 0.0, 0.0, 0.0],  // glowing
    [2.2, 0.0, 0.2, 1.0],  // cobblestone
    [1.6, 0.0, 0.2, 1.0],  // bricks
    [1.8, 0.0, 0.2, 1.0],  // roof tiles
    [2.5, 0.0, 0.0, 1.0],  // grass
];

/// Average brightness of each material's texture, so that recolouring keeps its detail.
pub const BRIGHTNESS: [f32; Material::ALL.len()] = [
    0.055, 0.075, 0.085, 0.33, 0.085, 0.42, 0.46, 0.065, 0.5, 0.6, 0.55, 0.6, 0.17, 0.16, 0.15,
    0.09,
];

struct Batch {
    range: Range<u32>,
    levels: [Range<u32>; LEVELS],
    base: i32,
    skin: Option<usize>,
    /// Its place in `Renderer::groups`.
    group: usize,
    figure: bool,
    /// Too small for its number of triangles to matter for bounced light.
    minor: bool,
}

struct Targets {
    color: Option<wgpu::TextureView>,
    resolved: wgpu::TextureView,
    resolved_texture: wgpu::Texture,
    depth: wgpu::TextureView,
    bloom: Vec<wgpu::TextureView>,
    down_groups: Vec<wgpu::BindGroup>,
    up_groups: Vec<wgpu::BindGroup>,
    final_group: wgpu::BindGroup,
    /// What the scene shader reads of this picture.
    screen_group: wgpu::BindGroup,
    /// The one without rays, while `screen_group` is the one with them.
    plain_group: Option<wgpu::BindGroup>,
    /// Everything below is only there when the style and the quality need it.
    pre: Option<Pre>,
    occlusion: Option<[(wgpu::TextureView, wgpu::BindGroup); 2]>,
    shafts: Option<[(wgpu::TextureView, wgpu::BindGroup); 2]>,
    history: Option<wgpu::Texture>,
    focus: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    paint: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    large: Option<Large>,
    /// Size of the scene as it is drawn, which upscaling makes smaller than the picture.
    drawn: (u32, u32),
}

struct Pre {
    depth: wgpu::TextureView,
    normal: wgpu::TextureView,
    motion: Option<wgpu::TextureView>,
}

/// The picture that upscaling builds, and the one from the frame before.
struct Large {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    past: wgpu::Texture,
    group: wgpu::BindGroup,
    /// For drawing lines on the small picture.
    lines: wgpu::BindGroup,
}

/// What has to exist for this style at this quality.
#[derive(Clone, Copy, PartialEq, Default)]
struct Needs {
    variant: Variant,
    pre: bool,
    focus: bool,
    paint: bool,
    upscale: Upscale,
    dlss: bool,
}

/// Average graphics card time in milliseconds for each part of a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct GpuTimes {
    /// The first pass, hidden light near surfaces and light shafts.
    pub effects: f32,
    pub scene: f32,
    /// Making the large picture out of the small one, and what a lens does to it.
    pub upscale: f32,
    pub bloom: f32,
    pub finish: f32,
    /// Bending characters into their poses. Only on cards that can time it, as with the shadows.
    pub figures: f32,
    pub shadows: f32,
}

impl GpuTimes {
    pub fn total(&self) -> f32 {
        self.effects
            + self.scene
            + self.upscale
            + self.bloom
            + self.finish
            + self.figures
            + self.shadows
    }
}

struct GpuTimer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    period: f32,
    /// Set while a measurement is on its way back.
    waiting: Option<mpsc::Receiver<bool>>,
    /// Whether the last measurement had passes for effects.
    effects: bool,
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
            .map(|(x, y, c)| {
                ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4)
                    as u8
            })
            .collect();
        Self {
            width: w,
            height: h,
            rgba,
        }
    }
    /// Pictures of one size next to each other, so many in a row, with a thin line between them.
    pub fn sheet(all: &[Self], across: u32) -> Self {
        const GAP: u32 = 4;
        let Some(first) = all.first() else {
            return Self {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            };
        };
        let across = across.min(all.len() as u32).max(1);
        let down = (all.len() as u32).div_ceil(across);
        let (width, height) = (
            (first.width + GAP) * across - GAP,
            (first.height + GAP) * down - GAP,
        );
        let mut rgba = [32, 32, 32, 255].repeat((width * height) as usize);
        for (i, image) in all.iter().enumerate() {
            let (x, y) = (
                i as u32 % across * (first.width + GAP),
                i as u32 / across * (first.height + GAP),
            );
            for row in 0..image.height.min(first.height) {
                let (to, from) = (
                    (((y + row) * width + x) * 4) as usize,
                    (row * image.width * 4) as usize,
                );
                let long = (image.width.min(first.width) * 4) as usize;
                rgba[to..to + long].copy_from_slice(&image.rgba[from..from + long]);
            }
        }
        Self {
            width,
            height,
            rgba,
        }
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
    /// Only there on graphics cards with Reflex.
    reflex: Option<Timing>,
    surface: Option<wgpu::Surface<'static>>,
    pane: Option<Pane>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Where frames go while there is no window to show them in.
    offscreen: Option<Offscreen>,
    can_copy: bool,
    uncapped: wgpu::PresentMode,
    pub adapter_name: String,
    pub backend: String,
    /// Seconds the last frame spent waiting for the graphics card and the screen.
    pub waited: f32,
    pub options: Options,
    /// Everything in full detail, for looking at one model alone.
    pub fine: bool,
    /// Never wait for bounced light to be finished.
    pub in_passing: bool,

    shapes: Vertices,
    corner_count: u32,
    /// Models that can move, and the shapes of those that are in use.
    figures: Option<Figures>,
    /// Models that are drawings, and where they are now.
    drawn: Option<Drawn>,
    /// Grass, once a look has asked for it.
    meadow: Option<Meadow>,
    drawn_shader: wgpu::ShaderModule,
    /// Land, where a scene has some.
    ground: Option<Ground>,
    /// The squares of it that the camera sees, and how many that was in the last picture.
    ground_seen: Vec<u32>,
    /// Where the probes for bounced light lie around, while land is so wide that they can't be everywhere.
    lit_around: Option<Vec3>,
    /// How many of `meshes` belong to no figure.
    still_meshes: usize,
    meshes: Vec<Vec<Part>>,
    /// The simpler versions of each of those.
    levels: Vec<Levels>,
    /// Where each of the still ones is solid.
    solid: Vec<Vec<Block>>,
    hidden: Hidden,
    /// Things that have moved since the list was made. They hide nothing.
    loose: Vec<bool>,
    /// Which figures the camera or a shadow map to draw can see.
    figures_seen: Vec<bool>,
    skins: Vec<Skin>,
    no_skin: Skin,
    skin_layout: wgpu::BindGroupLayout,
    painter: Painter,
    instances: wgpu::Buffer,
    instance_capacity: usize,
    /// Numbers of things: first all of them, then what each view of this frame can see.
    order: wgpu::Buffer,
    order_capacity: usize,
    /// What the probes see.
    probe_order: wgpu::Buffer,
    /// Things that are drawn together, as places in `placed`.
    groups: Vec<Range<u32>>,
    /// For each group, where its piece of the shape is, and how far the simpler versions of it are off.
    pieces: Vec<(Option<(Vec3, Vec3)>, [f32; LEVELS - 1])>,
    /// What the camera sees of each group, each level apart.
    seen: Vec<Range<u32>>,
    /// The middle and radius of everything in `placed`.
    balls: Vec<Vec4>,
    /// How far each mesh reaches from its middle, before it is made larger.
    reach: Vec<Vec3>,
    /// What decides the order of the things, for each thing, and that order.
    keys: Vec<u64>,
    sorted: Vec<u32>,
    /// Things that have moved since the last frame.
    changed: Vec<u32>,
    /// The same list as the last frame saw it, and what it has to become.
    old_instances: wgpu::Buffer,
    placed: Vec<Placed>,
    moved: bool,
    can_trace: bool,
    rays: Option<Rays>,
    ray_scene: Option<(
        wgpu::BindGroupLayout,
        wgpu::PipelineLayout,
        wgpu::ShaderModule,
    )>,
    /// The shader for surfaces that move, without and with rays. Made when the first one is there.
    living: [Option<wgpu::ShaderModule>; 2],
    batches: Vec<Batch>,
    frame_buffer: wgpu::Buffer,
    eyes: wgpu::Buffer,
    frame_layout: wgpu::BindGroupLayout,
    frame_group: wgpu::BindGroup,
    near_lights: wgpu::Buffer,
    material_layout: wgpu::BindGroupLayout,
    material_views: (wgpu::TextureView, wgpu::TextureView),
    material_group: wgpu::BindGroup,
    surface_sampler: wgpu::Sampler,
    compare: wgpu::Sampler,
    linear: wgpu::Sampler,
    screen_layout: wgpu::BindGroupLayout,
    effect_layout: wgpu::BindGroupLayout,
    /// Stands in for textures that a style doesn't need.
    blank: Blank,
    post_buffer: wgpu::Buffer,
    post_layout: wgpu::BindGroupLayout,

    scene_shader: wgpu::ShaderModule,
    scene_layout: wgpu::PipelineLayout,
    scenes: Vec<ScenePipelines>,
    capture: ScenePipelines,
    /// Smoothed within the frame, and over several.
    particle_pipelines: [wgpu::RenderPipeline; 2],
    shadow_pipelines: Solid,
    pre_pipelines: Solid,
    move_pipelines: Solid,
    upscale_layout: wgpu::BindGroupLayout,
    upscale_buffer: wgpu::Buffer,
    upscale_pipeline: wgpu::RenderPipeline,
    lines_pipeline: wgpu::RenderPipeline,
    /// The motion of the sky, which only DLSS wants to have in the picture.
    far_pipeline: wgpu::RenderPipeline,
    far_group: wgpu::BindGroup,
    /// Started the first time it is wanted. The error stays, so that it is only tried once.
    dlss: Option<Result<Dlss, String>>,
    dlss_coming: Option<dlss::Starting>,
    /// The next frame has to have everything that was asked for.
    complete: bool,
    /// One pixel that tells DLSS how bright the picture will be.
    brightness: wgpu::Texture,
    /// There is no earlier picture that fits.
    fresh: bool,
    last_eye: Vec3,
    effects: Effects,
    bright_pipeline: wgpu::RenderPipeline,
    down_pipeline: wgpu::RenderPipeline,
    up_pipeline: wgpu::RenderPipeline,
    focus_pipeline: wgpu::RenderPipeline,
    paint_pipeline: wgpu::RenderPipeline,
    final_pipeline: wgpu::RenderPipeline,

    look: Environment,
    needs: Needs,
    /// The box around everything that can be seen.
    bounds: (Vec3, Vec3),
    /// The same without the land.
    own_bounds: Option<(Vec3, Vec3)>,
    room: (Vec3, Vec3),
    spawn: Vec3,
    lights: Vec<LightItem>,
    /// The lamps as they were when the bounced light was last worked out.
    bounced_from: Vec<LightItem>,
    /// Bounced light was worked out while a lamp was lit that shouldn't count for it.
    stray_light: bool,
    /// Made when the first effect is needed.
    vfx: Option<Vfx>,
    /// Lamps of effects, which come after those of the scene in `all_lights`.
    effect_lights: usize,
    all_lights: Vec<LightItem>,
    /// Where the camera was when the lamps were picked.
    lights_from: Vec3,
    shadow_layers: Vec<wgpu::TextureView>,
    shadows: Vec<Shadow>,
    sun: Option<Vec3>,
    surround: Surround,
    targets: Targets,
    data: FrameData,
    timer: Option<GpuTimer>,
    pub gpu_times: GpuTimes,
    frame: u64,
    ui: Option<Ui>,
    pub triangles: u32,
    pub draw_calls: u32,
    pub shadow_redraws: u64,
    /// The quality has changed, so the pictures on models are needed at another size.
    pub pictures_wanted: bool,
}

pub fn texture(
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
    texture_for(device, label, size, format, samples, usage).create_view(&Default::default())
}

fn texture_for(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0.max(1),
            height: size.1.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub struct PipelineInfo<'a> {
    pub label: &'a str,
    pub layout: &'a wgpu::PipelineLayout,
    pub module: &'a wgpu::ShaderModule,
    pub vs: &'a str,
    pub fs: Option<&'a str>,
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub targets: &'a [Option<wgpu::ColorTargetState>],
    pub depth: Option<wgpu::DepthStencilState>,
    pub samples: u32,
    pub topology: wgpu::PrimitiveTopology,
    pub cull: Option<wgpu::Face>,
    pub front: wgpu::FrontFace,
    pub constants: &'a [(&'a str, f64)],
}

pub fn pipeline(device: &wgpu::Device, p: PipelineInfo) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(p.label),
        layout: Some(p.layout),
        vertex: wgpu::VertexState {
            module: p.module,
            entry_point: Some(p.vs),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: p.constants,
                ..Default::default()
            },
            buffers: p.buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: p.topology,
            cull_mode: p.cull,
            front_face: p.front,
            ..Default::default()
        },
        depth_stencil: p.depth,
        multisample: wgpu::MultisampleState {
            count: p.samples,
            ..Default::default()
        },
        fragment: p.fs.map(|fs| wgpu::FragmentState {
            module: p.module,
            entry_point: Some(fs),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: p.constants,
                ..Default::default()
            },
            targets: p.targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

struct Blank {
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    screen: wgpu::BindGroup,
}

/// Hidden light and light shafts, each in two steps.
struct Effects {
    layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    occlusion: [wgpu::RenderPipeline; 2],
    shafts: [wgpu::RenderPipeline; 2],
}

const OCCLUSION: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const SHAFTS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const NORMALS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const MOTION: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const LARGE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

impl Effects {
    fn pipelines(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        quality: Quality,
    ) -> [[wgpu::RenderPipeline; 2]; 2] {
        let (slices, steps) = quality.occlusion().unwrap_or((2, 4));
        let constants = [
            ("SLICES", slices as f64),
            ("STEPS", steps as f64),
            ("AIR_STEPS", quality.shaft_steps().max(1) as f64),
        ];
        [
            (["fs_occlusion", "fs_smooth"], OCCLUSION),
            (["fs_shafts", "fs_shafts_smooth"], SHAFTS),
        ]
        .map(|(names, format)| {
            names.map(|fs| {
                pipeline(
                    device,
                    PipelineInfo {
                        label: fs,
                        layout,
                        module,
                        vs: "vs",
                        fs: Some(fs),
                        buffers: &[],
                        targets: &[Some(format.into())],
                        depth: None,
                        samples: 1,
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull: None,
                        front: wgpu::FrontFace::Ccw,
                        constants: &constants,
                    },
                )
            })
        })
    }
}

fn depth_entry(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: Vec<wgpu::BindingResource>,
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

/// One set of pipelines for each kind of surface. `make` gets the kind, and what to switch on for it.
fn solid(
    constants: &[(&'static str, f64)],
    cull: Option<wgpu::Face>,
    make: impl Fn(usize, &[(&'static str, f64)], Option<wgpu::Face>) -> wgpu::RenderPipeline,
) -> Solid {
    [0, 1, 2, 3, 4, 5].map(|kind| {
        let mut all = constants.to_vec();
        all.extend([
            ("PICTURES", (kind > 0) as u32 as f64),
            ("CUTOUT", is_cut(kind) as u32 as f64),
            ("LEAF", (kind == 5) as u32 as f64),
        ]);
        // Leaves and fences are seen from both sides.
        make(kind, &all, cull.filter(|_| !is_cut(kind)))
    })
}

/// The scene's pipelines are made the first time a style asks for them.
fn scene_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    variant: Variant,
    capture: bool,
) -> ScenePipelines {
    let constants = variant.constants(capture);
    let target = [Some(wgpu::ColorTargetState::from(if capture {
        crate::surround::CAPTURE_FORMAT
    } else {
        HDR
    }))];
    let depth = |write| wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(write),
        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
        stencil: Default::default(),
        bias: Default::default(),
    };
    let samples = variant.samples;
    let topology = wgpu::PrimitiveTopology::TriangleList;
    ScenePipelines {
        variant,
        first: pipeline(
            device,
            PipelineInfo {
                label: "scene depth",
                layout,
                module,
                vs: "vs_depth",
                fs: Some("fs_nothing"),
                buffers: &[Some(VERTICES), Some(ORDER)],
                targets: &[Some(wgpu::ColorTargetState {
                    format: target[0].as_ref().map_or(HDR, |t| t.format),
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                })],
                depth: Some(depth(true)),
                samples,
                topology,
                constants: &[],
                cull: Some(wgpu::Face::Back),
                front: wgpu::FrontFace::Ccw,
            },
        ),
        // Cube pictures are mirrored, and probes need to see the backs of things to know that they are inside one.
        solid: solid(
            &constants,
            (!capture).then_some(wgpu::Face::Back),
            |kind, constants, cull| {
                pipeline(
                    device,
                    PipelineInfo {
                        constants,
                        label: "scene",
                        layout,
                        module,
                        vs: "vs",
                        fs: Some(if kind > 2 && !capture {
                            "fs_toon"
                        } else {
                            "fs"
                        }),
                        buffers: &[Some(VERTICES), Some(ORDER)],
                        targets: &target,
                        depth: Some(depth(true)),
                        samples,
                        topology,
                        cull,
                        front: if capture {
                            wgpu::FrontFace::Cw
                        } else {
                            wgpu::FrontFace::Ccw
                        },
                    },
                )
            },
        ),
        living: None,
        lines: (!capture).then(|| {
            [0.0, 1.0].map(|cut| {
                let constants: Vec<_> = constants
                    .into_iter()
                    .chain([("PICTURES", 1.0), ("CUTOUT", cut)])
                    .collect();
                pipeline(
                    device,
                    PipelineInfo {
                        label: "ink",
                        layout,
                        module,
                        vs: "vs_ink",
                        fs: Some("fs_ink"),
                        buffers: &[Some(VERTICES), Some(ORDER)],
                        targets: &target,
                        depth: Some(depth(true)),
                        samples,
                        topology,
                        constants: &constants,
                        cull: Some(wgpu::Face::Front),
                        front: wgpu::FrontFace::Ccw,
                    },
                )
            })
        }),
        sky: pipeline(
            device,
            PipelineInfo {
                label: "sky",
                layout,
                module,
                vs: "vs_sky",
                fs: Some(if capture { "fs_sky_probe" } else { "fs_sky" }),
                buffers: &[],
                targets: &target,
                depth: Some(depth(false)),
                samples,
                topology,
                cull: None,
                front: wgpu::FrontFace::Ccw,
                constants: &constants,
            },
        ),
    }
}

/// The one for surfaces that move: the scene's own shader with `living.wgsl` at the end of its surface.
fn living_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    variant: Variant,
) -> wgpu::RenderPipeline {
    let depth = wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
        stencil: Default::default(),
        bias: Default::default(),
    };
    pipeline(
        device,
        PipelineInfo {
            constants: &variant.constants(false),
            label: "living",
            layout,
            module,
            vs: "vs",
            fs: Some("fs"),
            buffers: &[Some(VERTICES), Some(ORDER)],
            targets: &[Some(HDR.into())],
            depth: Some(depth),
            samples: variant.samples,
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull: Some(wgpu::Face::Back),
            front: wgpu::FrontFace::Ccw,
        },
    )
}

fn living_source(rays: bool) -> String {
    let own = include_str!("shaders/living.wgsl");
    let (helpers, body) = own
        .split_once("//HELPERS")
        .and_then(|o| o.1.split_once("//BODY"))
        .unwrap_or_default();
    let scene = if rays {
        RAY_SCENE.to_string()
    } else {
        [
            include_str!("shaders/common.wgsl"),
            include_str!("shaders/scene.wgsl"),
            include_str!("shaders/no_rays.wgsl"),
        ]
        .concat()
    };
    scene
        .replace("    //@surface end", body)
        .replace(
            "//LIVE",
            &format!("live: array<vec4<f32>, {}>,", crate::living::SIZE),
        )
        // The colour of the object tells how much of it has appeared instead.
        .replace(
            "v.color = select(part, o.tag.w, part == 0u || o.tag.w != 0u);",
            "v.color = part;",
        )
        + helpers
}

const MEADOW: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/scene.wgsl"),
    include_str!("shaders/no_rays.wgsl"),
    include_str!("shaders/meadow.wgsl")
);
const RAY_SCENE: &str = concat!(
    "enable wgpu_ray_query;\nenable wgpu_binding_array;\n",
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/scene.wgsl"),
    include_str!("shaders/rays.wgsl"),
);

pub const VERTICES: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Uint32],
};

/// Where a corner was in the last picture.
const BEFORE: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![6 => Float32x3],
};

/// The number of the thing to draw. A list of them says what can be seen from somewhere.
pub const ORDER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 4,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![5 => Uint32],
};

fn color(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    })
}

pub fn shader(device: &wgpu::Device, label: &str, code: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    })
}

pub fn tex_entry(binding: u32, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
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

pub fn sampler_entry(binding: u32, ty: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    }
}

pub fn buffer_entry(
    binding: u32,
    vis: wgpu::ShaderStages,
    ty: wgpu::BufferBindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Has nothing changed about the lamps that cast shadows?
fn only_plain_lamps_changed(old: &[LightItem], new: &[LightItem]) -> bool {
    let both = old.len().min(new.len());
    // The flashes of effects come and go at the end of the list.
    old.iter()
        .zip(new)
        .all(|(a, b)| a == b || !a.shadows && !b.shadows)
        && old[both..].iter().chain(&new[both..]).all(|l| !l.shadows)
}

/// Is a lamp lit whose light shouldn't bounce?
fn stray(lights: &[LightItem]) -> bool {
    lights
        .iter()
        .any(|l| !l.bounce && l.color.max_element() > 0.0)
}

/// Things that have changed, given in rising order, as few pieces to send: neighbours go together, and so do those with a small gap between them.
fn runs(changed: &[u32]) -> Vec<Range<usize>> {
    // What lies in a gap is sent once more as it is, which is cheaper than another call.
    const GAP: usize = 8;
    let mut all: Vec<Range<usize>> = vec![];
    for i in changed.iter().map(|i| *i as usize) {
        match all.last_mut() {
            Some(r) if i <= r.end + GAP => r.end = r.end.max(i + 1),
            _ => all.push(i..i + 1),
        }
    }
    all
}

fn write_runs(queue: &wgpu::Queue, buffer: &wgpu::Buffer, placed: &[Placed], changed: &[u32]) {
    let mut list: Vec<GpuInstance> = vec![];
    for r in runs(changed) {
        list.clear();
        list.extend(placed[r.clone()].iter().map(|p| p.gpu));
        queue.write_buffer(
            buffer,
            (r.start * size_of::<GpuInstance>()) as u64,
            bytemuck::cast_slice(&list),
        );
    }
}

/// Is the light of the lamps so different that it's worth working out how it bounces again?
/// Lamps that only bob or flicker a little are not.
fn lit_differently(old: &[LightItem], new: &[LightItem]) -> bool {
    let bounce = |l: &&LightItem| l.bounce;
    old.iter().filter(bounce).count() != new.iter().filter(bounce).count()
        || old
            .iter()
            .filter(bounce)
            .zip(new.iter().filter(bounce))
            .any(|(a, b)| {
                a.kind != b.kind
                    || a.pos.distance(b.pos) > 0.4
                    || a.dir.dot(b.dir) < 0.97
                    || (a.angle - b.angle).abs() > 5.0
                    || (a.range - b.range).abs() > a.range * 0.2
                    || (a.color - b.color).abs().max_element() > a.color.max_element() * 0.25
            })
}

/// Which lamps reach each cell of the space around them, one bit for each lamp. Returns the lowest corner and the size of a cell too.
fn lamps_by_place(lights: &[LightItem]) -> (Vec3, Vec3, Vec<u32>) {
    let n = NEAR_CELLS;
    let mut cells = vec![0u32; n.element_product() as usize];
    let low = lights
        .iter()
        .map(|l| l.pos - l.range)
        .reduce(Vec3::min)
        .unwrap_or(Vec3::ZERO);
    let high = lights
        .iter()
        .map(|l| l.pos + l.range)
        .reduce(Vec3::max)
        .unwrap_or(Vec3::ONE);
    let size = ((high - low) / n.as_vec3()).max(Vec3::splat(0.01));
    for (i, l) in lights.iter().enumerate() {
        let cell = |p: Vec3| {
            ((p - low) / size)
                .floor()
                .as_ivec3()
                .clamp(glam::IVec3::ZERO, n.as_ivec3() - 1)
                .as_uvec3()
        };
        let (a, b) = (cell(l.pos - l.range), cell(l.pos + l.range));
        for z in a.z..=b.z {
            for y in a.y..=b.y {
                for x in a.x..=b.x {
                    let corner = low + glam::UVec3::new(x, y, z).as_vec3() * size;
                    let nearest = l.pos.clamp(corner, corner + size);
                    if nearest.distance_squared(l.pos) <= l.range * l.range {
                        cells[(x + n.x * (y + n.y * z)) as usize] |= 1 << i;
                    }
                }
            }
        }
    }
    (low, size, cells)
}

/// The graphics card and the window, which are ready at once. It can show an interface while the rest of the renderer is made.
pub struct Card {
    surface: wgpu::Surface<'static>,
    pub base: Base,
    ui: Ui,
}

/// What everything else is made with. Another thread can have a copy.
#[derive(Clone)]
pub struct Base {
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    adapter_name: String,
    backend: String,
    can_trace: bool,
    /// The window can be read, for glass that blurs what is behind it.
    can_copy: bool,
    uncapped: wgpu::PresentMode,
    options: Options,
}

impl Card {
    /// Without a usable Vulkan driver, as on some laptops, DirectX 12 does it.
    pub fn new(window: Arc<Window>, options: Options) -> Result<Self, String> {
        match Self::with(window.clone(), options) {
            Err(e) if options.backend == wgpu::Backends::VULKAN => Self::with(
                window,
                Options {
                    backend: wgpu::Backends::DX12,
                    ..options
                },
            )
            .map_err(|other| {
                if other == e {
                    e
                } else {
                    format!("{e}. With DirectX 12: {other}")
                }
            }),
            r => r,
        }
    }

    fn with(window: Arc<Window>, options: Options) -> Result<Self, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = options.backend;
        desc.flags = if cfg!(debug_assertions) {
            wgpu::InstanceFlags::debugging()
        } else {
            wgpu::InstanceFlags::empty()
        };
        let own = if options.backend == wgpu::Backends::VULKAN && !cfg!(debug_assertions) {
            crate::reflex::instance()
        } else {
            None
        };
        let instance = own.unwrap_or_else(|| wgpu::Instance::new(desc));
        let size = window.inner_size();
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("no drawing surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("no graphics card found: {e}"))?;
        let info = adapter.get_info();
        let (adapter_name, backend) = (info.name.clone(), info.backend.to_string());

        let timing = wgpu::Features::TIMESTAMP_QUERY;
        let can_trace = info.backend == wgpu::Backend::Vulkan
            && adapter.features().contains(crate::rays::FEATURES);
        let mut limits = wgpu::Limits::default().using_resolution(adapter.limits());
        // All corners are in one buffer. The usual limit is too small for many detailed characters.
        limits.max_buffer_size = adapter.limits().max_buffer_size;
        limits.max_storage_buffer_binding_size = adapter.limits().max_storage_buffer_binding_size;
        // The tactical shooter reads materials with more pictures than ours have.
        limits.max_sampled_textures_per_shader_stage = adapter
            .limits()
            .max_sampled_textures_per_shader_stage
            .clamp(limits.max_sampled_textures_per_shader_stage, 48);
        if can_trace {
            limits = limits.using_acceleration_structure_values(adapter.limits());
            limits.max_binding_array_elements_per_shader_stage = crate::rays::PICTURES;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("railshot"),
            // The light buffer is half the size of the usual format. Every desktop card can draw to it.
            required_features: adapter.features()
                & (timing
                    | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
                    | crate::shooter::WANTS)
                | wgpu::Features::RG11B10UFLOAT_RENDERABLE
                | if can_trace {
                    crate::rays::FEATURES
                } else {
                    wgpu::Features::empty()
                },
            required_limits: limits,
            // SAFETY: ray queries are the only experimental part in use, and only while the person turns ray tracing on.
            experimental_features: if can_trace {
                unsafe { wgpu::ExperimentalFeatures::enabled() }
            } else {
                wgpu::ExperimentalFeatures::disabled()
            },
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| format!("the graphics card refused to start: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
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
        let can_copy = caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
        config.present_mode = if options.vsync {
            wgpu::PresentMode::Fifo
        } else {
            uncapped
        };
        config.desired_maximum_frame_latency = options.latency;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        surface.configure(&device, &config);

        let ui = Ui {
            renderer: egui_wgpu::Renderer::new(&device, format, Default::default()),
            jobs: vec![],
            screen: egui_wgpu::ScreenDescriptor {
                size_in_pixels: [config.width, config.height],
                pixels_per_point: 1.0,
            },
        };
        Ok(Self {
            surface,
            base: Base {
                device,
                queue,
                config,
                adapter_name,
                backend,
                can_trace,
                can_copy,
                uncapped,
                options,
            },
            ui,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let c = &mut self.base.config;
        if width > 0 && height > 0 && (width, height) != (c.width, c.height) {
            (c.width, c.height) = (width, height);
            self.surface.configure(&self.base.device, c);
        }
    }
    pub fn set_ui(
        &mut self,
        textures: egui::TexturesDelta,
        jobs: Vec<egui::ClippedPrimitive>,
        pixels_per_point: f32,
    ) {
        let b = &self.base;
        self.ui.set(
            &b.device,
            &b.queue,
            (b.config.width, b.config.height),
            textures,
            jobs,
            pixels_per_point,
        );
    }
    /// Show only the interface. Returns false if the window can't be drawn to right now.
    pub fn show(&mut self) -> Result<bool, String> {
        let b = &self.base;
        only_ui(&self.surface, &b.device, &b.queue, &b.config, &self.ui)
    }
}

fn only_ui(
    surface: &wgpu::Surface,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    config: &wgpu::SurfaceConfiguration,
    ui: &Ui,
) -> Result<bool, String> {
    use wgpu::CurrentSurfaceTexture as C;
    let output = match surface.get_current_texture() {
        C::Success(t) | C::Suboptimal(t) => t,
        C::Outdated | C::Lost => {
            surface.configure(device, config);
            return Ok(false);
        }
        C::Timeout | C::Occluded => return Ok(false),
        C::Validation => return Err("the graphics card refused the frame".into()),
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    ui.draw(
        &mut encoder,
        &output.texture.create_view(&Default::default()),
    );
    queue.submit([encoder.finish()]);
    queue.present(output);
    Ok(true)
}

impl Ui {
    fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        mut textures: egui::TexturesDelta,
        jobs: Vec<egui::ClippedPrimitive>,
        pixels_per_point: f32,
    ) {
        for (id, deltas) in std::mem::take(&mut textures.set) {
            for delta in deltas {
                self.renderer.update_texture(device, queue, id, &delta);
            }
        }
        for id in std::mem::take(&mut textures.free) {
            self.renderer.free_texture(&id);
        }
        self.screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let extra = self
            .renderer
            .update_buffers(device, queue, &mut encoder, &jobs, &self.screen);
        queue.submit(extra.into_iter().chain([encoder.finish()]));
        self.jobs = jobs;
    }
    /// Nothing but the interface, in a picture as large as the window.
    fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interface"),
                color_attachments: &[color(target, wgpu::LoadOp::Clear(wgpu::Color::BLACK))],
                ..Default::default()
            })
            .forget_lifetime();
        if !self.jobs.is_empty() {
            self.renderer.render(&mut pass, &self.jobs, &self.screen);
        }
    }
}

/// A place in the interface that shows the scene. The scene is drawn into a picture of this size.
struct Pane {
    size: (u32, u32),
    view: wgpu::TextureView,
    id: egui::TextureId,
}

const _: fn() = || {
    fn other_thread<T: Send>() {}
    other_thread::<Renderer>();
};

impl Renderer {
    pub fn new(window: Arc<Window>, options: Options) -> Result<Self, String> {
        let card = Card::new(window, options)?;
        Ok(Self::make(card.base.clone()).join(card))
    }

    /// The slow part: everything that needs no window. Runs on any thread.
    pub fn make(base: Base) -> Self {
        let Base {
            device,
            queue,
            config,
            adapter_name,
            backend,
            can_trace,
            can_copy,
            uncapped,
            options,
        } = base;
        let format = config.format;
        let timing = wgpu::Features::TIMESTAMP_QUERY;
        // Shapes.
        let (shapes, corner_count, meshes, levels, blocks, reach) =
            Self::geometry(&device, &[], 0, can_trace, &[]);

        let uniform = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frame_buffer = uniform("frame", size_of::<FrameData>() as u64);
        let post_buffer = uniform("post", size_of::<PostData>() as u64);
        let eyes = uniform("eyes", (GROUND_EYE + 1) as u64 * EYE_STRIDE);
        let order = Self::order_buffer(&device, 1024);
        let probe_order = Self::order_buffer(&device, 1024);
        let instance_capacity = 256;
        let instances = Self::instance_buffer(&device, instance_capacity);
        let old_instances = Self::instance_buffer(&device, instance_capacity);
        let upscale_buffer = uniform("upscale", size_of::<UpscaleData>() as u64);

        use wgpu::ShaderStages as S;
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                buffer_entry(0, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                buffer_entry(
                    1,
                    S::VERTEX_FRAGMENT,
                    wgpu::BufferBindingType::Storage { read_only: true },
                ),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: S::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: std::num::NonZeroU64::new(size_of::<Eye>() as u64),
                    },
                    count: None,
                },
                buffer_entry(
                    3,
                    S::VERTEX,
                    wgpu::BufferBindingType::Storage { read_only: true },
                ),
                buffer_entry(
                    4,
                    S::VERTEX_FRAGMENT,
                    wgpu::BufferBindingType::Storage { read_only: true },
                ),
            ],
        });
        let near_lights = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lamps by place"),
            size: (NEAR_CELLS.element_product() * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = Self::frame_group(
            &device,
            &frame_layout,
            [
                &frame_buffer,
                &instances,
                &eyes,
                &old_instances,
                &near_lights,
            ],
        );

        let painter = Painter::new(&device);
        let material_views = painter.bake(&device, &queue);
        let skin_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pictures"),
            entries: &[
                buffer_entry(0, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                tex_entry(1, wgpu::TextureViewDimension::D2),
                tex_entry(2, wgpu::TextureViewDimension::D2),
                tex_entry(3, wgpu::TextureViewDimension::D2),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("materials"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2Array),
                tex_entry(1, wgpu::TextureViewDimension::D2Array),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                depth_entry(3, wgpu::TextureViewDimension::D2Array),
                sampler_entry(4, wgpu::SamplerBindingType::Comparison),
                sampler_entry(5, wgpu::SamplerBindingType::Filtering),
                tex_entry(6, wgpu::TextureViewDimension::D3),
                tex_entry(7, wgpu::TextureViewDimension::D3),
                tex_entry(8, wgpu::TextureViewDimension::D3),
                tex_entry(9, wgpu::TextureViewDimension::D3),
                tex_entry(10, wgpu::TextureViewDimension::Cube),
                // Grass is lit by its corners.
            ]
            .map(|e| wgpu::BindGroupLayoutEntry {
                visibility: S::VERTEX_FRAGMENT,
                ..e
            }),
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
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let no_skin = painter.skin(
            &device,
            &queue,
            &skin_layout,
            &surface_sampler,
            &Surface::default(),
            1,
        );
        let surround = Surround::new(&device, options.quality, &linear);
        let (shadow_view, shadow_layers) = Self::shadow_maps(&device, options.quality, 1);
        let material_group = Self::material_group(
            &device,
            &material_layout,
            &material_views,
            &surface_sampler,
            &shadow_view,
            &compare,
            &linear,
            &surround,
        );
        let float = wgpu::TextureViewDimension::D2;
        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen"),
            entries: &[
                tex_entry(0, float),
                tex_entry(1, float),
                depth_entry(2, float),
                tex_entry(3, float),
            ],
        });
        let effect_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects"),
            entries: &[
                depth_entry(0, float),
                tex_entry(1, float),
                tex_entry(2, float),
            ],
        });
        let blank_color = texture(&device, "blank", (1, 1), HDR, 1, true);
        let blank_depth = texture(&device, "blank", (1, 1), DEPTH, 1, true);
        let view = wgpu::BindingResource::TextureView;
        let blank = Blank {
            screen: bind(
                &device,
                &screen_layout,
                vec![
                    view(&blank_color),
                    view(&blank_color),
                    view(&blank_depth),
                    view(&blank_color),
                ],
            ),
            color: blank_color,
            depth: blank_depth,
        };
        let in_both = |e| wgpu::BindGroupLayoutEntry {
            visibility: S::VERTEX_FRAGMENT,
            ..e
        };
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2),
                in_both(sampler_entry(1, wgpu::SamplerBindingType::Filtering)),
                in_both(tex_entry(2, wgpu::TextureViewDimension::D2)),
                buffer_entry(3, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                depth_entry(4, wgpu::TextureViewDimension::D2),
                tex_entry(5, wgpu::TextureViewDimension::D2),
            ],
        });

        // Pipelines.
        let common = include_str!("shaders/common.wgsl");
        let scene_shader = shader(
            &device,
            "scene",
            &[
                common,
                include_str!("shaders/scene.wgsl"),
                include_str!("shaders/no_rays.wgsl"),
            ]
            .concat(),
        );
        let particle_shader = shader(
            &device,
            "particles",
            &[common, include_str!("shaders/particles.wgsl")].concat(),
        );
        let drawn_shader = shader(
            &device,
            "drawn",
            &[common, include_str!("shaders/drawn.wgsl")].concat(),
        );
        let post_shader = shader(&device, "post", include_str!("shaders/post.wgsl"));
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let scene_layout = layout(&[
            Some(&frame_layout),
            Some(&material_layout),
            Some(&screen_layout),
            Some(&skin_layout),
        ]);
        let cut_only = layout(&[Some(&frame_layout), None, None, Some(&skin_layout)]);
        let effects_only = layout(&[
            Some(&frame_layout),
            Some(&material_layout),
            Some(&effect_layout),
        ]);
        let frame_only = layout(&[Some(&frame_layout)]);
        let post_only = layout(&[Some(&post_layout)]);
        let depth = |write, compare, bias| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias,
        };
        let hdr = [Some(wgpu::ColorTargetState::from(HDR))];
        let add = [Some(wgpu::ColorTargetState {
            format: HDR,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    // Only petals cover what is behind them. Everything else shines and has an alpha of 0.
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        })];
        let out = [Some(wgpu::ColorTargetState::from(format))];
        use wgpu::PrimitiveTopology::{TriangleList, TriangleStrip};
        let ccw = wgpu::FrontFace::Ccw;
        let capture = scene_pipelines(
            &device,
            &scene_layout,
            &scene_shader,
            Variant {
                taps: 4,
                samples: 1,
                towers: true,
                ..Default::default()
            },
            true,
        );
        let effects_shader = shader(
            &device,
            "effects",
            &[common, include_str!("shaders/effects.wgsl")].concat(),
        );
        let [occlusion, shafts] =
            Effects::pipelines(&device, &effects_only, &effects_shader, options.quality);
        let effects = Effects {
            layout: effects_only,
            module: effects_shader,
            occlusion,
            shafts,
        };
        let back = Some(wgpu::Face::Back);
        let pre_pipelines = solid(&[], back, |kind, _, cull| {
            pipeline(
                &device,
                PipelineInfo {
                    label: "first pass",
                    layout: if is_cut(kind) { &cut_only } else { &frame_only },
                    module: &scene_shader,
                    vs: if is_cut(kind) { "vs_pre_cut" } else { "vs_pre" },
                    fs: Some(if is_cut(kind) { "fs_pre_cut" } else { "fs_pre" }),
                    buffers: &[Some(VERTICES), Some(ORDER)],
                    targets: &[Some(NORMALS.into())],
                    depth: Some(depth(
                        true,
                        wgpu::CompareFunction::GreaterEqual,
                        Default::default(),
                    )),
                    samples: 1,
                    topology: TriangleList,
                    cull,
                    front: ccw,
                    constants: &[],
                },
            )
        });
        let move_pipelines = solid(&[], back, |kind, _, cull| {
            pipeline(
                &device,
                PipelineInfo {
                    label: "first pass with motion",
                    layout: if is_cut(kind) { &cut_only } else { &frame_only },
                    module: &scene_shader,
                    vs: if is_cut(kind) {
                        "vs_move_cut"
                    } else {
                        "vs_move"
                    },
                    fs: Some(if is_cut(kind) {
                        "fs_move_cut"
                    } else {
                        "fs_move"
                    }),
                    buffers: &[Some(VERTICES), Some(ORDER), Some(BEFORE)],
                    targets: &[Some(NORMALS.into()), Some(MOTION.into())],
                    depth: Some(depth(
                        true,
                        wgpu::CompareFunction::GreaterEqual,
                        Default::default(),
                    )),
                    samples: 1,
                    topology: TriangleList,
                    cull,
                    front: ccw,
                    constants: &[],
                },
            )
        });
        let upscale_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[
                tex_entry(0, float),
                depth_entry(1, float),
                tex_entry(2, float),
                tex_entry(3, float),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
                buffer_entry(5, S::FRAGMENT, wgpu::BufferBindingType::Uniform),
            ],
        });
        let upscale_shader = shader(&device, "upscale", include_str!("shaders/upscale.wgsl"));
        let upscale_pipeline = pipeline(
            &device,
            PipelineInfo {
                label: "upscale",
                layout: &layout(&[Some(&upscale_layout)]),
                module: &upscale_shader,
                vs: "vs",
                fs: Some("fs"),
                buffers: &[],
                targets: &[Some(LARGE.into())],
                depth: None,
                samples: 1,
                topology: TriangleList,
                cull: None,
                front: ccw,
                constants: &[],
            },
        );
        let far_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("far"),
            entries: &[buffer_entry(
                5,
                S::FRAGMENT,
                wgpu::BufferBindingType::Uniform,
            )],
        });
        let far_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("far"),
            layout: &far_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 5,
                resource: upscale_buffer.as_entire_binding(),
            }],
        });
        let far_pipeline = pipeline(
            &device,
            PipelineInfo {
                label: "far",
                layout: &layout(&[Some(&far_layout)]),
                module: &upscale_shader,
                vs: "vs",
                fs: Some("fs_far"),
                buffers: &[],
                targets: &[Some(MOTION.into())],
                depth: Some(depth(
                    false,
                    wgpu::CompareFunction::Equal,
                    Default::default(),
                )),
                samples: 1,
                topology: TriangleList,
                cull: None,
                front: ccw,
                constants: &[],
            },
        );
        let brightness = texture_for(
            &device,
            "brightness",
            (1, 1),
            wgpu::TextureFormat::R32Float,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let shadow_pipelines = solid(&[], back, |kind, _, cull| {
            pipeline(
                &device,
                PipelineInfo {
                    label: "shadow",
                    layout: if is_cut(kind) { &cut_only } else { &frame_only },
                    module: &scene_shader,
                    vs: if is_cut(kind) {
                        "vs_depth_cut"
                    } else {
                        "vs_depth"
                    },
                    fs: is_cut(kind).then_some("fs_depth_cut"),
                    buffers: &[Some(VERTICES), Some(ORDER)],
                    targets: &[],
                    depth: Some(depth(
                        true,
                        wgpu::CompareFunction::LessEqual,
                        wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 2.0,
                            clamp: 0.0,
                        },
                    )),
                    samples: 1,
                    topology: TriangleList,
                    cull,
                    front: ccw,
                    constants: &[],
                },
            )
        });
        let particle_pipelines = [options.msaa, 1].map(|samples| {
            pipeline(
                &device,
                PipelineInfo {
                    label: "particles",
                    layout: &frame_only,
                    module: &particle_shader,
                    vs: "vs",
                    fs: Some("fs"),
                    buffers: &[],
                    targets: &add,
                    depth: Some(depth(
                        false,
                        wgpu::CompareFunction::GreaterEqual,
                        Default::default(),
                    )),
                    samples,
                    topology: TriangleStrip,
                    cull: None,
                    front: ccw,
                    constants: &[],
                },
            )
        });
        let post = |label, fs, targets| {
            pipeline(
                &device,
                PipelineInfo {
                    label,
                    layout: &post_only,
                    module: &post_shader,
                    vs: if label == "final" { "vs_final" } else { "vs" },
                    fs: Some(fs),
                    buffers: &[],
                    targets,
                    depth: None,
                    samples: 1,
                    topology: TriangleList,
                    cull: None,
                    front: ccw,
                    constants: &[],
                },
            )
        };
        let bright_pipeline = post("bright", "fs_bright", &hdr);
        let down_pipeline = post("down", "fs_down", &hdr);
        let up_pipeline = post("up", "fs_up", &add);
        let focus_pipeline = post("focus", "fs_focus", &hdr);
        let paint_pipeline = post("paint", "fs_paint", &hdr);
        let final_pipeline = post("final", "fs_final", &out);
        let over = [Some(wgpu::ColorTargetState {
            format: HDR,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::COLOR,
        })];
        let lines_pipeline = post("lines", "fs_lines", &over);

        let needs = Needs::default();
        let targets = Self::make_targets(
            &device,
            &post_layout,
            &screen_layout,
            &effect_layout,
            &blank,
            &post_buffer,
            &linear,
            (config.width, config.height),
            needs,
            &upscale_layout,
            &upscale_buffer,
        );
        let timer = device.features().contains(timing).then(|| {
            let bytes = 11 * 8;
            GpuTimer {
                queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("timer"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 11,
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
                effects: false,
            }
        });
        let mut data = FrameData::zeroed();
        data.materials[..MATERIALS.len()].copy_from_slice(&MATERIALS);
        for (d, b) in data.detail.iter_mut().zip(BRIGHTNESS) {
            d[0] = 1.0 / b;
        }

        Self {
            reflex: Timing::new(&device, options.reflex),
            surface: None,
            pane: None,
            device,
            queue,
            config,
            offscreen: None,
            can_copy,
            uncapped,
            adapter_name,
            backend,
            waited: 0.0,
            options,
            fine: false,
            in_passing: false,
            still_meshes: meshes.len(),
            figures: None,
            shapes,
            corner_count,
            can_trace,
            rays: None,
            ray_scene: None,
            living: [None, None],
            meshes,
            levels,
            solid: blocks,
            hidden: Hidden::default(),
            loose: vec![],
            figures_seen: vec![],
            pieces: vec![],
            skins: vec![],
            no_skin,
            skin_layout,
            painter,
            instances,
            instance_capacity,
            batches: vec![],
            old_instances,
            placed: vec![],
            moved: false,
            order,
            order_capacity: 1024,
            probe_order,
            groups: vec![],
            seen: vec![],
            balls: vec![],
            reach,
            keys: vec![],
            sorted: vec![],
            changed: vec![],
            move_pipelines,
            upscale_layout,
            upscale_buffer,
            upscale_pipeline,
            lines_pipeline,
            far_pipeline,
            far_group,
            dlss: None,
            dlss_coming: None,
            complete: false,
            brightness,
            fresh: true,
            last_eye: Vec3::ZERO,
            frame_buffer,
            eyes,
            frame_layout,
            frame_group,
            near_lights,
            material_layout,
            material_views,
            material_group,
            surface_sampler,
            compare,
            linear,
            screen_layout,
            effect_layout,
            blank,
            post_buffer,
            post_layout,
            drawn: None,
            meadow: None,
            drawn_shader,
            ground: None,
            ground_seen: vec![],
            lit_around: None,
            own_bounds: None,
            scene_shader,
            scene_layout,
            scenes: vec![],
            capture,
            particle_pipelines,
            shadow_pipelines,
            pre_pipelines,
            effects,
            bright_pipeline,
            down_pipeline,
            up_pipeline,
            focus_pipeline,
            paint_pipeline,
            final_pipeline,
            look: Environment::default(),
            needs,
            bounds: (Vec3::NEG_ONE, Vec3::ONE),
            room: (Vec3::NEG_ONE, Vec3::ONE),
            spawn: Vec3::ZERO,
            lights: vec![],
            bounced_from: vec![],
            stray_light: false,
            vfx: None,
            effect_lights: 0,
            all_lights: vec![],
            lights_from: Vec3::ZERO,
            shadow_layers,
            shadows: vec![],
            sun: None,
            surround,
            targets,
            data,
            timer,
            gpu_times: GpuTimes::default(),
            frame: 0,
            ui: None,
            triangles: 0,
            draw_calls: 0,
            shadow_redraws: 0,
            pictures_wanted: false,
        }
    }

    /// Put it together with the window. The window may have another size by now.
    pub fn join(mut self, card: Card) -> Self {
        let Card { surface, base, ui } = card;
        (self.surface, self.ui) = (Some(surface), Some(ui));
        let size = (base.config.width, base.config.height);
        if size != (self.config.width, self.config.height) {
            self.config = base.config;
            self.renew_targets();
        }
        self
    }

    /// Draw the scene into a picture of this size, for the interface to show, instead of filling the window with it.
    pub fn set_pane(&mut self, size: Option<(u32, u32)>) -> Option<egui::TextureId> {
        let size = size.map(|s| (s.0.clamp(16, 8192), s.1.clamp(16, 8192)));
        if self.pane.as_ref().map(|p| p.size) != size {
            let before = self.size();
            let (old, ui) = (self.pane.take(), self.ui.as_mut()?);
            if let Some(size) = size {
                let texture = texture_for(
                    &self.device,
                    "pane",
                    size,
                    self.config.format,
                    1,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                );
                let view = texture.create_view(&Default::default());
                let id = match &old {
                    // The interface that is on its way already knows it by this name.
                    Some(o) => {
                        ui.renderer.update_egui_texture_from_wgpu_texture(
                            &self.device,
                            &view,
                            wgpu::FilterMode::Linear,
                            o.id,
                        );
                        o.id
                    }
                    None => ui.renderer.register_native_texture(
                        &self.device,
                        &view,
                        wgpu::FilterMode::Linear,
                    ),
                };
                self.pane = Some(Pane { size, view, id });
            } else if let Some(o) = old {
                ui.renderer.free_texture(&o.id);
            }
            if self.size() != before {
                self.renew_targets();
            }
        }
        self.pane.as_ref().map(|p| p.id)
    }
    pub fn window_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Show only the interface, without drawing the scene.
    pub fn render_interface(&mut self) -> Result<bool, String> {
        let before = Instant::now();
        let (Some(surface), Some(ui)) = (&self.surface, &self.ui) else {
            return Ok(false);
        };
        if self.offscreen.is_some() {
            return Ok(true);
        }
        let shown = only_ui(surface, &self.device, &self.queue, &self.config, ui);
        self.waited = before.elapsed().as_secs_f32();
        shown
    }

    pub fn set_upscale(&mut self, upscale: Upscale) {
        self.options.upscale = upscale;
        self.settle_look();
    }

    /// Let DLSS do the upscaling, or the engine's own way.
    pub fn set_dlss(&mut self, on: bool) {
        self.options.dlss = on;
        self.settle_look();
    }

    /// Take over from the engine's own upscaling once DLSS has started.
    fn meet_dlss(&mut self, wait: bool) {
        let Some(result) = self.dlss_coming.as_mut().and_then(|d| d.done(wait)) else {
            return;
        };
        self.dlss_coming = None;
        match result {
            Ok(d) => self.dlss = Some(Ok(d)),
            Err(why) => self.lose_dlss(why),
        }
        self.settle_look();
    }

    pub fn dlss_starting(&self) -> bool {
        self.dlss_coming.is_some()
    }

    /// Whether DLSS does the upscaling. None when it can't.
    pub fn dlss(&self) -> Option<bool> {
        (dlss::possible() && !matches!(self.dlss, Some(Err(_)))).then_some(self.options.dlss)
    }

    /// Why DLSS isn't there.
    pub fn dlss_problem(&self) -> &str {
        match &self.dlss {
            Some(Err(why)) => why,
            _ if dlss::BUILT_IN => {
                "DLSS needs an RTX graphics card with a recent driver, and Vulkan"
            }
            _ => "this build has no DLSS. It has to be built with the dlss feature, see the README",
        }
    }

    /// Change how much the graphics card does. Takes a moment.
    pub fn set_quality(&mut self, quality: Quality) {
        if quality == self.options.quality {
            return;
        }
        self.options.quality = quality;
        self.pictures_wanted = true;
        [self.effects.occlusion, self.effects.shafts] = Effects::pipelines(
            &self.device,
            &self.effects.layout,
            &self.effects.module,
            quality,
        );
        self.surround = Surround::new(&self.device, quality, &self.linear);
        self.shadow_layers.clear();
        self.place_shadows();
        self.settle_look();
        self.cover();
    }

    fn shadow_maps(
        device: &wgpu::Device,
        quality: Quality,
        count: u32,
    ) -> (wgpu::TextureView, Vec<wgpu::TextureView>) {
        let size = quality.shadow_size();
        let maps = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadows"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let all = maps.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let one = |i| wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: i,
            array_layer_count: Some(1),
            ..Default::default()
        };
        (all, (0..count).map(|i| maps.create_view(&one(i))).collect())
    }

    #[expect(clippy::too_many_arguments)]
    fn material_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        materials: &(wgpu::TextureView, wgpu::TextureView),
        surface: &wgpu::Sampler,
        shadows: &wgpu::TextureView,
        compare: &wgpu::Sampler,
        linear: &wgpu::Sampler,
        surround: &Surround,
    ) -> wgpu::BindGroup {
        use wgpu::BindingResource::{Sampler, TextureView};
        let [r, g, b, ok] = &surround.light;
        bind(
            device,
            layout,
            vec![
                TextureView(&materials.0),
                TextureView(&materials.1),
                Sampler(surface),
                TextureView(shadows),
                Sampler(compare),
                Sampler(linear),
                TextureView(r),
                TextureView(g),
                TextureView(b),
                TextureView(ok),
                TextureView(&surround.cube),
            ],
        )
    }

    /// Make room for `count` shadow maps, and connect everything that surfaces are lit with.
    fn connect(&mut self, count: usize) {
        let count = (count.max(1) as u32).max(self.shadow_layers.len() as u32);
        let (all, layers) = Self::shadow_maps(&self.device, self.options.quality, count);
        self.shadow_layers = layers;
        for s in &mut self.shadows {
            s.dirty = true;
        }
        self.material_group = Self::material_group(
            &self.device,
            &self.material_layout,
            &self.material_views,
            &self.surface_sampler,
            &all,
            &self.compare,
            &self.linear,
            &self.surround,
        );
    }

    /// `skins` is how many materials come before those of the models.
    fn geometry(
        device: &wgpu::Device,
        models: &[&Mesh],
        mut skins: usize,
        trace: bool,
        figures: &[bool],
    ) -> (
        Vertices,
        u32,
        Vec<Vec<Part>>,
        Vec<Levels>,
        Vec<Vec<Block>>,
        Vec<Vec3>,
    ) {
        let basic = DRAWN.map(Mesh::of);
        let (mut vertices, mut indices, mut meshes) =
            (Vec::<Vertex>::new(), Vec::<u32>::new(), vec![]);
        let reach = basic
            .iter()
            .chain(models.iter().copied())
            .map(|m| {
                m.vertices
                    .iter()
                    .fold(Vec3::ZERO, |a, v| a.max(Vec3::from(v.pos).abs()))
            })
            .collect();
        for m in basic.iter().chain(models.iter().copied()) {
            let start = indices.len() as u32;
            let base = vertices.len() as i32;
            meshes.push(if m.groups.is_empty() {
                vec![Part {
                    range: start..start + m.indices.len() as u32,
                    base,
                    skin: None,
                }]
            } else {
                // What comes before the first picture is painted, such as the trunk of a tree.
                let bare = m.groups[0].0.start;
                let solid = (bare > 0).then(|| Part {
                    range: start..start + bare,
                    base,
                    skin: None,
                });
                solid
                    .into_iter()
                    .chain(m.groups.iter().map(|(r, s)| Part {
                        range: start + r.start..start + r.end,
                        base,
                        skin: Some(skins + s),
                    }))
                    .collect()
            });
            skins += m.groups.iter().map(|g| g.1 + 1).max().unwrap_or(0);
            vertices.extend(&m.vertices);
            indices.extend(&m.indices);
        }
        let ranges: Vec<Vec<Range<u32>>> = meshes
            .iter()
            .map(|m: &Vec<Part>| m.iter().map(|p| p.range.clone()).collect())
            .collect();
        let every: Vec<&Mesh> = basic.iter().chain(models.iter().copied()).collect();
        let starts: Vec<u32> = every
            .iter()
            .scan(0, |at, m| {
                let start = *at;
                *at += m.indices.len() as u32;
                Some(start)
            })
            .collect();
        let whole = |i: usize| i.checked_sub(DRAWN.len()).is_some_and(|i| figures[i]);
        levels::prepare(
            &(0..every.len())
                .map(|i| {
                    (
                        every[i],
                        ranges[i]
                            .iter()
                            .map(|r| r.start - starts[i]..r.end - starts[i])
                            .collect(),
                        whole(i),
                    )
                })
                .collect::<Vec<_>>(),
        );
        let levels = (0..every.len())
            .map(|i| Levels::new(every[i], starts[i], &ranges[i], whole(i), &mut indices))
            .collect();
        let solid = every
            .iter()
            .map(|m| m.solid.get().cloned().unwrap_or_default())
            .collect();
        let init = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let more = if trace {
            wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::STORAGE
        } else {
            wgpu::BufferUsages::empty()
        };
        let bend = if figures.contains(&true) {
            wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST
        } else {
            wgpu::BufferUsages::empty()
        };
        let shapes = Vertices {
            corners: init(
                "vertices",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX | more | bend,
            ),
            order: init(
                "indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX | more,
            ),
        };
        (shapes, vertices.len() as u32, meshes, levels, solid, reach)
    }

    /// Load imported models onto the graphics card. They are numbered after the basic shapes.
    /// `surfaces` are the materials that objects can name.
    pub fn set_models(&mut self, models: &[&Model], surfaces: &[&Surface]) {
        let meshes: Vec<_> = models.iter().map(|m| &m.mesh).collect();
        (
            self.shapes,
            self.corner_count,
            self.meshes,
            self.levels,
            self.solid,
            self.reach,
        ) = Self::geometry(
            &self.device,
            &meshes,
            surfaces.len(),
            self.can_trace,
            &models.iter().map(|m| m.rig.is_some()).collect::<Vec<_>>(),
        );
        self.still_meshes = self.meshes.len();
        let first = DRAWN.len();
        let bases: Vec<u32> = self.meshes[first..]
            .iter()
            .map(|m| m.first().map_or(0, |p| p.base as u32))
            .collect();
        self.figures = Figures::new(&self.device, models, &bases, first, self.corner_count);
        let (device, queue, painter) = (&self.device, &self.queue, &self.painter);
        self.drawn = Drawn::new(
            device,
            [&self.frame_layout, &self.material_layout],
            &self.drawn_shader,
            self.options.msaa,
            models,
            first,
            &mut |p, kind| painter.sheet(device, queue, p, kind),
        );
        self.skins.clear();
        let all = surfaces.iter().copied().chain(models.iter().flat_map(|m| {
            // As many as the mesh counts, so that the numbers of the next model stay right.
            m.surfaces
                .iter()
                .take(m.mesh.groups.iter().map(|g| g.1 + 1).max().unwrap_or(0))
        }));
        let most = self
            .options
            .quality
            .picture_size()
            .min(self.device.limits().max_texture_dimension_2d);
        self.skins = all
            .map(|s| {
                self.painter.skin(
                    &self.device,
                    &self.queue,
                    &self.skin_layout,
                    &self.surface_sampler,
                    s,
                    most,
                )
            })
            .collect();
        self.pictures_wanted = false;
        self.batches.clear();
        self.groups.clear();
        self.seen.clear();
        self.balls.clear();
        self.keys.clear();
        self.hidden.clear();
        self.placed.clear();
        if self.rays.is_some() {
            self.start_rays();
            self.renew_targets();
        }
        self.surround.at_once = true;
    }

    /// None when this graphics card doesn't have it.
    pub fn reflex(&self) -> Option<Reflex> {
        self.reflex.as_ref().map(|r| r.mode)
    }
    pub fn set_reflex(&mut self, mode: Reflex) {
        self.options.reflex = mode;
        if let Some(r) = &mut self.reflex {
            r.mode = mode;
        }
    }
    /// The mouse and keys for the next frame have been read.
    pub fn input_read(&self) {
        if let (None, Some(r)) = (&self.offscreen, &self.reflex) {
            r.input_read();
        }
    }
    pub fn delay(&self) -> Option<crate::reflex::Delay> {
        if self.offscreen.is_some() {
            None
        } else {
            self.reflex.as_ref()?.delay()
        }
    }

    /// Give each figure a mesh of its own. Returns the meshes that have changed, and whether the rest can stay.
    fn pose_figures(
        &mut self,
        items: &mut [DrawItem],
        poses: &[Figure],
        moved: bool,
    ) -> (Vec<bool>, bool) {
        let Some(figures) = &mut self.figures else {
            return (vec![], moved);
        };
        let who: Vec<usize> = (0..items.len())
            .filter(|i| items[*i].pose.is_some_and(|p| p < poses.len()))
            .collect();
        let (slots, grown) =
            figures.assign(&who.iter().map(|i| items[*i].mesh).collect::<Vec<_>>());
        if grown {
            figures.grow(&self.device, &self.queue, &mut self.shapes.corners);
            self.meshes.truncate(self.still_meshes);
            self.reach.truncate(self.still_meshes);
            self.levels.truncate(self.still_meshes);
            for (mesh, base, reach) in figures.meshes() {
                let parts = self.meshes[mesh]
                    .iter()
                    .map(|p| Part {
                        range: p.range.clone(),
                        base: base as i32,
                        skin: p.skin,
                    })
                    .collect();
                self.meshes.push(parts);
                self.reach.push(reach);
                self.levels.push(self.levels[mesh].clone());
            }
        }
        let mut bent = vec![false; self.meshes.len()];
        for (i, slot) in who.into_iter().zip(slots) {
            let Some(slot) = slot else { continue };
            let pose = items[i].pose.map_or(&poses[0], |p| &poses[p]);
            items[i].mesh = self.still_meshes + slot;
            if figures.pose(slot, pose, !moved || grown) {
                bent[items[i].mesh] = true;
            }
        }
        if grown && self.rays.is_some() {
            // What is in them no longer fits the list of shapes.
            self.placed.clear();
            self.start_rays();
            self.renew_targets();
        }
        (bent, moved && !grown)
    }

    /// Whether this graphics card can follow rays.
    pub fn can_trace(&self) -> bool {
        self.can_trace
    }

    pub fn set_rays(&mut self, on: bool) {
        self.options.rays = on;
        self.settle_look();
    }

    /// Hand every shape and its place to the graphics card.
    fn start_rays(&mut self) {
        let mut rays = Rays::new(
            &self.device,
            &self.meshes,
            &self.skins,
            (self.shapes.corners.size() / size_of::<Vertex>() as u64) as u32,
        );
        rays.place(&self.device, &self.queue, &self.placed, &self.skins);
        self.rays = Some(rays);
        if self.ray_scene.is_none() {
            let float = wgpu::TextureViewDimension::D2;
            let mut entries = vec![
                tex_entry(0, float),
                tex_entry(1, float),
                depth_entry(2, float),
                tex_entry(3, float),
            ];
            entries.extend(Rays::layout_entries());
            let screen = self
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("screen and rays"),
                    entries: &entries,
                });
            let layout = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[
                        Some(&self.frame_layout),
                        Some(&self.material_layout),
                        Some(&screen),
                        Some(&self.skin_layout),
                    ],
                    immediate_size: 0,
                });
            let module = shader(&self.device, "scene with rays", RAY_SCENE);
            self.ray_scene = Some((screen, layout, module));
        }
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

    fn order_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("order"),
            size: (capacity * 4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn frame_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        [frame, instances, eyes, old, near]: [&wgpu::Buffer; 5],
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: instances.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: eyes,
                        offset: 0,
                        size: std::num::NonZeroU64::new(size_of::<Eye>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: old.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: near.as_entire_binding(),
                },
            ],
        })
    }

    #[expect(clippy::too_many_arguments)]
    fn make_targets(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        screen_layout: &wgpu::BindGroupLayout,
        effect_layout: &wgpu::BindGroupLayout,
        blank: &Blank,
        post: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        whole: (u32, u32),
        needs: Needs,
        upscale_layout: &wgpu::BindGroupLayout,
        upscale_buffer: &wgpu::Buffer,
    ) -> Targets {
        use wgpu::{
            BindingResource::{Sampler, TextureView},
            TextureUsages as U,
        };
        let samples = needs.variant.samples.max(1);
        let size = needs.upscale.drawn(whole);
        let half = (size.0.div_ceil(2), size.1.div_ceil(2));
        let color = (samples > 1).then(|| texture(device, "scene msaa", size, HDR, samples, false));
        let resolved_texture = texture_for(
            device,
            "scene",
            size,
            HDR,
            1,
            U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC,
        );
        let resolved = resolved_texture.create_view(&Default::default());
        let depth = texture(device, "depth", size, DEPTH, samples, false);
        let bloom: Vec<_> = (0..BLOOM_LEVELS)
            .map(|i| {
                texture(
                    device,
                    "bloom",
                    ((whole.0 >> (i + 1)).max(1), (whole.1 >> (i + 1)).max(1)),
                    HDR,
                    1,
                    true,
                )
            })
            .collect();
        let pre = needs.pre.then(|| Pre {
            depth: texture(device, "first depth", size, DEPTH, 1, true),
            normal: texture(device, "normals", size, NORMALS, 1, true),
            motion: (needs.upscale != Upscale::Off)
                .then(|| texture(device, "motion", size, MOTION, 1, true)),
        });
        let (first_depth, first_normal) = pre
            .as_ref()
            .map_or((&blank.depth, &blank.color), |p| (&p.depth, &p.normal));
        let two_steps = |on: bool, label, half, format| {
            on.then(|| {
                let [raw, smooth] = [0, 1].map(|_| texture(device, label, half, format, 1, true));
                let group = |src: &wgpu::TextureView| {
                    bind(
                        device,
                        effect_layout,
                        vec![
                            TextureView(first_depth),
                            TextureView(first_normal),
                            TextureView(src),
                        ],
                    )
                };
                let (first, second) = (group(&blank.color), group(&raw));
                [(raw, first), (smooth, second)]
            })
        };
        let occlusion = two_steps(needs.variant.occlusion, "hidden light", half, OCCLUSION);
        let shafts = two_steps(
            needs.variant.shafts,
            "light shafts",
            (size.0.div_ceil(4), size.1.div_ceil(4)),
            SHAFTS,
        );
        let history = (needs.variant.mirror > 0).then(|| {
            texture_for(
                device,
                "last picture",
                size,
                HDR,
                1,
                U::TEXTURE_BINDING | U::COPY_DST,
            )
        });
        let last = history.as_ref().map(|t| t.create_view(&Default::default()));
        let screen_group = bind(
            device,
            screen_layout,
            vec![
                TextureView(occlusion.as_ref().map_or(&blank.color, |o| &o[1].0)),
                TextureView(shafts.as_ref().map_or(&blank.color, |s| &s[1].0)),
                TextureView(first_depth),
                TextureView(last.as_ref().unwrap_or(&blank.color)),
            ],
        );

        let group = |src: &wgpu::TextureView, glow: &wgpu::TextureView| {
            bind(
                device,
                layout,
                vec![
                    TextureView(src),
                    Sampler(sampler),
                    TextureView(glow),
                    post.as_entire_binding(),
                    TextureView(first_depth),
                    TextureView(first_normal),
                ],
            )
        };
        let large = pre.as_ref().and_then(|p| p.motion.as_ref()).map(|motion| {
            // DLSS keeps the earlier pictures itself.
            let (write, before) = if needs.dlss {
                (U::STORAGE_BINDING, (1, 1))
            } else {
                (U::COPY_SRC, whole)
            };
            let texture = texture_for(
                device,
                "large",
                whole,
                LARGE,
                1,
                U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | write,
            );
            let past = texture_for(
                device,
                "large before",
                before,
                LARGE,
                1,
                U::TEXTURE_BINDING | U::COPY_DST,
            );
            let sources = bind(
                device,
                upscale_layout,
                vec![
                    TextureView(&resolved),
                    TextureView(first_depth),
                    TextureView(motion),
                    TextureView(&past.create_view(&Default::default())),
                    Sampler(sampler),
                    upscale_buffer.as_entire_binding(),
                ],
            );
            Large {
                view: texture.create_view(&Default::default()),
                texture,
                past,
                group: sources,
                lines: group(&blank.color, &blank.color),
            }
        });
        let result = large.as_ref().map_or(&resolved, |l| &l.view);
        let focus = needs.focus.then(|| {
            (
                texture(device, "focus", whole, HDR, 1, true),
                group(result, &blank.color),
            )
        });
        let sharp = focus.as_ref().map_or(result, |f| &f.0);
        let paint = needs.paint.then(|| {
            (
                texture(device, "paint", whole, HDR, 1, true),
                group(sharp, &blank.color),
            )
        });
        let done = paint.as_ref().map_or(sharp, |p| &p.0);
        // The second slot is unused on the way down and up, so any texture not being drawn to will do.
        let down_groups = (0..BLOOM_LEVELS)
            .map(|i| {
                if i == 0 {
                    group(done, &blank.color)
                } else {
                    group(&bloom[i - 1], &blank.color)
                }
            })
            .collect();
        let up_groups = (1..BLOOM_LEVELS)
            .map(|i| group(&bloom[i], &blank.color))
            .collect();
        let final_group = group(done, &bloom[0]);
        Targets {
            color,
            resolved_texture,
            depth,
            bloom,
            down_groups,
            up_groups,
            final_group,
            screen_group,
            plain_group: None,
            pre,
            occlusion,
            shafts,
            history,
            focus,
            paint,
            large,
            drawn: size,
            resolved,
        }
    }

    fn renew_targets(&mut self) {
        let whole = self.size();
        if let (true, Some(Ok(d))) = (self.needs.dlss, &mut self.dlss) {
            if let Err(e) = d.prepare(
                &self.queue,
                self.needs.upscale.drawn(whole),
                whole,
                self.needs.upscale,
            ) {
                self.lose_dlss(e);
            }
        }
        self.targets = Self::make_targets(
            &self.device,
            &self.post_layout,
            &self.screen_layout,
            &self.effect_layout,
            &self.blank,
            &self.post_buffer,
            &self.linear,
            whole,
            self.needs,
            &self.upscale_layout,
            &self.upscale_buffer,
        );
        if let (Some(rays), Some((layout, ..))) = (&self.rays, &self.ray_scene) {
            let mut pictures: Vec<_> = self
                .skins
                .iter()
                .map(|s| &s.color)
                .take(crate::rays::PICTURES as usize)
                .collect();
            pictures.resize(crate::rays::PICTURES as usize, &self.blank.color);
            let t = &self.targets;
            let view = wgpu::BindingResource::TextureView;
            let mut all = vec![
                view(t.occlusion.as_ref().map_or(&self.blank.color, |o| &o[1].0)),
                view(t.shafts.as_ref().map_or(&self.blank.color, |s| &s[1].0)),
                view(t.pre.as_ref().map_or(&self.blank.depth, |p| &p.depth)),
                view(&self.blank.color),
            ];
            all.extend(rays.resources(&self.shapes, &pictures));
            let group = bind(&self.device, layout, all);
            let plain = std::mem::replace(&mut self.targets.screen_group, group);
            self.targets.plain_group = Some(plain);
        }
        self.fresh = true;
    }

    /// Go on without DLSS.
    fn lose_dlss(&mut self, why: String) {
        eprintln!("{why}. The engine's own upscaling takes over.");
        self.dlss = Some(Err(why));
        self.needs.dlss = false;
    }

    /// Size of the picture of the scene.
    pub fn size(&self) -> (u32, u32) {
        self.pane.as_ref().map_or(self.window_size(), |p| p.size)
    }
    /// Size of the scene as it is drawn, before upscaling.
    pub fn drawn_size(&self) -> (u32, u32) {
        self.targets.drawn
    }
    /// How many frames it takes until a still picture is as good as it gets.
    pub fn frames_to_settle(&self) -> u32 {
        if self.needs.upscale == Upscale::Off {
            0
        } else {
            2 * self.shifts()
        }
    }
    /// How many different points of view upscaling goes through.
    fn shifts(&self) -> u32 {
        (8.0 / self.needs.upscale.scale().powi(2)).ceil() as u32
    }
    pub fn aspect(&self) -> f32 {
        let (w, h) = self.size();
        w as f32 / h as f32
    }
    pub fn present_mode(&self) -> String {
        if self.offscreen.is_some() {
            "Offscreen".into()
        } else {
            format!("{:?}", self.config.present_mode)
        }
    }

    /// For a game with a renderer of its own, which draws into this window.
    pub fn gear(&self) -> (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat) {
        (&self.device, &self.queue, self.config.format)
    }
    /// Such a game reads the window back, and chooses whether it follows the screen. None: the window is ours again.
    pub fn lend(&mut self, vsync: Option<bool>) -> Result<(), String> {
        if vsync.is_some() && !self.can_copy {
            return Err(
                "this graphics card can't read its own window back, which the shooter needs".into(),
            );
        }
        let (usage, mode) = (self.config.usage, self.config.present_mode);
        self.config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | if vsync.is_some() {
                wgpu::TextureUsages::COPY_SRC
            } else {
                wgpu::TextureUsages::empty()
            };
        self.config.present_mode = if vsync.unwrap_or(self.options.vsync) {
            wgpu::PresentMode::Fifo
        } else {
            self.uncapped
        };
        if let Some(s) = self
            .surface
            .as_ref()
            .filter(|_| (usage, mode) != (self.config.usage, self.config.present_mode))
        {
            s.configure(&self.device, &self.config);
        }
        Ok(())
    }
    /// A built-in material as pictures: its colour, and its bumps with roughness and the depth of the joints.
    pub fn material_picture(&self, which: Material, size: u32) -> [image::RgbaImage; 2] {
        self.painter.picture(&self.device, &self.queue, which, size)
    }
    /// The same in a picture, as large as the window.
    pub fn picture_of(&self, draw: impl FnOnce(&wgpu::TextureView)) -> Image {
        let (width, height) = self.window_size();
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let t = texture_for(
            &self.device,
            "picture",
            (width, height),
            self.config.format,
            1,
            usage,
        );
        draw(&t.create_view(&Default::default()));
        let mut rgba = valengine::render::renderer::read_picture(&self.device, &self.queue, &t);
        for p in rgba.chunks_exact_mut(4) {
            p[3] = 255;
        }
        Image {
            width,
            height,
            rgba,
        }
    }
    /// Lets somebody else draw the whole window. False: it can't be drawn to right now.
    pub fn with_window(&mut self, draw: impl FnOnce(&wgpu::TextureView)) -> Result<bool, String> {
        use wgpu::CurrentSurfaceTexture as C;
        if let Some(o) = &self.offscreen {
            draw(&o.target);
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|e| e.to_string())?;
            return Ok(true);
        }
        let Some(surface) = &self.surface else {
            return Ok(false);
        };
        let before = Instant::now();
        let next = surface.get_current_texture();
        self.waited = before.elapsed().as_secs_f32();
        let output = match next {
            C::Success(t) | C::Suboptimal(t) => t,
            C::Outdated | C::Lost => {
                surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            C::Timeout | C::Occluded => return Ok(false),
            C::Validation => return Err("the graphics card refused the frame".into()),
        };
        draw(&output.texture.create_view(&Default::default()));
        self.queue.present(output);
        Ok(true)
    }

    pub fn offscreen(&self) -> bool {
        self.offscreen.is_some()
    }
    /// Draw into a picture that nobody sees, instead of the window.
    pub fn set_offscreen(&mut self, on: bool) {
        self.offscreen = on.then(|| {
            let target = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("offscreen"),
                size: wgpu::Extent3d {
                    width: self.config.width,
                    height: self.config.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            Offscreen {
                target: target.create_view(&Default::default()),
                sent: VecDeque::new(),
            }
        });
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.window_size() {
            return;
        }
        (self.config.width, self.config.height) = (width, height);
        if let Some(s) = &self.surface {
            s.configure(&self.device, &self.config);
        }
        if self.pane.is_none() {
            self.renew_targets();
        }
        if self.offscreen.is_some() {
            self.set_offscreen(true);
        }
    }

    /// Replace everything that is drawn. Only call this when something has changed.
    /// When things only `moved`, bounced light stays as it is.
    /// `poses` are those that the items ask for.
    pub fn set_items(&mut self, items: &[DrawItem], poses: &[Figure], mut moved: bool) {
        let mut rest = vec![];
        let items = if let Some(drawn) = &mut self.drawn {
            let (flat, solid): (Vec<DrawItem>, Vec<DrawItem>) =
                items.iter().partition(|d| drawn.is_one(d.mesh));
            drawn.set(
                flat.into_iter()
                    .map(|d| (d, d.pose.and_then(|p| poses.get(p).cloned())))
                    .collect(),
            );
            rest = solid;
            &rest[..]
        } else {
            items
        };
        let mut own = vec![];
        let mut bent: Vec<bool> = vec![];
        let items = if poses.is_empty() || self.figures.is_none() {
            items
        } else {
            own.extend_from_slice(items);
            (bent, moved) = self.pose_figures(&mut own, poses, moved);
            &own[..]
        };
        // Large pieces such as walls go last, so that whatever hides them is already in place.
        const BOX: usize = 0;
        const CYLINDER: usize = 2;
        let big = |d: &DrawItem| d.mesh == BOX && d.scale.max_element() > 5.0;
        let triangles: Vec<usize> = self
            .meshes
            .iter()
            .map(|m| m.iter().map(|p| p.range.len() / 3).sum())
            .collect();
        // Flowers and door handles hardly change the light around them, but would cost most of the work.
        let minor = |d: &DrawItem| {
            let area = d.scale.abs().element_product().powf(2.0 / 3.0);
            area < 16.0 && area < 0.001 * triangles[d.mesh] as f32
        };
        // Things with the same number are drawn together, in the order of the numbers.
        let key = |d: &DrawItem| {
            let class = if minor(d) {
                1
            } else if big(d) {
                2
            } else {
                0u64
            };
            class << 60 | (d.mesh as u64) << 30 | d.skin.map_or(0, |s| s as u64 + 1)
        };
        let keys: Vec<u64> = items.iter().map(key).collect();
        let same = moved && keys == self.keys;
        if !same {
            self.sorted = (0..items.len() as u32).collect();
            self.sorted.sort_by_key(|i| keys[*i as usize]);
            self.batches.clear();
            self.groups.clear();
            self.pieces.clear();
            (self.triangles, self.draw_calls) = (PARTICLES * 2, 2);
            for group in self
                .sorted
                .chunk_by(|a, b| keys[*a as usize] == keys[*b as usize])
            {
                let d = &items[group[0] as usize];
                let start = self.groups.last().map_or(0, |g| g.end);
                let count = group.len() as u32;
                let figure = d.mesh >= self.still_meshes;
                for piece in &self.levels[d.mesh].0 {
                    for (p, levels) in self.meshes[d.mesh]
                        .iter()
                        .zip(&piece.parts)
                        .filter(|(_, l)| !l[0].is_empty())
                    {
                        self.batches.push(Batch {
                            range: levels[0].clone(),
                            levels: levels.clone(),
                            base: p.base,
                            skin: p.skin.or(d.skin),
                            group: self.groups.len(),
                            figure,
                            minor: minor(d),
                        });
                        self.triangles += count * levels[0].len() as u32 / 3;
                        self.draw_calls += 1;
                    }
                    self.groups.push(start..start + count);
                    self.pieces.push((piece.place, piece.off));
                }
            }
            // Changing the kind of surface costs time. Things that are cut away go last.
            let cut = |b: &Batch| {
                b.skin
                    .and_then(|i| self.skins.get(i))
                    .map_or(0, |s| [0, 1, 3, 2, 4, 5, 0][s.kind()])
            };
            self.batches.sort_by_key(cut);
            self.keys = keys;
        }
        let placed: Vec<Placed> = self
            .sorted
            .iter()
            .map(|i| {
                let d = &items[*i as usize];
                Placed {
                    gpu: GpuInstance {
                        pos: d
                            .pos
                            .extend((d.seed.wrapping_mul(2654435761) >> 22) as f32 / 97.0)
                            .to_array(),
                        rot: d.rot.to_array(),
                        scale_glow: d.scale.extend(d.glow).to_array(),
                        tag: [
                            d.material as u32,
                            match d.mesh {
                                BOX if !big(d) => 1,
                                CYLINDER => 2,
                                _ => 0,
                            },
                            d.element.min(MAX_ELEMENTS - 1) as u32,
                            d.tint.map_or(0, |Rgb([r, g, b])| {
                                1 << 31 | (r as u32) << 16 | (g as u32) << 8 | b as u32
                            }),
                        ],
                    },
                    mesh: d.mesh,
                    skin: d.skin,
                }
            })
            .collect();
        let ball = |p: &Placed| {
            let [x, y, z, _] = p.gpu.pos;
            // A little more than needed, for the shift of upscaling and rounding.
            Vec4::new(
                x,
                y,
                z,
                (Vec3::from_slice(&p.gpu.scale_glow) * self.reach[p.mesh]).length() * 1.01 + 0.01,
            )
        };
        if placed.len() > self.instance_capacity {
            self.instance_capacity = placed.len().next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.instance_capacity);
            self.old_instances = Self::instance_buffer(&self.device, self.instance_capacity);
            self.frame_group = Self::frame_group(
                &self.device,
                &self.frame_layout,
                [
                    &self.frame_buffer,
                    &self.instances,
                    &self.eyes,
                    &self.old_instances,
                    &self.near_lights,
                ],
            );
        }
        let mut walls_moved = !same;
        if same {
            // Usually only a few things have moved.
            let texels = self.options.quality.shadow_size();
            let volumes: Vec<Volume> = self.shadows.iter().map(|s| s.volume(texels)).collect();
            let suns = if self.sun.is_some() { SUN_MAPS } else { 0 };
            let before = self.changed.len();
            for i in 0..placed.len() {
                let now = &placed[i];
                if bytemuck::bytes_of(&now.gpu) == bytemuck::bytes_of(&self.placed[i].gpu)
                    && !bent.get(now.mesh).is_some_and(|b| *b)
                {
                    continue;
                }
                let balls = [self.balls[i], ball(now)];
                self.balls[i] = balls[1];
                if !std::mem::replace(&mut self.loose[i], true)
                    && self.solid.get(now.mesh).is_some_and(|s| !s.is_empty())
                {
                    walls_moved = true;
                }
                self.changed.push(i as u32);
                for (n, v) in volumes.iter().enumerate() {
                    if self.shadows[n].dirty || !balls.iter().any(|b| v.sees(*b)) {
                        continue;
                    }
                    // The sun's shadow of something falls straight down its own map, and the sharpest map is the one that shows.
                    let sharper = (1..suns).contains(&n) && {
                        let edge = self.shadows[n - 1].info[2] * 0.04;
                        balls.iter().all(|b| volumes[n - 1].holds(*b, edge))
                    };
                    if sharper {
                        self.shadows[n].stale = true
                    } else if (1..suns).contains(&n) {
                        self.shadows[n].later = true
                    } else {
                        self.shadows[n].dirty = true
                    }
                }
            }
            write_runs(
                &self.queue,
                &self.instances,
                &placed,
                &self.changed[before..],
            );
            self.moved |= !self.changed.is_empty();
        } else {
            self.balls = placed.iter().map(ball).collect();
            self.loose = vec![false; placed.len()];
            let all: Vec<GpuInstance> = placed.iter().map(|p| p.gpu).collect();
            // Another list of things, so nothing is known about where they were.
            self.queue
                .write_buffer(&self.instances, 0, bytemuck::cast_slice(&all));
            self.queue
                .write_buffer(&self.old_instances, 0, bytemuck::cast_slice(&all));
            self.changed.clear();
            self.moved = false;
            self.fit_order(placed.len() * 4);
            let every: Vec<u32> = (0..placed.len() as u32).collect();
            self.queue
                .write_buffer(&self.order, 0, bytemuck::cast_slice(&every));
            for s in &mut self.shadows {
                s.dirty = true;
            }
        }
        self.placed = placed;
        if walls_moved {
            let cut =
                |s: Option<usize>| s.and_then(|s| self.skins.get(s)).is_some_and(|s| s.cutout);
            let own = |m: usize| self.meshes[m].iter().any(|p| cut(p.skin));
            let still = self.placed.iter().zip(&self.loose).filter(|(p, loose)| {
                !**loose
                    && !cut(p.skin)
                    && self.solid.get(p.mesh).is_some_and(|s| !s.is_empty())
                    && !own(p.mesh)
            });
            self.hidden
                .set(still.map(|(p, _)| (&p.gpu, &self.solid[p.mesh][..], self.reach[p.mesh])));
        }
        if let Some(rays) = &mut self.rays
            && rays.place(&self.device, &self.queue, &self.placed, &self.skins)
        {
            self.renew_targets();
        }
        if !moved {
            // Things far outside the rest, such as an endless ground, don't stretch the box without end.
            let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for d in items {
                let reach = d
                    .rot
                    .abs_diff_eq(Quat::IDENTITY, 1e-4)
                    .then_some(d.scale * 0.5)
                    .unwrap_or(Vec3::splat(d.scale.length() * 0.5));
                low = low.min(d.pos - reach);
                high = high.max(d.pos + reach);
            }
            self.own_bounds = (!items.is_empty()).then_some((low, high));
            self.bounds = self.all_bounds();
            self.place_shadows();
            self.cover();
            if let Some(m) = &mut self.meadow {
                m.touch();
            }
            self.surround.touch();
        }

        // Glowing stone throws embers.
        let mut glows: Vec<[f32; 4]> = items
            .iter()
            .filter(|d| d.material == Material::EmberBasalt && d.skin.is_none() && d.glow > 0.05)
            .map(|d| {
                d.pos
                    .extend(
                        d.scale.max_element().min(90.0) * 0.5
                            + 100.0 * d.element.min(MAX_ELEMENTS - 1) as f32,
                    )
                    .to_array()
            })
            .collect();
        glows.sort_by(|a, b| (b[3] % 100.0).total_cmp(&(a[3] % 100.0)));
        glows.truncate(MAX_GLOWS);
        self.data.misc[2] = glows.len() as f32;
        self.data.glows[..glows.len()].copy_from_slice(&glows);
    }

    fn all_bounds(&self) -> (Vec3, Vec3) {
        match (self.own_bounds, self.ground.as_ref().map(Ground::bounds)) {
            (Some(a), Some(b)) => (a.0.min(b.0), a.1.max(b.1)),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => (Vec3::NEG_ONE, Vec3::ONE),
        }
    }

    /// The land below everything. Costs next to nothing while it stays the same, and only what was changed is made again.
    pub fn set_land(&mut self, land: Option<&Land>) {
        let changed = match (&mut self.ground, land) {
            (None, None) => return,
            (ground, None) => {
                *ground = None;
                self.lit_around = None;
                self.ground_seen.clear();
                true
            }
            (Some(g), Some(land)) => g.set(&self.device, &self.queue, land),
            (ground, Some(land)) => {
                *ground = Some(Ground::new(
                    &self.device,
                    &self.queue,
                    [
                        &self.frame_layout,
                        &self.material_layout,
                        &self.screen_layout,
                    ],
                    land,
                ));
                true
            }
        };
        if !changed {
            return;
        }
        let bounds = self.all_bounds();
        if bounds != self.bounds {
            self.bounds = bounds;
            self.place_shadows();
            self.cover();
        }
        for s in &mut self.shadows {
            s.dirty = true;
        }
        if let Some(m) = &mut self.meadow {
            m.touch();
        }
        self.surround.touch();
    }

    fn fit_order(&mut self, count: usize) {
        if count > self.order_capacity {
            self.order_capacity = count.next_power_of_two();
            self.order = Self::order_buffer(&self.device, self.order_capacity);
            let every: Vec<u32> = (0..self.placed.len() as u32).collect();
            self.queue
                .write_buffer(&self.order, 0, bytemuck::cast_slice(&every));
        }
    }

    /// A few simple things are drawn faster than looked at.
    fn busy(&self) -> bool {
        self.triangles > 100_000 || self.placed.len() > 300
    }

    /// Add what can be seen to `list`, which has its place in the buffer at `start`. Every level of each group comes back.
    fn look(
        &self,
        v: &Volume,
        hidden: Option<&Hidden>,
        start: u32,
        list: &mut Vec<u32>,
    ) -> Vec<Range<u32>> {
        let mut simpler: [Vec<u32>; LEVELS - 1] = Default::default();
        let mut out = Vec::with_capacity(self.groups.len() * LEVELS);
        for (g, (place, off)) in self.groups.iter().zip(&self.pieces) {
            let mut from = list.len() as u32;
            for i in g.clone().filter(|i| v.sees(self.balls[*i as usize])) {
                let p = &self.placed[i as usize];
                let scale = Vec3::from_slice(&p.gpu.scale_glow);
                let mut ball = self.balls[i as usize];
                if let Some((middle, half)) = place {
                    let middle = Vec3::from_slice(&p.gpu.pos)
                        + Quat::from_array(p.gpu.rot) * (*middle * scale);
                    ball = middle.extend((*half * scale).length() * 1.01 + 0.01);
                    if !v.sees(ball) {
                        continue;
                    }
                }
                if hidden.is_some_and(|h| {
                    h.hides(&p.gpu, place.unwrap_or((Vec3::ZERO, self.reach[p.mesh])))
                }) {
                    continue;
                }
                let level = if self.fine || off[0] == f32::INFINITY {
                    0
                } else {
                    levels::pick(off, v.allowed(ball) / scale.abs().max_element().max(1e-6))
                };
                if level == 0 {
                    list.push(i)
                } else {
                    simpler[level - 1].push(i)
                }
            }
            out.push(start + from..start + list.len() as u32);
            for s in &mut simpler {
                from = list.len() as u32;
                list.append(s);
                out.push(start + from..start + list.len() as u32);
            }
        }
        out
    }

    /// Write down what the camera and every shadow map to draw can see. The lists of the shadow maps come back.
    /// Get the grass ready. Returns what the view from above has to show when its map is drawn again.
    fn plan_meadow(&mut self, view: &View, m: &Mat4) -> Option<Volume> {
        if self.look.grass <= 0.0 {
            self.meadow = None;
            return None;
        }
        let meadow = self.meadow.get_or_insert_with(|| {
            let module = shader(&self.device, "meadow", MEADOW);
            Meadow::new(
                &self.device,
                [
                    &self.frame_layout,
                    &self.material_layout,
                    &self.screen_layout,
                ],
                module,
            )
        });
        let v = self.needs.variant;
        meadow.ready(&self.device, v.samples.max(1), v.shafts);
        let above = meadow.due(view.eye).map(|(m, high)| {
            let eye = Eye {
                view_proj: m.to_cols_array_2d(),
                at: view.eye.extend(high).to_array(),
            };
            self.queue.write_buffer(
                &self.eyes,
                GROUND_EYE as u64 * EYE_STRIDE,
                bytemuck::bytes_of(&eye),
            );
            Volume::new(&eye.view_proj, view.eye, (0.0, 0.0), (0.0, 0.0))
        });
        // Figures near the camera bend the grass at their feet.
        let mut pushers: Vec<Vec4> = self
            .placed
            .iter()
            .filter(|p| p.mesh >= self.still_meshes)
            .map(|p| {
                let (at, size) = (
                    Vec3::from_slice(&p.gpu.pos),
                    Vec3::from_slice(&p.gpu.scale_glow).abs(),
                );
                (at - Vec3::Y * size.y * 0.5).extend((size.x.min(size.z) * 0.75).clamp(0.3, 1.6))
            })
            .collect();
        pushers.sort_by(|a, b| {
            a.truncate()
                .distance_squared(view.eye)
                .total_cmp(&b.truncate().distance_squared(view.eye))
        });
        pushers.truncate(meadow::PUSHERS);
        let volume = Volume::new(&m.to_cols_array_2d(), view.eye, (0.0, 0.0), (0.0, 0.0));
        let pixel = (view.fov * 0.5).tan() * 2.0 / self.targets.drawn.1 as f32;
        meadow.prepare(
            &self.queue,
            &self.look,
            self.options.quality.grass(),
            view.eye,
            pixel,
            &pushers,
            |ball| volume.sees(ball),
            |at| self.ground.as_ref().map(|g| g.height(at)),
        );
        above
    }

    fn look_around(
        &mut self,
        view: &View,
        m: &Mat4,
        ground: Option<&Volume>,
    ) -> (Vec<Vec<Range<u32>>>, Option<Vec<Range<u32>>>) {
        let start = self.placed.len() as u32;
        let mut list = Vec::with_capacity(self.placed.len() * 2);
        let busy = self.busy();
        if busy {
            self.hidden.look(m, view.eye);
        }
        // Things under about half a pixel wide can't be made out.
        let pixel = (view.fov * 0.5).tan() / self.targets.drawn.1 as f32;
        // `pixel` is half of one. More than one is hard to see on small things, and the lowest quality takes a little more.
        let off = pixel
            * if self.options.quality == Quality::Low {
                3.0
            } else {
                1.5
            };
        let seen = self.look(
            &Volume::new(
                &m.to_cols_array_2d(),
                view.eye,
                (0.0, pixel * 0.5),
                (0.0, off),
            ),
            busy.then_some(&self.hidden),
            start,
            &mut list,
        );
        let texels = self.options.quality.shadow_size();
        let shadows = self
            .shadows
            .iter()
            .map(|s| {
                if s.dirty {
                    self.look(&s.volume(texels), None, start, &mut list)
                } else {
                    vec![]
                }
            })
            .collect();
        let below = ground.map(|v| self.look(v, None, start, &mut list));
        self.seen = seen;
        self.figures_seen.clear();
        self.figures_seen
            .resize(self.meshes.len() - self.still_meshes, false);
        if !self.figures_seen.is_empty() {
            for i in &list {
                if let Some(f) = self.placed[*i as usize].mesh.checked_sub(self.still_meshes) {
                    self.figures_seen[f] = true;
                }
            }
        }
        self.fit_order(self.placed.len() + list.len());
        self.queue
            .write_buffer(&self.order, start as u64 * 4, bytemuck::cast_slice(&list));
        (shadows, below)
    }

    /// Get the squares of the land ready that this frame needs: for the camera, every shadow map to draw, and the view from above for the grass.
    fn look_at_land(
        &mut self,
        view: &View,
        m: &Mat4,
        above: Option<&Volume>,
        wait: bool,
    ) -> (Vec<Vec<u32>>, Vec<u32>) {
        let (number, plain) = self.needs.variant.without_rays();
        let pixel = (view.fov * 0.5).tan() * 2.0 / self.targets.drawn.1 as f32;
        let off = pixel
            * if self.options.quality == Quality::Low {
                3.0
            } else {
                1.5
            };
        let texels = self.options.quality.shadow_size();
        let Some(g) = &mut self.ground else {
            return (vec![], vec![]);
        };
        g.ready(
            &self.device,
            number,
            plain.samples.max(1),
            &plain.constants(false),
        );
        g.begin();
        let mut look = |v: &Volume, wait| {
            g.gather(&self.device, &self.queue, v, wait);
            g.look(v)
        };
        self.ground_seen = look(
            &Volume::new(&m.to_cols_array_2d(), view.eye, (0.0, 0.0), (0.0, off)),
            wait,
        );
        let shadows = self
            .shadows
            .iter()
            .map(|s| {
                if s.dirty {
                    let v = s.volume(texels);
                    // Lamps have no even dots. Their light reaches so little that a few centimetres are enough.
                    look(
                        &Volume {
                            allowed: (v.allowed.0.max(0.02), 0.0),
                            ..v
                        },
                        true,
                    )
                } else {
                    vec![]
                }
            })
            .collect();
        let below = above.map_or(vec![], |v| {
            look(
                &Volume {
                    allowed: (0.05, 0.0),
                    ..*v
                },
                true,
            )
        });
        (shadows, below)
    }

    /// How many triangles the camera looked at in the last picture, and with how many calls.
    pub fn drawn(&self) -> (u32, u32) {
        let squares = self.ground_seen.len() as u32;
        let grass = self.meadow.as_ref().map_or((0, 0), Meadow::drawn);
        let land = (
            grass.0 + squares * self.ground.as_ref().map_or(0, Ground::triangles),
            grass.1 + squares,
        );
        let all = self
            .batches
            .iter()
            .filter(|b| self.seen.len() >= (b.group + 1) * LEVELS);
        all.flat_map(|b| b.levels.iter().zip(&self.seen[b.group * LEVELS..]))
            .filter(|(r, s)| !r.is_empty() && !s.is_empty())
            .fold(land, |(t, c), (r, s)| {
                (t + (r.len() / 3 * s.len()) as u32, c + 1)
            })
    }

    pub fn set_lights(&mut self, lights: &[LightItem]) {
        let own = self.all_lights.len() - self.effect_lights;
        if self.all_lights[..own] == *lights {
            return;
        }
        self.all_lights.splice(..own, lights.iter().cloned());
        self.pick_lights(self.last_eye);
    }

    /// Get ready for effects, so that the first one doesn't stop the game for a moment.
    pub fn warm_effects(&mut self) {
        if self.vfx.is_none() {
            self.vfx = Some(Vfx::new(
                &self.device,
                &self.queue,
                [
                    &self.frame_layout,
                    &self.material_layout,
                    &self.screen_layout,
                ],
                self.options.msaa,
            ));
        }
    }

    /// The effects that play right now. Their lamps are added to those of the scene.
    pub fn set_effects(&mut self, items: &[vfx::draw::Item]) {
        if items.is_empty() && self.vfx.is_none() {
            return;
        }
        self.warm_effects();
        if let Some(v) = &mut self.vfx {
            v.set(items);
        }
        let own = self.all_lights.len() - self.effect_lights;
        let lamps: Vec<LightItem> = vfx::show::lamps(items).collect();
        if self.all_lights[own..] != lamps {
            self.effect_lights = lamps.len();
            self.all_lights.splice(own.., lamps);
            self.pick_lights(self.last_eye);
        }
    }

    /// The card gets a limited number of lamps: the ones that matter most from here.
    fn pick_lights(&mut self, eye: Vec3) {
        self.lights_from = eye;
        let mut best: Vec<usize> = (0..self.all_lights.len()).collect();
        if best.len() > MAX_LIGHTS {
            let rank = |i: &usize| {
                let l = &self.all_lights[*i];
                l.pos.distance(eye) - l.range * 0.5 - if l.shadows { 1e6 } else { 0.0 }
            };
            best.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
            best.truncate(MAX_LIGHTS);
            best.sort_unstable();
        }
        let lights: Vec<LightItem> = best
            .into_iter()
            .map(|i| self.all_lights[i].clone())
            .collect();
        if self.lights == lights {
            return;
        }
        let shadows_stay = only_plain_lamps_changed(&self.lights, &lights);
        self.lights = lights;
        if shadows_stay {
            self.place_lamps();
        } else {
            self.place_shadows();
        }
        if !shadows_stay || lit_differently(&self.bounced_from, &self.lights) {
            self.bounced_from = self.lights.clone();
            self.surround.touch();
        }
        if self.stray_light && !stray(&self.lights) {
            self.stray_light = false;
            self.surround.touch();
        }
    }

    /// Lamps without shadows have moved or changed. All shadow maps can stay as they are.
    fn place_lamps(&mut self) {
        for (i, l) in self.lights.iter().enumerate().filter(|(_, l)| !l.shadows) {
            self.data.lights[i].pos_range = l.pos.extend(l.range).to_array();
            self.data.lights[i].color_kind = l
                .color
                .extend((l.kind == LightKind::Spot) as u32 as f32)
                .to_array();
            self.data.lights[i].dir_cos =
                l.dir.extend((l.angle.to_radians() * 0.5).cos()).to_array();
            self.data.lights[i].extra = [(l.angle.to_radians() * 0.5 * 0.55).cos(), 0.0, 0.0, 0.0];
        }
        self.data.misc[1] = self.lights.len() as f32;
        self.sort_lamps();
    }

    fn sort_lamps(&mut self) {
        let (low, size, cells) = lamps_by_place(&self.lights);
        self.data.near_min = low.extend(0.0).to_array();
        self.data.near_size = size.extend(0.0).to_array();
        self.queue
            .write_buffer(&self.near_lights, 0, bytemuck::cast_slice(&cells));
    }

    /// Share out the shadow maps: the sun first, then the lamps in the order of the scene.
    fn place_shadows(&mut self) {
        self.shadows.clear();
        let nothing = Eye {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            at: [0.0; 4],
        };
        if self.sun.is_some() {
            // Placed around the camera when the next frame is drawn.
            self.shadows.extend((0..SUN_MAPS).map(|_| Shadow {
                eye: nothing,
                info: [0.0; 4],
                dirty: true,
                stale: false,
                later: false,
                drawn: None,
            }));
        }
        for (i, l) in self.lights.iter().enumerate() {
            let spot = l.kind == LightKind::Spot;
            let maps = if !l.shadows {
                0
            } else if spot {
                1
            } else {
                6
            };
            let first = if maps > 0 && self.shadows.len() + maps <= MAX_SHADOWS {
                self.shadows.len() + 1
            } else {
                0
            };
            let outer = (l.angle.to_radians() * 0.5).cos();
            let inner = (l.angle.to_radians() * 0.5 * 0.55).cos();
            self.data.lights[i] = GpuLight {
                pos_range: l.pos.extend(l.range).to_array(),
                color_kind: l.color.extend(spot as u32 as f32).to_array(),
                dir_cos: l.dir.extend(outer).to_array(),
                extra: [
                    inner,
                    first as f32,
                    if !l.shadows {
                        0.0
                    } else if spot {
                        0.32
                    } else {
                        0.1
                    },
                    0.0,
                ],
            };
            if first == 0 {
                continue;
            }
            const AROUND: [Vec3; 6] = [
                Vec3::X,
                Vec3::NEG_X,
                Vec3::Y,
                Vec3::NEG_Y,
                Vec3::Z,
                Vec3::NEG_Z,
            ];
            let near = if spot { 0.2 } else { 0.08 };
            // A little wider than needed, so that soft edges have something to read.
            let angle = if spot {
                (l.angle + 4.0).to_radians().min(2.9)
            } else {
                94f32.to_radians()
            };
            let one = [l.dir];
            for dir in if spot { &one[..] } else { &AROUND[..] } {
                let up = if dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
                let proj = glam::camera::rh::proj::directx::perspective(
                    angle,
                    1.0,
                    near,
                    l.range.max(near * 2.0),
                );
                let m = proj * glam::camera::rh::view::look_to_mat4(l.pos, *dir, up);
                self.shadows.push(Shadow {
                    eye: Eye {
                        view_proj: m.to_cols_array_2d(),
                        at: l.pos.extend(0.0).to_array(),
                    },
                    info: [
                        near,
                        l.range.max(near * 2.0),
                        2.0 * (angle * 0.5).tan(),
                        0.0,
                    ],
                    dirty: true,
                    stale: false,
                    later: false,
                    drawn: None,
                });
            }
        }
        self.data.misc[1] = self.lights.len() as f32;
        self.sort_lamps();
        self.data.misc[3] = self.options.quality.shadow_size() as f32;
        if self.shadow_layers.len() < self.shadows.len() || self.shadow_layers.is_empty() {
            self.connect(self.shadows.len());
        }
    }

    /// Keep the sun's sharper maps around the camera. They are only drawn again after it has gone some way.
    fn follow_sun(&mut self, eye: Vec3) {
        let Some(sun) = self.sun else { return };
        let (low, high) = self.bounds;
        // On wide land the last map stays around the camera too, or its dots would get too coarse.
        let size = (high - low).min(Vec3::splat(if self.ground.is_some() {
            700.0
        } else {
            3000.0
        }));
        let middle = if size == high - low {
            (low + high) * 0.5
        } else {
            eye
        };
        let reach = size.length() * 0.5 + 1.0;
        let up = if sun.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
        let turn = Quat::from_mat4(&glam::camera::rh::view::look_to_mat4(Vec3::ZERO, -sun, up));
        for i in 0..SUN_MAPS {
            let s = &self.shadows[i];
            let gone = if s.info[2] == 0.0 {
                f32::MAX
            } else {
                Vec3::from_slice(&s.eye.at).distance(eye)
            };
            let (center, half) = match SUN_NEAR.get(i) {
                Some(&near) if gone < near * 0.25 => continue,
                Some(&near) => (eye, near * 1.25),
                None if gone < f32::MAX && (size == high - low || gone < reach * 0.25) => continue,
                None => (middle, reach),
            };
            // What only the sharper map knew about has to show in the others when that one goes elsewhere.
            for other in &mut self.shadows[i + 1..SUN_MAPS] {
                other.dirty |= other.stale;
            }
            // Whole steps of a texel, so that edges don't crawl.
            let texel = 2.0 * half / self.options.quality.shadow_size() as f32;
            let seen = turn * center;
            let seen = Vec3::new(
                (seen.x / texel).round() * texel,
                (seen.y / texel).round() * texel,
                seen.z,
            );
            // Drawings are not among the solid things that the reach is measured from.
            let deep = (reach * 2.0 + center.distance(middle)).max(if self.drawn.is_some() {
                60.0
            } else {
                0.0
            });
            let proj = glam::camera::rh::proj::directx::orthographic(
                seen.x - half,
                seen.x + half,
                seen.y - half,
                seen.y + half,
                -seen.z - deep,
                -seen.z + deep,
            );
            self.shadows[i] = Shadow {
                eye: Eye {
                    view_proj: (proj * Mat4::from_quat(turn)).to_cols_array_2d(),
                    at: center.extend(0.0).to_array(),
                },
                info: [0.0, 0.0, half * 2.0, deep * 2.0],
                dirty: true,
                stale: false,
                later: false,
                drawn: None,
            };
        }
    }

    /// Spread the probes for bounced light over the room, or over everything outdoors.
    fn cover(&mut self) {
        let closed = self.closed();
        let (low, high) = if closed {
            self.room
        } else {
            let reach = Vec3::new(150.0, 40.0, 150.0);
            let middle = self.lit_around.unwrap_or(self.spawn);
            (
                self.bounds.0.max(middle - reach),
                (self.bounds.1 + Vec3::Y * 3.0).min(middle + reach),
            )
        };
        let inset = Vec3::splat(if closed { 0.12 } else { 0.0 }).min((high - low) * 0.2);
        self.surround.cube_at = self.spawn + Vec3::Y * 1.6;
        if self.surround.cover(&self.device, low + inset, high - inset) {
            self.connect(self.shadows.len());
        }
        let g = self.surround.grid;
        self.data.grid_size = g.size.extend(g.spacing).to_array();
        self.data.cube_at = self
            .surround
            .cube_at
            .extend((self.surround.cube_levels - 1) as f32)
            .to_array();
    }

    /// On wide land the probes for bounced light come along, in large steps.
    fn follow_light(&mut self, eye: Vec3) {
        let Some(g) = &self.ground else { return };
        let at = self.lit_around.unwrap_or(self.spawn);
        if Vec3::new(at.x - eye.x, 0.0, at.z - eye.z).length() < 80.0 || self.closed() {
            return;
        }
        let on = |v: f32| (v / 20.0).round() * 20.0;
        let here = Vec2::new(on(eye.x), on(eye.z));
        self.lit_around = Some(Vec3::new(here.x, on(g.height(here)), here.y));
        let hurried = self.surround.at_once;
        self.cover();
        // Nobody should have to wait for it while walking.
        self.surround.at_once = hurried;
    }

    fn closed(&self) -> bool {
        self.look.sky_strength == 0.0
            && self.room.0.min_element() > -900.0
            && self.room.1.max_element() < 900.0
    }

    pub fn set_environment(&mut self, e: &Environment, room: (Vec3, Vec3), spawn: Vec3) {
        if self.look == *e && self.room == room && self.spawn == spawn {
            return;
        }
        (self.look, self.room, self.spawn) = (e.clone(), room, spawn);
        self.settle_look();
        self.place_shadows();
        self.cover();
        self.surround.touch();
    }

    /// Turn the style into numbers for the shaders, and find out which effects it needs.
    fn settle_look(&mut self) {
        let e = &self.look;
        let d = &mut self.data;
        let sky = |c: Rgb, w: f32| (c.linear() * e.sky_strength).extend(w).to_array();
        d.ambient = (e.ambient.linear() * e.ambient_strength)
            .extend(e.pattern)
            .to_array();
        d.mist = e.mist.linear().extend(e.mist_density).to_array();
        d.misc[0] = e.dust;
        let sun = e.sun_strength > 0.0 && e.sun_height > -2.0;
        let (turn, height) = (e.sun_turn.to_radians(), e.sun_height.to_radians());
        let towards = Vec3::new(
            -turn.sin() * height.cos(),
            height.sin(),
            -turn.cos() * height.cos(),
        );
        self.sun = sun.then_some(towards);
        d.sun_dir = towards.extend(sun as u32 as f32).to_array();
        d.sun_color = (e.sun_color.linear() * e.sun_strength)
            .extend(e.sun_softness.to_radians().tan())
            .to_array();
        d.sky_top = sky(
            e.sky_top,
            if e.sky_strength > 0.0 {
                1.0 + e.cloud_towers
            } else {
                0.0
            },
        );
        d.sky_horizon = sky(e.sky_horizon, e.clouds);
        d.sky_ground = sky(e.sky_ground, e.stars);
        d.shading = [
            e.light_bands.round(),
            e.texture_detail,
            e.facets as u32 as f32,
            e.rim_light,
        ];
        d.effects = [e.occlusion, e.bounce, e.reflections, e.shafts];
        d.drawn = e.drawing_tint.linear().extend(e.drawing_light).to_array();
        let tip = if e.grass > 0.0 {
            e.grass_tip.linear()
        } else {
            Vec3::NEG_ONE
        };
        d.figures = [e.figure_light, tip.x, tip.y, tip.z];
        let turn = e.fire_turn.to_radians();
        d.fire = [-turn.sin(), -turn.cos(), e.fire, e.grass_patches];
        d.air = [e.cloud_strokes, e.grass_fine, 0.0, 0.0];
        d.weather = [
            e.wetness,
            e.rain,
            if e.snow > 0.0 {
                e.snow
            } else if e.petals > 0.0 {
                -e.petals
            } else if e.embers > 0.0 {
                -10.0 - e.embers
            } else {
                0.0
            },
            if e.sky_strength > 0.0 { e.haze } else { 0.0 },
        ];
        let closed = self.closed();
        // Stains and moss cost a few percent, so low quality goes without them.
        let weathering = if self.options.quality == Quality::Low {
            0.0
        } else {
            self.look.weathering
        };
        let d = &mut self.data;
        d.room_min = self.room.0.extend(weathering).to_array();
        d.room_max = self.room.1.extend(closed as u32 as f32).to_array();

        let (e, q) = (&self.look, self.options.quality);
        let trace = self.options.rays && self.can_trace;
        // Big pixels are meant to be seen, so there is nothing to smooth.
        let upscale = if e.pixel_size > 1.0 {
            Upscale::Off
        } else {
            self.options.upscale
        };
        let variant = Variant {
            towers: e.sky_strength > 0.0 && e.cloud_towers > 0.0,
            grass: e.grass > 0.0,
            fire: e.sky_strength > 0.0 && e.fire > 0.0,
            occlusion: q.occlusion().is_some() && e.occlusion > 0.0,
            shafts: q.shaft_steps() > 0 && e.shafts > 0.0 && e.mist_density > 0.0005,
            mirror: if !trace && e.reflections > 0.0 && e.light_bands < 0.5 {
                q.mirror_steps()
            } else {
                0
            },
            taps: q.shadow_taps(),
            soft: q >= Quality::High,
            samples: if upscale == Upscale::Off {
                self.options.msaa
            } else {
                1
            },
            // Several frames together make soft shadows out of a single ray.
            rays: if !trace {
                0
            } else if upscale != Upscale::Off {
                1
            } else if q >= Quality::High {
                6
            } else {
                3
            },
        };
        let dlss = self.options.dlss && upscale != Upscale::Off && dlss::possible();
        if dlss && self.dlss.is_none() && self.dlss_coming.is_none() {
            self.dlss_coming = Some(dlss::Starting::new(&self.device));
        }
        let needs = Needs {
            variant,
            pre: variant.occlusion
                || variant.shafts
                || variant.mirror > 0
                || e.outline > 0.0
                || e.blur > 0.0
                || upscale != Upscale::Off,
            focus: e.blur > 0.0,
            paint: e.paint > 0.0,
            upscale,
            dlss: dlss && matches!(self.dlss, Some(Ok(_))),
        };
        if needs != self.needs || self.scenes.is_empty() {
            self.needs = needs;
            if !trace {
                self.rays = None;
            } else if self.rays.is_none() {
                self.start_rays();
            }
            self.renew_targets();
        }
        if !self.scenes.iter().any(|s| s.variant == variant) {
            let (layout, module) = match &self.ray_scene {
                Some((_, layout, module)) if trace => (layout, module),
                _ => (&self.scene_layout, &self.scene_shader),
            };
            self.scenes.push(scene_pipelines(
                &self.device,
                layout,
                module,
                variant,
                false,
            ));
        }
        // Only games that have such surfaces pay for them.
        if self.skins.iter().any(|s| s.living)
            && let Some(scene) = self
                .scenes
                .iter_mut()
                .find(|s| s.variant == variant && s.living.is_none())
        {
            let (layout, rays) = match &self.ray_scene {
                Some((_, layout, _)) if trace => (layout, true),
                _ => (&self.scene_layout, false),
            };
            let module = self.living[rays as usize]
                .get_or_insert_with(|| shader(&self.device, "living", &living_source(rays)));
            scene.living = Some(living_pipeline(&self.device, layout, module, variant));
        }
    }

    fn post_data(&self, time: f32, exposure: f32) -> PostData {
        let e = &self.look;
        let (w, h) = self.size();
        let tint = |c: Rgb, w: f32| c.linear().extend(w).to_array();
        PostData {
            exposure,
            time,
            bloom: e.bloom,
            vignette: e.vignette,
            contrast: e.contrast,
            saturation: e.saturation,
            warmth: e.warmth,
            grain: e.grain,
            tone: match e.tone {
                Tone::None => 0.0,
                Tone::Film => 1.0,
                Tone::Natural => 2.0,
                Tone::Neutral => 3.0,
            },
            pixel: (e.pixel_size * h as f32 / 1080.0)
                .round()
                .max(1.0)
                .min(if e.pixel_size > 1.0 { 200.0 } else { 1.0 }),
            levels: e.color_levels.round(),
            outline: e.outline,
            outline_color: tint(e.outline_color, 1.0),
            dark_tint: tint(e.shadow_tint, exposure),
            light_tint: tint(e.highlight_tint, 1.0),
            focus: e.focus,
            blur: e.blur,
            paint: e.paint,
            fringe: e.lens_fringe,
            size: [
                w as f32,
                h as f32,
                e.sharpness * 0.25
                    + if self.needs.upscale == Upscale::Off {
                        0.0
                    } else {
                        0.08
                    },
                (self.needs.pre && self.needs.upscale == Upscale::Off) as u32 as f32,
            ],
            adapt: [e.adapt, e.halo, 0.0, 0.0],
        }
    }

    /// Finish bounced light before the next frame instead of a little at a time, and wait for DLSS, for pictures and measurements.
    pub fn hurry(&mut self) {
        self.complete = true;
        self.surround.at_once = true;
    }

    /// Let bounced light come in little by little, also after a change, for a look in passing that must not hold anything up.
    pub fn no_hurry(&mut self) {
        self.surround.at_once = false;
    }

    /// Swap in a new interface picture.
    pub fn set_ui(
        &mut self,
        textures: egui::TexturesDelta,
        jobs: Vec<egui::ClippedPrimitive>,
        pixels_per_point: f32,
    ) {
        let size = self.window_size();
        if let Some(ui) = &mut self.ui {
            ui.set(
                &self.device,
                &self.queue,
                size,
                textures,
                jobs,
                pixels_per_point,
            );
        }
    }

    /// Draw and show one frame. Returns false if the window can't be drawn to right now.
    pub fn render(&mut self, view: &View, time: f32, exposure: f32) -> Result<bool, String> {
        use wgpu::CurrentSurfaceTexture as C;
        let wait = std::mem::take(&mut self.complete);
        self.meet_dlss(wait);
        if let (None, Some(r)) = (&self.offscreen, &self.reflex) {
            r.drawing();
        }
        let before = Instant::now();
        let (output, target) = if let Some(o) = &mut self.offscreen {
            // The same number of frames may wait in line as with a window.
            while o.sent.len() >= self.options.latency as usize {
                let wait = wgpu::PollType::Wait {
                    submission_index: o.sent.pop_front(),
                    timeout: None,
                };
                self.device.poll(wait).map_err(|e| e.to_string())?;
            }
            self.waited = before.elapsed().as_secs_f32();
            (None, o.target.clone())
        } else {
            let Some(surface) = &self.surface else {
                return Ok(false);
            };
            let next = surface.get_current_texture();
            self.waited = before.elapsed().as_secs_f32();
            let output = match next {
                // When suboptimal, the resize event that follows sets the right size.
                C::Success(t) | C::Suboptimal(t) => t,
                C::Outdated | C::Lost => {
                    surface.configure(&self.device, &self.config);
                    return Ok(false);
                }
                C::Timeout | C::Occluded => return Ok(false),
                C::Validation => return Err("the graphics card refused the frame".into()),
            };
            let view = output.texture.create_view(&Default::default());
            (Some(output), view)
        };

        let (width, height) = self.targets.drawn;
        let steady = view.matrix(self.aspect());
        let on = self.needs.upscale != Upscale::Off;
        let jitter = if on {
            spread((self.frame % self.shifts() as u64) as u32)
        } else {
            Vec2::ZERO
        };
        // Down on the picture is up in clip space.
        let shift = Vec2::new(
            jitter.x * 2.0 / width as f32,
            -jitter.y * 2.0 / height as f32,
        );
        let seen = Mat4::from_translation(shift.extend(0.0)) * steady;
        self.data.shift = [
            shift.x,
            shift.y,
            if on {
                self.needs.upscale.scale().log2() - 0.5
            } else {
                0.0
            },
            if on {
                (self.frame % 64 + 1) as f32
            } else {
                0.0
            },
        ];
        let mut fresh = false;
        if on {
            let (w, h) = self.size();
            fresh = std::mem::take(&mut self.fresh) || self.last_eye.distance(view.eye) > 4.0;
            let old = Mat4::from_cols_array_2d(&self.data.prev_view_proj);
            self.queue.write_buffer(
                &self.upscale_buffer,
                0,
                bytemuck::bytes_of(&UpscaleData {
                    reproject: (old * steady.inverse()).to_cols_array_2d(),
                    small: [
                        width as f32,
                        height as f32,
                        1.0 / width as f32,
                        1.0 / height as f32,
                    ],
                    large: [w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32],
                    jitter: jitter.to_array(),
                    exposure: exposure.max(0.001),
                    fresh: fresh as u32 as f32,
                }),
            );
            if self.needs.dlss {
                self.queue.write_texture(
                    self.brightness.as_image_copy(),
                    &exposure.max(0.001).to_le_bytes(),
                    Default::default(),
                    self.brightness.size(),
                );
            }
        }
        self.last_eye = view.eye;
        if self.all_lights.len() > MAX_LIGHTS && self.lights_from.distance(view.eye) > 2.0 {
            self.pick_lights(view.eye);
        }
        let m = seen.to_cols_array_2d();
        let tall = (view.fov * 0.5).tan();
        self.data.inv_view_proj = seen.inverse().to_cols_array_2d();
        self.data.right = (view.rot * Vec3::X).extend(tall * self.aspect()).to_array();
        self.data.up = (view.rot * Vec3::Y).extend(tall).to_array();
        self.data.screen = [
            width as f32,
            height as f32,
            1.0 / width as f32,
            1.0 / height as f32,
        ];
        self.follow_sun(view.eye);
        self.follow_light(view.eye);
        for (i, s) in self.shadows.iter_mut().enumerate().filter(|(_, s)| s.later) {
            s.dirty |= wait
                || s.drawn.is_none_or(|t| {
                    t.elapsed().as_secs_f32() >= SUN_EVERY.get(i).copied().unwrap_or(0.0)
                });
        }
        for (i, s) in self.shadows.iter().enumerate() {
            self.data.shadow_proj[i] = s.eye.view_proj;
            self.data.shadow_info[i] = s.info;
        }
        let eye = Eye {
            view_proj: m,
            at: view.eye.extend(time).to_array(),
        };
        self.queue
            .write_buffer(&self.eyes, 0, bytemuck::bytes_of(&eye));
        self.queue.write_buffer(
            &self.post_buffer,
            0,
            bytemuck::bytes_of(&self.post_data(time, exposure)),
        );

        self.read_timer();
        let timed = self.frame % GPU_TIME_EVERY == 0
            && self.timer.as_ref().is_some_and(|t| t.waiting.is_none());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.write_frame();
        let close = timed
            && self
                .device
                .features()
                .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        self.mark(&mut encoder, close, 8);
        let suns = self.sun.is_some();
        let texels = self.options.quality.shadow_size();
        // The last of the sun's maps is too coarse for drawings.
        let coarse = if self.sun.is_some() {
            SUN_MAPS - 1
        } else {
            usize::MAX
        };
        let lit = self.look.drawing_light > 0.0;
        if let Some(d) = self.drawn.as_mut().filter(|_| lit)
            && d.moves(time)
        {
            for (i, s) in self
                .shadows
                .iter_mut()
                .enumerate()
                .filter(|(i, s)| *i != coarse && !s.dirty)
            {
                let volume = s.volume(texels);
                let stirs = d.stirs(|ball| volume.sees(ball));
                // The wider map of the sun is renewed less often.
                if suns && i > 0 && i < SUN_MAPS {
                    s.later |= stirs
                } else {
                    s.dirty = stirs
                }
            }
        }
        let ground = self.plan_meadow(view, &steady);
        let (seen, below) = self.look_around(view, &steady, ground.as_ref());
        let (land_shadows, land_below) = self.look_at_land(view, &steady, ground.as_ref(), wait);
        let motion = self
            .targets
            .pre
            .as_ref()
            .is_some_and(|p| p.motion.is_some());
        let bent: Vec<usize> = self
            .figures
            .as_mut()
            .map_or(vec![], |f| {
                f.draw(&self.queue, &mut encoder, motion, |i| {
                    self.rays.is_some() || self.figures_seen[i]
                })
            })
            .iter()
            .map(|i| self.still_meshes + i)
            .collect();
        if let Some(rays) = &mut self.rays {
            rays.build(&mut encoder, &self.shapes, &self.meshes, &bent);
        }
        if let Some(d) = &mut self.drawn {
            let maps: Vec<(usize, Volume)> = self
                .shadows
                .iter()
                .enumerate()
                .filter(|(i, s)| lit && *i != coarse && s.dirty)
                .map(|(i, s)| (i, s.volume(texels)))
                .collect();
            let volume = Volume::new(&steady.to_cols_array_2d(), view.eye, (0.0, 0.0), (0.0, 0.0));
            d.prepare(
                &self.device,
                &self.queue,
                view.eye,
                view.rot,
                time,
                |ball| volume.sees(ball),
                &maps
                    .iter()
                    .map(|(i, v)| (*i, move |ball| v.sees(ball)))
                    .collect::<Vec<_>>(),
            );
        }
        if let Some(v) = &mut self.vfx {
            let volume = Volume::new(&steady.to_cols_array_2d(), view.eye, (0.0, 0.0), (0.0, 0.0));
            v.prepare(
                &self.device,
                &self.queue,
                view.eye,
                (view.fov * 0.5).tan() / height as f32,
                |ball| volume.sees(ball),
            );
        }
        if let (Some(m), Some(seen)) = (&self.meadow, &below) {
            m.draw_map(
                &mut encoder,
                &self.frame_group,
                (GROUND_EYE as u64 * EYE_STRIDE) as u32,
                |pass, cover| {
                    Draws {
                        seen,
                        ..self.draws()
                    }
                    .draw_ground(pass, cover);
                    if let (Some(g), false) = (&self.ground, cover) {
                        g.draw_map(pass, &land_below);
                    }
                },
            );
        }
        self.mark(&mut encoder, close, 9);
        self.draw_shadows(&mut encoder, &seen, &land_shadows);
        self.mark(&mut encoder, close, 10);
        let mut waiting = VecDeque::new();
        let begun = Instant::now();
        while self.surround.due() {
            self.renew_surround(&mut encoder, time);
            if !self.surround.at_once || self.in_passing {
                self.surround.at_once = false;
                break;
            }
            // In a very large scene the rest comes while the game already runs, unless somebody needs a finished picture.
            if !wait && begun.elapsed() > LIGHT_WAIT {
                self.surround.at_once = false;
                break;
            }
            // Each step uses the same buffers, so it has to be on its way before the next.
            let full = std::mem::replace(
                &mut encoder,
                self.device.create_command_encoder(&Default::default()),
            );
            let sent = self.queue.submit([full.finish()]);
            // Lists of commands take a lot of memory, which is kept for later. So only a few may wait in line.
            waiting.push_back(sent);
            if waiting.len() > 3 {
                let _ = self.device.poll(wgpu::PollType::Wait {
                    submission_index: waiting.pop_front(),
                    timeout: None,
                });
            }
            self.write_frame();
        }
        if std::mem::take(&mut self.surround.at_once) {
            // All of that is still in line, so wait here rather than in the frames that follow.
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        }
        self.draw_effects(&mut encoder, timed);
        self.draw_scene(&mut encoder, timed);
        let mut commands = vec![];
        self.draw_large(&mut encoder, &mut commands, jitter, fresh);
        self.draw_lens(&mut encoder);
        self.draw_bloom(&mut encoder, timed);
        self.draw_window(&mut encoder, &target, true, timed);
        self.data.prev_view_proj = steady.to_cols_array_2d();
        let effects = self.targets.pre.is_some();
        // All have to be written before they can be read.
        self.mark(&mut encoder, close && !effects, 6);
        self.mark(&mut encoder, close && !effects, 7);
        if let (true, Some(t)) = (timed, &mut self.timer) {
            t.effects = effects;
            let count = if close {
                11
            } else if t.effects {
                8
            } else {
                6
            };
            encoder.resolve_query_set(&t.queries, 0..count, &t.resolve, 0);
            encoder.copy_buffer_to_buffer(&t.resolve, 0, &t.read, 0, 11 * 8);
        }
        commands.push(encoder.finish());
        let sent = self.queue.submit(commands);
        if std::mem::take(&mut self.moved) {
            // The same thing can have moved more than once since the last frame.
            self.changed.sort_unstable();
            self.changed.dedup();
            write_runs(
                &self.queue,
                &self.old_instances,
                &self.placed,
                &self.changed,
            );
            self.changed.clear();
        }
        if let (true, Some(t)) = (timed, &mut self.timer) {
            let (tx, rx) = mpsc::channel();
            t.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r.is_ok());
            });
            t.waiting = Some(rx);
        }
        if let Some(output) = output {
            if let Some(r) = &self.reflex {
                r.showing();
            }
            self.queue.present(output);
            if let Some(r) = &mut self.reflex {
                r.shown();
                // The next thing to happen is reading the mouse and keys.
                r.sleep();
            }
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
                    let bytes = t
                        .read
                        .slice(..)
                        .get_mapped_range()
                        .expect("the timer buffer is mapped");
                    let v: Vec<u64> = bytes
                        .chunks_exact(8)
                        .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
                        .collect();
                    let ms = |a: usize| v[a + 1].saturating_sub(v[a]) as f32 * t.period / 1.0e6;
                    let mix = |old: f32, new: f32| {
                        if old == 0.0 {
                            new
                        } else {
                            old * 0.9 + new * 0.1
                        }
                    };
                    let g = &mut self.gpu_times;
                    (g.scene, g.bloom, g.finish) = (
                        mix(g.scene, ms(0)),
                        mix(g.bloom, ms(2)),
                        mix(g.finish, ms(4)),
                    );
                    g.upscale = if self.needs.upscale == Upscale::Off {
                        0.0
                    } else {
                        mix(g.upscale, ms(1))
                    };
                    g.effects = if t.effects {
                        mix(g.effects, ms(6))
                    } else {
                        0.0
                    };
                    if self
                        .device
                        .features()
                        .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
                    {
                        (g.figures, g.shadows) = (mix(g.figures, ms(8)), mix(g.shadows, ms(9)));
                    }
                }
                t.read.unmap();
                t.waiting = None;
            }
            Ok(false) | Err(mpsc::TryRecvError::Disconnected) => t.waiting = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Note the time between two passes.
    fn mark(&self, encoder: &mut wgpu::CommandEncoder, on: bool, index: u32) {
        if let Some(t) = self.timer.as_ref().filter(|_| on) {
            encoder.write_timestamp(&t.queries, index);
        }
    }

    fn stamps(
        &self,
        on: bool,
        begin: Option<u32>,
        end: Option<u32>,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.timer
            .as_ref()
            .filter(|_| on)
            .map(|t| wgpu::RenderPassTimestampWrites {
                query_set: &t.queries,
                beginning_of_pass_write_index: begin,
                end_of_pass_write_index: end,
            })
    }

    fn draws(&self) -> Draws<'_> {
        Draws {
            vertices: &self.shapes.corners,
            indices: &self.shapes.order,
            skins: &self.skins,
            no_skin: &self.no_skin,
            batches: &self.batches,
            order: &self.order,
            seen: &self.seen,
            leveled: true,
            minor: true,
            before: None,
        }
    }

    fn write_frame(&mut self) {
        self.data.grid_min = self
            .surround
            .grid
            .min
            .extend(self.surround.ready as u32 as f32)
            .to_array();
        self.queue
            .write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&self.data));
    }

    fn draw_shadows(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        seen: &[Vec<Range<u32>>],
        land: &[Vec<u32>],
    ) {
        for i in 0..self.shadows.len() {
            if !std::mem::take(&mut self.shadows[i].dirty) {
                continue;
            }
            (
                self.shadows[i].stale,
                self.shadows[i].later,
                self.shadows[i].drawn,
            ) = (false, false, Some(Instant::now()));
            self.shadow_redraws += 1;
            let offset = (1 + i) as u64 * EYE_STRIDE;
            self.queue
                .write_buffer(&self.eyes, offset, bytemuck::bytes_of(&self.shadows[i].eye));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_layers[i],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[offset as u32]);
            Draws {
                seen: &seen[i],
                ..self.draws()
            }
            .draw(&mut pass, &self.shadow_pipelines, None, false);
            if let (Some(g), Some(list)) = (&self.ground, land.get(i)) {
                g.draw_shadow(&mut pass, list);
            }
            if let Some(d) = &self.drawn {
                d.draw_shadow(&mut pass, i);
            }
        }
    }

    fn renew_surround(&mut self, encoder: &mut wgpu::CommandEncoder, time: f32) {
        self.stray_light |= stray(&self.lights);
        let busy = self.busy();
        let all: usize = self
            .batches
            .iter()
            .filter(|b| !b.minor)
            .map(|b| self.groups[b.group].len() * b.range.len() / 3)
            .sum();
        let (mut list, mut seen) = (vec![], vec![]);
        let land_seen = |e: &Eye| {
            Volume::new(
                &e.view_proj,
                Vec3::from_slice(&e.at),
                (0.0, 0.0),
                (0.4, 0.04),
            )
        };
        let eyes = self.surround.plan(time, |eyes, pixels| {
            let land = self.ground.as_ref().map_or(0, |g| {
                eyes.iter().map(|e| g.work(&land_seen(e))).sum::<usize>()
            });
            if !busy {
                return all * 6 + land;
            }
            // Many small things together matter for light, so only the very smallest are left out.
            let pixel = 1.0 / pixels as f32;
            let mut work = self.placed.len() * PROBE_LOOK + land;
            for e in eyes {
                let v = Volume::new(
                    &e.view_proj,
                    Vec3::from_slice(&e.at),
                    (0.0, (pixel * 0.5).min(0.01)),
                    (0.0, pixel.min(0.06)),
                );
                let ranges = self.look(&v, None, 0, &mut list);
                work += self
                    .batches
                    .iter()
                    .filter(|b| !b.minor)
                    .flat_map(|b| b.levels.iter().zip(&ranges[b.group * LEVELS..]))
                    .map(|(l, r)| l.len() / 3 * r.len())
                    .sum::<usize>();
                seen.push(ranges);
            }
            work
        });
        if list.len() * 4 > self.probe_order.size() as usize {
            self.probe_order = Self::order_buffer(&self.device, list.len().next_power_of_two());
        }
        self.queue
            .write_buffer(&self.probe_order, 0, bytemuck::cast_slice(&list));
        let draws = Draws {
            vertices: &self.shapes.corners,
            indices: &self.shapes.order,
            skins: &self.skins,
            no_skin: &self.no_skin,
            batches: &self.batches,
            order: if busy { &self.probe_order } else { &self.order },
            seen: &self.groups,
            leveled: busy,
            minor: false,
            before: None,
        };
        let mut land = vec![];
        if let Some(g) = &mut self.ground {
            g.ready_capture(&self.device, &self.capture.variant.constants(true));
            for e in &eyes {
                let v = land_seen(e);
                g.gather(&self.device, &self.queue, &v, true);
                land.push(g.look(&v));
            }
        }
        let (ground, no_skin) = (self.ground.as_ref(), &self.no_skin.group);
        let (capture, frame, material, blank) = (
            &self.capture,
            &self.frame_group,
            &self.material_group,
            &self.blank.screen,
        );
        self.surround
            .step(&self.queue, encoder, &self.eyes, &eyes, &|pass, i, eye| {
                pass.set_bind_group(0, frame, &[(eye as u64 * EYE_STRIDE) as u32]);
                pass.set_bind_group(1, material, &[]);
                pass.set_bind_group(2, blank, &[]);
                Draws {
                    seen: seen.get(i).map_or(draws.seen, |s| s),
                    ..draws
                }
                .draw(pass, &capture.solid, None, true);
                if let (Some(g), Some(list)) = (ground, land.get(i)) {
                    g.draw_capture(pass, list);
                    pass.set_bind_group(3, no_skin, &[]);
                }
                pass.set_pipeline(&capture.sky);
                pass.draw(0..3, 0..1);
            });
    }

    /// The first pass, and the effects that are worked out from it at half size.
    fn draw_effects(&self, encoder: &mut wgpu::CommandEncoder, timed: bool) {
        let t = &self.targets;
        let Some(pre) = &t.pre else { return };
        let mut steps = vec![];
        for (textures, pipelines) in [
            (&t.occlusion, &self.effects.occlusion),
            (&t.shafts, &self.effects.shafts),
        ] {
            if let Some(x) = textures {
                steps.extend(x.iter().zip(pipelines));
            }
        }
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let attachments = [
            color(&pre.normal, clear),
            pre.motion.as_ref().and_then(|m| color(m, clear)),
        ];
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("first pass"),
                color_attachments: &attachments[..1 + pre.motion.is_some() as usize],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &pre.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self.stamps(timed, Some(6), steps.is_empty().then_some(7)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[0]);
            let before = pre
                .motion
                .as_ref()
                .map(|_| self.figures.as_ref().map_or(0, Figures::before));
            Draws {
                before,
                ..self.draws()
            }
            .draw(
                &mut pass,
                if pre.motion.is_some() {
                    &self.move_pipelines
                } else {
                    &self.pre_pipelines
                },
                None,
                false,
            );
            if let Some(g) = &self.ground {
                g.draw_first(&mut pass, &self.ground_seen, pre.motion.is_some());
            }
        }
        let last = steps.len().saturating_sub(1);
        for (i, ((view, group), pipeline)) in steps.into_iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("effects"),
                color_attachments: &[color(view, clear)],
                timestamp_writes: if i == last {
                    self.stamps(timed, None, Some(7))
                } else {
                    None
                },
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.frame_group, &[0]);
            pass.set_bind_group(1, &self.material_group, &[]);
            pass.set_bind_group(2, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Make the large picture out of the small one and the earlier ones.
    /// DLSS needs commands of its own, so what came before it goes to `commands` and `encoder` starts anew.
    fn draw_large(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        commands: &mut Vec<wgpu::CommandBuffer>,
        jitter: Vec2,
        fresh: bool,
    ) {
        let Some(l) = &self.targets.large else { return };
        let lines = (self.look.outline > 0.0).then_some((
            &self.targets.resolved,
            wgpu::LoadOp::Load,
            &self.lines_pipeline,
            &l.lines,
        ));
        // With DLSS this is only there so that the picture is never empty.
        let grow = (!self.needs.dlss || fresh).then_some((
            &l.view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &self.upscale_pipeline,
            &l.group,
        ));
        for (view, load, pipeline, group) in lines.into_iter().chain(grow) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("upscale"),
                color_attachments: &[color(view, load)],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        if !self.needs.dlss {
            encoder.copy_texture_to_texture(
                l.texture.as_image_copy(),
                l.past.as_image_copy(),
                l.past.size(),
            );
            return;
        }
        let Some(Pre {
            depth,
            motion: Some(motion),
            ..
        }) = &self.targets.pre
        else {
            return;
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("far"),
                color_attachments: &[color(motion, wgpu::LoadOp::Load)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.far_pipeline);
            pass.set_bind_group(0, &self.far_group, &[]);
            pass.draw(0..3, 0..1);
        }
        let Some(Ok(dlss)) = &mut self.dlss else {
            return;
        };
        let exposure = self.brightness.create_view(&Default::default());
        let frame = dlss::Frame {
            color: &self.targets.resolved,
            depth,
            motion,
            exposure: &exposure,
            output: &l.view,
            jitter: jitter.to_array(),
            fresh,
        };
        match dlss.draw(encoder, frame) {
            Ok(own) => {
                let next = self
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("after dlss"),
                    });
                commands.extend([std::mem::replace(encoder, next).finish(), own]);
            }
            Err(why) => {
                self.lose_dlss(why);
                self.renew_targets();
            }
        }
    }

    /// What a camera or a brush does to the finished picture.
    fn draw_lens(&self, encoder: &mut wgpu::CommandEncoder) {
        let t = &self.targets;
        if let Some(last) = &t.history {
            encoder.copy_texture_to_texture(
                t.resolved_texture.as_image_copy(),
                last.as_image_copy(),
                last.size(),
            );
        }
        for (step, pipeline) in [
            (&t.focus, &self.focus_pipeline),
            (&t.paint, &self.paint_pipeline),
        ] {
            let Some((view, group)) = step else { continue };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lens"),
                color_attachments: &[color(view, wgpu::LoadOp::Clear(wgpu::Color::BLACK))],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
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
                    store: if resolve.is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.stamps(timed, Some(0), Some(1)),
            ..Default::default()
        });
        let Some(scene) = self.scenes.iter().find(|s| s.variant == self.needs.variant) else {
            return;
        };
        pass.set_bind_group(0, &self.frame_group, &[0]);
        pass.set_bind_group(1, &self.material_group, &[]);
        pass.set_bind_group(2, &t.screen_group, &[]);
        // Land is drawn without rays, so its group for the screen can be another one.
        let number = self.needs.variant.without_rays().0;
        let land = |pass: &mut wgpu::RenderPass, depth| {
            if let Some(g) = &self.ground {
                pass.set_bind_group(2, t.plain_group.as_ref().unwrap_or(&t.screen_group), &[]);
                g.draw_scene(pass, &self.ground_seen, number, depth);
                pass.set_bind_group(2, &t.screen_group, &[]);
                pass.set_bind_group(3, &self.no_skin.group, &[]);
            }
        };
        // Drawing everything twice only pays off where light costs a lot.
        if self.lights.len() + self.batches.len() / 8 > 9 {
            self.draws().draw_depth(&mut pass, &scene.first);
            land(&mut pass, true);
        }
        self.draws()
            .draw(&mut pass, &scene.solid, scene.living.as_ref(), true);
        land(&mut pass, false);
        // A style with lines of its own draws them around these too.
        if let Some(lines) = scene.lines.as_ref().filter(|_| self.look.outline == 0.0) {
            self.draws().draw_lines(&mut pass, lines);
        }
        if let Some(m) = &self.meadow {
            m.draw(
                &mut pass,
                self.needs.variant.samples.max(1),
                self.needs.variant.shafts,
            );
            pass.set_bind_group(3, &self.no_skin.group, &[]);
        }
        pass.set_pipeline(&scene.sky);
        pass.draw(0..3, 0..1);
        if let Some(d) = &self.drawn {
            d.draw(
                &mut pass,
                &self.material_group,
                self.needs.upscale != Upscale::Off,
            );
        }
        if let Some(v) = &self.vfx {
            v.draw(
                &mut pass,
                [&self.material_group, &t.screen_group],
                self.needs.upscale != Upscale::Off,
            );
        }
        let weather = if self.look.rain + self.look.snow + self.look.petals + self.look.embers > 0.0
        {
            RAIN
        } else {
            0
        };
        if self.look.dust > 0.0 || self.data.misc[2] > 0.0 || weather > 0 {
            pass.set_pipeline(
                &self.particle_pipelines[(self.needs.upscale != Upscale::Off) as usize],
            );
            pass.draw(0..4, 0..PARTICLES + weather);
        }
    }

    fn draw_bloom(&self, encoder: &mut wgpu::CommandEncoder, timed: bool) {
        let t = &self.targets;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        for i in 0..BLOOM_LEVELS {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom down"),
                color_attachments: &[color(&t.bloom[i], clear)],
                timestamp_writes: if i == 0 {
                    self.stamps(timed, Some(2), None)
                } else {
                    None
                },
                ..Default::default()
            });
            pass.set_pipeline(if i == 0 {
                &self.bright_pipeline
            } else {
                &self.down_pipeline
            });
            pass.set_bind_group(0, &t.down_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
        for i in (0..BLOOM_LEVELS - 1).rev() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom up"),
                color_attachments: &[color(&t.bloom[i], wgpu::LoadOp::Load)],
                timestamp_writes: if i == 0 {
                    self.stamps(timed, None, Some(3))
                } else {
                    None
                },
                ..Default::default()
            });
            pass.set_pipeline(&self.up_pipeline);
            pass.set_bind_group(0, &t.up_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// The scene and the interface: one over the other, or the scene as a part of the interface.
    fn draw_window(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        ui: bool,
        timed: bool,
    ) {
        match (&self.pane, &self.ui) {
            (Some(p), Some(all)) if ui => {
                self.draw_final(encoder, &p.view, false, timed);
                all.draw(encoder, target);
            }
            _ => self.draw_final(encoder, target, ui, timed),
        }
    }

    fn draw_final(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        ui: bool,
        timed: bool,
    ) {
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
        if let Some(ui) = self.ui.as_ref().filter(|u| ui && !u.jobs.is_empty()) {
            ui.renderer.render(&mut pass, &ui.jobs, &ui.screen);
        }
    }

    /// Read back the last frame that was drawn.
    pub fn screenshot(&mut self, with_ui: bool) -> Result<Image, String> {
        let (width, height) = if with_ui {
            self.window_size()
        } else {
            self.size()
        };
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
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
        self.draw_window(
            &mut encoder,
            &tex.create_view(&Default::default()),
            with_ui,
            false,
        );
        encoder.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        let (tx, rx) = mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let bytes = buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|e| e.to_string())?;
        let swap = self.config.format == wgpu::TextureFormat::Bgra8Unorm;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in bytes.chunks_exact(stride as usize) {
            for p in row[..width as usize * 4].chunks_exact(4) {
                rgba.extend(if swap {
                    [p[2], p[1], p[0], 255]
                } else {
                    [p[0], p[1], p[2], 255]
                });
            }
        }
        Ok(Image {
            width,
            height,
            rgba,
        })
    }
}

const PICTURES: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Rgba8Unorm,
];

/// Paints the built-in materials, and makes the smaller copies of pictures that are used far away.
struct Painter {
    paint_layout: wgpu::BindGroupLayout,
    mip_layout: wgpu::BindGroupLayout,
    paint: wgpu::RenderPipeline,
    /// One for each of `PICTURES`.
    shrink: [wgpu::RenderPipeline; 2],
    sampler: wgpu::Sampler,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkinData {
    tile: f32,
    normal_strength: f32,
    glow: f32,
    kind: f32,
    /// w: where the shade begins.
    shade: [f32; 4],
    /// w: width in metres.
    line: [f32; 4],
    /// Strength and place of the shine, softness of the shade, rim of light.
    shine: [f32; 4],
    /// How many faces the picture holds, how real it looks, threads across it.
    faces: [f32; 4],
}

impl Painter {
    fn new(device: &wgpu::Device) -> Self {
        let module = shader(device, "bake", include_str!("shaders/bake.wgsl"));
        let frag = wgpu::ShaderStages::FRAGMENT;
        let paint_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[buffer_entry(0, frag, wgpu::BufferBindingType::Uniform)],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                tex_entry(1, wgpu::TextureViewDimension::D2),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let make =
            |group: &wgpu::BindGroupLayout, fs, targets: &[Option<wgpu::ColorTargetState>]| {
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[Some(group)],
                    immediate_size: 0,
                });
                pipeline(
                    device,
                    PipelineInfo {
                        label: "bake",
                        layout: &layout,
                        module: &module,
                        vs: "vs",
                        fs: Some(fs),
                        buffers: &[],
                        targets,
                        depth: None,
                        samples: 1,
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull: None,
                        front: wgpu::FrontFace::Ccw,
                        constants: &[],
                    },
                )
            };
        Self {
            paint: make(&paint_layout, "fs", &PICTURES.map(|f| Some(f.into()))),
            shrink: PICTURES.map(|f| make(&mip_layout, "fs_mip", &[Some(f.into())])),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            paint_layout,
            mip_layout,
        }
    }

    fn texture(device: &wgpu::Device, size: u32, layers: u32, kind: usize) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("materials"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
            mip_level_count: size.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURES[kind],
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn part(t: &wgpu::Texture, layer: u32, mip: u32) -> wgpu::TextureView {
        t.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: mip,
            mip_level_count: Some(1),
            base_array_layer: layer,
            array_layer_count: Some(1),
            ..Default::default()
        })
    }

    /// Fill every smaller level from the one above it.
    fn shrink(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        t: &wgpu::Texture,
        layer: u32,
        kind: usize,
    ) {
        for mip in 1..t.mip_level_count() {
            let from = Self::part(t, layer, mip - 1);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.mip_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&from),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            let target = Self::part(t, layer, mip);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[color(&target, wgpu::LoadOp::Clear(wgpu::Color::BLACK))],
                ..Default::default()
            });
            pass.set_pipeline(&self.shrink[kind]);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Paint all built-in materials into two texture arrays.
    fn bake(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> (wgpu::TextureView, wgpu::TextureView) {
        let layers = Material::ALL.len() as u32;
        let textures = [0, 1].map(|kind| Self::texture(device, TEXTURE_SIZE, layers, kind));
        let mut encoder = device.create_command_encoder(&Default::default());
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        for layer in 0..layers {
            let info = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&[layer, TEXTURE_SIZE, 0, 0]),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let group = bind(device, &self.paint_layout, vec![info.as_entire_binding()]);
            {
                let (a, b) = (
                    Self::part(&textures[0], layer, 0),
                    Self::part(&textures[1], layer, 0),
                );
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[color(&a, clear), color(&b, clear)],
                    ..Default::default()
                });
                pass.set_pipeline(&self.paint);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
            for (kind, t) in textures.iter().enumerate() {
                self.shrink(device, &mut encoder, t, layer, kind);
            }
        }
        queue.submit([encoder.finish()]);
        let full = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        (full(&textures[0]), full(&textures[1]))
    }

    /// One built-in material as it is painted: its colour, and its bumps with roughness and the depth of its joints.
    fn picture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        m: Material,
        size: u32,
    ) -> [image::RgbaImage; 2] {
        let pictures = PICTURES.map(|f| {
            texture_for(
                device,
                "material",
                (size, size),
                f,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            )
        });
        let info = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[m as u32, size, 0, 0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = bind(device, &self.paint_layout, vec![info.as_entire_binding()]);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let [a, b] = pictures
                .each_ref()
                .map(|t| t.create_view(&Default::default()));
            let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[color(&a, clear), color(&b, clear)],
                ..Default::default()
            });
            pass.set_pipeline(&self.paint);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        pictures.map(|t| {
            image::RgbaImage::from_raw(
                size,
                size,
                valengine::render::renderer::read_picture(device, queue, &t),
            )
            .unwrap_or_default()
        })
    }

    /// Put a material made from pictures on the graphics card, no wider than `most` pixels.
    /// The pictures of a drawing, with smaller ones for when it is far away.
    fn sheet(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &image::RgbaImage,
        kind: usize,
    ) -> wgpu::TextureView {
        let most = device.limits().max_texture_dimension_2d;
        let mut p = std::borrow::Cow::Borrowed(p);
        while p.width().max(p.height()) > most {
            p = std::borrow::Cow::Owned(image::imageops::resize(
                &*p,
                p.width() / 2,
                p.height() / 2,
                image::imageops::FilterType::Triangle,
            ));
        }
        let size = wgpu::Extent3d {
            width: p.width(),
            height: p.height(),
            depth_or_array_layers: 1,
        };
        let t = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sheet"),
            size,
            // Pictures lie 32 dots apart, so smaller ones than this would run into each other.
            mip_level_count: 5.min(p.width().min(p.height()).ilog2() + 1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURES[kind],
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            t.as_image_copy(),
            p.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(p.width() * 4),
                rows_per_image: None,
            },
            size,
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        self.shrink(device, &mut encoder, &t, 0, kind);
        queue.submit([encoder.finish()]);
        t.create_view(&Default::default())
    }

    fn skin(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        s: &Surface,
        most: u32,
    ) -> Skin {
        let i = &s.info;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let Rgb([r, g, b]) = Rgb::from_linear(i.color.into());
        let shine = if s.color.is_none() && i.glow > 0.0 {
            [r, g, b]
        } else {
            [0; 3]
        };
        // One pixel stands in for a picture that isn't there.
        let one = |c: [u8; 4]| image::RgbaImage::from_pixel(1, 1, image::Rgba(c));
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut put = |picture: &Option<Arc<image::RgbaImage>>, other: [u8; 4], kind: usize| {
            let mut p = match picture {
                Some(p) if p.width() == p.height() && p.width().is_power_of_two() => p.clone(),
                Some(p) => {
                    let side = p.width().max(p.height()).next_power_of_two().min(most);
                    Arc::new(image::imageops::resize(
                        &**p,
                        side,
                        side,
                        image::imageops::FilterType::Triangle,
                    ))
                }
                None => Arc::new(one(other)),
            };
            while p.width() > most {
                p = Arc::new(halve(&p));
            }
            let t = Self::texture(device, p.width(), 1, kind);
            queue.write_texture(
                t.as_image_copy(),
                p.as_raw(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(p.width() * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: p.width(),
                    height: p.width(),
                    depth_or_array_layers: 1,
                },
            );
            self.shrink(device, &mut encoder, &t, 0, kind);
            t.create_view(&Default::default())
        };
        let color = put(&s.color, [r, g, b, 255], 0);
        let fine = put(&s.fine, [128, 128, byte(i.roughness), 255], 1);
        let extra = put(&s.extra, [shine[0], shine[1], shine[2], byte(i.metal)], 0);
        queue.submit([encoder.finish()]);
        let t = i.toon.clone().unwrap_or_default();
        let ([sr, sg, sb], [lr, lg, lb]) = (t.shade, t.line);
        let data = SkinData {
            tile: i.tile,
            normal_strength: i.normal_strength,
            glow: i.glow,
            kind: t.kind as u32 as f32,
            shade: [sr, sg, sb, t.edge],
            line: s
                .living
                .as_ref()
                .map_or([lr, lg, lb, t.line_width.max(0.0) * 0.001], |l| l.front),
            shine: [t.shine, t.shine_place, t.soft.max(0.002), t.rim],
            faces: [
                t.faces.len() as f32,
                t.real.clamp(0.0, 1.0),
                t.threads.max(0.0),
                t.folds.max(0.0),
            ],
        };
        let mut bytes = bytemuck::bytes_of(&data).to_vec();
        if let Some(l) = &s.living {
            bytes.extend_from_slice(bytemuck::cast_slice(&l.data()));
        }
        let info = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("material"),
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        use wgpu::BindingResource::{Sampler, TextureView};
        let group = bind(
            device,
            layout,
            vec![
                info.as_entire_binding(),
                TextureView(&color),
                TextureView(&fine),
                TextureView(&extra),
                Sampler(sampler),
            ],
        );
        Skin {
            group,
            cutout: i.cutout,
            tile: i.tile,
            toon: i.toon.is_some(),
            leaf: i.cutout && i.toon.as_ref().is_some_and(|t| t.kind == ToonKind::Leaf),
            line: i.toon.as_ref().is_some_and(|t| t.line_width > 0.0),
            living: s.living.is_some(),
            color,
        }
    }
}

/// Half as wide and high. Each pixel is the average of four.
pub fn halve(p: &image::RgbaImage) -> image::RgbaImage {
    let (w, raw) = (p.width() as usize, p.as_raw());
    let (half, rows) = (w / 2, p.height() as usize / 2);
    let mut out = Vec::with_capacity(half * rows * 4);
    for y in 0..rows {
        for x in 0..half {
            let at = (y * 2 * w + x * 2) * 4;
            for c in 0..4 {
                let sum = raw[at + c] as u32
                    + raw[at + 4 + c] as u32
                    + raw[at + w * 4 + c] as u32
                    + raw[at + w * 4 + 4 + c] as u32;
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    image::RgbaImage::from_raw(half as u32, rows as u32, out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga::{front::wgsl, valid};

    /// Whatever has a part in the picture must be drawn.
    #[test]
    fn neighbours_that_changed_are_sent_together() {
        assert!(super::runs(&[]).is_empty());
        assert_eq!(super::runs(&[3, 4, 5]), [3..6]);
        assert_eq!(super::runs(&[0, 9, 100]), [0..10, 100..101]);
        assert_eq!(super::runs(&[0, 10]), [0..1, 10..11]);
        let many: Vec<u32> = (0..500)
            .filter(|i| i % 7 != 3 && !(200..240).contains(i))
            .collect();
        let runs = super::runs(&many);
        assert_eq!(runs.len(), 2);
        assert!(
            many.iter()
                .all(|i| runs.iter().any(|r| r.contains(&(*i as usize))))
        );
    }

    #[test]
    fn only_what_is_out_of_view_is_skipped() {
        let view = View {
            eye: Vec3::new(3.0, 2.0, 5.0),
            rot: Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.2),
            fov: 1.2,
        };
        let m = view.matrix(1.6);
        let volume = Volume::new(&m.to_cols_array_2d(), view.eye, (0.0, 0.0), (0.0, 0.0));
        let (mut inside, mut skipped) = (0, 0);
        for i in 0..8000 {
            let at =
                Vec3::new((i % 20) as f32, (i / 20 % 20) as f32, (i / 400) as f32) * 4.0 - 38.0;
            let p = m * at.extend(1.0);
            let shows = p.w > NEAR && p.x.abs() <= p.w && p.y.abs() <= p.w;
            assert!(
                !shows || volume.sees(at.extend(0.01)),
                "{at} is in the picture"
            );
            inside += shows as u32;
            skipped += !volume.sees(at.extend(0.01)) as u32;
        }
        assert!(inside > 300 && skipped > 5000, "{inside} {skipped}");
        // Behind the camera, but large enough to reach into the picture.
        let behind = view.eye + view.rot * Vec3::Z * 3.0;
        assert!(!volume.sees(behind.extend(1.0)) && volume.sees(behind.extend(4.0)));
        // Far away and tiny.
        let far = (view.eye + view.rot * Vec3::NEG_Z * 500.0).extend(0.1);
        assert!(
            volume.sees(far)
                && !Volume {
                    least: (0.0, 0.001),
                    ..volume
                }
                .sees(far)
        );
    }

    /// Something in the middle of the sharp map of the sun leaves the others alone, near its edge it doesn't.
    #[test]
    fn a_bobbing_lamp_leaves_the_shadows_and_the_bounced_light_alone() {
        let lamp = LightItem {
            kind: LightKind::Point,
            pos: Vec3::Y,
            dir: Vec3::NEG_Y,
            color: Vec3::ONE,
            range: 5.0,
            angle: 60.0,
            shadows: false,
            bounce: true,
        };
        let fire = LightItem {
            shadows: true,
            ..lamp.clone()
        };
        let up = |l: &LightItem, by: f32| LightItem {
            pos: l.pos + Vec3::Y * by,
            ..l.clone()
        };
        let old = [fire.clone(), lamp.clone()];
        let bobbed = [fire.clone(), up(&lamp, 0.1)];
        assert!(only_plain_lamps_changed(&old, &bobbed) && !lit_differently(&old, &bobbed));
        assert!(lit_differently(&old, &[fire.clone(), up(&lamp, 1.0)]));
        assert!(!only_plain_lamps_changed(
            &old,
            &[up(&fire, 0.1), lamp.clone()]
        ));
        // One without shadows may come and go, one with shadows may not.
        assert!(only_plain_lamps_changed(&old, &old[..1]) && lit_differently(&old, &old[..1]));
        assert!(
            !only_plain_lamps_changed(&old, &old[1..])
                && !only_plain_lamps_changed(&old[1..], &[lamp.clone(), fire.clone()])
        );
        // One that doesn't count may fly around and go out.
        let flash = LightItem {
            bounce: false,
            ..lamp.clone()
        };
        let dark = LightItem {
            color: Vec3::ZERO,
            ..flash.clone()
        };
        assert!(!lit_differently(
            &[lamp.clone(), flash.clone()],
            &[lamp.clone(), up(&dark, 9.0)]
        ));
        assert!(!lit_differently(
            &old,
            &[fire.clone(), flash.clone(), lamp.clone()]
        ));
        assert!(super::stray(&[lamp.clone(), flash]) && !super::stray(&[lamp, dark]));
    }

    #[test]
    fn a_sharper_shadow_map_holds_what_is_inside() {
        let proj =
            glam::camera::rh::proj::directx::orthographic(-10.0, 10.0, -10.0, 10.0, -50.0, 50.0);
        let volume = Volume::new(&proj.to_cols_array_2d(), Vec3::ZERO, (0.0, 0.0), (0.0, 0.0));
        assert!(volume.holds(Vec4::new(2.0, 3.0, -40.0, 1.0), 0.8));
        assert!(!volume.holds(Vec4::new(8.5, 3.0, 0.0, 1.0), 0.8));
        assert!(
            volume.sees(Vec4::new(10.5, 3.0, 0.0, 1.0))
                && !volume.sees(Vec4::new(12.0, 3.0, 0.0, 1.0))
        );
    }

    /// Mistakes in shaders otherwise only show when the engine starts.
    #[test]
    fn shaders_are_valid() {
        let common = include_str!("shaders/common.wgsl");
        for (name, common, own) in [
            (
                "scene",
                common,
                concat!(
                    include_str!("shaders/scene.wgsl"),
                    include_str!("shaders/no_rays.wgsl")
                ),
            ),
            ("scene with rays", "", super::RAY_SCENE),
            ("particles", common, include_str!("shaders/particles.wgsl")),
            ("drawn", common, include_str!("shaders/drawn.wgsl")),
            ("meadow", "", super::MEADOW),
            ("land", "", &crate::ground::source()),
            ("living", "", &super::living_source(false)),
            ("living with rays", "", &super::living_source(true)),
            ("effects", common, include_str!("shaders/effects.wgsl")),
            ("visual effects", "", crate::vfx::draw::SHADER),
            ("post", "", include_str!("shaders/post.wgsl")),
            ("upscale", "", include_str!("shaders/upscale.wgsl")),
            ("bake", "", include_str!("shaders/bake.wgsl")),
            ("probes", "", include_str!("shaders/probes.wgsl")),
            ("prefilter", "", include_str!("shaders/prefilter.wgsl")),
        ] {
            let source = [common, own].concat();
            let module = wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
            valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
        }
    }
}

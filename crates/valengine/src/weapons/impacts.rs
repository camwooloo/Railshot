//! What appears where the bullet hits: mark and particles by surface, and blood or sparks on bots.
use crate::assets::materials::read_materials;
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::bots::pose::Region;
use crate::math::*;
use crate::random::Random;
use crate::render::gpu::{self, Look, OVER, Reads, WORLD, see};
use crate::render::model::{Coat, Painter, Painting};
use crate::render::paint::{PaintFrame, read_paints, smooth_gradients};
use crate::render::renderer::{Camera, Light, Renderer, Target, camera_matrix};
use crate::skeleton::{Matrix, transform_point};
use crate::weapons::draw::sun_color;
use crate::weapons::glows::WeaponEffects;
use crate::weapons::particles::Particles;
use crate::weapons::penetration::{BulletForce, Touch, TouchKind, WallRules};
use crate::weapons::puffs::{Hits, Puffs};
use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::*};
use wgpu::*;

/// Categories of the marks in the file. The first wall uses the one of the weapon, by the size of its bullet.
const FIRST_STOPS: i32 = 3;
/// Of a knife whose skin has no marks of its own.
const KNIFE: i32 = 10;
const MAX_MARKS: usize = 256;
const MEASURES: usize = 32;
const DART_LIFE: f32 = 5.0;
/// From how many frames on the drawing waits for the card to say how far the wall is.
const PATIENCE: u32 = 3;

type Curve = Vec<(f32, f32)>;

fn at(c: &Curve, x: f32) -> f32 {
    let (Some(first), Some(last)) = (c.first(), c.last()) else {
        return 1.0;
    };
    if x <= first.0 {
        return first.1;
    }
    for p in c.windows(2) {
        let ((x0, y0), (x1, y1)) = (p[0], p[1]);
        if x < x1 {
            let k = (x - x0) / (x1 - x0).max(1e-6);
            return y0 + (y1 - y0) * k;
        }
    }
    last.1
}

fn straight(v: Vec3) -> Vec3 {
    let n = length(v);
    if n > 1e-6 {
        v * (1.0 / n)
    } else {
        vec3(0.0, 0.0, 1.0)
    }
}

fn sideways(n: Vec3) -> Vec3 {
    let up = if n.z.abs() < 0.9 {
        vec3(0.0, 0.0, 1.0)
    } else {
        vec3(1.0, 0.0, 0.0)
    };
    straight(cross(up, n))
}

/// X axis in the given direction, equal scale on the three axes.
fn turned(p: Vec3, x: Vec3, s: f32) -> Matrix {
    let y = sideways(x);
    let z = cross(x, y);
    let mut m = [0.0; 16];
    for (k, v) in [x * s, y * s, z * s, p].into_iter().enumerate() {
        m[k * 4..k * 4 + 3].copy_from_slice(&[v.x, v.y, v.z]);
    }
    m[15] = 1.0;
    m
}

/// How a mark looks, how large it is and how long it stays.
#[derive(Clone, Debug)]
struct Line {
    scale: Curve,
    mark_scale: Curve,
    texture: Option<usize>,
    /// 0 multiplies what is behind it, 1 covers it, 3 adds light.
    sum: i32,
    gray: bool,
    mirrors: bool,
    hole: bool,
    dent: bool,
    /// The particles follow the bullet, not the face.
    along_bullet: bool,
    size: f32,
    high: f32,
    life: f32,
    enters: f32,
    exits: f32,
    base_spin: f32,
    spin_range: f32,
    contrast: f32,
    dark: f32,
    bright: f32,
    /// Color of a mark that only adds light.
    glow: Vec3,
    /// 1: it fades towards the edge.
    soft: f32,
}

impl Default for Line {
    fn default() -> Self {
        Self {
            scale: Vec::new(),
            mark_scale: Vec::new(),
            texture: None,
            sum: 0,
            gray: false,
            mirrors: false,
            hole: false,
            dent: false,
            along_bullet: false,
            size: 15.0,
            high: 1.0,
            life: 10.0,
            enters: 0.0,
            exits: 1.0,
            base_spin: 0.0,
            spin_range: 180.0,
            contrast: 0.0,
            dark: 0.0,
            bright: 1.0,
            glow: Vec3::default(),
            soft: 0.0,
        }
    }
}

/// What a skin adds: particles on one surface or on all (-1), a glowing mark, or a dart that stays in the wall.
struct OfSkin {
    category: i32,
    surface: i32,
    /// Its texture.
    dart: Option<usize>,
    action: String,
    /// One for each color.
    marks: Vec<usize>,
}

#[derive(Default)]
struct OfWeapon {
    category: i32,
    force: BulletForce,
}

/// The file with every impact of the game, ready to be drawn.
pub struct ImpactFile {
    coat: Arc<Coat>,
    fx: WeaponEffects,
    weapons: BTreeMap<String, OfWeapon>,
    walls: WallRules,
    lines: Vec<Line>,
    /// By category and surface.
    by: BTreeMap<(i32, i32), usize>,
    skins: HashMap<String, Vec<OfSkin>>,
    /// The first of the four "categories" of the skins with their own marks.
    of_knives: HashMap<String, i32>,
    swings: HashMap<String, Curve>,
    /// Of the body and of the head.
    per_damage: [Curve; 2],
    /// Place, normal and place in the texture of each corner.
    dart: Option<(Buffer, u32)>,
}

fn curve(l: &mut FileReader) -> Result<Curve> {
    Ok(l.list::<[f32; 2]>()?
        .into_iter()
        .map(|[x, y]| (x, y))
        .collect())
}

impl ImpactFile {
    /// Can run on a thread of its own: it compiles what the effects need.
    pub fn read(painting: &Arc<Painting>, file: &[u8]) -> Result<Self> {
        let mut l = FileReader::new(file);
        if l.bytes(4)? != b"TRIA" {
            return Err("impact file from another version".into());
        }
        let l = &mut l;
        let (mut textures, mat) = read_materials(l)?;
        let paints = read_paints(l, mat.len(), textures.len())?;
        let fx = WeaponEffects::read(l, Some(&painting.kit), mat.len(), false)?;
        let texture = |k: i32| match usize::try_from(k) {
            Ok(k) if k < textures.len() => Ok(Some(k)),
            Err(_) if k == -1 => Ok(None),
            _ => Err("bad impact texture".to_string()),
        };

        let mut weapons = BTreeMap::new();
        for _ in 0..l.count(16)? {
            let name = l.text()?;
            let category = l.int()?;
            let force = BulletForce {
                range: l.float()?,
                strength: l.float()?,
            };
            weapons.insert(name, OfWeapon { category, force });
        }
        let walls = WallRules {
            resists: l.list()?,
            left: curve(l)?,
        };
        let mut lines = Vec::new();
        let mut by = BTreeMap::new();
        for _ in 0..l.count(48)? {
            let key = (l.int()?, l.int()?);
            let scale = curve(l)?;
            let which = l.int()?;
            let sum = l.int()?;
            let [
                size,
                high,
                life,
                enters,
                exits,
                base_spin,
                spin_range,
                contrast,
                dark,
                bright,
            ] = l.one::<[f32; 10]>()?;
            let mark_scale = curve(l)?;
            let along_bullet = l.flag()?;
            let texture = texture(which)?;
            by.insert(key, lines.len());
            lines.push(Line {
                scale,
                mark_scale,
                texture,
                sum: sum & 1,
                mirrors: sum & 2 != 0,
                hole: sum & 4 != 0,
                dent: sum & 8 != 0,
                along_bullet,
                size,
                high,
                life,
                enters,
                exits,
                base_spin,
                spin_range,
                contrast,
                dark,
                bright,
                ..Default::default()
            });
        }
        let corners: Vec<[f32; 8]> = l.list()?;
        let mut skins: HashMap<String, Vec<OfSkin>> = HashMap::new();
        for _ in 0..l.count(48)? {
            let skin = l.text()?;
            let category = l.int()?;
            let mut action = l.text()?;
            let surface = l.int()?;
            let which = l.int()?;
            let [size, high, mut life, exits] = l.one::<[f32; 4]>()?;
            if life <= 0.0 {
                life = exits;
            }
            let mark_scale = curve(l)?;
            let soft = l.float()?;
            let texture = texture(which)?;
            let mut dart = None;
            if action == "dart" {
                action.clear();
                dart = texture;
            }
            let line = Line {
                sum: 3,
                texture,
                size,
                high,
                life,
                exits: exits.min(life),
                mark_scale,
                soft,
                ..Default::default()
            };
            let mut marks = Vec::new();
            for _ in 0..l.count(12)? {
                marks.push(lines.len());
                lines.push(Line {
                    glow: l.one()?,
                    ..line.clone()
                });
            }
            skins.entry(skin).or_default().push(OfSkin {
                category,
                surface,
                dart,
                action,
                marks,
            });
        }
        let mut of_knives = HashMap::new();
        for _ in 0..l.count(8)? {
            of_knives.insert(l.text()?, l.int()?);
        }
        let mut swings = HashMap::new();
        for _ in 0..l.count(8)? {
            swings.insert(l.text()?, curve(l)?);
        }
        let per_damage = [curve(l)?, curve(l)?];
        if l.left() != 0 {
            return Err("bad impact file".into());
        }
        smooth_gradients(&mut textures, &paints);
        for q in &mut lines {
            q.gray = q
                .texture
                .is_some_and(|k| matches!(textures[k].format, 4 | 61));
        }
        let coat = Arc::new(Coat::new(painting, mat, &textures, &paints));
        // the sparks are drawn apart, in the colors of the screen
        let sparks = fx.file.places.iter();
        for p in sparks.filter(|p| p.action.starts_with(names::SPARK_PREFIX)) {
            let all = &fx.file.systems[p.system].emitters;
            for paint in all.iter().flat_map(|e| &e.parts) {
                if let Some(p) = coat.paint(*paint) {
                    p.for_screen(&painting.kit);
                }
            }
        }
        let dart = (!corners.is_empty()).then(|| {
            let data = bytemuck::cast_slice(&corners);
            let device = painting.kit.device();
            let b = gpu::buffer(device, "dart", data, BufferUsages::VERTEX);
            (b, corners.len() as u32)
        });
        Ok(Self {
            coat,
            fx,
            weapons,
            walls,
            lines,
            by,
            skins,
            of_knives,
            swings,
            per_damage,
            dart,
        })
    }

    /// What walls do to the bullets of a weapon.
    pub fn walls(&self) -> &WallRules {
        &self.walls
    }

    pub fn force(&self, weapon: &str) -> BulletForce {
        self.weapons
            .get(weapon)
            .map_or_else(BulletForce::default, |w| w.force)
    }

    /// Which color of the marks of the skin the weapon shows: the one its lights ended the last inspection with. Before any, the first.
    fn color_of(&self, skin: &str, worn: Option<&WeaponEffects>) -> usize {
        let Some(worn) = worn.filter(|w| w.color >= 0) else {
            return 0;
        };
        let (mut best, mut most) = (0, 0);
        for of in self.skins.get(skin).into_iter().flatten() {
            for (k, &line) in of.marks.iter().enumerate() {
                let g = self.lines[line].glow;
                let c = g * (1.0 / dot(g, g).max(1e-9).sqrt());
                let like_it = |e: &&[f32]| {
                    let q = vec3(e[0], e[1], e[2]);
                    let size = length(q);
                    size > 0.05 && dot(q, c) > size * 0.9999
                };
                let n: usize = worn
                    .glows
                    .iter()
                    .filter(|g| g.action == names::INSPECT && g.turn == worn.color)
                    .map(|g| g.end.windows(3).filter(like_it).count())
                    .sum();
                if n > most {
                    most = n;
                    best = k;
                }
            }
        }
        best
    }
}

/// The collision model does not always match the drawn one. On the frame of the shot the camera is on the bullet's line, so the depth of
/// that pixel tells where the drawn wall is; the answer arrives on a later frame.
struct Pending {
    p: Vec3,
    n: Vec3,
    dir: Vec3,
    eye: Vec3,
    surface: i32,
    weapon: String,
    skin: String,
    rolled: usize,
    dist: f32,
    kind: TouchKind,
    /// Which one of the points measured.
    point: Option<usize>,
    forward: f32,
}

/// The bullets of one frame, and what will say how far their walls are.
struct Batch {
    all: Vec<Pending>,
    answer: Option<(Buffer, Arc<AtomicU8>)>,
    waited: u32,
}

const ARRIVED: u8 = 1;
const FAILED: u8 = 2;

struct Mark {
    p: Vec3,
    n: Vec3,
    a: Vec3,
    size: f32,
    high: f32,
    t: f32,
    line: usize,
}

struct Dart {
    m: Matrix,
    texture: usize,
    t: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MarkNumbers {
    vp: [f32; 16],
    inv: [f32; 16],
    p: [f32; 4],
    n: [f32; 4],
    a: [f32; 4],
    screen: [f32; 4],
    tone: [f32; 4],
    glow: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DartNumbers {
    vp: [f32; 16],
    m: Matrix,
    light: [f32; 4],
}

struct Looks {
    fold: RenderPipeline,
    covers: RenderPipeline,
    adds: RenderPipeline,
    dart: RenderPipeline,
    marks: BindGroup,
    darts: BindGroup,
    reads_depth: BindGroupLayout,
    reads_texture: BindGroupLayout,
    measure: ComputePipeline,
    measures: BindGroupLayout,
    points: Buffer,
    output: Buffer,
}

/// The depth of the world as this needs it; made again when the image changes its size.
struct Depth {
    of: TextureView,
    marks: BindGroup,
    measure: BindGroup,
}

/// What is around when the impacts are drawn.
pub struct Around<'a> {
    pub light: &'a Light,
    /// The light in the air there.
    pub air: Vec3,
    pub sun_visible: f32,
    pub sun: Vec3,
    pub reflection: Option<&'a TextureView>,
    /// Since the program started.
    pub now: f32,
    pub dt: f32,
}

/// How a body was hit.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub region: Region,
    pub killed: bool,
    /// Or sparks.
    pub blood: bool,
    pub dist: f32,
    /// Part of the full damage left at that distance.
    pub falloff: f32,
    /// What the effect follows from then on, -1 nothing.
    pub rider: i32,
}

pub struct Impacts {
    file: Option<Arc<ImpactFile>>,
    textures: Vec<BindGroup>,
    marks: Vec<Mark>,
    darts: Vec<Dart>,
    fresh: Vec<Pending>,
    measuring: VecDeque<Batch>,
    answers: Vec<Buffer>,
    /// Every answer comes on the frame after the shot, even if the drawing has to wait for it: for tests.
    pub waits: bool,
    fx: Particles,
    /// What replaces the blood, drawn in the colors of the screen, as the game shows it.
    sparks: Particles,
    /// Our own, for files without any.
    puffs: Puffs,
    pi: Painter,
    pub dice: Random,
    looks: Looks,
    depth: Option<Depth>,
    /// How far the last wall drawn was from the one that the bullet hit.
    pub deviation: f32,
    pub last_surface: i32,
    pub last_table: i32,
}

fn invert(m: &[f32; 16]) -> Option<[f32; 16]> {
    let mut a = [[0f64; 8]; 4];
    for (i, line) in a.iter_mut().enumerate() {
        for j in 0..4 {
            line[j] = m[i * 4 + j].into();
        }
        line[4 + i] = 1.0;
    }
    for c in 0..4 {
        let mut k = c;
        for i in c + 1..4 {
            if a[i][c].abs() > a[k][c].abs() {
                k = i;
            }
        }
        if a[k][c].abs() < 1e-12 {
            return None;
        }
        a.swap(k, c);
        let q = 1.0 / a[c][c];
        for x in &mut a[c] {
            *x *= q;
        }
        let whole = a[c];
        for (i, line) in a.iter_mut().enumerate() {
            if i != c {
                let z = line[c];
                for (x, y) in line.iter_mut().zip(&whole) {
                    *x -= z * y;
                }
            }
        }
    }
    Some(std::array::from_fn(|k| a[k / 4][4 + k % 4] as f32))
}

fn push<T>(all: &mut Vec<T>, one: T) {
    if all.len() >= MAX_MARKS {
        all.remove(0);
    }
    all.push(one);
}

impl Looks {
    fn new(v: &mut Renderer) -> Self {
        let (mark_layout, marks) = v.moving(size_of::<MarkNumbers>() as u64);
        let (dart_layout, darts) = v.moving(size_of::<DartNumbers>() as u64);
        let d = &v.device;
        let reads_depth = gpu::layout(d, "mark: depth", &[Reads::Depth]);
        let reads_texture = gpu::layout(d, "mark: texture", &[Reads::Picture, Reads::Mixes]);
        let shader = gpu::shader(d, "marks", include_str!("impacts.wgsl"));
        let mark = |name, src_factor, dst_factor| {
            let color = BlendComponent {
                src_factor,
                dst_factor,
                operation: BlendOperation::Add,
            };
            let blend = BlendState { color, ..OVER };
            gpu::pipeline(
                d,
                &Look {
                    name,
                    shader: &shader,
                    vertex: "vs",
                    pixel: Some("ps"),
                    groups: &[&mark_layout, &reads_depth, &reads_texture],
                    buffers: &[],
                    targets: &[(WORLD, Some(blend))],
                    depth: gpu::depth(false, CompareFunction::Always),
                    strip: false,
                    cull: Some(Face::Front),
                    unclipped: true,
                },
            )
        };
        let attributes = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let dart = Look {
            name: "dart",
            shader: &gpu::shader(d, "darts", include_str!("darts.wgsl")),
            vertex: "vs",
            pixel: Some("ps"),
            groups: &[&dart_layout, &reads_texture],
            buffers: &[VertexBufferLayout {
                array_stride: 32,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            }],
            targets: &[(WORLD, None)],
            depth: gpu::depth(true, CompareFunction::GreaterEqual),
            strip: false,
            cull: None,
            unclipped: true,
        };
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty| BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let measures = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("measure"),
            entries: &[
                entry(0, buffer(BufferBindingType::Uniform)),
                entry(
                    1,
                    BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, buffer(BufferBindingType::Storage { read_only: false })),
            ],
        });
        let measure = d.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("measure"),
            layout: Some(&d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("measure"),
                bind_group_layouts: &[Some(&measures)],
                immediate_size: 0,
            })),
            module: &gpu::shader(d, "measure", include_str!("measure.wgsl")),
            entry_point: Some("cs"),
            compilation_options: Default::default(),
            cache: None,
        });
        let buffer = |name, size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: Some(name),
                size: (MEASURES * size) as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        use BlendFactor as F;
        Self {
            fold: mark("mark that folds", F::Dst, F::Src),
            covers: mark("mark that covers", F::SrcAlpha, F::OneMinusSrcAlpha),
            adds: mark("mark that shines", F::SrcAlpha, F::One),
            dart: gpu::pipeline(d, &dart),
            marks,
            darts,
            points: buffer("points", 16, BufferUsages::UNIFORM | BufferUsages::COPY_DST),
            output: buffer(
                "measured",
                4,
                BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            ),
            reads_depth,
            reads_texture,
            measure,
            measures,
        }
    }

    fn depth(&self, v: &Renderer) -> Depth {
        let (d, of) = (&v.device, v.depth().clone());
        let marks = gpu::group(d, "mark: depth", &self.reads_depth, &[see(&of)]);
        let all = [
            self.points.as_entire_binding(),
            see(&of),
            self.output.as_entire_binding(),
        ];
        let measure = gpu::group(d, "measure", &self.measures, &all);
        Depth { of, marks, measure }
    }
}

impl Impacts {
    pub fn new(v: &mut Renderer, painting: &Arc<Painting>) -> Self {
        // nobody sees the same marks twice
        let seed = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), 0) as u32;
        Self {
            file: None,
            textures: Vec::new(),
            marks: Vec::new(),
            darts: Vec::new(),
            fresh: Vec::new(),
            measuring: VecDeque::new(),
            answers: Vec::new(),
            waits: false,
            fx: Particles::default(),
            sparks: Particles::default(),
            puffs: Puffs::default(),
            pi: Painter::new(painting),
            dice: Random::new(seed),
            looks: Looks::new(v),
            depth: None,
            deviation: 0.0,
            last_surface: -1,
            last_table: -1,
        }
    }

    /// From now on with what is in this file.
    pub fn wear(&mut self, v: &Renderer, file: Arc<ImpactFile>) {
        self.clear();
        let nothing = &v.shared.nothing;
        self.textures = file
            .coat
            .textures()
            .iter()
            .map(|t| {
                // the shader only takes flat ones, not the six sides of a reflection
                let flat = |t: &&TextureView| t.texture().depth_or_array_layers() == 1;
                t.as_ref().filter(flat).unwrap_or(nothing)
            })
            .map(|t| {
                let with = [see(t), BindingResource::Sampler(&v.shared.edge)];
                gpu::group(&v.device, "mark: texture", &self.looks.reads_texture, &with)
            })
            .collect();
        self.fx.prepare(&file.fx, &file.coat);
        self.file = Some(file);
    }

    pub fn file(&self) -> Option<&Arc<ImpactFile>> {
        self.file.as_ref()
    }

    pub fn clear(&mut self) {
        self.marks.clear();
        self.darts.clear();
        self.fresh.clear();
        self.measuring.clear();
        self.fx.clear();
        self.sparks.clear();
        self.puffs.clear();
    }

    /// Marks alive.
    pub fn count(&self) -> usize {
        self.marks.len()
    }

    /// One face of a wall that a bullet from the eye went through or stopped at. `skin`: its color file, empty for the common weapon;
    /// `worn`: the effects of the skin, which know the rolled color it is showing.
    pub fn wall(
        &mut self,
        eye: Vec3,
        dir: Vec3,
        touch: &Touch,
        weapon: &str,
        skin: &str,
        worn: Option<&WeaponEffects>,
    ) {
        let Some(file) = &self.file else { return };
        self.fresh.push(Pending {
            p: eye + dir * touch.dist,
            n: touch.n,
            dir,
            eye,
            surface: touch.surface,
            weapon: weapon.into(),
            skin: skin.into(),
            rolled: file.color_of(skin, worn),
            dist: touch.dist,
            kind: touch.kind,
            point: None,
            forward: 1.0,
        });
    }

    fn take_measure(&mut self, v: &mut Renderer, cam: &Camera) {
        if self.fresh.is_empty() {
            return;
        }
        let ahead = ahead(cam);
        let vp = camera_matrix(cam, v.aspect());
        let (width, height) = v.size();
        let line = |k: usize, p: Vec3| vp[k] * p.x + vp[k + 1] * p.y + vp[k + 2] * p.z + vp[k + 3];
        let mut points = [[0i32; 4]; MEASURES];
        let mut n = 0;
        for b in &mut self.fresh {
            let w = line(12, b.p);
            let outside = b.eye - cam.eye;
            // only the first wall is on the screen in front of the bullet
            if !matches!(b.kind, TouchKind::First | TouchKind::FirstStops)
                || n >= MEASURES
                || w < 5.0
                || dot(outside, outside) > 1.0
            {
                continue;
            }
            let (x, y) = (line(0, b.p) / w, line(4, b.p) / w);
            if x.abs() >= 1.0 || y.abs() >= 1.0 {
                continue;
            }
            b.point = Some(n);
            b.forward = (b.dir.x * ahead.x + b.dir.y * ahead.y + b.dir.z * ahead.z).max(0.05);
            points[n][0] = ((x + 1.0) * 0.5 * width) as i32;
            points[n][1] = ((1.0 - y) * 0.5 * height) as i32;
            n += 1;
        }
        let mut answer = None;
        if n > 0 {
            let size = (MEASURES * 4) as u64;
            let to = self.answers.pop().unwrap_or_else(|| {
                v.device.create_buffer(&BufferDescriptor {
                    label: Some("measured, to read"),
                    size,
                    usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                })
            });
            v.queue
                .write_buffer(&self.looks.points, 0, bytemuck::bytes_of(&points));
            let group = self.depth.as_ref().map(|d| &d.measure);
            v.pass(); // what was asked to be cleared
            let e = v.encoder();
            let mut pass = e.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.looks.measure);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
            drop(pass);
            e.copy_buffer_to_buffer(&self.looks.output, 0, &to, 0, size);
            let arrived = Arc::new(AtomicU8::new(0));
            let tell = arrived.clone();
            e.map_buffer_on_submit(&to, MapMode::Read, .., move |r| {
                tell.store(if r.is_ok() { ARRIVED } else { FAILED }, Release);
            });
            answer = Some((to, arrived));
        }
        self.measuring.push_back(Batch {
            all: std::mem::take(&mut self.fresh),
            answer,
            waited: 0,
        });
    }

    fn respond(&mut self, v: &Renderer) {
        while let Some(b) = self.measuring.front_mut() {
            let mut z = [0f32; MEASURES];
            if let Some((buffer, arrived)) = &b.answer {
                if arrived.load(Acquire) == 0 {
                    b.waited += 1;
                    let waits = self.waits || b.waited > PATIENCE;
                    let _ = v.device.poll(if waits {
                        PollType::wait_indefinitely()
                    } else {
                        PollType::Poll
                    });
                    if !waits && arrived.load(Acquire) == 0 {
                        return;
                    }
                }
                if arrived.load(Acquire) == ARRIVED {
                    if let Ok(read) = buffer.slice(..).get_mapped_range() {
                        bytemuck::bytes_of_mut(&mut z).copy_from_slice(&read);
                    }
                    buffer.unmap();
                    self.answers.push(buffer.clone());
                }
            }
            let batch = self.measuring.pop_front().unwrap();
            for mut b in batch.all {
                if let Some(z) = b.point.map(|k| z[k]).filter(|z| *z > 1e-6) {
                    let d = 5.0 / z / b.forward;
                    if (d - b.dist).abs() < 60.0 {
                        self.deviation = d - b.dist;
                        b.dist = d;
                        b.p = b.eye + b.dir * d;
                    }
                }
                self.add_mark(&b);
            }
        }
    }

    fn add_mark(&mut self, b: &Pending) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let of = file.weapons.get(&b.weapon).map_or(0, |w| w.category);
        let first = b.kind == TouchKind::First;
        if !b.skin.is_empty() && matches!(b.kind, TouchKind::First | TouchKind::FirstStops) {
            self.add_of_skin(&file, b, if first { of } else { FIRST_STOPS });
        }
        let mut category = match b.kind {
            TouchKind::First => of,
            TouchKind::FirstStops => FIRST_STOPS,
            TouchKind::Next => FIRST_STOPS + 1,
            TouchKind::NextStops => FIRST_STOPS + 2,
            TouchKind::Exit => FIRST_STOPS + 3,
        };
        let mut surface = b.surface;
        let mut found = file.by.get(&(category, surface));
        if found.is_none() && b.kind == TouchKind::FirstStops {
            category = of;
            found = file.by.get(&(category, surface));
        }
        if found.is_none() {
            // no defined type: concrete (the original's choice), but nothing comes out of a surface that has no such effect
            if !matches!(b.kind, TouchKind::First | TouchKind::FirstStops) && surface != 0 {
                return;
            }
            surface = 1;
            found = file.by.get(&(category, surface));
        }
        let Some(&line) = found else { return };
        self.last_surface = b.surface;
        self.last_table = category;
        let q = &file.lines[line];
        self.fx.release(
            &file.fx,
            &file.coat,
            &format!("{category}.{surface}"),
            &turned(
                b.p,
                if q.along_bullet { b.dir } else { b.n },
                at(&q.scale, b.dist),
            ),
            -1,
            false,
        );
        if self.plain() {
            let strength = match b.kind {
                TouchKind::First | TouchKind::FirstStops => 0.95,
                _ => 0.6,
            };
            let hits = Hits::surface(b.surface);
            self.puffs.add(hits, b.p, b.n, b.dir, strength);
        }
        self.place(&file, line, b.p, b.n, b.dist);
    }

    /// The file brings no particles, so ours take their place.
    fn plain(&self) -> bool {
        (self.file.as_ref()).is_some_and(|f| f.fx.file.systems.is_empty())
    }

    fn add_of_skin(&mut self, file: &ImpactFile, b: &Pending, category: i32) {
        for a in file.skins.get(&b.skin).into_iter().flatten() {
            if a.category != category || a.surface >= 0 && a.surface != b.surface {
                continue;
            }
            // the dart points into the wall, a little out of it and at twice its size, as the game's logic says
            if let Some(texture) = a.dart {
                let m = turned(b.p + b.n * 2.887, b.n * -1.0, 2.0);
                push(&mut self.darts, Dart { m, texture, t: 0.0 });
            }
            if !a.action.is_empty() {
                let m = turned(b.p, b.n, 1.0);
                self.fx
                    .release(&file.fx, &file.coat, &a.action, &m, -1, false);
            }
            if !a.marks.is_empty() {
                self.place(file, a.marks[b.rolled % a.marks.len()], b.p, b.n, b.dist);
            }
        }
    }

    fn place(&mut self, file: &ImpactFile, line: usize, p: Vec3, n: Vec3, dist: f32) {
        let q = &file.lines[line];
        if q.texture.is_none() {
            return;
        }
        let g = (q.base_spin + self.dice.between(-1.0, 1.0) * q.spin_range) * DEGREES;
        let x = sideways(n);
        let size = q.size * at(&q.mark_scale, dist);
        self.mark(line, q, p, n, (x, cross(n, x)), g, size);
    }

    #[allow(clippy::too_many_arguments)]
    fn mark(
        &mut self,
        line: usize,
        q: &Line,
        p: Vec3,
        n: Vec3,
        (x, y): (Vec3, Vec3),
        g: f32,
        size: f32,
    ) {
        let mark = Mark {
            p,
            n,
            a: x * g.cos() + y * g.sin(),
            size,
            // minimum height of 4: the collision model and the drawn one do not always match
            high: q.high.max(4.0),
            t: 0.0,
            line,
        };
        push(&mut self.marks, mark);
    }

    /// The marks on something that moves or breaks.
    pub fn clear_inside(&mut self, b: &Box3) {
        let inside = |p: Vec3| {
            p.x > b.min.x
                && p.y > b.min.y
                && p.z > b.min.z
                && p.x < b.max.x
                && p.y < b.max.y
                && p.z < b.max.z
        };
        self.marks.retain(|m| !inside(m.p));
        self.darts
            .retain(|d| !inside(transform_point(Vec3::default(), &d.m)));
    }

    /// An effect of the map. `stays`: until `end_of_part`.
    pub fn of_part(&mut self, effect: &str, place: &Matrix, stays: bool) {
        if let Some(f) = &self.file {
            let action = format!("part.{effect}");
            self.fx.release(&f.fx, &f.coat, &action, place, -1, stays);
        }
    }

    /// It is going on, or can't be shown at all.
    pub fn has_of_part(&self, effect: &str) -> bool {
        self.file.is_none() || self.fx.has(&format!("part.{effect}"))
    }

    pub fn end_of_part(&mut self, effect: &str) {
        self.fx.turn_off(&format!("part.{effect}"));
    }

    /// Knife scratch and spark on the wall, the skin's own if it has them (`skin`: its color file). `which`: 0 to 2 in the sequence, 3 the
    /// heavy one, 4 and 5 the rest of the sequence.
    pub fn swing(&mut self, p: Vec3, n: Vec3, dir: Vec3, which: i32, skin: &str) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let category = file.of_knives.get(skin).copied().unwrap_or(KNIFE)
            + if which > 3 { which - 4 } else { which };
        self.fx.release(
            &file.fx,
            &file.coat,
            &format!("{category}.1"),
            &turned(p, n, 1.0),
            -1,
            false,
        );
        if self.plain() {
            self.puffs.add(Hits::Blade, p, n, dir, 0.8);
        }
        let count = (1..)
            .take_while(|k| file.by.contains_key(&(category, *k)))
            .count();
        if count == 0 {
            return;
        }
        let line = file.by[&(category, 1 + self.dice.pick(count) as i32)];
        let q = &file.lines[line];
        if q.texture.is_none() {
            return;
        }
        let mut x = cross(vec3(0.0, 0.0, 1.0), dir);
        x = x - n * dot(x, n);
        if dot(x, x) < 1e-4 {
            x = sideways(n);
        }
        let x = straight(x);
        // the scratch follows the attacker's side, with the rotation of each swing
        self.mark(
            line,
            q,
            p,
            n,
            (x, cross(n, x)),
            q.base_spin * DEGREES,
            q.size,
        );
    }

    pub fn body(&mut self, p: Vec3, dir: Vec3, h: &Hit) {
        let Some(file) = &self.file else { return };
        if self.plain() {
            let hits = match h.region {
                _ if h.killed => Hits::Kill,
                Region::Head => Hits::Head,
                _ => Hits::Body,
            };
            self.puffs.add(hits, p, dir * -1.0, dir, h.falloff);
            return;
        }
        let name = [
            if h.blood {
                names::BLOOD_PREFIX
            } else {
                names::SPARK_PREFIX
            },
            match h.region {
                Region::Head => names::HEAD,
                Region::Leg => names::LEG,
                Region::Body => names::BODY,
            },
            if h.killed { names::KILL_PULSE } else { "" },
        ]
        .concat();
        let Some(swing) = file.swings.get(&name) else {
            return;
        };
        let damage = &file.per_damage[usize::from(h.region == Region::Head)];
        let m = turned(p, dir, at(swing, h.dist) * at(damage, h.falloff));
        if h.blood {
            &mut self.fx
        } else {
            &mut self.sparks
        }
        .release(&file.fx, &file.coat, &name, &m, h.rider, false);
    }

    /// Particles and marks alive, for the tests.
    pub fn list(&self) -> String {
        let mut r = self.fx.list() + &self.sparks.list();
        let Some(file) = &self.file else { return r };
        let named: HashMap<_, _> = file.by.iter().map(|(k, line)| (line, k)).collect();
        for m in &self.marks {
            let Some((category, surface)) = named.get(&m.line) else {
                continue;
            };
            let l = &file.lines[m.line];
            r += &format!(
                "mark {category}.{surface} tex {} covers {} gray {} at {:.0} {:.0} {:.0} normal {:.2} {:.2} {:.2} half {:.1}\n",
                l.texture.map_or(-1, |t| t as i32),
                l.sum,
                i32::from(l.gray),
                m.p.x,
                m.p.y,
                m.p.z,
                m.n.x,
                m.n.y,
                m.n.z,
                m.size
            );
        }
        r
    }

    /// `carrier`: where each rider is now.
    pub fn draw(
        &mut self,
        v: &mut Renderer,
        cam: &Camera,
        around: &Around,
        carrier: &dyn Fn(i32) -> Option<Matrix>,
    ) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let dt = around.dt;
        self.respond(v);
        if (!self.fresh.is_empty() || !self.marks.is_empty())
            && self.depth.as_ref().is_none_or(|d| d.of != *v.depth())
        {
            self.depth = Some(self.looks.depth(v));
        }
        self.take_measure(v, cam);
        for m in &mut self.marks {
            m.t += dt;
        }
        self.marks.retain(|m| m.t < file.lines[m.line].life);
        let shade = around.light.ambient * 0.4 + around.light.sun * around.sun_visible * 0.3;
        self.draw_marks(v, cam, &file, shade);
        self.draw_darts(v, cam, &file, shade, around.sun, dt);
        let light = around.light.ambient * 0.5 + around.light.sun * around.sun_visible * 0.5;
        self.puffs.draw(v, cam, light, around.sun, dt);
        if self.fx.count() == 0 && self.sparks.count() == 0 && self.fx.is_warm() {
            return;
        }
        let (cy, sy) = (cam.yaw.cos(), cam.yaw.sin());
        let (cp, sp) = (cam.tilt.cos(), cam.tilt.sin());
        let e = cam.eye;
        #[rustfmt::skip]
        let eye = [cy * cp, sy * cp, sp, 0.0, -sy, cy, 0.0, 0.0, -cy * sp, -sy * sp, cp, 0.0, e.x, e.y, e.z, 1.0];
        for f in [&mut self.fx, &mut self.sparks] {
            f.carry(carrier);
            f.step(dt, 0, &|_| None, &eye);
        }
        let (width, height) = v.size();
        let mut q = PaintFrame {
            cam: *cam,
            aspect: v.aspect(),
            width,
            height,
            sun: around.sun,
            sun_color: sun_color(around.light, around.sun_visible),
            reflection: around.reflection.cloned(),
            time: around.now,
            dt,
            ..Default::default()
        };
        q.air(around.air);
        let pi = &mut self.pi;
        pi.originals.frame(&q);
        let scene = v.copy_scene();
        pi.originals.scene(Some(scene));
        let depth = v.copy_depth();
        pi.originals.depth(Some(depth));
        self.fx.warm(v, pi);
        self.fx.draw(v, pi, cam, &[], &mut |_, _, _| {});
        if self.sparks.count() > 0 {
            v.begin_screen_colors(around.light.exposure);
            self.sparks.draw(v, pi, cam, &[], &mut |_, _, _| {});
            v.end_screen_colors(around.light.exposure);
        }
        pi.originals.depth(None);
        pi.originals.scene(None);
    }

    fn draw_marks(&mut self, v: &mut Renderer, cam: &Camera, file: &ImpactFile, shade: f32) {
        if self.marks.is_empty() {
            return;
        }
        let nearby = Camera {
            eye: Vec3::default(),
            ..*cam
        };
        let vp = camera_matrix(&nearby, v.aspect());
        let Some(inv) = invert(&vp) else { return };
        let (width, height) = v.size();
        let ahead = ahead(cam);
        v.draw_on(Target::WorldReads);
        let mut before = None;
        for m in &self.marks {
            let p = m.p - cam.eye;
            if p.x * ahead.x + p.y * ahead.y + p.z * ahead.z < -m.size * 2.0 {
                continue;
            }
            let l = &file.lines[m.line];
            let part = |t: f32, of: f32| if of > 0.0 { t / of } else { 1.0 };
            let strength = part(m.t, l.enters)
                .min(part(l.life - m.t, l.exits))
                .min(1.0);
            let kind = match l {
                _ if l.hole => 2.0,
                _ if l.dent => -1.0,
                _ => l.sum as f32,
            };
            let how = f32::from(u8::from(l.gray)) + 2.0 * f32::from(u8::from(l.mirrors));
            let at = v.put(&MarkNumbers {
                vp,
                inv,
                p: [p.x, p.y, p.z, m.size],
                n: [m.n.x, m.n.y, m.n.z, m.high],
                a: [m.a.x, m.a.y, m.a.z, strength],
                screen: [width, height, kind, shade],
                tone: [l.contrast, l.dark, l.bright, how],
                glow: [l.glow.x, l.glow.y, l.glow.z, l.soft],
            });
            let look = match l.sum {
                3 => &self.looks.adds,
                0 => &self.looks.fold,
                _ => &self.looks.covers,
            };
            let pass = v.pass();
            if before.is_none() {
                pass.set_bind_group(1, self.depth.as_ref().map(|d| &d.marks), &[]);
            }
            if before.is_none_or(|b| b != l.sum) {
                pass.set_pipeline(look);
                before = Some(l.sum);
            }
            pass.set_bind_group(0, &self.looks.marks, &[at]);
            pass.set_bind_group(2, &self.textures[l.texture.unwrap_or(0)], &[]);
            pass.draw(0..36, 0..1);
        }
        v.draw_on(Target::World);
    }

    fn draw_darts(
        &mut self,
        v: &mut Renderer,
        cam: &Camera,
        file: &ImpactFile,
        light: f32,
        sun: Vec3,
        dt: f32,
    ) {
        for e in &mut self.darts {
            e.t += dt;
        }
        self.darts.retain(|e| e.t < DART_LIFE);
        let Some((corners, count)) = file.dart.as_ref().filter(|_| !self.darts.is_empty()) else {
            return;
        };
        let vp = camera_matrix(cam, v.aspect());
        for e in &self.darts {
            let at = v.put(&DartNumbers {
                vp,
                m: e.m,
                light: [sun.x, sun.y, sun.z, light],
            });
            let pass = v.pass();
            pass.set_pipeline(&self.looks.dart);
            pass.set_vertex_buffer(0, corners.slice(..));
            pass.set_bind_group(0, &self.looks.darts, &[at]);
            pass.set_bind_group(1, &self.textures[e.texture], &[]);
            pass.draw(0..*count, 0..1);
        }
    }
}

fn ahead(cam: &Camera) -> Vec3 {
    let (cy, sy) = (cam.yaw.cos(), cam.yaw.sin());
    let (cp, sp) = (cam.tilt.cos(), cam.tilt.sin());
    vec3(cy * cp, sy * cp, sp)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_ends_where_its_points_do() {
        let c = vec![(0.0, 1.0), (10.0, 3.0), (10.0, 5.0)];
        let found = [-1.0, 5.0, 10.0, 20.0].map(|x| at(&c, x));
        assert_eq!(found, [1.0, 2.0, 5.0, 5.0]);
        assert_eq!(at(&Vec::new(), 7.0), 1.0);
    }

    #[test]
    fn the_inverse_takes_places_back() {
        let cam = Camera {
            yaw: 0.7,
            tilt: -0.3,
            ..Default::default()
        };
        let m = camera_matrix(&cam, 1.7);
        let i = invert(&m).unwrap();
        for k in 0..16 {
            let sum: f32 = (0..4).map(|j| m[k / 4 * 4 + j] * i[j * 4 + k % 4]).sum();
            assert!((sum - f32::from(u8::from(k % 5 == 0))).abs() < 1e-5);
        }
    }
}

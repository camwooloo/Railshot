//! Draws a loaded map: grouped instances, only what the camera can see, and sun shadow.
use crate::maps::file::{MapFile, Section, Vertex};
use crate::math::*;
use crate::render::air_light::AirLight;
use crate::render::gpu::{self, ADDED, Look, OVER, Reads, WORLD, group, layout, see};
use crate::render::occlusion::{Occlusion, TurnedBox};
use crate::render::paint::{PaintFrame, Paints};
use crate::render::painted::{self, Needs};
use crate::render::renderer::{Camera, Light, Renderer, Target, camera_matrix};
use bytemuck::{Pod, Zeroable};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::num::NonZeroU64;
use wgpu::*;

const SHADOW: u32 = 8192;
/// Where a piece has no colors of its own.
const NO_COLORS: i32 = i32::MIN;
/// Of the options of a material: only drawn from its front.
const ONE_SIDE: i32 = 1 << 22;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Frame {
    vp: [f32; 16],
    vp_shadow: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    sun_color: [f32; 4],
    light: [f32; 4],
    indirect: [f32; 4],
    fog: [f32; 12],
    bend: [f32; 4],
    bend_up: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialNumbers {
    tint: [f32; 4],
    tint2: [f32; 4],
    ao: [f32; 4],
    uses: [f32; 4],
    uses2: [f32; 4],
    options: [i32; 4],
    x: [f32; 20],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PieceNumbers {
    m: [f32; 12],
    light: [f32; 20],
    colors: i32,
    texture: i32,
    shadow: i32,
    /// Of the piece instead of its materials, 0 to 10 in 10 bits each; 0: none.
    glow: i32,
    /// Of its corners: three lines for each, the other layers of coordinates and the tangent.
    layers: i32,
    mirrored: i32,
    none: [i32; 2],
    /// The box of its model.
    lo: [f32; 4],
    hi: [f32; 4],
}

/// How a piece of the parts of the map that move or break is now, from where it was loaded: higher, turned around a line, gone, or
/// glowing with another color.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    pub by: Vec3,
    /// Radians around the axis that goes through the pivot.
    pub turn: f32,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub gone: bool,
    pub glows: bool,
    pub glow: Vec3,
}

/// Of this piece, what is near the camera moves away from it, as the rope one holds does (Mat_BendingRope).
#[derive(Clone, Copy, Debug, Default)]
pub struct Bend {
    pub piece: i32,
    pub by: Vec3,
    /// The way it goes.
    pub up: Vec3,
}

/// All meshes are in one buffer: this is where one begins.
struct Mesh {
    corner: i32,
    index: u32,
    center: Vec3,
    half: Vec3,
    radius: f32,
    sections: Vec<Section>,
}

struct Group {
    mesh: usize,
    section: usize,
    material: usize,
    /// Which of the pairs of light and shadow.
    light: usize,
    solid: bool,
    sides: Sides,
    /// Of the programs of the game.
    paint: Option<usize>,
    pieces: Vec<u32>,
}

struct Piece {
    center: Vec3,
    radius: f32,
    gone: bool,
}

struct Moving {
    loaded: PieceNumbers,
    center: Vec3,
    shape: TurnedBox,
    now: Change,
}

/// What of a group is seen: where its pieces are in the buffer.
#[derive(Clone, Copy)]
struct Slice {
    group: usize,
    start: u32,
    count: u32,
}

const OPAQUE: usize = 0;
const SKY: usize = 1;
const CLEAR: usize = 2;
const EFFECTS: usize = 3;

/// Which triangles of a group are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Sides {
    Both,
    /// Only the front, of a piece as it is and of one that is mirrored.
    Front,
    Mirrored,
}

impl Sides {
    const ALL: [Self; 3] = [Self::Both, Self::Front, Self::Mirrored];

    fn cull(self) -> Option<Face> {
        match self {
            Self::Both => None,
            Self::Front => Some(Face::Front),
            Self::Mirrored => Some(Face::Back),
        }
    }
}

/// In which of the passes with color something is drawn: where the depth is already there, where it is not, and see-through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Stage {
    Solid,
    Holes,
    Clear,
}

impl Stage {
    fn of(list: usize, solid: bool) -> Self {
        match list {
            CLEAR => Self::Clear,
            OPAQUE if !solid => Self::Holes,
            _ => Self::Solid,
        }
    }
}

/// What a program of the game gives to a material.
struct Painted {
    numbers: Buffer,
    with: BindGroup,
    lives: Vec<Vec<f32>>,
    since: Option<usize>,
    step: Option<usize>,
}

/// One of the programs of the game.
struct Program {
    shader: ShaderModule,
    layout: BindGroupLayout,
    needs: Needs,
}

/// Helps whoever works on the translation; players see the plain material instead.
fn tell(error: &str) {
    if std::env::var_os("VAL_PAINTS").is_some() {
        eprintln!("a program of the map can't be used: {error}");
    }
}

impl Program {
    fn new(d: &Device, program: &str) -> Option<Self> {
        let (text, needs) = painted::shader(program).map_err(|e| tell(&e)).ok()?;
        let errors = d.push_error_scope(ErrorFilter::Validation);
        let shader = gpu::shader(d, "map program", &text);
        let mut reads = vec![Reads::Numbers, Reads::List];
        reads.extend((needs.cubes.iter()).map(|c| if *c { Reads::Cube } else { Reads::Picture }));
        reads.extend((0..needs.samplers).map(|_| Reads::Mixes));
        let layout = layout(d, "map program", &reads);
        if let Some(e) = gpu::error_of(errors) {
            tell(&e);
            return None;
        }
        Some(Self {
            shader,
            layout,
            needs,
        })
    }
}

/// Gives each material what its program reads.
fn paint(
    d: &Device,
    m: &MapFile,
    programs: &[Option<Program>],
    pictures: &[TextureView],
    view: &Buffer,
    nothing: &TextureView,
) -> Vec<Option<Painted>> {
    let mut repeats = HashMap::new();
    for k in m.painted.iter().flatten().flat_map(|p| &p.samplers) {
        (repeats.entry(k & 31)).or_insert_with(|| gpu::repeats(d, (k & 31) as usize));
    }
    let plain = gpu::repeats(d, 0);
    let no_cube = gpu::no_cube(d);
    let one = |p: &crate::maps::file::Painted| {
        let program = programs[p.program].as_ref()?;
        let mut numbers = p.numbers.clone();
        numbers.resize(numbers.len().max(4), 0.0);
        let numbers = gpu::buffer(
            d,
            "map numbers",
            bytemuck::cast_slice(&numbers),
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        );
        let mut with = vec![view.as_entire_binding(), numbers.as_entire_binding()];
        for (k, cube) in program.needs.cubes.iter().enumerate() {
            let t = (p.textures.get(k).map(|t| *t as usize))
                .filter(|t| matches!(m.textures[*t].format, 106 | 110) == *cube);
            with.push(see(match t {
                Some(t) => &pictures[t],
                None if *cube => &no_cube,
                None => nothing,
            }));
        }
        for k in 0..program.needs.samplers {
            let s = p.samplers.get(k).and_then(|k| repeats.get(&(k & 31)));
            with.push(BindingResource::Sampler(s.unwrap_or(&plain)));
        }
        let with = group(d, "map program", &program.layout, &with);
        Some(Painted {
            numbers,
            with,
            lives: p.lives.clone(),
            since: p.since,
            step: None,
        })
    };
    (m.painted.iter()).map(|p| one(p.as_ref()?)).collect()
}

struct Looks {
    depth: [RenderPipeline; 3],
    /// The same colors in each stage, without a program and with each of them.
    colors: HashMap<(Stage, Sides, Option<usize>), RenderPipeline>,
    effects: RenderPipeline,
    sky: RenderPipeline,
    shadow: RenderPipeline,
    /// Nothing there: clears part of the shadow.
    far: RenderPipeline,
}

pub struct Scene {
    /// How many pieces and draws the last image had.
    pub visible_pieces: usize,
    pub calls: usize,
    /// 1 to 9 show raw data, without the tone curve; 10 shows where effects are and 11 leaves them out.
    pub study: f32,
    /// Also draws what the walls hide, to compare.
    pub draws_hidden: bool,
    /// Cube with what shiny things reflect.
    pub reflection: Option<TextureView>,
    pub bend: Bend,
    painted: Vec<Option<Painted>>,
    /// The materials of each piece that shows a life.
    living: HashMap<usize, Vec<u32>>,
    /// What the programs see of the camera, and when they saw it last.
    view: Buffer,
    time: f32,
    /// Where the numbers of this frame are.
    at: u32,
    meshes: Vec<Mesh>,
    pieces: Vec<Piece>,
    moving: HashMap<usize, Moving>,
    boxes: Vec<TurnedBox>,
    occlusion: Occlusion,
    /// The camera of what is visible.
    seen_from: [f32; 16],
    visible: Vec<bool>,
    groups: [Vec<Group>; 4],
    slices: [Vec<Slice>; 4],
    looks: Looks,
    corners: Buffer,
    indices: Buffer,
    places: Buffer,
    seen: Buffer,
    cast: Buffer,
    frame: BindGroup,
    frame_shadow: BindGroup,
    depth_layout: BindGroupLayout,
    materials: Vec<BindGroup>,
    lights: Vec<BindGroup>,
    shadow: TextureView,
    vp_shadow: [f32; 16],
    /// The shadow of the whole map is slow to draw: once. Then only the rectangle of it where a part of the map moved, from -1 to 1.
    shadow_ready: bool,
    soiled: Option<[f32; 4]>,
    sun: Vec3,
    sun_color: Vec3,
    indirect: Vec3,
    fog: [f32; 12],
    least: Vec3,
    most: Vec3,
}

const CORNER: VertexBufferLayout = VertexBufferLayout {
    array_stride: 40,
    step_mode: VertexStepMode::Vertex,
    attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2],
};
const WHICH: VertexBufferLayout = VertexBufferLayout {
    array_stride: 4,
    step_mode: VertexStepMode::Instance,
    attributes: &vertex_attr_array![4 => Uint32],
};

fn place(k: &[f32; 16], o: Vec3) -> Vec3 {
    vec3(
        o.x * k[0] + o.y * k[4] + o.z * k[8] + k[12],
        o.x * k[1] + o.y * k[5] + o.z * k[9] + k[13],
        o.x * k[2] + o.y * k[6] + o.z * k[10] + k[14],
    )
}

impl Looks {
    fn new(
        device: &Device,
        frame: &BindGroupLayout,
        material: &BindGroupLayout,
        light: &BindGroupLayout,
        depth: &BindGroupLayout,
        programs: &[Option<Program>],
        used: &HashSet<(Stage, Sides, Option<usize>)>,
    ) -> Self {
        let text = include_str!("scene.wgsl");
        let shader = gpu::shader(device, "scene", text);
        let world: &[(TextureFormat, Option<BlendState>)] = &[(WORLD, None)];
        let holes = Look {
            name: "map",
            shader: &shader,
            vertex: "vs",
            pixel: Some("ps"),
            groups: &[frame, material, light],
            buffers: &[CORNER, WHICH],
            targets: world,
            depth: gpu::depth(true, CompareFunction::GreaterEqual),
            strip: false,
            cull: None,
            unclipped: false,
        };
        let reads = gpu::depth(false, CompareFunction::GreaterEqual);
        let solid = Look {
            depth: reads.clone(),
            ..holes.clone()
        };
        let mut cast = gpu::depth(true, CompareFunction::Less);
        if let Some(d) = &mut cast {
            d.format = TextureFormat::Depth16Unorm;
            d.bias.slope_scale = 1.5;
        }
        let make = |look: &Look| gpu::pipeline(device, look);
        let color = |&(stage, sides, program): &(Stage, Sides, Option<usize>)| {
            let mut look = if stage == Stage::Holes {
                holes.clone()
            } else {
                solid.clone()
            };
            look.cull = sides.cull();
            if stage == Stage::Clear {
                // the programs leave the color already multiplied by how much it covers
                let blend = if program.is_some() { ADDED } else { OVER };
                (look.name, look.targets) = ("map see-through", &[(WORLD, Some(OVER))]);
                if blend == ADDED {
                    look.targets = &[(WORLD, Some(ADDED))];
                }
            }
            let Some(p) = program else {
                return Some(make(&look));
            };
            let p = programs[p].as_ref()?;
            let errors = device.push_error_scope(ErrorFilter::Validation);
            let made = make(&Look {
                name: "map program",
                shader: &p.shader,
                pixel: Some("ps_painted"),
                groups: &[frame, material, light, &p.layout],
                ..look
            });
            match gpu::error_of(errors) {
                None => Some(made),
                Some(e) => {
                    tell(&e);
                    None
                }
            }
        };
        let used: Vec<_> = used.iter().copied().collect();
        // the programs are many, and each takes a moment
        let colors = (used.par_iter())
            .filter_map(|k| Some((*k, color(k)?)))
            .collect();
        Self {
            depth: Sides::ALL.map(|sides| {
                make(&Look {
                    name: "map depth",
                    vertex: "vs_depth",
                    pixel: None,
                    groups: &[frame],
                    targets: &[],
                    cull: sides.cull(),
                    ..holes.clone()
                })
            }),
            colors,
            far: make(&Look {
                name: "map shadow of nothing",
                vertex: "vs_far",
                pixel: None,
                groups: &[],
                buffers: &[],
                targets: &[],
                depth: cast.clone().map(|d| DepthStencilState {
                    depth_compare: Some(CompareFunction::Always),
                    bias: Default::default(),
                    ..d
                }),
                unclipped: true,
                ..holes.clone()
            }),
            effects: make(&Look {
                name: "map effects",
                vertex: "vs_effect",
                pixel: Some("ps_effect"),
                groups: &[frame, material, light, depth],
                targets: &[(WORLD, Some(ADDED))],
                ..solid.clone()
            }),
            sky: make(&Look {
                name: "sky",
                vertex: "vs_sky",
                pixel: Some("ps_sky"),
                groups: &[frame],
                buffers: &[],
                ..solid.clone()
            }),
            shadow: make(&Look {
                name: "map shadow",
                vertex: "vs_shadow",
                pixel: Some("ps_shadow"),
                groups: &[frame, material],
                targets: &[],
                depth: cast,
                unclipped: true,
                ..holes.clone()
            }),
        }
    }
}

impl Scene {
    /// `air`: lights the pieces without light of their own.
    pub fn new(v: &mut Renderer, m: &MapFile, air: &AirLight) -> Result<Self, String> {
        let (d, queue) = (v.device.clone(), v.queue.clone());
        // the video card takes them from several threads at once
        let pictures: Option<Vec<TextureView>> = m
            .textures
            .par_iter()
            .map(|t| gpu::picture(&d, &queue, t))
            .collect();
        let pictures = pictures.ok_or("could not create a texture of the map")?;
        let reflection = (m.reflection.len() == 8)
            .then(|| {
                let t = crate::assets::materials::Texture {
                    format: 110,
                    srgb: false,
                    w: 128,
                    h: 128,
                    mips: m
                        .reflection
                        .iter()
                        .map(|q| bytemuck::cast_slice(q).to_vec())
                        .collect(),
                };
                gpu::picture(&d, &queue, &t)
            })
            .flatten();

        let (mut corners, mut indices) = (Vec::<Vertex>::new(), Vec::<u32>::new());
        let mut meshes = Vec::new();
        let (mut layers, mut layers_at) = (Vec::<f32>::new(), Vec::new());
        for a in &m.meshes {
            layers_at.push(if a.more.is_empty() {
                NO_COLORS
            } else {
                (layers.len() / 4) as i32 - corners.len() as i32 * 3
            });
            layers.extend_from_slice(&a.more);
            let mut g = Mesh {
                corner: corners.len() as i32,
                index: indices.len() as u32,
                center: Vec3::default(),
                half: Vec3::default(),
                radius: 0.0,
                sections: a.sections.clone(),
            };
            if a.vertices.is_empty() || a.indices.is_empty() {
                g.sections.clear();
                meshes.push(g);
                continue;
            }
            let (mut lo, mut hi) = (
                vec3(f32::MAX, f32::MAX, f32::MAX),
                vec3(-f32::MAX, -f32::MAX, -f32::MAX),
            );
            for p in &a.vertices {
                lo = vec3(lo.x.min(p.p.x), lo.y.min(p.p.y), lo.z.min(p.p.z));
                hi = vec3(hi.x.max(p.p.x), hi.y.max(p.p.y), hi.z.max(p.p.z));
            }
            g.center = (lo + hi) * 0.5;
            g.half = (hi - lo) * 0.5;
            g.radius = dot(hi - lo, hi - lo).sqrt() * 0.5;
            corners.extend_from_slice(&a.vertices);
            indices.extend_from_slice(&a.indices);
            meshes.push(g);
        }

        let mut moves = vec![false; m.pieces.len()];
        let mut living = HashMap::new();
        for p in &m.parts {
            for i in p.pieces.iter().filter(|i| i.paints) {
                living.insert(i.index, m.pieces[i.index].materials.clone());
            }
            for i in p
                .pieces
                .iter()
                .map(|i| i.index)
                .chain(p.switches.iter().flat_map(|w| w.lamp))
                .chain(p.switches.iter().flat_map(|w| w.lever))
            {
                moves[i] = true;
            }
        }
        let mode = |t: u32| m.materials[t as usize].mode;
        let (mut pieces, mut numbers, mut boxes) = (Vec::new(), Vec::new(), Vec::new());
        let mut occlusion = Occlusion::default();
        let mut moving = HashMap::new();
        let mut grouped: BTreeMap<(u32, usize, usize, i32, i32, bool), Vec<u32>> = BTreeMap::new();
        for (id, p) in m.pieces.iter().enumerate() {
            let (g, k) = (&meshes[p.mesh], &p.m);
            let axis = |i: usize| vec3(k[i * 4], k[i * 4 + 1], k[i * 4 + 2]);
            let mirrored = dot(cross(axis(0), axis(1)), axis(2)) < 0.0;
            let corner = |a: Vec3| [a.x, a.y, a.z, 0.0];
            let mut n = PieceNumbers {
                m: std::array::from_fn(|i| k[i % 4 * 4 + i / 4]),
                light: p.light_decal,
                // the corners are counted from the start of the buffer of all meshes
                colors: if p.colors >= 0 {
                    p.colors - g.corner
                } else {
                    NO_COLORS
                },
                texture: p.light,
                shadow: p.shadow,
                glow: 0,
                layers: layers_at[p.mesh],
                mirrored: mirrored.into(),
                none: [0; 2],
                lo: corner(g.center - g.half),
                hi: corner(g.center + g.half),
            };
            let mut q = Piece {
                center: place(k, g.center),
                radius: 0.0,
                gone: false,
            };
            if p.light < 0 && !air.is_empty() {
                // what has no stored light takes the one of the air around it, as in the game: s0 of the shader
                let (l, i) = (air.at(q.center), m.indirect_light);
                n.light[8] = l.x / i.x.max(0.01);
                n.light[9] = l.y / i.y.max(0.01);
                n.light[10] = l.z / i.z.max(0.01);
                n.light[11] = 1.01858136f32.log2();
            }
            numbers.push(n);
            let scale = (0..3)
                .map(|l| {
                    (k[l * 4] * k[l * 4]
                        + k[l * 4 + 1] * k[l * 4 + 1]
                        + k[l * 4 + 2] * k[l * 4 + 2])
                        .sqrt()
                })
                .fold(0.0, f32::max);
            q.radius = g.radius * scale;
            let turns = p.materials.iter().any(|t| mode(*t) == 5);
            if turns {
                // the card can turn to the camera
                let r = q.center - vec3(k[12], k[13], k[14]);
                q.radius += dot(r, r).sqrt() * 2.0 + 150.0;
            }
            let h = g.half;
            let (center, r) = (q.center, q.radius);
            let shape = TurnedBox {
                center,
                half: if turns {
                    [vec3(r, 0.0, 0.0), vec3(0.0, r, 0.0), vec3(0.0, 0.0, r)]
                } else {
                    [
                        vec3(k[0] * h.x, k[1] * h.x, k[2] * h.x),
                        vec3(k[4] * h.y, k[5] * h.y, k[6] * h.y),
                        vec3(k[8] * h.z, k[9] * h.z, k[10] * h.z),
                    ]
                },
            };
            pieces.push(q);
            boxes.push(shape);
            if moves[id] {
                let now = Change::default();
                moving.insert(
                    id,
                    Moving {
                        loaded: n,
                        center,
                        shape,
                        now,
                    },
                );
            }
            // what moves or breaks hides nothing behind it
            let mut solid = Vec::new();
            let mesh = &m.meshes[p.mesh];
            for (s, section) in g.sections.iter().enumerate() {
                let Some(&t) = usize::try_from(section.material)
                    .ok()
                    .and_then(|i| p.materials.get(i))
                else {
                    continue;
                };
                if !moves[id] && mode(t) == 1 {
                    let all = section.start as usize..(section.start + section.total) as usize;
                    let both = m.materials[t as usize].options & ONE_SIDE == 0;
                    for t in mesh.indices[all].as_chunks::<3>().0 {
                        let [a, b, c] = t.map(|i| place(k, mesh.vertices[i as usize].p));
                        if both || !mirrored {
                            solid.extend([a, b, c]);
                        }
                        if both || mirrored {
                            solid.extend([a, c, b]);
                        }
                    }
                }
                if mode(t) != 0 {
                    grouped
                        .entry((t, p.mesh, s, p.light, p.shadow, mirrored))
                        .or_default()
                        .push(id as u32);
                }
            }
            occlusion.add_piece(&solid);
        }

        let frame_layout = layout(
            &d,
            "map",
            &[
                Reads::Moving(size_of::<Frame>() as u64),
                Reads::List,
                Reads::List,
                Reads::Depth,
                Reads::Mixes,
                Reads::Mixes,
                Reads::Compares,
                Reads::List,
            ],
        );
        let p = Reads::Picture;
        let material_layout = layout(&d, "map material", &[Reads::Numbers, p, p, p, p]);
        let light_layout = layout(&d, "map light", &[p, p]);
        let depth_layout = layout(&d, "map depth", &[Reads::Depth]);

        let programs: Vec<Option<Program>> = (m.programs.par_iter())
            .map(|p| Program::new(&d, p))
            .collect();
        let view = d.create_buffer(&BufferDescriptor {
            label: Some("map camera"),
            size: 4096,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let painted = paint(&d, m, &programs, &pictures, &view, &v.shared.nothing);
        let mut groups: [Vec<Group>; 4] = Default::default();
        let (mut lights, mut pairs) = (Vec::new(), HashMap::new());
        let picture = |i: i32| {
            see(usize::try_from(i)
                .ok()
                .and_then(|i| pictures.get(i))
                .unwrap_or(&v.shared.nothing))
        };
        for ((material, mesh, section, light, shadow, mirrored), pieces) in grouped {
            let light = *pairs.entry((light, shadow)).or_insert_with(|| {
                lights.push(group(
                    &d,
                    "map light",
                    &light_layout,
                    &[picture(light), picture(shadow)],
                ));
                lights.len() - 1
            });
            let list = match mode(material) {
                5 => EFFECTS,
                4 => SKY,
                3 => CLEAR,
                _ => OPAQUE,
            };
            let solid = mode(material) == 1;
            let material = material as usize;
            let one = mode(material as u32) <= 3 && m.materials[material].options & ONE_SIDE != 0;
            let sides = match (one, mirrored) {
                (false, _) => Sides::Both,
                (_, false) => Sides::Front,
                _ => Sides::Mirrored,
            };
            let paint = (m.painted.get(material).and_then(Option::as_ref))
                .map(|p| p.program)
                .filter(|p| matches!(list, OPAQUE | CLEAR) && programs[*p].is_some());
            groups[list].push(Group {
                mesh,
                section,
                material,
                light,
                solid,
                sides,
                paint,
                pieces,
            });
        }
        // fewer changes of program
        groups[OPAQUE].sort_by_key(|g| (!g.solid, g.paint, g.sides));
        let mut used = HashSet::new();
        for (list, all) in groups.iter().enumerate() {
            for g in all {
                let stage = Stage::of(list, g.solid);
                used.extend([(stage, g.sides, g.paint), (stage, g.sides, None)]);
            }
        }
        // water covers the background; translucents come on top
        groups[EFFECTS].sort_by_key(|g| m.materials[g.material].options & 15 != 6);

        let yes = |i: i32| f32::from(u8::from(i >= 0));
        let materials = m
            .materials
            .iter()
            .map(|a| {
                let n = MaterialNumbers {
                    tint: [a.tint[0], a.tint[1], a.tint[2], a.power],
                    tint2: [
                        a.tint2[0],
                        a.tint2[1],
                        a.tint2[2],
                        if a.mode == 3 && a.options & 2 == 0 {
                            a.x[0]
                        } else {
                            1.0
                        },
                    ],
                    ao: [a.ao[0], a.ao[1], a.ao[2], a.glow],
                    uses: [
                        yes(a.color),
                        yes(a.normal),
                        yes(a.mra),
                        match a.mode {
                            2 => 1.0,
                            3 => 2.0,
                            4 => 3.0,
                            _ => 0.0,
                        },
                    ],
                    uses2: [yes(a.color2), yes(a.normal2), yes(a.mra2), 0.0],
                    options: [a.options, 0, 0, 0],
                    x: a.x,
                };
                let b = gpu::buffer(
                    &d,
                    "material",
                    bytemuck::bytes_of(&n),
                    BufferUsages::UNIFORM,
                );
                let with = [
                    b.as_entire_binding(),
                    picture(a.color),
                    picture(a.normal),
                    picture(a.mra),
                    picture(a.color2),
                ];
                group(&d, "map material", &material_layout, &with)
            })
            .collect();

        if numbers.is_empty() {
            numbers.push(Zeroable::zeroed());
        }
        let list = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let places = gpu::buffer(&d, "pieces", bytemuck::cast_slice(&numbers), list);
        let white = [u32::MAX];
        let colors = gpu::buffer(
            &d,
            "colors",
            bytemuck::cast_slice(if m.colors.is_empty() {
                &white
            } else {
                &m.colors
            }),
            BufferUsages::STORAGE,
        );
        if layers.is_empty() {
            layers.resize(4, 0.0);
        }
        let layers = gpu::buffer(
            &d,
            "layers",
            bytemuck::cast_slice(&layers),
            BufferUsages::STORAGE,
        );
        let which = |name, lists: &[Vec<Group>]| {
            let n: usize = lists.iter().flatten().map(|g| g.pieces.len()).sum();
            d.create_buffer(&BufferDescriptor {
                label: Some(name),
                size: n.max(1) as u64 * 4,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let shadow_map = |size| {
            gpu::target(&d, "shadow", TextureFormat::Depth16Unorm, size, size)
                .create_view(&Default::default())
        };
        let compares = d.create_sampler(&SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            compare: Some(CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow = shadow_map(SHADOW);
        let frame = |shadow: &TextureView| {
            let b = BindingResource::Buffer(BufferBinding {
                buffer: v.frame_numbers(),
                offset: 0,
                size: NonZeroU64::new(size_of::<Frame>() as u64),
            });
            let with = [
                b,
                places.as_entire_binding(),
                colors.as_entire_binding(),
                see(shadow),
                BindingResource::Sampler(&v.shared.game),
                BindingResource::Sampler(&v.shared.edge),
                BindingResource::Sampler(&compares),
                layers.as_entire_binding(),
            ];
            group(&d, "map", &frame_layout, &with)
        };
        if corners.is_empty() {
            corners.push(Vertex::default());
            indices.push(0);
        }

        // The shadow covers the playable area; the distant scenery does not need it.
        let (mut least, mut most) = (
            vec3(f32::MAX, f32::MAX, f32::MAX),
            vec3(-f32::MAX, -f32::MAX, -f32::MAX),
        );
        for i in &m.spawn_points {
            least = vec3(least.x.min(i.pos.x), least.y.min(i.pos.y), 0.0);
            most = vec3(most.x.max(i.pos.x), most.y.max(i.pos.y), 0.0);
        }
        Ok(Self {
            bend: Bend {
                piece: -1,
                ..Default::default()
            },
            painted,
            living,
            view,
            time: 0.0,
            at: 0,
            visible_pieces: 0,
            calls: 0,
            study: 0.0,
            draws_hidden: false,
            reflection,
            looks: Looks::new(
                &d,
                &frame_layout,
                &material_layout,
                &light_layout,
                &depth_layout,
                &programs,
                &used,
            ),
            corners: gpu::buffer(
                &d,
                "map corners",
                bytemuck::cast_slice(&corners),
                BufferUsages::VERTEX,
            ),
            indices: gpu::buffer(
                &d,
                "map indices",
                bytemuck::cast_slice(&indices),
                BufferUsages::INDEX,
            ),
            frame_shadow: frame(&shadow_map(1)),
            frame: frame(&shadow),
            seen: which("seen", &groups),
            cast: which("cast", &groups[..1]),
            places,
            meshes,
            pieces,
            moving,
            boxes,
            occlusion,
            seen_from: [0.0; 16],
            visible: Vec::new(),
            groups,
            slices: Default::default(),
            depth_layout,
            materials,
            lights,
            shadow,
            vp_shadow: [0.0; 16],
            shadow_ready: false,
            soiled: None,
            sun: m.sun,
            sun_color: m.sun_color,
            indirect: m.indirect_light,
            fog: m.fog,
            least,
            most,
        })
    }

    pub fn change_piece(&mut self, v: &Renderer, piece: usize, now: Change) {
        let Some(m) = self.moving.get_mut(&piece) else {
            return;
        };
        let before = m.now;
        let stays = before.by == now.by && before.turn == now.turn && before.gone == now.gone;
        if stays && before.glows == now.glows && before.glow == now.glow {
            return;
        }
        m.now = now;
        let mut g = m.loaded;
        if now.glows {
            let bits = |x: f32| (clamp(x / 10.0, 0.0, 1.0) * 1023.0 + 0.5) as i32;
            g.glow = 1 << 30 | bits(now.glow.x) << 20 | bits(now.glow.y) << 10 | bits(now.glow.z);
        }
        let (c, s) = (now.turn.cos(), now.turn.sin());
        let turned =
            |p: Vec3| p * c + cross(now.axis, p) * s + now.axis * (dot(now.axis, p) * (1.0 - c));
        let placed = |p: Vec3| {
            (if now.turn != 0.0 {
                turned(p - now.pivot) + now.pivot
            } else {
                p
            }) + now.by
        };
        for k in 0..4 {
            let column = vec3(g.m[k], g.m[4 + k], g.m[8 + k]);
            let q = if k == 3 {
                placed(column)
            } else if now.turn != 0.0 {
                turned(column)
            } else {
                column
            };
            g.m[k] = q.x;
            g.m[4 + k] = q.y;
            g.m[8 + k] = q.z;
        }
        let at = (piece * size_of::<PieceNumbers>()) as u64;
        v.queue
            .write_buffer(&self.places, at, bytemuck::bytes_of(&g));
        if stays {
            return;
        }
        let before = self.boxes[piece];
        self.pieces[piece].center = placed(m.center);
        self.pieces[piece].gone = now.gone;
        let mut shape = m.shape;
        shape.center = placed(shape.center);
        if now.turn != 0.0 {
            shape.half = shape.half.map(turned);
        }
        self.boxes[piece] = shape;
        self.visible.clear();
        self.soil(&before);
        self.soil(&shape);
    }

    /// The shadow there is no longer right.
    fn soil(&mut self, b: &TurnedBox) {
        if !self.shadow_ready {
            return; // all of it is still to be drawn
        }
        const AROUND: f32 = 4.0 / SHADOW as f32; // two points
        let s = self.soiled.get_or_insert([1.0, 1.0, -1.0, -1.0]);
        for k in 0..2 {
            let m = &self.vp_shadow[k * 4..];
            let way = vec3(m[0], m[1], m[2]);
            let at = dot(way, b.center) + m[3];
            let half = b.half.iter().map(|h| dot(way, *h).abs()).sum::<f32>() + AROUND;
            s[k] = s[k].min(at - half).max(-1.0);
            s[k + 2] = s[k + 2].max(at + half).min(1.0);
        }
    }

    /// From 0 to 1, of the part it belongs to.
    pub fn paint_life(&mut self, v: &Renderer, piece: usize, life: f32) {
        for k in self.living.get(&piece).into_iter().flatten() {
            let Some(p) = &mut self.painted[*k as usize] else {
                continue;
            };
            let Some(last) = p.lives.len().checked_sub(1) else {
                continue;
            };
            let step = if life <= 0.0 {
                0
            } else {
                ((life * last as f32 + 0.5) as usize).clamp(1, last.max(1))
            };
            if p.step == Some(step) || step > last {
                continue;
            }
            p.step = Some(step);
            let mut now = p.lives[step].clone();
            if let (0, Some(since)) = (step, p.since) {
                now[since] = self.time;
            }
            v.queue
                .write_buffer(&p.numbers, 0, bytemuck::cast_slice(&now));
        }
    }

    /// From the camera of the last image, nothing of it shows.
    pub fn hides(&self, b: &TurnedBox) -> bool {
        !self.draws_hidden && self.occlusion.hides(b)
    }

    /// Which pieces the camera sees, and with them what each group draws. Nothing is done while the camera stands still.
    fn find_visible(&mut self, v: &Renderer, vp: &[f32; 16], cam: &Camera) {
        if self.visible.len() == self.pieces.len() && self.seen_from == *vp {
            return;
        }
        self.seen_from = *vp;
        let mut planes = [[0.0f32; 4]; 5];
        for (k, p) in planes.iter_mut().enumerate() {
            for i in 0..4 {
                let side = match k {
                    0 => vp[i],
                    1 => -vp[i],
                    2 => vp[4 + i],
                    3 => -vp[4 + i],
                    _ => 0.0,
                };
                p[i] = vp[12 + i] + side;
            }
            let n = 1.0 / (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            *p = p.map(|x| x * n);
        }
        self.visible.clear();
        self.visible.extend(self.pieces.iter().map(|p| {
            let c = p.center;
            !p.gone
                && planes
                    .iter()
                    .all(|q| q[0] * c.x + q[1] * c.y + q[2] * c.z + q[3] >= -p.radius)
        }));
        if !self.draws_hidden {
            self.occlusion
                .hide(vp, cam.eye, v.size().0, &self.boxes, &mut self.visible);
        }
        let mut which = Vec::with_capacity(self.pieces.len() * 2);
        for (groups, slices) in self.groups.iter().zip(&mut self.slices) {
            gather(groups, slices, &mut which, |i| self.visible[i as usize]);
        }
        v.queue
            .write_buffer(&self.seen, 0, bytemuck::cast_slice(&which));
    }

    fn make_shadow(&mut self, v: &mut Renderer) {
        let f = self.sun * -1.0;
        let mut r = cross(vec3(0.0, 0.0, 1.0), f);
        r = r * (1.0 / dot(r, r).max(1e-6).sqrt());
        let u = cross(f, r);
        let c = (self.least + self.most) * 0.5;
        let size = self.most - self.least;
        let half = size.x.max(size.y).max(4000.0) * 0.5 + 3500.0;
        let far = 2.0 * 20000.0;
        #[rustfmt::skip]
        let m = [
            r.x / half, r.y / half, r.z / half, -dot(r, c) / half,
            u.x / half, u.y / half, u.z / half, -dot(u, c) / half,
            f.x / far, f.y / far, f.z / far, 0.5 - dot(f, c) / far,
            0.0, 0.0, 0.0, 1.0,
        ];
        self.vp_shadow = m;
        let at = v.put(&Frame {
            vp_shadow: m,
            ..Default::default()
        });
        // only what may throw a shadow on the part that is drawn again
        let soil = self.soiled.take().filter(|_| self.shadow_ready);
        self.shadow_ready = true;
        let all = [-1.0, -1.0, 1.0, 1.0];
        let s = soil.unwrap_or(all);
        if s[0] >= s[2] || s[1] >= s[3] {
            return;
        }
        let size = dot(r, r).sqrt() / half;
        let shades = |p: &Piece| {
            let x = dot(r, p.center) / half + m[3];
            let y = dot(u, p.center) / half + m[7];
            let r = p.radius * size;
            x + r >= s[0] && x - r <= s[2] && y + r >= s[1] && y - r <= s[3]
        };
        let (mut which, mut slices) = (Vec::new(), Vec::new());
        let groups = &self.groups[OPAQUE];
        gather(groups, &mut slices, &mut which, |i| {
            let p = &self.pieces[i as usize];
            !p.gone && (soil.is_none() || shades(p))
        });
        v.queue
            .write_buffer(&self.cast, 0, bytemuck::cast_slice(&which));
        let mut pass = v.encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("map shadow"),
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.shadow,
                depth_ops: Some(Operations {
                    load: if soil.is_some() {
                        LoadOp::Load
                    } else {
                        LoadOp::Clear(1.0)
                    },
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if soil.is_some() {
            let point = |v: f32| (clamp((v + 1.0) * 0.5, 0.0, 1.0) * SHADOW as f32) as u32;
            let (x0, y0) = (point(s[0]), SHADOW - point(s[3]));
            let (x1, y1) = (point(s[2]), SHADOW - point(s[1]));
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.set_pipeline(&self.looks.far);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&self.looks.shadow);
        pass.set_bind_group(0, &self.frame_shadow, &[at]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.cast.slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
        let mut material = usize::MAX;
        for s in &slices {
            let g = &groups[s.group];
            if g.material != material {
                material = g.material;
                pass.set_bind_group(1, &self.materials[material], &[]);
            }
            self.draw_slice(&mut pass, g, s);
        }
    }

    fn draw_slice(&self, pass: &mut RenderPass, g: &Group, s: &Slice) {
        let mesh = &self.meshes[g.mesh];
        let section = &mesh.sections[g.section];
        let start = mesh.index + section.start as u32;
        pass.draw_indexed(
            start..start + section.total as u32,
            mesh.corner,
            s.start..s.start + s.count,
        );
    }

    fn draw_color(&self, pass: &mut RenderPass, list: usize) -> (usize, usize) {
        let (mut material, mut light, mut look, mut total) = (usize::MAX, usize::MAX, None, 0);
        for s in &self.slices[list] {
            let g = &self.groups[list][s.group];
            let paint = g.paint.filter(|_| self.study == 0.0);
            let now = (Stage::of(list, g.solid), g.sides, paint);
            if list != EFFECTS && look != Some(now) {
                look = Some(now);
                let (stage, sides, _) = now;
                let plain = (stage, sides, None);
                let colors = &self.looks.colors;
                let Some(p) = colors.get(&now).or_else(|| colors.get(&plain)) else {
                    continue;
                };
                pass.set_pipeline(p);
            }
            if g.material != material {
                material = g.material;
                pass.set_bind_group(1, &self.materials[material], &[]);
                if let (Some(_), Some(p)) = (paint, &self.painted[material]) {
                    pass.set_bind_group(3, &p.with, &[]);
                }
            }
            if g.light != light {
                light = g.light;
                pass.set_bind_group(2, &self.lights[light], &[]);
            }
            self.draw_slice(pass, g, s);
            total += s.count as usize;
        }
        (self.slices[list].len(), total)
    }

    /// `time`: seconds since the start, for what moves by itself.
    pub fn draw(&mut self, v: &mut Renderer, cam: &Camera, light: &Light, time: f32) {
        (self.visible_pieces, self.calls) = (0, 0);
        if !self.shadow_ready || self.soiled.is_some() {
            self.make_shadow(v);
        }
        v.targets();
        let of = |a: Vec3, w: f32| [a.x, a.y, a.z, w];
        let q = Frame {
            vp: camera_matrix(cam, v.aspect()),
            vp_shadow: self.vp_shadow,
            eye: of(cam.eye, light.open),
            sun: of(self.sun, 0.0),
            sun_color: of(self.sun_color, 0.0),
            light: [light.sun, light.ambient, light.exposure, self.study],
            indirect: of(self.indirect, time),
            fog: self.fog,
            bend: of(self.bend.by, self.bend.piece as f32),
            bend_up: of(self.bend.up, 0.0),
        };
        self.at = v.put(&q);
        if self.painted.iter().any(Option::is_some) {
            let (width, height) = v.size();
            let mut lines = Paints::camera(&PaintFrame {
                cam: *cam,
                aspect: v.aspect(),
                width,
                height,
                time,
                dt: time - self.time,
                ..Default::default()
            });
            // what this map multiplies the light it stored by
            lines[174][..3].copy_from_slice(&of(self.indirect, 0.0)[..3]);
            v.queue
                .write_buffer(&self.view, 0, bytemuck::cast_slice(&lines));
        }
        self.time = time;
        self.find_visible(v, &q.vp, cam);
        v.draw_on(Target::Depth);
        let pass = v.pass();
        self.common(pass);
        // only the solid part of the scene, so that what ends up covered costs no light
        let mut sides = None;
        for s in &self.slices[OPAQUE] {
            let g = &self.groups[OPAQUE][s.group];
            if g.solid {
                if sides != Some(g.sides) {
                    sides = Some(g.sides);
                    pass.set_pipeline(&self.looks.depth[g.sides as usize]);
                }
                self.draw_slice(pass, g, s);
            }
        }
        v.draw_on(Target::World);
        let pass = v.pass();
        self.common(pass);
        let solid = self.draw_color(pass, OPAQUE);
        pass.set_pipeline(&self.looks.sky);
        pass.draw(0..3, 0..1);
        let sky = self.draw_color(pass, SKY);
        self.count(solid);
        self.count(sky);
    }

    fn count(&mut self, (calls, pieces): (usize, usize)) {
        self.calls += calls;
        self.visible_pieces += pieces;
    }

    /// What all of an image shares; others draw in between.
    fn common(&self, pass: &mut RenderPass) {
        pass.set_bind_group(0, &self.frame, &[self.at]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.seen.slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
    }

    /// The glass, the water and the light in the air, with the camera and the light of the last `draw`: after the solid things of the
    /// match, so that they cover whoever is behind them.
    pub fn draw_translucent(&mut self, v: &mut Renderer) {
        v.draw_on(Target::World);
        if !self.slices[CLEAR].is_empty() {
            let pass = v.pass();
            self.common(pass);
            let clear = self.draw_color(pass, CLEAR);
            self.count(clear);
        }
        // study: without effects, to measure their cost
        if self.slices[EFFECTS].is_empty() || self.study == 11.0 {
            return;
        }
        let depth = [see(v.depth())];
        let reads = group(&v.device, "map depth", &self.depth_layout, &depth);
        v.draw_on(Target::WorldReads);
        let pass = v.pass();
        self.common(pass);
        pass.set_bind_group(3, &reads, &[]);
        pass.set_pipeline(&self.looks.effects);
        let effects = self.draw_color(pass, EFFECTS);
        self.count(effects);
        v.draw_on(Target::World);
    }
}

/// Puts the pieces that count into one list, group after group.
fn gather(
    groups: &[Group],
    slices: &mut Vec<Slice>,
    which: &mut Vec<u32>,
    counts: impl Fn(u32) -> bool,
) {
    slices.clear();
    for (group, g) in groups.iter().enumerate() {
        let start = which.len() as u32;
        which.extend(g.pieces.iter().copied().filter(|i| counts(*i)));
        let count = which.len() as u32 - start;
        if count > 0 {
            slices.push(Slice {
                group,
                start,
                count,
            });
        }
    }
}

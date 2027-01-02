//! Draws land: sharp from nearby, simpler further away, and only where somebody looks.
//!
//! The land is cut into squares, each made of four smaller ones. Every square has the same number of triangles, so the largest show all of the
//! land and the smallest every bump. For each picture the largest squares are picked that look no different. Their shapes are made when they are
//! needed, a few in each frame, and the oldest make room. What the ground is made of comes from two pictures of the whole land.

use crate::land::{LAYERS, Land, TILE};
use crate::render::{
    DEPTH, HDR, PipelineInfo, Volume, buffer_entry, pipeline, sampler_entry, shader,
};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

const ROW: usize = TILE + 1;
/// Corners of one square: the grid, and a row along each side that hangs down to hide gaps.
const CORNERS: usize = ROW * ROW + 4 * ROW;
/// Shapes made in one frame, so that no frame takes long.
const AT_ONCE: usize = 24;
/// Probes for bounced light only have a few dots for each picture, so they get by with every fourth corner.
const ROUGH: usize = 4;
/// How far the edge of the land runs on, as in `ground.wgsl`.
const FAR: f32 = 6000.0;
const FIRST_SLOTS: usize = 192;
/// Levels of the two pictures. Each tile makes its own, down to one dot.
const LEVELS: u32 = TILE.ilog2() + 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Corner {
    height: f32,
    at: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Data {
    place: [f32; 4],
    bare: [f32; 4],
    kinds: [[f32; 4]; LAYERS],
    colors: [[f32; 4]; LAYERS],
}

/// A square: how often its side was doubled, and which one of that size it is.
type Key = (u8, u16, u16);

#[derive(Clone, Copy, Default)]
struct Square {
    low: f32,
    high: f32,
    /// How far it is off, in metres, from the land as it is.
    off: f32,
}

struct Slot {
    key: Option<Key>,
    used: u64,
}

pub struct Ground {
    land: Land,
    /// For each size, from the smallest.
    squares: Vec<Vec<Square>>,
    homes: HashMap<Key, u32>,
    slots: Vec<Slot>,
    frame: u64,
    corners: wgpu::Buffer,
    tiles: wgpu::Buffer,
    /// All triangles of a square, then the few that probes see.
    order: wgpu::Buffer,
    count: u32,
    rough: u32,
    data: wgpu::Buffer,
    paint: wgpu::Texture,
    slope: wgpu::Texture,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    module: wgpu::ShaderModule,
    light: wgpu::PipelineLayout,
    shadow: wgpu::RenderPipeline,
    first: wgpu::RenderPipeline,
    motion: wgpu::RenderPipeline,
    map: wgpu::RenderPipeline,
    capture: Option<wgpu::RenderPipeline>,
    /// For each way of drawing the scene, the depth alone and the light.
    scenes: Vec<(u64, [wgpu::RenderPipeline; 2])>,
    /// Something wasn't ready in time, so simpler squares were drawn in its place.
    pub late: bool,
}

/// The scene's shader with the code of the land in place of that of materials.
pub fn source() -> String {
    let scene = include_str!("shaders/scene.wgsl");
    let own = include_str!("shaders/ground.wgsl");
    let (before, rest) = scene.split_once("//@surface:").unwrap_or((scene, ""));
    let after = rest.split_once("//@surface end").map_or("", |r| r.1);
    let (own, surface) = own.split_once("/*SURFACE").unwrap_or((own, ""));
    let surface = surface.split_once("SURFACE*/").map_or("", |s| s.0);
    // Probes reach only so far over wide land. Beyond them the sky has to do.
    let before = before.replace(
        "if (ok < 0.01) { return vec3(0.0); }",
        "if (ok < 0.01) { return open_light(n); }",
    );
    [
        include_str!("shaders/common.wgsl"),
        &before,
        surface,
        after,
        include_str!("shaders/no_rays.wgsl"),
        own,
    ]
    .concat()
}

const BUFFERS: [Option<wgpu::VertexBufferLayout>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Corner>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32, 1 => Uint32],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: 16,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![2 => Float32x4],
    }),
];

/// The triangles of a square, or a simpler shape of it that uses only every few corners.
fn triangles(gap: usize) -> Vec<u16> {
    let mut all = vec![];
    for z in (0..TILE).step_by(gap) {
        for x in (0..TILE).step_by(gap) {
            let i = (z * ROW + x) as u16;
            let down = (ROW * gap) as u16;
            let (b, c, d) = (i + gap as u16, i + down, i + down + gap as u16);
            all.extend([i, c, b, b, c, d]);
        }
    }
    for side in 0..4 {
        for k in (0..TILE).step_by(gap) {
            let (a, b) = (edge(side, k) as u16, edge(side, k + gap) as u16);
            let (c, d) = (
                (ROW * ROW + side * ROW + k) as u16,
                (ROW * ROW + side * ROW + k + gap) as u16,
            );
            // Seen from both sides, because either neighbour can be the simpler one.
            all.extend([a, b, c, b, d, c, a, c, b, b, c, d]);
        }
    }
    all
}
fn edge(side: usize, k: usize) -> usize {
    match side {
        0 => k,
        1 => TILE * ROW + k,
        2 => k * ROW,
        _ => k * ROW + TILE,
    }
}

fn picture(
    device: &wgpu::Device,
    n: u32,
    label: &str,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn slot_buffers(device: &wgpu::Device, count: usize) -> [wgpu::Buffer; 2] {
    [
        ("land", CORNERS * size_of::<Corner>()),
        ("land squares", 16),
    ]
    .map(|(label, size)| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (size * count) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    })
}

impl Ground {
    /// `layouts` are those of the frame, the light and the screen.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: [&wgpu::BindGroupLayout; 3],
        land: &Land,
    ) -> Self {
        use wgpu::ShaderStages as S;
        let flat = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: S::FRAGMENT,
            count: None,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("land"),
            entries: &[
                buffer_entry(5, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                flat(6),
                flat(7),
                sampler_entry(8, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = shader(device, "land", &source());
        let all = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("land"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let light = all(&[
            Some(layouts[0]),
            Some(layouts[1]),
            Some(layouts[2]),
            Some(&layout),
        ]);
        let plain = all(&[Some(layouts[0]), None, None, Some(&layout)]);
        let make =
            |label, vs, fs, targets: &[Option<wgpu::ColorTargetState>], compare, bias, cull| {
                pipeline(
                    device,
                    PipelineInfo {
                        label,
                        layout: &plain,
                        module: &module,
                        vs,
                        fs,
                        buffers: &BUFFERS,
                        targets,
                        samples: 1,
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        depth: Some(wgpu::DepthStencilState {
                            format: DEPTH,
                            depth_write_enabled: Some(true),
                            depth_compare: Some(compare),
                            stencil: Default::default(),
                            bias,
                        }),
                        cull,
                        front: wgpu::FrontFace::Ccw,
                        constants: &[],
                    },
                )
            };
        use wgpu::CompareFunction::{GreaterEqual, Less, LessEqual};
        let back = Some(wgpu::Face::Back);
        let (normals, motion) = (
            Some(crate::render::NORMALS.into()),
            Some(crate::render::MOTION.into()),
        );
        let mut order = triangles(1);
        let count = order.len() as u32;
        order.extend(triangles(ROUGH));
        let data = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("land"),
            size: size_of::<Data>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (paint, slope) = Self::pictures(device, land);
        let group = Self::group(device, &layout, &data, &paint, &slope);
        let [corners, tiles] = slot_buffers(device, FIRST_SLOTS);
        let mut g = Self {
            land: land.clone(),
            squares: vec![],
            homes: HashMap::new(),
            slots: (0..FIRST_SLOTS)
                .map(|_| Slot { key: None, used: 0 })
                .collect(),
            frame: 1,
            corners,
            tiles,
            count,
            rough: order.len() as u32 - count,
            order: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("land"),
                contents: bytemuck::cast_slice(&order),
                usage: wgpu::BufferUsages::INDEX,
            }),
            data,
            paint,
            slope,
            shadow: make(
                "land shadow",
                "vs_land_depth",
                None,
                &[],
                LessEqual,
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
                back,
            ),
            first: make(
                "land first pass",
                "vs_land_pre",
                Some("fs_land_pre"),
                std::slice::from_ref(&normals),
                GreaterEqual,
                Default::default(),
                back,
            ),
            motion: make(
                "land first pass with motion",
                "vs_land_pre",
                Some("fs_land_move"),
                &[normals.clone(), motion],
                GreaterEqual,
                Default::default(),
                back,
            ),
            map: make(
                "land from above",
                "vs_land_pre",
                Some("fs_land_map"),
                &[Some(wgpu::TextureFormat::Rgba8UnormSrgb.into())],
                Less,
                Default::default(),
                None,
            ),
            capture: None,
            layout,
            group,
            module,
            light,
            scenes: vec![],
            late: false,
        };
        g.start(queue);
        g
    }

    fn pictures(device: &wgpu::Device, l: &Land) -> (wgpu::Texture, wgpu::Texture) {
        (
            picture(
                device,
                l.cells,
                "land paint",
                wgpu::TextureFormat::Rgba8Unorm,
            ),
            picture(
                device,
                l.cells,
                "land direction",
                wgpu::TextureFormat::Rgba8Snorm,
            ),
        )
    }
    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        data: &wgpu::Buffer,
        paint: &wgpu::Texture,
        slope: &wgpu::Texture,
    ) -> wgpu::BindGroup {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let (a, b) = (
            paint.create_view(&Default::default()),
            slope.create_view(&Default::default()),
        );
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("land"),
            layout,
            entries: &[
                entry(5, data.as_entire_binding()),
                entry(6, wgpu::BindingResource::TextureView(&a)),
                entry(7, wgpu::BindingResource::TextureView(&b)),
                entry(8, wgpu::BindingResource::Sampler(&sampler)),
            ],
        })
    }

    /// Everything from the beginning.
    fn start(&mut self, queue: &wgpu::Queue) {
        self.homes.clear();
        for s in &mut self.slots {
            s.key = None;
        }
        let mut across = self.land.across();
        self.squares = vec![vec![Square::default(); across * across]];
        while across > 1 {
            across = across.div_ceil(2);
            self.squares.push(vec![Square::default(); across * across]);
        }
        let all: Vec<usize> = (0..self.squares[0].len()).collect();
        self.renew(queue, &all);
        self.write(queue);
    }

    fn write(&self, queue: &wgpu::Queue) {
        let l = &self.land;
        let [from, to] = if l.steep >= 90.0 {
            [-2.0, -3.0]
        } else {
            l.bare_from()
        };
        let corner = l.corner();
        let mut d = Data {
            place: [corner.x, corner.y, l.size(), l.cells as f32],
            bare: [from, to, 0.0, 0.0],
            kinds: [[0.0; 4]; LAYERS],
            colors: [[0.0; 4]; LAYERS],
        };
        for (i, layer) in l.layers.iter().enumerate().take(LAYERS) {
            d.kinds[i] = [
                layer.material as u32 as f32,
                layer.tint.is_some() as u32 as f32,
                0.0,
                0.0,
            ];
            d.colors[i] = layer
                .tint
                .map_or(Vec3::ONE, |t| t.linear())
                .extend(1.0)
                .to_array();
        }
        queue.write_buffer(&self.data, 0, bytemuck::bytes_of(&d));
    }

    /// Take over a changed land. Returns whether anything is different.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, land: &Land) -> bool {
        let same = land.same_ground(&self.land);
        if same && land.layers == self.land.layers && land.steep == self.land.steep {
            return false;
        }
        let old = std::mem::replace(&mut self.land, land.clone());
        if (old.cells, old.step) != (land.cells, land.step) {
            if old.cells != land.cells {
                (self.paint, self.slope) = Self::pictures(device, land);
                self.group =
                    Self::group(device, &self.layout, &self.data, &self.paint, &self.slope);
            }
            self.start(queue);
            return true;
        }
        let n = land.across();
        // The edges of a tile belong to its neighbours too.
        let mut due: Vec<usize> = land
            .changed(&old)
            .flat_map(|i| {
                let (x, z) = ((i % n) as i32, (i / n) as i32);
                (-1..=1).flat_map(move |a| (-1..=1).map(move |b| (x + a, z + b)))
            })
            .filter(|(x, z)| (0..n as i32).contains(x) && (0..n as i32).contains(z))
            .map(|(x, z)| z as usize * n + x as usize)
            .collect();
        due.sort_unstable();
        due.dedup();
        self.renew(queue, &due);
        self.write(queue);
        true
    }

    /// These tiles have another shape: measure them again, paint their part of the pictures, and forget what was made of them.
    fn renew(&mut self, queue: &wgpu::Queue, due: &[usize]) {
        let n = self.land.across();
        let land = &self.land;
        let cores = std::thread::available_parallelism()
            .map_or(4, |c| c.get())
            .min(12);
        // All levels of both pictures, one after the other.
        type Made = (usize, Square, Vec<[u8; 4]>, Vec<[i8; 4]>);
        let made: Vec<Made> = std::thread::scope(|t| {
            let parts: Vec<_> = due
                .chunks(due.len().div_ceil(cores).max(1))
                .map(|part| {
                    t.spawn(move || part.iter().map(|i| tile(land, *i)).collect::<Vec<_>>())
                })
                .collect();
            parts
                .into_iter()
                .flat_map(|p| p.join().unwrap_or_default())
                .collect()
        });
        for (i, square, paint, slope) in made {
            self.squares[0][i] = square;
            let (mut from, mut size) = (0, TILE);
            for level in 0..LEVELS {
                let count = size * size;
                let origin = wgpu::Origin3d {
                    x: (i % n * size) as u32,
                    y: (i / n * size) as u32,
                    z: 0,
                };
                for (to, bytes) in [
                    (
                        &self.paint,
                        bytemuck::cast_slice::<_, u8>(&paint[from..from + count]),
                    ),
                    (
                        &self.slope,
                        bytemuck::cast_slice(&slope[from..from + count]),
                    ),
                ] {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: to,
                            mip_level: level,
                            origin,
                            aspect: wgpu::TextureAspect::All,
                        },
                        bytes,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(size as u32 * 4),
                            rows_per_image: None,
                        },
                        wgpu::Extent3d {
                            width: size as u32,
                            height: size as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                (from, size) = (from + count, size / 2);
            }
        }
        // The larger squares above them.
        let mut keys: Vec<(u16, u16)> = due
            .iter()
            .map(|i| ((i % n) as u16, (i / n) as u16))
            .collect();
        for level in 0..self.squares.len() {
            if level > 0 {
                keys = keys.iter().map(|(x, z)| (x / 2, z / 2)).collect();
                keys.sort_unstable();
                keys.dedup();
                let below = n.div_ceil(1 << (level - 1));
                for &(x, z) in &keys {
                    let mut s = Square {
                        low: f32::MAX,
                        high: f32::MIN,
                        off: 0.0,
                    };
                    for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (a, b) = (x as usize * 2 + a, z as usize * 2 + b);
                        if a < below && b < below {
                            let c = self.squares[level - 1][b * below + a];
                            (s.low, s.high, s.off) =
                                (s.low.min(c.low), s.high.max(c.high), s.off.max(c.off));
                        }
                    }
                    s.off += lost(&self.land, level, x as usize, z as usize);
                    let across = n.div_ceil(1 << level);
                    self.squares[level][z as usize * across + x as usize] = s;
                }
            }
            for &(x, z) in &keys {
                if let Some(slot) = self.homes.remove(&(level as u8, x, z)) {
                    self.slots[slot as usize].key = None;
                }
            }
        }
    }

    /// The box around all of it, in steps, so that small changes of the land don't make everything else start anew.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let top = self
            .squares
            .last()
            .and_then(|l| l.first())
            .copied()
            .unwrap_or_default();
        let half = self.land.size() * 0.5;
        (
            Vec3::new(-half, (top.low / 32.0).floor() * 32.0, -half),
            Vec3::new(half, (top.high / 32.0).ceil() * 32.0 + 1.0, half),
        )
    }
    pub fn height(&self, at: Vec2) -> f32 {
        self.land.height(at)
    }

    /// The middle and half the size of a square.
    fn place(&self, (level, x, z): Key) -> (Vec3, Vec3, Square) {
        let across = self.land.across().div_ceil(1 << level);
        let s = self.squares[level as usize][z as usize * across + x as usize];
        let wide = self.land.tile_size() * (1u32 << level) as f32;
        let low = self.land.corner() + Vec2::new(x as f32, z as f32) * wide;
        let high = (low + wide).min(Vec2::splat(self.land.size() * 0.5));
        let (a, b) = (
            Vec3::new(low.x, s.low, low.y),
            Vec3::new(high.x, s.high, high.y),
        );
        ((a + b) * 0.5, (b - a) * 0.5 + Vec3::splat(0.05), s)
    }
    /// Whether a view sees a square, with what runs on from it to the horizon.
    fn sees(&self, v: &Volume, (level, x, z): Key) -> bool {
        let (middle, half, _) = self.place((level, x, z));
        if v.sees_box(middle, half) {
            return true;
        }
        let end = (self.land.across().div_ceil(1 << level) - 1) as u16;
        let out = Vec2::new(
            (x == end) as i32 as f32 - (x == 0) as i32 as f32,
            (z == end) as i32 as f32 - (z == 0) as i32 as f32,
        );
        let both = Vec2::new(
            (x == end || x == 0) as i32 as f32,
            (z == end || z == 0) as i32 as f32,
        );
        if both == Vec2::ZERO || self.squares.len() as u8 - 1 == level {
            return both != Vec2::ZERO;
        }
        let top = self.squares.last().map_or(0.0, |s| s[0].low);
        let (low, high) = ((middle.y - half.y).min(top), middle.y + half.y);
        let m = Vec3::new(
            middle.x + out.x * FAR * 0.5,
            (low + high) * 0.5,
            middle.z + out.y * FAR * 0.5,
        );
        v.sees_box(
            m,
            Vec3::new(
                half.x + both.x * FAR * 0.5,
                (high - low) * 0.5 + 0.05,
                half.z + both.y * FAR * 0.5,
            ),
        )
    }
    fn parts(&self, (level, x, z): Key) -> impl Iterator<Item = Key> + use<> {
        let across = self.land.across().div_ceil(1 << (level - 1)) as u16;
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .map(|(a, b)| (level - 1, x * 2 + a, z * 2 + b))
            .into_iter()
            .filter(move |k| k.1 < across && k.2 < across)
    }
    fn root(&self) -> Key {
        (self.squares.len() as u8 - 1, 0, 0)
    }

    /// Before the views of a frame are looked at.
    pub fn begin(&mut self) {
        self.frame += 1;
        self.late = false;
    }

    /// Make what a view needs. Unless somebody waits for a finished picture, only a few at a time.
    pub fn gather(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, v: &Volume, wait: bool) {
        let (mut next, mut made) = (vec![self.root()], 0);
        while let Some(k) = next.pop() {
            let (middle, half, s) = self.place(k);
            if k != self.root() && !self.sees(v, k) {
                continue;
            }
            match self.homes.get(&k) {
                Some(i) => self.slots[*i as usize].used = self.frame,
                None if !wait && made >= AT_ONCE => {
                    self.late = true;
                    continue;
                }
                None => {
                    made += 1;
                    self.make(device, queue, k);
                }
            }
            if k.0 > 0 && s.off > v.allowed_box(middle, half) {
                next.extend(self.parts(k));
            }
        }
    }

    fn make(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: Key) {
        // A free place, or the one that wasn't used for the longest time.
        let best = (0..self.slots.len())
            .min_by_key(|i| self.slots[*i].key.map_or(0, |_| self.slots[*i].used))
            .unwrap_or(0);
        let slot = if self.slots[best].key.is_some() && self.slots[best].used == self.frame {
            // All are needed right now.
            let (old, count) = (self.slots.len(), self.slots.len() * 2);
            let [corners, tiles] = slot_buffers(device, count);
            (self.corners, self.tiles) = (corners, tiles);
            self.slots
                .resize_with(count, || Slot { key: None, used: 0 });
            for i in 0..old {
                if let Some(k) = self.slots[i].key {
                    self.fill(queue, i, k);
                }
            }
            old
        } else {
            best
        };
        if let Some(k) = self.slots[slot].key.replace(key) {
            self.homes.remove(&k);
        }
        self.slots[slot].used = self.frame;
        self.homes.insert(key, slot as u32);
        self.fill(queue, slot, key);
    }

    fn fill(&self, queue: &wgpu::Queue, slot: usize, key: Key) {
        let (level, x, z) = key;
        let l = &self.land;
        let gap = 1i64 << level;
        let (ox, oz) = (x as i64 * TILE as i64, z as i64 * TILE as i64);
        let mut corners = Vec::with_capacity(CORNERS);
        for b in 0..ROW {
            for a in 0..ROW {
                corners.push(Corner {
                    height: l.point((ox + a as i64) * gap, (oz + b as i64) * gap),
                    at: a as u32 | (b as u32) << 8,
                });
            }
        }
        for side in 0..4 {
            for k in 0..ROW {
                let c = corners[edge(side, k)];
                corners.push(Corner {
                    at: c.at | 1 << 16,
                    ..c
                });
            }
        }
        // At the edge of the land that row runs on to the horizon, where everything is as low as the lowest place.
        let (wide, across) = (TILE as i64 * gap, l.cells as i64);
        let low = self
            .squares
            .last()
            .and_then(|s| s.first())
            .map_or(0.0, |s| s.low);
        for (side, out) in [
            (0, z == 0),
            (1, (z as i64 + 1) * wide >= across),
            (2, x == 0),
            (3, (x as i64 + 1) * wide >= across),
        ] {
            if out {
                for c in &mut corners[ROW * ROW + side * ROW..][..ROW] {
                    *c = Corner {
                        height: low,
                        at: c.at & 0xffff | 2 << 16,
                    };
                }
            }
        }
        queue.write_buffer(
            &self.corners,
            (slot * CORNERS * size_of::<Corner>()) as u64,
            bytemuck::cast_slice(&corners),
        );
        let wide = l.tile_size() * gap as f32;
        let low = l.corner() + Vec2::new(x as f32, z as f32) * wide;
        // As deep as the next larger square can be off, which may lie beside it.
        let above = self.squares.get(level as usize + 1).map_or(0.0, |s| {
            let across = l.across().div_ceil(2 << level);
            s[z as usize / 2 * across + x as usize / 2].off
        });
        let cell = l.step * gap as f32;
        let drop = above * 2.0 + cell * 0.15;
        queue.write_buffer(
            &self.tiles,
            (slot * 16) as u64,
            bytemuck::cast_slice(&[low.x, low.y, cell, drop]),
        );
    }

    /// The squares to draw for a view, out of those that are there, from near to far.
    pub fn look(&self, v: &Volume) -> Vec<u32> {
        let mut list: Vec<(f32, u32)> = vec![];
        let mut next = vec![self.root()];
        while let Some(k) = next.pop() {
            let (middle, half, s) = self.place(k);
            if !self.sees(v, k) {
                continue;
            }
            if k.0 > 0
                && s.off > v.allowed_box(middle, half)
                && self
                    .parts(k)
                    .all(|p| self.homes.contains_key(&p) || !self.sees(v, p))
            {
                next.extend(self.parts(k));
            } else if let Some(i) = self.homes.get(&k) {
                list.push((v.near(middle, half), *i));
            }
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        list.into_iter().map(|l| l.1).collect()
    }

    /// How many triangles a probe's eye would see.
    pub fn work(&self, v: &Volume) -> usize {
        let (mut next, mut count) = (vec![self.root()], 0);
        while let Some(k) = next.pop() {
            let (middle, half, s) = self.place(k);
            if self.sees(v, k) {
                if k.0 > 0 && s.off > v.allowed_box(middle, half) {
                    next.extend(self.parts(k))
                } else {
                    count += self.rough as usize / 3
                }
            }
        }
        count
    }

    /// The pipelines for one way of drawing the scene. The first time it takes a moment.
    pub fn ready(
        &mut self,
        device: &wgpu::Device,
        number: u64,
        samples: u32,
        constants: &[(&'static str, f64)],
    ) {
        if self.scenes.iter().any(|s| s.0 == number) {
            return;
        }
        let light = self.lit(device, samples, constants, false);
        let depth = pipeline(
            device,
            PipelineInfo {
                label: "land depth",
                layout: &self.light,
                module: &self.module,
                vs: "vs_land_depth",
                fs: Some("fs_nothing"),
                buffers: &BUFFERS,
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                })],
                depth: Some(Self::depth()),
                samples,
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull: Some(wgpu::Face::Back),
                front: wgpu::FrontFace::Ccw,
                constants: &[],
            },
        );
        self.scenes.push((number, [depth, light]));
    }
    pub fn ready_capture(&mut self, device: &wgpu::Device, constants: &[(&'static str, f64)]) {
        if self.capture.is_none() {
            self.capture = Some(self.lit(device, 1, constants, true));
        }
    }
    fn depth() -> wgpu::DepthStencilState {
        wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }
    }
    fn lit(
        &self,
        device: &wgpu::Device,
        samples: u32,
        constants: &[(&'static str, f64)],
        capture: bool,
    ) -> wgpu::RenderPipeline {
        pipeline(
            device,
            PipelineInfo {
                label: "land",
                layout: &self.light,
                module: &self.module,
                vs: "vs_land",
                fs: Some("fs"),
                buffers: &BUFFERS,
                targets: &[Some(
                    if capture {
                        crate::surround::CAPTURE_FORMAT
                    } else {
                        HDR
                    }
                    .into(),
                )],
                depth: Some(Self::depth()),
                samples,
                topology: wgpu::PrimitiveTopology::TriangleList,
                constants,
                cull: (!capture).then_some(wgpu::Face::Back),
                front: if capture {
                    wgpu::FrontFace::Cw
                } else {
                    wgpu::FrontFace::Ccw
                },
            },
        )
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        pipeline: &wgpu::RenderPipeline,
        list: &[u32],
        rough: bool,
    ) {
        if list.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(3, &self.group, &[]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.tiles.slice(..));
        pass.set_index_buffer(self.order.slice(..), wgpu::IndexFormat::Uint16);
        let range = if rough {
            self.count..self.count + self.rough
        } else {
            0..self.count
        };
        for i in list {
            pass.draw_indexed(range.clone(), (*i as usize * CORNERS) as i32, *i..*i + 1);
        }
    }
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass, list: &[u32]) {
        self.draw(pass, &self.shadow, list, false);
    }
    pub fn draw_first(&self, pass: &mut wgpu::RenderPass, list: &[u32], motion: bool) {
        self.draw(
            pass,
            if motion { &self.motion } else { &self.first },
            list,
            false,
        );
    }
    pub fn draw_map(&self, pass: &mut wgpu::RenderPass, list: &[u32]) {
        self.draw(pass, &self.map, list, false);
    }
    pub fn draw_capture(&self, pass: &mut wgpu::RenderPass, list: &[u32]) {
        if let Some(p) = &self.capture {
            self.draw(pass, p, list, true);
        }
    }
    pub fn draw_scene(&self, pass: &mut wgpu::RenderPass, list: &[u32], number: u64, depth: bool) {
        if let Some((_, p)) = self.scenes.iter().find(|s| s.0 == number) {
            self.draw(pass, &p[!depth as usize], list, false);
        }
    }
    /// Triangles in one square.
    pub fn triangles(&self) -> u32 {
        self.count / 3
    }
}

/// How high and low one tile is, and its part of both pictures with all smaller versions.
fn tile(l: &Land, i: usize) -> (usize, Square, Vec<[u8; 4]>, Vec<[i8; 4]>) {
    let n = l.across();
    let (ox, oz) = ((i % n * TILE) as i64, (i / n * TILE) as i64);
    let mut s = Square {
        low: f32::MAX,
        high: f32::MIN,
        off: 0.0,
    };
    for z in 0..ROW as i64 {
        for x in 0..ROW as i64 {
            let h = l.point(ox + x, oz + z);
            (s.low, s.high) = (s.low.min(h), s.high.max(h));
        }
    }
    let (mut paint, mut slope) = (vec![], vec![]);
    for z in 0..TILE as i64 {
        for x in 0..TILE as i64 {
            paint.push(l.paint_at(ox + x, oz + z));
            let n = l.point_normal(ox + x, oz + z, 1);
            slope.push([n.x, n.z, 0.0, 0.0].map(|v| (v * 127.0).round() as i8));
        }
    }
    let (mut from, mut size) = (0, TILE);
    while size > 1 {
        let half = size / 2;
        for z in 0..half {
            for x in 0..half {
                let four = [0, 1, size, size + 1].map(|k| from + z * 2 * size + x * 2 + k);
                let p = std::array::from_fn(|c| {
                    (four.iter().map(|f| paint[*f][c] as u32).sum::<u32>() / 4) as u8
                });
                let n = std::array::from_fn(|c| {
                    (four.iter().map(|f| slope[*f][c] as i32).sum::<i32>() / 4) as i8
                });
                paint.push(p);
                slope.push(n);
            }
        }
        (from, size) = (from + size * size, half);
    }
    (i, s, paint, slope)
}

/// The most that is lost when every second point of the next smaller squares is left out.
fn lost(l: &Land, level: usize, x: usize, z: usize) -> f32 {
    let gap = 1i64 << level;
    let (ox, oz, half) = (
        x as i64 * TILE as i64 * gap,
        z as i64 * TILE as i64 * gap,
        gap / 2,
    );
    let mut most = 0.0f32;
    for b in 0..TILE as i64 {
        for a in 0..TILE as i64 {
            let (px, pz) = (ox + a * gap, oz + b * gap);
            let h = |i: i64, j: i64| l.point(px + i * half, pz + j * half);
            // The middles of the sides and of the long side that both triangles share.
            let (p, q, r) = (h(0, 0), h(2, 0), h(0, 2));
            most = most
                .max((h(1, 0) - (p + q) * 0.5).abs())
                .max((h(0, 1) - (p + r) * 0.5).abs())
                .max((h(1, 1) - (q + r) * 0.5).abs());
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_has_every_corner_once_and_faces_up() {
        let t = triangles(1);
        assert!(t.iter().all(|i| (*i as usize) < CORNERS) && CORNERS < u16::MAX as usize);
        let at = |i: u16| Vec3::new((i as usize % ROW) as f32, 0.0, (i as usize / ROW) as f32);
        for c in t[..TILE * TILE * 6]
            .chunks(3)
            .chain(triangles(ROUGH)[..(TILE / ROUGH).pow(2) * 6].chunks(3))
        {
            assert!((at(c[1]) - at(c[0])).cross(at(c[2]) - at(c[0])).y > 0.0);
        }
    }

    #[test]
    fn the_smaller_pictures_of_a_tile_keep_its_paint() {
        let mut l = Land::new(64.0, 1.0).unwrap();
        l.touch(
            Vec2::ZERO,
            &crate::land::Brush {
                work: crate::land::Work::Paint,
                radius: 200.0,
                soft: 0.0,
                layer: 3,
                ..Default::default()
            },
        );
        let (_, s, paint, slope) = tile(&l, 0);
        assert_eq!(
            paint.len(),
            (0..LEVELS).map(|i| (TILE >> i).pow(2)).sum::<usize>()
        );
        assert!(
            paint.iter().all(|p| *p == [0, 0, 255, 0])
                && slope.iter().all(|s| *s == [0; 4])
                && s.low == 0.0
        );
    }
}

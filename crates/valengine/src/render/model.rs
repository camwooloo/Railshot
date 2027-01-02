//! Skinned model read from the game and its drawing: used by the weapon in hand and by the bots.
use crate::assets::materials::{Material, Texture};
use crate::assets::reader::{FileReader, Result};
use crate::maps::file::Section;
use crate::math::*;
use crate::render::gpu::{self, Look, Reads, WORLD, see};
use crate::render::living::{self, Kind, Living, LivingLook};
use crate::render::paint::{Kit, Paint, PaintCpu, Paints};
use crate::render::renderer::Renderer;
use crate::skeleton::{Bone, IDENTITY, MAX_BONES, Matrix, quat};
use bytemuck::{Pod, Zeroable};
use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::{Arc, OnceLock, RwLock, RwLockReadGuard};
use wgpu::*;

/// Sizes of a corner: ours, and what the programs of the game want besides.
const CORNER: usize = 52;
const EXTRA: usize = 64;

pub struct Model {
    pub names: Vec<String>,
    pub parents: Vec<i32>,
    pub base: Vec<Bone>,
    pub inverse: Vec<Matrix>,
    pub sections: Vec<Section>,
    pub corners: Buffer,
    pub extra: Buffer,
    pub indices: Buffer,
    /// Of a boneless piece: uv, tangents and color, which the rigid mesh program fetches.
    pub search: Option<BindGroup>,
    pub smallest: Vec3,
    pub largest: Vec3,
    /// Of the vertices each bone moves most, in the place of the model; empty when reversed.
    pub boxes: Vec<(Vec3, Vec3)>,
}

pub fn read_bone(l: &mut FileReader) -> Result<Bone> {
    let f: [f32; 10] = l.one()?;
    Ok(Bone {
        r: quat(f[0], f[1], f[2], f[3]),
        t: vec3(f[4], f[5], f[6]),
        s: vec3(f[7], f[8], f[9]),
    })
}

fn least(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn most(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

fn floats<const N: usize>(b: &[u8]) -> [f32; N] {
    let mut f = [0.0; N];
    bytemuck::cast_slice_mut::<f32, u8>(&mut f).copy_from_slice(&b[..N * 4]);
    f
}

impl Model {
    pub fn read(l: &mut FileReader, kit: &Kit, materials: usize) -> Result<Self> {
        let n = l.count(112)?;
        if n > MAX_BONES {
            return Err("too many bones".into());
        }
        let (mut names, mut parents, mut base, mut inverse) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for i in 0..n {
            names.push(l.text()?);
            parents.push(l.int()?);
            if parents[i] >= i as i32 {
                return Err("bones out of order".into());
            }
            base.push(read_bone(l)?);
            inverse.push(l.one::<Matrix>()?);
        }
        let (nv, ni, ns) = (l.int()?, l.int()?, l.int()?);
        if nv <= 0
            || ni <= 0
            || ns < 0
            || nv as u64 * (CORNER + EXTRA) as u64 + ni as u64 * 4 + ns as u64 * 12
                > l.left() as u64
        {
            return Err("bad model".into());
        }
        let (nv, ni, ns) = (nv as usize, ni as usize, ns as usize);
        let corners = l.bytes(nv * CORNER)?;
        let far = vec3(1e9, 1e9, 1e9);
        let (mut smallest, mut largest) = (far, far * -1.0);
        let mut boxes = vec![(smallest, largest); n];
        for c in corners.as_chunks::<CORNER>().0 {
            let [x, y, z] = floats(c);
            let p = vec3(x, y, z);
            smallest = least(smallest, p);
            largest = most(largest, p);
            let w: [f32; 4] = floats(&c[36..]);
            let mut strongest = 0;
            for k in 1..4 {
                if w[k] > w[strongest] {
                    strongest = k;
                }
            }
            if let Some((low, high)) = boxes.get_mut(usize::from(c[32 + strongest])) {
                *low = least(*low, p);
                *high = most(*high, p);
            }
        }
        let device = kit.device();
        let corners = gpu::buffer(device, "model", corners, BufferUsages::VERTEX);
        let more = l.bytes(nv * EXTRA)?;
        let extra = gpu::buffer(device, "model: more", more, BufferUsages::VERTEX);
        let search = (names.len() == 1).then(|| {
            // boneless piece: uv, tangents and color also in buffers the rigid mesh program fetches. There they have as many numbers as
            // they need; here always four, filled as the original's graphics card does
            let (mut uv, mut tangents, mut color) = (Vec::new(), Vec::new(), Vec::new());
            for c in more.as_chunks::<EXTRA>().0 {
                let f: [f32; 16] = floats(c);
                uv.extend(
                    f[7..15]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|t| [t[0], t[1], 0.0, 1.0]),
                );
                tangents.push([f[0], f[1], f[2], 0.0]);
                tangents.push([f[3], f[4], f[5], f[6]]);
                color.push(std::array::from_fn(|k| f32::from(c[60 + k]) / 255.0));
            }
            let list = |v: &[[f32; 4]]| {
                gpu::buffer(
                    device,
                    "model: rigid",
                    bytemuck::cast_slice(v),
                    BufferUsages::STORAGE,
                )
            };
            kit.search_group(&[list(&uv), list(&tangents), list(&color)])
        });
        let indices = gpu::buffer(
            device,
            "model: triangles",
            l.bytes(ni * 4)?,
            BufferUsages::INDEX,
        );
        let sections: Vec<Section> = l.many(ns)?;
        if sections
            .iter()
            .any(|s| s.material < 0 || s.material as usize >= materials || !s.fits(ni))
        {
            return Err("bad section".into());
        }
        Ok(Self {
            names,
            parents,
            base,
            inverse,
            sections,
            corners,
            extra,
            indices,
            search,
            smallest,
            largest,
            boxes,
        })
    }

    /// The bones of a model whose mesh nobody sees.
    pub fn only_bones(l: &mut FileReader, kit: &Kit) -> Result<Self> {
        let n = l.count(8)?;
        if n == 0 || n > MAX_BONES {
            return Err("bad bones".into());
        }
        let (mut names, mut parents, mut base) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..n {
            names.push(l.text()?);
            parents.push(l.int()?);
            if parents[i] >= i as i32 {
                return Err("bones out of order".into());
            }
            base.push(read_bone(l)?);
        }
        let nothing = gpu::buffer(kit.device(), "bones", &[0; 4], BufferUsages::VERTEX);
        Ok(Self {
            names,
            parents,
            base,
            inverse: Vec::new(),
            sections: Vec::new(),
            corners: nothing.clone(),
            extra: nothing.clone(),
            indices: nothing,
            search: None,
            smallest: Vec3::default(),
            largest: Vec3::default(),
            boxes: Vec::new(),
        })
    }

    pub fn bone(&self, n: &str) -> Option<usize> {
        // names in the game ignore case: the Holoflare equip effect asks for "root" on a model whose bone is "Root"
        self.names
            .iter()
            .position(|m| m == n)
            .or_else(|| self.names.iter().position(|m| m.eq_ignore_ascii_case(n)))
    }

    fn put(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.extra.slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
    }
}

/// The materials of a model with everything they need to be drawn.
#[derive(Default)]
pub struct Coat {
    pub mat: Vec<Material>,
    tex: RwLock<Vec<Option<TextureView>>>,
    /// The game's own paints; where there is none, ours is used.
    pub pin: Vec<Option<Paint>>,
    /// Textures of each material, for our paint.
    groups: RwLock<Vec<BindGroup>>,
    /// Surfaces of our own skins.
    pub living: Option<Living>,
}

impl Coat {
    pub fn new(
        painting: &Painting,
        mat: Vec<Material>,
        textures: &[Texture],
        paints: &[Option<PaintCpu>],
    ) -> Self {
        let kit = &painting.kit;
        let tex: Vec<_> = textures
            .iter()
            .map(|t| gpu::picture(kit.device(), kit.queue(), t))
            .collect();
        let pin = Paints::create(kit, paints, &tex);
        let groups = mat.iter().map(|m| painting.group(m, &tex)).collect();
        Self {
            mat,
            tex: RwLock::new(tex),
            pin,
            groups: RwLock::new(groups),
            living: None,
        }
    }

    pub fn textures(&self) -> RwLockReadGuard<'_, Vec<Option<TextureView>>> {
        self.tex.read().unwrap()
    }

    /// Another image for one of the textures, such as the portrait of who died.
    pub fn replace(&self, painting: &Painting, which: usize, view: Option<TextureView>) {
        let mut tex = self.tex.write().unwrap();
        let Some(t) = tex.get_mut(which) else {
            return;
        };
        *t = view;
        for p in self.pin.iter().flatten() {
            p.replaced(&painting.kit, which, &tex);
        }
        let mut groups = self.groups.write().unwrap();
        for (m, g) in self.mat.iter().zip(&mut *groups) {
            if [m.color, m.normal, m.mra, m.color2].contains(&(which as i32)) {
                *g = painting.group(m, &tex);
            }
        }
    }

    pub fn paint(&self, k: usize) -> Option<&Paint> {
        self.pin.get(k)?.as_ref()
    }
}

/// What our own paint and the small drawings around it read.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ModelFrame {
    pub vp: [f32; 16],
    pub eye: [f32; 4],
    pub sun: [f32; 4],
    pub light: [f32; 4],
    pub mark: [[f32; 4]; 128],
}

type Bones = [Matrix; MAX_BONES];

/// How every model is drawn, for `make`, which changes what it wants.
fn with_look<T>(d: &Device, groups: [&BindGroupLayout; 2], make: impl FnOnce(&Look) -> T) -> T {
    let shader = gpu::shader(d, "model", include_str!("model.wgsl"));
    let attributes = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint8x4, 4 => Float32x4];
    let corners = [VertexBufferLayout {
        array_stride: CORNER as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &attributes,
    }];
    let mut writes = gpu::depth(true, CompareFunction::GreaterEqual);
    if let Some(d) = &mut writes {
        d.stencil = gpu::marks();
    }
    let look = Look {
        name: "model",
        shader: &shader,
        vertex: "vs",
        pixel: Some("ps"),
        groups: &groups,
        buffers: &corners,
        targets: &[(WORLD, None)],
        depth: writes,
        strip: false,
        cull: None,
        unclipped: false,
    };
    make(&look)
}

/// What draws with our own paint, made once and shared by everybody who draws models.
pub struct Painting {
    pub kit: Arc<Kit>,
    numbers: BindGroupLayout,
    textures: BindGroupLayout,
    sampler: Sampler,
    nothing: TextureView,
    models: RenderPipeline,
    highlight: RenderPipeline,
    marks: RenderPipeline,
    flash: RenderPipeline,
    living: OnceLock<LivingLook>,
}

impl Painting {
    pub fn new(v: &Renderer) -> Arc<Self> {
        let d = &v.device;
        let numbers = gpu::layout(
            d,
            "model",
            &[
                Reads::Moving(size_of::<ModelFrame>() as u64),
                Reads::Moving(size_of::<Bones>() as u64),
                Reads::Moving(32),
            ],
        );
        let textures = gpu::layout(
            d,
            "model: textures",
            &[
                Reads::Picture,
                Reads::Picture,
                Reads::Picture,
                Reads::Picture,
                Reads::Mixes,
            ],
        );
        let add = |src_factor, dst_factor| {
            Some(BlendState {
                color: BlendComponent {
                    src_factor,
                    dst_factor,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent::REPLACE,
            })
        };
        let reads = gpu::depth(false, CompareFunction::GreaterEqual);
        let (models, highlight, marks, flash) = with_look(d, [&numbers, &textures], |look| {
            let models = gpu::pipeline(d, look);
            let highlight = gpu::pipeline(
                d,
                &Look {
                    name: "highlight",
                    vertex: "vs_highlight",
                    pixel: Some("ps_highlight"),
                    groups: &[&numbers],
                    targets: &[(WORLD, Some(gpu::ADDED))],
                    depth: reads.clone(),
                    ..look.clone()
                },
            );
            let free = |name, vertex, pixel, blend| {
                gpu::pipeline(
                    d,
                    &Look {
                        name,
                        vertex,
                        pixel: Some(pixel),
                        groups: &[&numbers],
                        buffers: &[],
                        targets: &[(WORLD, blend)],
                        depth: reads.clone(),
                        ..look.clone()
                    },
                )
            };
            let marks = free("shot marks", "vs_mark", "ps_mark", Some(gpu::OVER));
            let flash = free(
                "flash",
                "vs_flash",
                "ps_flash",
                add(BlendFactor::One, BlendFactor::One),
            );
            (models, highlight, marks, flash)
        });
        Arc::new(Self {
            kit: Kit::new(d, &v.queue),
            sampler: v.shared.game.clone(),
            nothing: v.shared.nothing.clone(),
            models,
            highlight,
            marks,
            flash,
            numbers,
            textures,
            living: OnceLock::new(),
        })
    }

    /// Made when the first skin that lives is read, which happens on a thread of its own.
    pub fn living(&self) -> &LivingLook {
        self.living.get_or_init(|| {
            let d = self.kit.device();
            let extra = EXTRA as u64;
            with_look(d, [&self.numbers, &self.textures], |base| {
                LivingLook::new(d, base, [&self.numbers, &self.textures], extra)
            })
        })
    }

    fn group(&self, m: &Material, tex: &[Option<TextureView>]) -> BindGroup {
        let t = |k: i32| {
            let view = usize::try_from(k)
                .ok()
                .and_then(|k| tex.get(k))
                .and_then(Option::as_ref);
            see(view.unwrap_or(&self.nothing))
        };
        gpu::group(
            self.kit.device(),
            "model: textures",
            &self.textures,
            &[
                t(m.color),
                t(m.normal),
                t(m.mra),
                t(m.color2),
                BindingResource::Sampler(&self.sampler),
            ],
        )
    }
}

/// Draws models: with the game's paints, or with ours.
pub struct Painter {
    pub painting: Arc<Painting>,
    pub originals: Paints,
    group: Option<BindGroup>,
    living: Option<BindGroup>,
    frame_at: u32,
}

/// Which parts of a model are drawn now.
#[derive(Clone, Copy, Default)]
pub struct Parts<'a> {
    pub translucent: bool,
    /// Another material in the place of each one; -1: a piece hidden now.
    pub swap: Option<&'a [i32]>,
    /// Only the transparent parts that have it.
    pub priority: Option<i32>,
}

impl Painter {
    pub fn new(painting: &Arc<Painting>) -> Self {
        Self {
            painting: painting.clone(),
            originals: Paints::new(&painting.kit),
            group: None,
            living: None,
            frame_at: 0,
        }
    }

    /// The numbers that count from now on, until the frame ends.
    pub fn frame(&mut self, v: &mut Renderer, q: &ModelFrame) {
        self.frame_at = v.put(q);
    }

    fn group(&mut self, v: &Renderer) -> &BindGroup {
        self.group.get_or_insert_with(|| {
            let part = |size: usize| {
                BindingResource::Buffer(BufferBinding {
                    buffer: v.frame_numbers(),
                    offset: 0,
                    size: NonZeroU64::new(size as u64),
                })
            };
            let all = [
                part(size_of::<ModelFrame>()),
                part(size_of::<Bones>()),
                part(32),
            ];
            gpu::group(&v.device, "model", &self.painting.numbers, &all)
        })
    }

    /// A surface of one of our own skins.
    fn draw_living(
        &mut self,
        v: &mut Renderer,
        m: &Model,
        numbers: &living::Numbers,
        kind: Kind,
        (bones, paint): (u32, [[f32; 4]; 2]),
        (textures, triangles): (&BindGroup, std::ops::Range<u32>),
    ) {
        let painting = self.painting.clone();
        let look = painting.living();
        let own = self.living.get_or_insert_with(|| {
            let all = [BindingResource::Buffer(BufferBinding {
                buffer: v.frame_numbers(),
                offset: 0,
                size: NonZeroU64::new(size_of::<living::Numbers>() as u64),
            })];
            gpu::group(&v.device, "living", &look.layout, &all)
        });
        let own = own.clone();
        let own_at = v.put(numbers);
        let group = self.group(v).clone();
        let (width, height) = v.size();
        let mut all = vec![];
        if kind == Kind::Ink {
            let line = |(color, wide)| (&look.line, [color, [wide, width, height, 0.0]]);
            all.extend(living::lines(numbers).map(line));
            all.push((&look.ink, paint));
        } else {
            all.push((&look.painted, paint));
        }
        for (look, paint) in all {
            let at = [self.frame_at, bones, v.put(&paint)];
            let pass = v.pass();
            pass.set_pipeline(look);
            pass.set_stencil_reference(self.originals.mark);
            pass.set_bind_group(0, &group, &at);
            pass.set_bind_group(1, textures, &[]);
            pass.set_bind_group(2, &own, &[own_at]);
            m.put(pass);
            pass.draw_indexed(triangles.clone(), 0, 0..1);
        }
    }

    fn put_bones(v: &mut Renderer, bones: &[Matrix]) -> u32 {
        let mut all: Box<Bones> = Box::new([[0.0; 16]; MAX_BONES]);
        all[..bones.len()].copy_from_slice(bones);
        v.put(&*all)
    }

    /// Enemy highlight: glow on the edge of the body itself, added over what was already drawn. Uses mark[0] (color, strength) and mark[1]
    /// (width, long range boost, feet height).
    pub fn highlight(&mut self, v: &mut Renderer, m: &Model, bones: &[Matrix], mat: &[Material]) {
        let at = [self.frame_at, Self::put_bones(v, bones), 0];
        let group = self.group(v).clone();
        let pass = v.pass();
        pass.set_pipeline(&self.painting.highlight);
        pass.set_bind_group(0, &group, &at);
        m.put(pass);
        for s in &m.sections {
            let mode = mat[s.material as usize].mode;
            if mode != 0 && mode != 3 {
                pass.draw_indexed(s.start as u32..(s.start + s.total) as u32, 0, 0..1);
            }
        }
    }

    fn free(&mut self, v: &mut Renderer, look: &RenderPipeline, copies: u32) {
        let at = [self.frame_at, 0, 0];
        let group = self.group(v).clone();
        let pass = v.pass();
        pass.set_pipeline(look);
        pass.set_bind_group(0, &group, &at);
        pass.draw(0..6, 0..copies);
    }

    /// Simple shot marks: place and direction of each in `mark`.
    pub fn marks(&mut self, v: &mut Renderer, n: u32) {
        let look = self.painting.marks.clone();
        self.free(v, &look, n);
    }

    /// Our own flash of the muzzle, from the first two of `mark`.
    pub fn flash(&mut self, v: &mut Renderer) {
        let look = self.painting.flash.clone();
        self.free(v, &look, 1);
    }

    /// The priorities of the transparent parts of the model; true when one of them bends what is behind it.
    pub fn priorities(m: &Model, coat: &Coat, swap: Option<&[i32]>, out: &mut BTreeMap<i32, bool>) {
        for s in &m.sections {
            let k = swap.map_or(s.material, |w| w[s.material as usize]);
            let Ok(k) = usize::try_from(k) else {
                continue;
            };
            if coat.mat[k].mode != 0
                && let Some(p) = coat.paint(k)
                && p.blend > 1
            {
                *out.entry(p.priority).or_default() |= p.bends;
            }
        }
    }

    pub fn draw(
        &mut self,
        v: &mut Renderer,
        m: &Model,
        bones: &[Matrix],
        coat: &Coat,
        root: &Matrix,
        parts: Parts,
    ) {
        let bones = &bones[..m.names.len().min(bones.len())];
        let (mut ours, mut its_own) = (None, false);
        for s in &m.sections {
            let which = parts.swap.map_or(s.material, |w| w[s.material as usize]);
            let Ok(k) = usize::try_from(which) else {
                continue;
            };
            let a = &coat.mat[k];
            let paint = coat.paint(k);
            if a.mode == 0
                || paint.is_some_and(|p| p.blend > 1) != parts.translucent
                || parts
                    .priority
                    .is_some_and(|n| paint.is_none_or(|p| p.priority != n))
            {
                continue;
            }
            let triangles = s.start as u32..(s.start + s.total) as u32;
            if let Some(p) = paint {
                if p.rigid {
                    if m.search.is_none() {
                        continue;
                    }
                    let first = bones.first().copied().unwrap_or(IDENTITY);
                    self.originals.piece(bones, &first, m.smallest, m.largest);
                    its_own = false;
                } else if !its_own {
                    self.originals.piece(bones, root, m.smallest, m.largest);
                    its_own = true;
                }
                self.originals.bind(v, p, false, m.search.as_ref());
            } else {
                let bones_at = *ours.get_or_insert_with(|| Self::put_bones(v, bones));
                let yes = |b: bool| if b { 1.0f32 } else { 0.0 };
                let own = a.options & 32 != 0;
                let glows = if a.options & 64 != 0 {
                    -1.0
                } else {
                    yes(own && a.color2 >= 0)
                };
                let mra = if a.mra < 0 {
                    0.0
                } else if own {
                    2.0
                } else {
                    1.0
                };
                let numbers = [
                    [a.tint[0], a.tint[1], a.tint[2], glows],
                    [yes(a.color >= 0), yes(a.normal >= 0), mra, yes(a.mode == 2)],
                ];
                let living = (coat.living.as_ref()).and_then(|l| Some((l, l.of.get(k).copied()??)));
                if let Some((l, (which, kind))) = living {
                    let with = coat.groups.read().unwrap()[k].clone();
                    let paint = (bones_at, numbers);
                    self.draw_living(v, m, &l.now(which), kind, paint, (&with, triangles));
                    continue;
                }
                let at = [self.frame_at, bones_at, v.put(&numbers)];
                let group = self.group(v).clone();
                let pass = v.pass();
                pass.set_pipeline(&self.painting.models);
                pass.set_stencil_reference(self.originals.mark);
                pass.set_bind_group(0, &group, &at);
                pass.set_bind_group(1, &coat.groups.read().unwrap()[k], &[]);
            }
            let pass = v.pass();
            m.put(pass);
            pass.draw_indexed(triangles, 0, 0..1);
        }
    }
}

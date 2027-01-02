//! Draws effects on the graphics card. It is only made when the first effect is needed, so a game without any pays nothing.

use super::{Effect, Facing, Form, Layer, MAX_LAYERS, PIECES, pictures};
use crate::render::{
    DEPTH, HDR, PipelineInfo, buffer_entry, pipeline, sampler_entry, shader, tex_entry,
};
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3, Vec4};
use std::sync::Arc;

/// Places on the way of an effect that moves.
pub const PATH: usize = 16;

/// One effect at one moment.
#[derive(Clone, Debug)]
pub struct Item {
    pub effect: Arc<Effect>,
    pub at: Vec3,
    pub rot: Quat,
    pub size: f32,
    pub tint: Vec3,
    /// Where its bolts end.
    pub goal: Option<Vec3>,
    pub age: f32,
    /// When it was told to end. Infinite if it wasn't.
    pub stopped: f32,
    /// Height of the ground.
    pub floor: f32,
    pub seed: u32,
    /// Where it has been, and how old it was there, newest first. Empty if it never moves.
    pub path: Vec<Vec4>,
}

impl Item {
    pub fn new(effect: Arc<Effect>, at: Vec3) -> Self {
        Self {
            effect,
            at,
            rot: Quat::IDENTITY,
            size: 1.0,
            tint: Vec3::ONE,
            goal: None,
            age: 0.0,
            stopped: f32::INFINITY,
            floor: -1.0e3,
            seed: 1,
            path: vec![],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Recipe {
    kinds: [u32; 4],
    flags: [u32; 4],
    numbers: [[f32; 4]; 10],
    colors: [[f32; 4]; 32],
    grow: [f32; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Run {
    at: [f32; 4],
    rot: [f32; 4],
    goal: [f32; 4],
    time: [f32; 4],
    tint: [f32; 4],
    ids: [u32; 4],
    path: [[f32; 4]; PATH],
}

/// Both are larger than what they hold, because the card wants them to begin at multiples of 256.
const RECIPE: usize = 1024;
const RUN: usize = 512;
const _: () = assert!(size_of::<Recipe>() <= RECIPE && size_of::<Run>() <= RUN);

fn recipe(l: &Layer) -> Recipe {
    let (first, many) = pictures::place(l.look);
    let aim = Vec3::from(l.aim).normalize_or(Vec3::Y);
    let at = |i: usize| i as f32 / 31.0;
    Recipe {
        kinds: [
            l.form as u32,
            l.facing as u32,
            l.from as u32,
            l.floor as u32,
        ],
        flags: [
            first as u32,
            many as u32,
            l.turned as u32 + 2 * l.follow as u32,
            0,
        ],
        numbers: [
            [
                l.size,
                l.size_mix,
                l.long,
                if l.facing == Facing::Flight {
                    l.stretch
                } else {
                    0.0
                },
            ],
            [l.trail, l.reach, l.life, l.life_mix],
            [l.wide * 0.5, l.tall * 0.5, l.raise, l.soft],
            [l.speed, l.speed_mix, l.spread.to_radians().cos(), l.outward],
            aim.extend(l.weight * 9.81).to_array(),
            aim.any_orthonormal_vector().extend(l.drag).to_array(),
            [l.drift[0], l.drift[1], l.drift[2], l.bounce],
            [l.stir, l.stir_size, l.stir_speed, l.swirl.to_radians()],
            [l.pull, l.spin.to_radians(), l.color_mix, l.flicker],
            [l.glow, l.shine, l.lit, l.dissolve],
        ],
        colors: std::array::from_fn(|i| l.colors.at(at(i)).extend(l.fade.at(at(i))).to_array()),
        grow: std::array::from_fn(|i| l.grow.at(at(i))),
    }
}

/// One call for the card.
struct Call {
    recipe: u32,
    run: u32,
    corners: u32,
    count: u32,
}

/// An effect, and a ball around all it can reach.
type Known = (Arc<Effect>, (Vec3, f32));

pub struct Vfx {
    pipelines: [wgpu::RenderPipeline; 2],
    layout: wgpu::BindGroupLayout,
    pictures: wgpu::TextureView,
    sampler: wgpu::Sampler,
    recipes: wgpu::Buffer,
    runs: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// Which effects have their recipes on the card. Each has room for the most layers.
    known: Vec<Option<Known>>,
    room: usize,
    items: Vec<Item>,
    calls: Vec<Call>,
}

pub const SHADER: &str = concat!(
    include_str!("../shaders/common.wgsl"),
    include_str!("../shaders/vfx.wgsl")
);

impl Vfx {
    /// `layouts` are those of the frame, the light and the screen.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: [&wgpu::BindGroupLayout; 3],
        samples: u32,
    ) -> Self {
        use wgpu::ShaderStages as S;
        let with_offset = |binding, size: usize| {
            let mut e = buffer_entry(
                binding,
                S::VERTEX_FRAGMENT,
                wgpu::BufferBindingType::Uniform,
            );
            e.ty = wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(size as u64),
            };
            e
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visual effects"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2Array),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
                with_offset(2, size_of::<Recipe>()),
                with_offset(3, size_of::<Run>()),
            ],
        });
        let module = shader(device, "visual effects", SHADER);
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("visual effects"),
            bind_group_layouts: &[
                Some(layouts[0]),
                Some(layouts[1]),
                Some(layouts[2]),
                Some(&layout),
            ],
            immediate_size: 0,
        });
        let pipelines = [samples, 1].map(|samples| {
            pipeline(
                device,
                PipelineInfo {
                    label: "visual effects",
                    layout: &whole,
                    module: &module,
                    vs: "vs",
                    fs: Some("fs"),
                    buffers: &[],
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR,
                        // What shines has an alpha of 0 and is added. The rest covers what is behind it.
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::REPLACE,
                        }),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                    depth: Some(wgpu::DepthStencilState {
                        format: DEPTH,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    samples,
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    cull: None,
                    front: wgpu::FrontFace::Ccw,
                    constants: &[],
                },
            )
        });
        let pictures = upload(device, queue);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let recipes = buffer(device, 16 * MAX_LAYERS * RECIPE);
        let runs = buffer(device, 64 * RUN);
        let group = group(device, &layout, &pictures, &sampler, &recipes, &runs);
        Self {
            pipelines,
            layout,
            pictures,
            sampler,
            recipes,
            runs,
            group,
            known: vec![None; 16],
            room: 64,
            items: vec![],
            calls: vec![],
        }
    }

    pub fn set(&mut self, items: &[Item]) {
        self.items.clear();
        self.items.extend_from_slice(items);
    }

    fn place(&self, e: &Arc<Effect>) -> Option<usize> {
        self.known
            .iter()
            .position(|k| k.as_ref().is_some_and(|k| Arc::ptr_eq(&k.0, e)))
    }

    /// Find a place for every effect that is played. Those that aren't any more make room. Gives back the new ones.
    fn know(&mut self) -> Vec<(usize, Arc<Effect>)> {
        let mut fresh = vec![];
        for n in 0..self.items.len() {
            let e = self.items[n].effect.clone();
            if self.place(&e).is_some() {
                continue;
            }
            let free = self.known.iter().position(|k| {
                k.as_ref()
                    .is_none_or(|(e, _)| !self.items.iter().any(|i| Arc::ptr_eq(&i.effect, e)))
            });
            let p = free.unwrap_or(self.known.len());
            if p == self.known.len() {
                self.known.push(None);
            }
            self.known[p] = Some((e.clone(), e.bounds()));
            fresh.push((p, e));
        }
        fresh
    }

    /// Work out what can be seen. `pixel` is how wide half a pixel is, a metre away.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        eye: Vec3,
        pixel: f32,
        sees: impl Fn(Vec4) -> bool,
    ) {
        self.calls.clear();
        if self.items.is_empty() {
            return;
        }
        let mut fresh = self.know();
        let mut seen: Vec<(f32, usize, &Item)> = vec![];
        for i in &self.items {
            let Some(place) = self.place(&i.effect) else {
                continue;
            };
            let Some((_, (mid, radius))) = &self.known[place] else {
                continue;
            };
            let (mut mid, mut radius) = (i.at + i.rot * *mid * i.size, radius * i.size);
            if let Some(last) = i.path.last() {
                // All around its way.
                let half = (last.truncate() - i.at) * 0.5;
                (mid, radius) = (mid + half, radius + half.length() * 1.5);
            }
            if let Some(g) = i.goal {
                let half = (g - i.at) * 0.5;
                (mid, radius) = (i.at + half, radius + half.length());
            }
            let far = mid.distance(eye);
            if sees(mid.extend(radius)) && radius > far * pixel {
                seen.push((far, place, i));
            }
        }
        // What is further away is covered by what is nearer.
        seen.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut runs: Vec<[u8; RUN]> = vec![];
        for (_, place, i) in seen {
            let mut path = [[0.0; 4]; PATH];
            for (to, from) in path.iter_mut().zip(&i.path) {
                *to = from.to_array();
            }
            for (n, l) in i.effect.layers.iter().enumerate() {
                for r in l.runs(&i.effect, i.age, i.stopped) {
                    let steps = if l.form == Form::Pictures { 1 } else { PIECES };
                    let data = Run {
                        at: i.at.extend(i.size).to_array(),
                        rot: (i.rot * i.effect.turned()).to_array(),
                        goal: i.goal.map_or([0.0; 4], |g| g.extend(1.0).to_array()),
                        time: [
                            i.age,
                            i.age - r.born,
                            r.step,
                            ((i.floor - i.at.y) / i.size).max(-1.0e3),
                        ],
                        tint: i.tint.extend(1.0).to_array(),
                        ids: [r.first, i.seed, i.path.len().min(PATH) as u32, steps],
                        path,
                    };
                    let mut bytes = [0; RUN];
                    bytes[..size_of::<Run>()].copy_from_slice(bytemuck::bytes_of(&data));
                    self.calls.push(Call {
                        recipe: ((place * MAX_LAYERS + n) * RECIPE) as u32,
                        run: (runs.len() * RUN) as u32,
                        corners: (steps + 1) * 2,
                        count: r.count,
                    });
                    runs.push(bytes);
                }
            }
        }
        let had = self.recipes.size() as usize;
        let needed = self.known.len() * MAX_LAYERS * RECIPE;
        let (more_recipes, more_runs) = (needed > had, runs.len() > self.room);
        if more_recipes {
            self.recipes = buffer(device, needed.next_power_of_two());
            fresh = self
                .known
                .iter()
                .enumerate()
                .filter_map(|(i, k)| Some((i, k.as_ref()?.0.clone())))
                .collect();
        }
        if more_runs {
            self.room = runs.len().next_power_of_two();
            self.runs = buffer(device, self.room * RUN);
        }
        if more_recipes || more_runs {
            self.group = group(
                device,
                &self.layout,
                &self.pictures,
                &self.sampler,
                &self.recipes,
                &self.runs,
            );
        }
        for (place, e) in fresh {
            for (n, l) in e.layers.iter().enumerate() {
                queue.write_buffer(
                    &self.recipes,
                    ((place * MAX_LAYERS + n) * RECIPE) as u64,
                    bytemuck::bytes_of(&recipe(l)),
                );
            }
        }
        if !runs.is_empty() {
            queue.write_buffer(&self.runs, 0, runs.as_flattened());
        }
    }

    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        [light, screen]: [&wgpu::BindGroup; 2],
        single: bool,
    ) {
        if self.calls.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipelines[single as usize]);
        pass.set_bind_group(1, light, &[]);
        pass.set_bind_group(2, screen, &[]);
        for c in &self.calls {
            pass.set_bind_group(3, &self.group, &[c.recipe, c.run]);
            pass.draw(0..c.corners, 0..c.count);
        }
    }
}

fn buffer(device: &wgpu::Device, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("visual effects"),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    pictures: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    recipes: &wgpu::Buffer,
    runs: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let part = |buffer, size: usize| {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: 0,
            size: wgpu::BufferSize::new(size as u64),
        })
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("visual effects"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(pictures),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: part(recipes, size_of::<Recipe>()),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: part(runs, size_of::<Run>()),
            },
        ],
    })
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let all = pictures::all();
    let levels = pictures::SIDE.ilog2() - 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pictures of effects"),
        size: wgpu::Extent3d {
            width: pictures::SIDE as u32,
            height: pictures::SIDE as u32,
            depth_or_array_layers: all.len() as u32,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, p) in all.iter().enumerate() {
        let (mut p, mut side) = (p.clone(), pictures::SIDE);
        for level in 0..levels {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &p,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side as u32 * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: side as u32,
                    height: side as u32,
                    depth_or_array_layers: 1,
                },
            );
            p = pictures::half(&p, side);
            side /= 2;
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

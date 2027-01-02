//! Puts drawings (`drawing.rs`) into the picture: bent by their bones, with hair and cloth that lags behind and eyes that blink.
//!
//! Everything lies in buffers that stay on the graphics card. Per frame only where the bones are is sent, and only for what can be seen.

use crate::assets::Model;
use crate::drawing::{COLORS, Corner};
use crate::render::{DrawItem, PipelineInfo, pipeline};
use crate::rig::Figure;
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3, Vec4};
use std::collections::HashMap;
use std::ops::Range;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Copy_ {
    pos: [f32; 4],
    rot: [f32; 4],
    size: [f32; 4],
    tint: [f32; 4],
    sway: [f32; 4],
    first: [u32; 4],
}

struct Kind {
    range: Range<u32>,
    base: i32,
    sheet: wgpu::TextureView,
    relief: wgpu::TextureView,
    shadow: bool,
    group: Option<wgpu::BindGroup>,
    size: Vec3,
    figure: bool,
    first_color: u32,
    /// How far it reaches from its middle, in metres.
    reach: f32,
}

/// What moves by itself on one figure, between one frame and the next.
struct Loose {
    at: Vec3,
    lag: Vec2,
    speed: Vec2,
    left: bool,
    seen: u64,
}

pub struct Drawn {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    colors: wgpu::Buffer,
    copies: (wgpu::Buffer, usize),
    joints: (wgpu::Buffer, usize),
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pipelines: [wgpu::RenderPipeline; 2],
    /// By the number of the model.
    kinds: HashMap<usize, Kind>,
    items: Vec<(DrawItem, Option<Figure>)>,
    loose: HashMap<u32, Loose>,
    draws: Vec<(usize, Range<u32>)>,
    /// The same for each shadow map that is drawn in this frame, by its number.
    casts: Vec<(usize, Vec<(usize, Range<u32>)>)>,
    caster: wgpu::RenderPipeline,
    /// Places of drawings that move, and when their shadows were last drawn.
    stirred: Vec<Vec4>,
    shaded: f32,
    last: f32,
    frame: u64,
}

const HDR: wgpu::TextureFormat = crate::render::HDR;

fn list(device: &wgpu::Device, bytes: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("drawn"),
        size: bytes as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Drawn {
    /// Nothing when no model is a drawing. `first` is the number of the first model.
    pub fn new(
        device: &wgpu::Device,
        [frame, light]: [&wgpu::BindGroupLayout; 2],
        module: &wgpu::ShaderModule,
        samples: u32,
        models: &[&Model],
        first: usize,
        sheet: &mut dyn FnMut(&image::RgbaImage, usize) -> wgpu::TextureView,
    ) -> Option<Self> {
        let (mut corners, mut indices, mut colors, mut kinds) = (
            Vec::<Corner>::new(),
            Vec::<u32>::new(),
            Vec::<Vec4>::new(),
            HashMap::new(),
        );
        for (i, m) in models.iter().enumerate() {
            let Some(d) = &m.drawing else { continue };
            let start = indices.len() as u32;
            kinds.insert(
                first + i,
                Kind {
                    range: start..start + d.indices.len() as u32,
                    base: corners.len() as i32,
                    sheet: sheet(&d.sheet, 0),
                    relief: sheet(&d.relief, 1),
                    shadow: d.shadow,
                    group: None,
                    size: m.size,
                    figure: d.figure,
                    first_color: colors.len() as u32,
                    reach: d
                        .corners
                        .iter()
                        .map(|c| Vec2::from(c.pos).length())
                        .fold(0.0, f32::max)
                        * if d.figure { 1.5 } else { 1.05 },
                },
            );
            corners.extend_from_slice(&d.corners);
            indices.extend_from_slice(&d.indices);
            colors.extend(d.colors.iter().flatten());
        }
        if kinds.is_empty() {
            return None;
        }
        colors.resize(colors.len().max(COLORS), Vec4::ONE);
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            count: None,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("drawn"),
            entries: &[
                storage(0),
                storage(1),
                storage(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    count: None,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    count: None,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    count: None,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                },
            ],
        });
        let own = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("drawn"),
            bind_group_layouts: &[Some(frame), Some(&layout), Some(light)],
            immediate_size: 0,
        });
        let dark = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("drawn shadow"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let vertices = wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Uint32x2, 5 => Float32x2],
        };
        let pipelines = [samples, 1].map(|samples| {
            pipeline(
                device,
                PipelineInfo {
                    label: "drawn",
                    layout: &own,
                    module,
                    vs: "vs",
                    fs: Some("fs"),
                    buffers: &[Some(vertices.clone())],
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                    depth: Some(wgpu::DepthStencilState {
                        format: crate::render::DEPTH,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    samples,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull: None,
                    front: wgpu::FrontFace::Ccw,
                    constants: &[],
                },
            )
        });
        let caster = pipeline(
            device,
            PipelineInfo {
                label: "drawn shadow",
                layout: &dark,
                module,
                vs: "vs",
                fs: Some("fs_shadow"),
                buffers: &[Some(vertices.clone())],
                targets: &[],
                depth: Some(wgpu::DepthStencilState {
                    format: crate::render::DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                samples: 1,
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull: None,
                front: wgpu::FrontFace::Ccw,
                constants: &[],
            },
        );
        let filled = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("drawn"),
                contents,
                usage,
            })
        };
        Some(Self {
            corners: filled(bytemuck::cast_slice(&corners), wgpu::BufferUsages::VERTEX),
            indices: filled(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            colors: filled(bytemuck::cast_slice(&colors), wgpu::BufferUsages::STORAGE),
            copies: (list(device, size_of::<Copy_>() * 16), 16),
            joints: (list(device, 48 * 64), 64),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 4,
                ..Default::default()
            }),
            layout,
            pipelines,
            kinds,
            items: vec![],
            loose: HashMap::new(),
            draws: vec![],
            casts: vec![],
            caster,
            stirred: vec![],
            shaded: f32::MIN,
            last: 0.0,
            frame: 0,
        })
    }

    pub fn is_one(&self, mesh: usize) -> bool {
        self.kinds.contains_key(&mesh)
    }

    pub fn set(&mut self, items: Vec<(DrawItem, Option<Figure>)>) {
        self.stirred.clear();
        for (i, (d, pose)) in items.iter().enumerate() {
            let k = &self.kinds[&d.mesh];
            let same = self.items.get(i).is_some_and(|(o, _)| {
                o.mesh == d.mesh && o.pos == d.pos && o.rot == d.rot && o.scale == d.scale
            });
            if k.shadow && (pose.is_some() || !same) {
                self.stirred
                    .push(d.pos.extend(k.reach * (d.scale / k.size).max_element()));
            }
        }
        self.items = items;
    }

    /// Whether it is time to draw the shadows of what moves again. More often than this can't be seen.
    pub fn moves(&mut self, time: f32) -> bool {
        let due = !self.stirred.is_empty() && (time - self.shaded).abs() > 1.0 / 90.0;
        if due {
            self.shaded = time;
        }
        due
    }

    /// Whether something that moves is in a shadow map.
    pub fn stirs(&self, sees: impl Fn(Vec4) -> bool) -> bool {
        self.stirred.iter().any(|b| sees(*b))
    }

    /// Before the scene is drawn. `sees` tells whether a ball is in the picture.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        eye: Vec3,
        turn: Quat,
        time: f32,
        sees: impl Fn(Vec4) -> bool,
        maps: &[(usize, impl Fn(Vec4) -> bool)],
    ) {
        let step = (time - self.last).clamp(0.0, 0.1);
        self.last = time;
        self.frame += 1;
        let (ahead, right) = (turn * Vec3::NEG_Z, turn * Vec3::X);
        // Figures stand upright and turn to the camera like a page.
        let flat = Vec3::new(ahead.x, 0.0, ahead.z).normalize_or(turn * Vec3::Y);
        let upright = Quat::from_rotation_y((-flat.x).atan2(-flat.z));
        let mut order: Vec<(f32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, (d, _))| {
                let k = &self.kinds[&d.mesh];
                let grown = (d.scale / k.size).max_element();
                sees(d.pos.extend(k.reach * grown)).then(|| ((d.pos - eye).dot(ahead), i))
            })
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (mut copies, mut joints) = (Vec::with_capacity(order.len()), Vec::<[Vec4; 3]>::new());
        self.draws.clear();
        self.casts.clear();
        // First what the camera sees, from the back to the front, then for each shadow map what stands in its light.
        let mut lists = vec![order.into_iter().map(|o| o.1).collect::<Vec<_>>()];
        for (_, sees) in maps {
            let mut list: Vec<usize> = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, (d, _))| {
                    let k = &self.kinds[&d.mesh];
                    k.shadow && sees(d.pos.extend(k.reach * (d.scale / k.size).max_element()))
                })
                .map(|(i, _)| i)
                .collect();
            list.sort_by_key(|i| self.items[*i].0.mesh);
            lists.push(list);
        }
        let mut posed = HashMap::<usize, (u32, u32)>::new();
        for (list, i) in lists
            .iter()
            .enumerate()
            .flat_map(|(n, l)| l.iter().map(move |i| (n, *i)))
        {
            let (d, pose) = &self.items[i];
            let k = &self.kinds[&d.mesh];
            let seed = (d.seed.wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32;
            let l = self.loose.entry(d.seed).or_insert(Loose {
                at: d.pos,
                lag: Vec2::ZERO,
                speed: Vec2::ZERO,
                left: false,
                seen: 0,
            });
            let again = l.seen == self.frame;
            if l.seen + 1 < self.frame || l.at.distance(d.pos) > 0.3 + 45.0 * step {
                (l.at, l.lag, l.speed) = (d.pos, Vec2::ZERO, Vec2::ZERO);
            }
            l.seen = self.frame;
            if step > 0.0 && !again {
                let by = (d.pos - l.at) / step;
                l.at = d.pos;
                let goal = (-Vec2::new(by.dot(right), by.y) * 0.05).clamp_length_max(0.42);
                for _ in 0..4 {
                    let h = step / 4.0;
                    l.speed += ((goal - l.lag) * 70.0 - l.speed * 8.5) * h;
                    l.lag += l.speed * h;
                }
            }
            let mut size = d.scale / k.size;
            let mut rot = d.rot;
            if k.figure {
                let side = (d.rot * Vec3::Z).dot(right);
                if side.abs() > 0.15 {
                    l.left = side < 0.0;
                }
                if l.left {
                    size.x = -size.x;
                }
                rot = upright;
            }
            let blink = {
                let every = 3.1 + seed * 1.9;
                let t = (time + seed * 40.0) % every;
                // Now and then twice in a row.
                let t = if t > 0.26 && t < 0.52 && ((time + seed * 40.0) / every) as u32 % 3 == 0 {
                    t - 0.26
                } else {
                    t
                };
                if t < 0.2 {
                    1.0 - 0.92 * (t / 0.2 * std::f32::consts::PI).sin().powf(0.6)
                } else {
                    1.0
                }
            };
            let look =
                (time * 0.43 + seed * 9.0).sin() * 0.6 + (time * 0.19 + seed * 31.0).sin() * 0.4;
            let lag = Vec2::new(l.lag.x * size.x.signum(), l.lag.y);
            let tint = d.tint.map_or(Vec3::ONE, |t| t.linear());
            let (first, count) = *posed.entry(i).or_insert_with(|| {
                let first = joints.len() as u32;
                (
                    first,
                    pose.as_ref().map_or(0, |p| {
                        joints.extend_from_slice(p);
                        p.len() as u32
                    }),
                )
            });
            let n = copies.len() as u32;
            copies.push(Copy_ {
                pos: d.pos.extend(d.glow.max(0.0)).to_array(),
                rot: rot.to_array(),
                size: size.extend(blink).to_array(),
                tint: tint.extend(1.0).to_array(),
                sway: [lag.x, lag.y, seed * 60.0, if k.figure { look } else { 0.0 }],
                first: [first, count, k.first_color, d.face as u32],
            });
            let draws = if list == 0 {
                &mut self.draws
            } else {
                let map = maps[list - 1].0;
                if self.casts.last().is_none_or(|c| c.0 != map) {
                    self.casts.push((map, vec![]));
                }
                &mut self.casts.last_mut().unwrap().1
            };
            match draws.last_mut() {
                Some((mesh, range)) if *mesh == d.mesh => range.end = n + 1,
                _ => draws.push((d.mesh, n..n + 1)),
            }
        }
        if self.frame % 600 == 0 {
            self.loose.retain(|_, l| l.seen + 600 > self.frame);
        }
        if copies.is_empty() {
            return;
        }
        let mut fresh = self.kinds.values().any(|k| k.group.is_none());
        if copies.len() > self.copies.1 {
            self.copies.1 = copies.len().next_power_of_two();
            self.copies.0 = list(device, self.copies.1 * size_of::<Copy_>());
            fresh = true;
        }
        if joints.len() > self.joints.1 {
            self.joints.1 = joints.len().next_power_of_two();
            self.joints.0 = list(device, self.joints.1 * 48);
            fresh = true;
        }
        if fresh {
            for k in self.kinds.values_mut() {
                let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
                k.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("drawn"),
                    layout: &self.layout,
                    entries: &[
                        entry(0, self.copies.0.as_entire_binding()),
                        entry(1, self.joints.0.as_entire_binding()),
                        entry(2, self.colors.as_entire_binding()),
                        entry(3, wgpu::BindingResource::TextureView(&k.sheet)),
                        entry(4, wgpu::BindingResource::Sampler(&self.sampler)),
                        entry(5, wgpu::BindingResource::TextureView(&k.relief)),
                    ],
                }));
            }
        }
        queue.write_buffer(&self.copies.0, 0, bytemuck::cast_slice(&copies));
        if !joints.is_empty() {
            queue.write_buffer(&self.joints.0, 0, bytemuck::cast_slice(&joints));
        }
    }

    /// The frame's own group is already in place 0.
    /// `light` holds the shadow maps.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, light: &wgpu::BindGroup, single: bool) {
        pass.set_bind_group(2, light, &[]);
        self.list(pass, &self.pipelines[single as usize], &self.draws);
    }

    /// What stands in the light of one shadow map.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass, map: usize) {
        if let Some((_, draws)) = self.casts.iter().find(|c| c.0 == map) {
            self.list(pass, &self.caster, draws);
        }
    }

    fn list(
        &self,
        pass: &mut wgpu::RenderPass,
        how: &wgpu::RenderPipeline,
        draws: &[(usize, Range<u32>)],
    ) {
        if draws.is_empty() {
            return;
        }
        pass.set_pipeline(how);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (mesh, copies) in draws {
            let k = &self.kinds[mesh];
            pass.set_bind_group(1, k.group.as_ref(), &[]);
            pass.draw_indexed(k.range.clone(), k.base, copies.clone());
        }
    }
}

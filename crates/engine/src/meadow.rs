//! Grass that grows by itself wherever the ground is made of grass, for scenes whose look asks for it.
//!
//! A map of the ground from above is drawn when the camera has gone far enough or when things have changed. The blades are made on the
//! graphics card in patches around the camera (`shaders/meadow.wgsl`). Here it is only worked out which patches can be seen, and how many blades each needs.

use crate::look::Environment;
use crate::render::{DEPTH, HDR, ORDER, PipelineInfo, VERTICES, buffer_entry, pipeline};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// Half the width of the map in metres, and its dots.
const HALF: f32 = 60.0;
const DOTS: u32 = 1024;
/// Metres between the lowest and the highest ground on the map.
const DEEP: f32 = 160.0;
/// How far the camera may go before the map is drawn again.
const ROAM: f32 = 9.0;
/// Width of a patch in metres.
const PATCH: f32 = 4.0;
const PATCHES: usize = 1024;
pub const PUSHERS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Data {
    at: [f32; 4],
    look: [f32; 4],
    tip: [f32; 4],
    more: [f32; 4],
    pushers: [[f32; 4]; PUSHERS],
}

pub struct Meadow {
    ground: wgpu::RenderPipeline,
    cover: wgpu::RenderPipeline,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    depth_group: wgpu::BindGroup,
    data: wgpu::Buffer,
    patches: wgpu::Buffer,
    group: wgpu::BindGroup,
    layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    /// One for each number of samples and with or without shafts of light.
    blades: Vec<((u32, bool), wgpu::RenderPipeline)>,
    /// The middle of the map. Nothing while there is none.
    at: Option<Vec3>,
    most: u32,
    /// Which patches show, and how many blades they have.
    draws: Vec<u32>,
}

impl Meadow {
    /// `layouts` are those of the frame, the light and the screen.
    pub fn new(
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        module: wgpu::ShaderModule,
    ) -> Self {
        use wgpu::ShaderStages as S;
        let texture = |binding, sample_type, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            count: None,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        };
        let own = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meadow"),
            entries: &[
                buffer_entry(0, S::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                buffer_entry(
                    1,
                    S::VERTEX,
                    wgpu::BufferBindingType::Storage { read_only: true },
                ),
                texture(
                    2,
                    wgpu::TextureSampleType::Float { filterable: false },
                    S::VERTEX,
                ),
                texture(3, wgpu::TextureSampleType::Depth, S::VERTEX),
            ],
        });
        let depth_only = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[texture(0, wgpu::TextureSampleType::Depth, S::FRAGMENT)],
        });
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("meadow"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        const FLAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
        let map = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: DOTS,
                        height: DOTS,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let (color, depth) = (map("ground colour", FLAT), map("ground height", DEPTH));
        let from_above =
            |label, groups: &[Option<&wgpu::BindGroupLayout>], fs, write_mask, depth| {
                pipeline(
                    device,
                    PipelineInfo {
                        label,
                        layout: &layout(groups),
                        module: &module,
                        vs: "vs_ground",
                        fs: Some(fs),
                        buffers: &[Some(VERTICES), Some(ORDER)],
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FLAT,
                            blend: None,
                            write_mask,
                        })],
                        depth,
                        samples: 1,
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull: None,
                        front: wgpu::FrontFace::Ccw,
                        constants: &[],
                    },
                )
            };
        let highest = wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        };
        let ground = from_above(
            "ground",
            &[Some(layouts[0])],
            "fs_ground",
            wgpu::ColorWrites::ALL,
            Some(highest),
        );
        let cover = from_above(
            "what lies on the ground",
            &[Some(layouts[0]), Some(&depth_only)],
            "fs_cover",
            wgpu::ColorWrites::ALPHA,
            None,
        );
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let data = buffer(
            "meadow",
            size_of::<Data>() as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        let patches = buffer(
            "patches",
            (PATCHES * 16) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        use wgpu::BindingResource::TextureView;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meadow"),
            layout: &own,
            entries: &[
                entry(0, data.as_entire_binding()),
                entry(1, patches.as_entire_binding()),
                entry(2, TextureView(&color)),
                entry(3, TextureView(&depth)),
            ],
        });
        let depth_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &depth_only,
            entries: &[entry(0, TextureView(&depth))],
        });
        let layout = layout(&[
            Some(layouts[0]),
            Some(layouts[1]),
            Some(layouts[2]),
            Some(&own),
        ]);
        Self {
            ground,
            cover,
            color,
            depth,
            depth_group,
            data,
            patches,
            group,
            layout,
            module,
            blades: vec![],
            at: None,
            most: 0,
            draws: vec![],
        }
    }

    /// The things on the ground have changed.
    pub fn touch(&mut self) {
        self.at = None;
    }

    /// The view from above that the map has to be drawn with now, if it is time for that. The last number is how high it is.
    pub fn due(&mut self, eye: Vec3) -> Option<(Mat4, f32)> {
        if self.at.is_some_and(|a| a.distance(eye) < ROAM) {
            return None;
        }
        // On whole dots, so that nothing shifts by a part of one.
        let dot = 2.0 * HALF / DOTS as f32;
        let at = Vec3::new(
            (eye.x / dot).round() * dot,
            eye.y.round(),
            (eye.z / dot).round() * dot,
        );
        self.at = Some(at);
        // x to the right, z down the picture, and the highest ground nearest.
        let top = at.y + DEEP * 0.5;
        let m = Mat4::from_cols(
            Vec4::new(1.0 / HALF, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0 / DEEP, 0.0),
            Vec4::new(0.0, -1.0 / HALF, 0.0, 0.0),
            Vec4::new(-at.x / HALF, at.z / HALF, top / DEEP, 1.0),
        );
        Some((m, DEEP))
    }

    /// Draw the map. `draw` puts either everything that may be grass or everything that may lie on it into the pass.
    pub fn draw_map(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        offset: u32,
        draw: impl Fn(&mut wgpu::RenderPass, bool),
    ) {
        for cover in [false, true] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ground"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if cover {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: (!cover).then_some(
                    wgpu::RenderPassDepthStencilAttachment {
                        view: &self.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    },
                ),
                ..Default::default()
            });
            pass.set_bind_group(0, frame, &[offset]);
            if cover {
                pass.set_bind_group(1, &self.depth_group, &[]);
            }
            pass.set_pipeline(if cover { &self.cover } else { &self.ground });
            draw(&mut pass, cover);
        }
    }

    /// Before the scene is drawn. `sees` tells whether a ball is in the picture, `pixel` how wide one is a metre away.
    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        look: &Environment,
        most: u32,
        eye: Vec3,
        pixel: f32,
        pushers: &[Vec4],
        sees: impl Fn(Vec4) -> bool,
        land: impl Fn(Vec2) -> Option<f32>,
    ) {
        let Some(at) = self.at else { return };
        self.most = ((most as f32 * look.grass.clamp(0.0, 1.0)) as u32).max(1);
        let far = HALF - ROAM - PATCH;
        let mut data = Data {
            at: [at.x, at.z, HALF, at.y + DEEP * 0.5],
            look: [look.grass_height, self.most as f32, far, DEEP],
            tip: look.grass_tip.linear().extend(pixel).to_array(),
            more: [PATCH, look.flowers, 0.0, 0.0],
            pushers: [[0.0; 4]; PUSHERS],
        };
        for (to, p) in data.pushers.iter_mut().zip(pushers) {
            *to = p.to_array();
        }
        queue.write_buffer(&self.data, 0, bytemuck::bytes_of(&data));
        let n = (far / PATCH).ceil() as i32;
        let home = (eye / PATCH).floor();
        let mut list: Vec<(f32, [f32; 4])> = vec![];
        for z in -n..=n {
            for x in -n..=n {
                let low = Vec3::new(
                    (home.x + x as f32) * PATCH,
                    0.0,
                    (home.z + z as f32) * PATCH,
                );
                let middle = low + Vec3::new(PATCH * 0.5, 0.0, PATCH * 0.5);
                // How far away it is on the ground. The height of the ground is only known where there is land, so elsewhere the test is a tall one.
                let near = ((middle.x - eye.x).hypot(middle.z - eye.z) - PATCH * 0.71).max(0.0);
                let tall = 3.0 + near * 0.5;
                let seen = || match land(Vec2::new(middle.x, middle.z)) {
                    Some(y) => sees(Vec4::new(middle.x, y, middle.z, PATCH * 1.3)),
                    None => [-tall, 0.0, tall].iter().any(|y| {
                        sees(Vec4::new(
                            middle.x,
                            eye.y - 1.0 + y,
                            middle.z,
                            PATCH * 0.75 + tall * 0.5,
                        ))
                    }),
                };
                if near < far && seen() {
                    list.push((near, [low.x, low.z, 0.0, 0.0]));
                }
            }
        }
        // From near to far, so that what is hidden costs little.
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        list.truncate(PATCHES);
        self.draws = list
            .iter()
            .map(|(near, _)| ((share(*near) * self.most as f32).ceil() as u32).min(self.most))
            .collect();
        let places: Vec<[f32; 4]> = list.into_iter().map(|p| p.1).collect();
        if !places.is_empty() {
            queue.write_buffer(&self.patches, 0, bytemuck::cast_slice(&places));
        }
    }

    /// Get ready for this way of drawing. The first time it takes a moment.
    pub fn ready(&mut self, device: &wgpu::Device, samples: u32, shafts: bool) {
        if self.blades.iter().any(|b| b.0 == (samples, shafts)) {
            return;
        }
        let blades = pipeline(
            device,
            PipelineInfo {
                label: "grass",
                layout: &self.layout,
                module: &self.module,
                vs: "vs_blade",
                fs: Some("fs_blade"),
                buffers: &[],
                targets: &[Some(HDR.into())],
                depth: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                samples,
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                cull: None,
                front: wgpu::FrontFace::Ccw,
                constants: &[("SHAFTS", shafts as u32 as f64), ("SHADOW_TAPS", 4.0)],
            },
        );
        self.blades.push(((samples, shafts), blades));
    }

    /// The groups of the frame, the light and the screen are already in place.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, samples: u32, shafts: bool) {
        let Some((_, blades)) = self
            .blades
            .iter()
            .find(|b| b.0 == (samples, shafts))
            .filter(|_| self.at.is_some())
        else {
            return;
        };
        pass.set_pipeline(blades);
        pass.set_bind_group(3, &self.group, &[]);
        for (i, count) in self.draws.iter().enumerate() {
            let first = i as u32 * self.most;
            pass.draw(0..7, first..first + count);
        }
    }

    /// Triangles and calls of the last picture.
    pub fn drawn(&self) -> (u32, u32) {
        (self.draws.iter().sum::<u32>() * 5, self.draws.len() as u32)
    }
}

/// How many of the blades are left at a distance. The shader works it out in the same way.
fn share(dist: f32) -> f32 {
    (7.0 / dist.max(7.0)).powf(1.45)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_thins_out_and_never_grows_again() {
        let all: Vec<f32> = (0..60).map(|d| share(d as f32)).collect();
        assert_eq!(all[0], 1.0);
        assert!(all.windows(2).all(|w| w[1] <= w[0]) && all[50] < 0.08);
    }
}

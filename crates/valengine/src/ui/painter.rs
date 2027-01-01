//! Brings the lists of the interface to the screen.
use super::fonts::{Fonts, SIDE};
use super::list::{Corner, List, Material};
use crate::render::gpu::{self, Look, Reads, see};
use crate::render::renderer::Renderer;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    screen: [f32; 2],
    letters: f32,
    pad: f32,
    m: Material,
}

/// The pictures that are read together, and the last frame that did it.
struct Together {
    group: BindGroup,
    used: u64,
}

pub struct Painter {
    layout: BindGroupLayout,
    numbers: BindGroup,
    plain: RenderPipeline,
    material: RenderPipeline,
    light: RenderPipeline,
    /// Never goes to the smaller sizes of a picture, as Dear ImGui does.
    sharp: Sampler,
    repeats: Sampler,
    letters: Texture,
    letters_view: TextureView,
    groups: HashMap<[TextureView; 4], Together>,
    /// What was drawn so far, for the blur.
    behind: Option<(Texture, TextureView)>,
    frame: u64,
}

impl Painter {
    pub fn new(v: &mut Renderer) -> Self {
        let device = v.device.clone();
        let (moving, numbers) = v.moving(size_of::<Numbers>() as u64);
        let layout = gpu::layout(
            &device,
            "interface",
            &[
                Reads::Picture,
                Reads::Picture,
                Reads::Picture,
                Reads::Picture,
                Reads::Mixes,
                Reads::Mixes,
            ],
        );
        let shader = gpu::shader(&device, "interface", include_str!("painter.wgsl"));
        let alpha = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        };
        let adds = BlendComponent {
            dst_factor: BlendFactor::One,
            ..alpha
        };
        let attributes = vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
        let look = |pixel, blend| {
            gpu::pipeline(
                &device,
                &Look {
                    name: "interface",
                    shader: &shader,
                    vertex: "vs",
                    pixel: Some(pixel),
                    groups: &[&moving, &layout],
                    buffers: &[VertexBufferLayout {
                        array_stride: size_of::<Corner>() as u64,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &attributes,
                    }],
                    targets: &[(v.format, Some(blend))],
                    depth: None,
                    strip: false,
                    cull: None,
                    unclipped: false,
                },
            )
        };
        let over = BlendState { alpha, ..gpu::OVER };
        let light = BlendState {
            color: adds,
            alpha: adds,
        };
        let side = SIDE as u32;
        let letters = device.create_texture(&TextureDescriptor {
            label: Some("letters"),
            size: Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rg8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            plain: look("ps", over),
            material: look("ps_material", over),
            light: look("ps_light", light),
            sharp: device.create_sampler(&SamplerDescriptor {
                label: Some("interface"),
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                lod_max_clamp: 0.0,
                ..Default::default()
            }),
            repeats: device.create_sampler(&SamplerDescriptor {
                label: Some("repeats"),
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            letters_view: letters.create_view(&Default::default()),
            letters,
            layout,
            numbers,
            groups: HashMap::new(),
            behind: None,
            frame: 0,
        }
    }

    /// Everything that was drawn on the screen so far, apart.
    fn copy(&mut self, v: &mut Renderer, window: &TextureView) -> TextureView {
        let from = v.shown(window).texture().clone();
        let size = from.size();
        let same = |t: &Texture| t.size() == size && t.format() == from.format();
        if !self.behind.as_ref().is_some_and(|(t, _)| same(t)) {
            let t = v.device.create_texture(&TextureDescriptor {
                label: Some("behind"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: from.format(),
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = t.create_view(&Default::default());
            self.behind = Some((t, view));
        }
        let Some((to, view)) = &self.behind else {
            return v.shared.nothing.clone();
        };
        v.encoder()
            .copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), size);
        view.clone()
    }

    /// The lists one over the other, after `Renderer::close`. Once per frame.
    pub fn draw(&mut self, v: &mut Renderer, window: &TextureView, fonts: &Fonts, lists: &[&List]) {
        self.frame += 1;
        if self.frame.is_multiple_of(256) {
            let now = self.frame;
            self.groups.retain(|_, g| now - g.used < 256);
        }
        fonts.fresh(|row, pixels| {
            let rows = (pixels.len() / SIDE) as u32;
            v.queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.letters,
                    mip_level: 0,
                    origin: Origin3d {
                        x: 0,
                        y: row as u32,
                        z: 0,
                    },
                    aspect: TextureAspect::All,
                },
                bytemuck::cast_slice(pixels),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(2 * SIDE as u32),
                    rows_per_image: None,
                },
                Extent3d {
                    width: SIDE as u32,
                    height: rows,
                    depth_or_array_layers: 1,
                },
            );
        });
        // the blur reads what is drawn, which needs its own copy of the image
        let (w, h) = v.screen_size();
        let mut pass: Option<RenderPass<'static>> = None;
        for list in lists.iter().filter(|l| !l.indices.is_empty()) {
            let corners = v.put_corners(&list.corners);
            let indices = v.put_corners(&list.indices);
            let buffer = v.frame_corners().clone();
            let mut last: Option<(Numbers, u32)> = None;
            let mut fresh = true;
            for d in list.draws.iter().filter(|d| d.count > 0) {
                let (l, t) = (d.clip[0].max(0.0), d.clip[1].max(0.0));
                let (r, b) = (d.clip[2].min(w), d.clip[3].min(h));
                if r <= l || b <= t {
                    continue;
                }
                let (l, t, r, b) = (l as u32, t as u32, r as u32, b as u32);
                if r <= l || b <= t {
                    continue;
                }
                let nothing = v.shared.nothing.clone();
                let mut more = match &d.more {
                    Some(m) => m.clone(),
                    None => [nothing.clone(), nothing.clone(), nothing],
                };
                if d.material.kind == 6.0 {
                    pass = None;
                    more[0] = self.copy(v, window);
                }
                let first = d.picture.as_ref().unwrap_or(&self.letters_view).clone();
                let [p, q, s] = more;
                let all = [first, p, q, s];
                let n = Numbers {
                    screen: [w, h],
                    letters: f32::from(u8::from(d.picture.is_none())),
                    pad: 0.0,
                    m: d.material,
                };
                let at = match &last {
                    Some((l, at)) if bytemuck::bytes_of(l) == bytemuck::bytes_of(&n) => *at,
                    _ => v.put(&n),
                };
                last = Some((n, at));
                if pass.is_none() {
                    pass = Some(v.interface(window));
                    fresh = true;
                }
                let Some(pass) = &mut pass else { continue };
                if std::mem::take(&mut fresh) {
                    let size = size_of_val(&list.corners[..]) as u64;
                    pass.set_vertex_buffer(0, buffer.slice(corners..corners + size));
                    let size = size_of_val(&list.indices[..]) as u64;
                    pass.set_index_buffer(
                        buffer.slice(indices..indices + size),
                        IndexFormat::Uint32,
                    );
                }
                let group = self.groups.entry(all).or_insert_with_key(|all| {
                    let [a, b, c, d] = all;
                    let what = [
                        see(a),
                        see(b),
                        see(c),
                        see(d),
                        BindingResource::Sampler(&self.sharp),
                        BindingResource::Sampler(&self.repeats),
                    ];
                    Together {
                        group: gpu::group(&v.device, "interface", &self.layout, &what),
                        used: 0,
                    }
                });
                group.used = self.frame;
                pass.set_pipeline(match d.material.kind {
                    0.0 => &self.plain,
                    9.0 => &self.light,
                    _ => &self.material,
                });
                pass.set_scissor_rect(l, t, r - l, b - t);
                pass.set_bind_group(0, &self.numbers, &[at]);
                pass.set_bind_group(1, &group.group, &[]);
                pass.draw_indexed(d.from..d.from + d.count, 0, 0..1);
            }
        }
    }
}

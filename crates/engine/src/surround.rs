//! Bounced light and reflections, worked out from small pictures taken all over the scene.
//!
//! A grid of probes holds how much light arrives from each side, and one cube holds what shiny things
//! reflect. They are renewed a few probes at a time after something has changed, and then left alone.

use crate::render::{Eye, FIRST_PROBE_EYE, NEAR, Quality};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const CAPTURE_FORMAT: wgpu::TextureFormat = FORMAT;
/// Probes in one go, and the size of each side of their pictures.
const BATCH: u32 = 16;
const TILE: u32 = 8;
/// About as many triangles as may be drawn for probes in one frame, so that no frame takes long.
const TRIANGLES: usize = 1_500_000;
/// Light goes around twice: from the lamps to a surface, to another, and to the eye.
const ROUNDS: u32 = 2;
const PAUSE: Duration = Duration::from_micros(1500);
pub const EYES: usize = (BATCH * 6 + 6) as usize;
const MOST_CELLS: u32 = 96;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GatherJob {
    first: u32,
    count: u32,
    tile: u32,
    pad: u32,
    cells: [u32; 4],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grid {
    pub min: Vec3,
    pub size: Vec3,
    pub spacing: f32,
    pub cells: [u32; 3],
}

impl Grid {
    /// Spread about `budget` probes evenly over a box.
    pub fn over(low: Vec3, high: Vec3, budget: usize) -> Self {
        let size = (high - low).max(Vec3::splat(0.5));
        let count = |spacing: f32| {
            (size / spacing)
                .ceil()
                .to_array()
                .map(|n| (n as u32 + 1).clamp(2, MOST_CELLS))
        };
        let mut spacing = 0.5;
        while count(spacing).iter().product::<u32>() as usize > budget {
            spacing *= 1.05;
        }
        Self {
            min: low,
            size,
            spacing,
            cells: count(spacing),
        }
    }
    fn count(&self) -> u32 {
        self.cells.iter().product()
    }
    fn at(&self, i: u32) -> Vec3 {
        let [x, y, _] = self.cells;
        let n = Vec3::new((i % x) as f32, (i / x % y) as f32, (i / (x * y)) as f32);
        self.min + self.size * n / (Vec3::from(self.cells.map(|c| c as f32)) - 1.0)
    }
}

/// Right, up and forward of each side of a cube: +X -X +Y -Y +Z -Z, as graphics cards order them.
const SIDES: [[Vec3; 3]; 6] = [
    [Vec3::NEG_Z, Vec3::Y, Vec3::X],
    [Vec3::Z, Vec3::Y, Vec3::NEG_X],
    [Vec3::X, Vec3::NEG_Z, Vec3::Y],
    [Vec3::X, Vec3::Z, Vec3::NEG_Y],
    [Vec3::X, Vec3::Y, Vec3::Z],
    [Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z],
];

fn eye(at: Vec3, side: usize, time: f32) -> Eye {
    let [r, u, f] = SIDES[side];
    let column = |i: usize| [r[i], u[i], 0.0, f[i]];
    Eye {
        view_proj: [
            column(0),
            column(1),
            column(2),
            [-r.dot(at), -u.dot(at), NEAR, -f.dot(at)],
        ],
        at: at.extend(time).to_array(),
    }
}

struct CubePass {
    pipeline: usize,
    group: wgpu::BindGroup,
    target: wgpu::TextureView,
}

pub struct Surround {
    pub grid: Grid,
    /// Red, green, blue, and which probes can be trusted.
    pub light: [wgpu::TextureView; 4],
    pub cube: wgpu::TextureView,
    pub cube_levels: u32,
    pub cube_at: Vec3,
    budget: usize,
    next: u32,
    left: u32,
    cube_due: bool,
    /// Do everything before the next frame, because what is there belongs to another scene.
    pub at_once: bool,
    pub ready: bool,
    last: Instant,
    pub updates: u64,

    gather_layout: wgpu::BindGroupLayout,
    gather: wgpu::ComputePipeline,
    gather_group: wgpu::BindGroup,
    gather_job: wgpu::Buffer,
    atlas: wgpu::TextureView,
    atlas_depth: wgpu::TextureView,
    raw_sides: Vec<wgpu::TextureView>,
    raw_depth: wgpu::TextureView,
    raw_size: u32,
    cube_pipelines: [wgpu::RenderPipeline; 2],
    cube_passes: Vec<CubePass>,
}

fn light_textures(device: &wgpu::Device, grid: &Grid) -> [wgpu::TextureView; 4] {
    let [width, height, depth] = grid.cells;
    std::array::from_fn(|_| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("bounced light"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: depth,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: FORMAT,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    })
}

fn gather_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    job: &wgpu::Buffer,
    atlas: &wgpu::TextureView,
    light: &[wgpu::TextureView; 4],
) -> wgpu::BindGroup {
    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: job.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(atlas),
        },
    ];
    entries.extend((2..).zip(light).map(|(binding, v)| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(v),
    }));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gather"),
        layout,
        entries: &entries,
    })
}

fn picture(
    device: &wgpu::Device,
    size: (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    crate::render::texture(device, "probe pictures", size, format, 1, true)
}

fn cube(device: &wgpu::Device, size: u32, levels: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("reflections"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}
fn cube_view(t: &wgpu::Texture, level: Option<u32>) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: level.unwrap_or(0),
        mip_level_count: level.map(|_| 1),
        ..Default::default()
    })
}
fn side_view(t: &wgpu::Texture, side: u32, level: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: side,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

impl Surround {
    pub fn new(device: &wgpu::Device, quality: Quality, linear: &wgpu::Sampler) -> Self {
        let budget = quality.probes();
        let grid = Grid::over(Vec3::splat(-1.0), Vec3::ONE, 8);
        let light = light_textures(device, &grid);
        let atlas = picture(device, (TILE * 6, TILE * BATCH), FORMAT);
        let atlas_depth = picture(
            device,
            (TILE * 6, TILE * BATCH),
            wgpu::TextureFormat::Depth32Float,
        );
        let compute = wgpu::ShaderStages::COMPUTE;
        let mut entries = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: compute,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: compute,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ];
        entries.extend((2..6).map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D3,
            },
            count: None,
        }));
        let gather_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gather"),
            entries: &entries,
        });
        let layout = |group: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            })
        };
        let gather = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("gather"),
            layout: Some(&layout(&gather_layout)),
            module: &crate::render::shader(device, "probes", include_str!("shaders/probes.wgsl")),
            entry_point: Some("gather"),
            compilation_options: Default::default(),
            cache: None,
        });
        let gather_job = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gather"),
            size: size_of::<GatherJob>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = gather_group(device, &gather_layout, &gather_job, &atlas, &light);

        // The cube: what was seen, its smaller copies, and the blurred levels for rough surfaces.
        let size = quality.cube_size();
        let raw_levels = size.ilog2() - 1;
        let levels = size.ilog2() - 2;
        let raw = cube(device, size, raw_levels);
        let clean = cube(device, size, levels);
        let frag = wgpu::ShaderStages::FRAGMENT;
        let filter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("reflections"),
            entries: &[
                crate::render::buffer_entry(0, frag, wgpu::BufferBindingType::Uniform),
                crate::render::tex_entry(1, wgpu::TextureViewDimension::Cube),
                crate::render::sampler_entry(2, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = crate::render::shader(
            device,
            "reflections",
            include_str!("shaders/prefilter.wgsl"),
        );
        let filter_layout_full = layout(&filter_layout);
        let cube_pipelines = ["fs_shrink", "fs"].map(|fs| {
            crate::render::pipeline(
                device,
                crate::render::PipelineInfo {
                    label: "reflections",
                    layout: &filter_layout_full,
                    module: &module,
                    vs: "vs",
                    fs: Some(fs),
                    buffers: &[],
                    targets: &[Some(FORMAT.into())],
                    depth: None,
                    samples: 1,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull: None,
                    front: wgpu::FrontFace::Ccw,
                    constants: &[],
                },
            )
        });
        let mut cube_passes = vec![];
        let mut add = |pipeline: usize,
                       source: &wgpu::TextureView,
                       side: u32,
                       rough: f32,
                       size: f32,
                       target| {
            let job = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&[f32::from_bits(side), rough, size, 0.0]),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &filter_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: job.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(linear),
                    },
                ],
            });
            cube_passes.push(CubePass {
                pipeline,
                group,
                target,
            });
        };
        for level in 1..raw_levels {
            let source = cube_view(&raw, Some(level - 1));
            for side in 0..6 {
                add(0, &source, side, 0.0, 0.0, side_view(&raw, side, level));
            }
        }
        let source = cube_view(&raw, None);
        for level in 0..levels {
            for side in 0..6 {
                add(
                    1,
                    &source,
                    side,
                    level as f32 / (levels - 1) as f32,
                    size as f32,
                    side_view(&clean, side, level),
                );
            }
        }
        Self {
            grid,
            light,
            cube: cube_view(&clean, None),
            cube_levels: levels,
            cube_at: Vec3::ZERO,
            budget,
            next: 0,
            left: 0,
            cube_due: false,
            at_once: true,
            ready: false,
            last: Instant::now(),
            updates: 0,
            gather_layout,
            gather,
            gather_group: group,
            gather_job,
            atlas,
            atlas_depth,
            raw_sides: (0..6).map(|s| side_view(&raw, s, 0)).collect(),
            raw_depth: picture(device, (size, size), wgpu::TextureFormat::Depth32Float),
            raw_size: size,
            cube_pipelines,
            cube_passes,
        }
    }

    /// Something has changed: go around again.
    pub fn touch(&mut self) {
        self.left = self.grid.count() * ROUNDS;
        self.cube_due = true;
    }

    /// Returns true when the textures are new ones.
    pub fn cover(&mut self, device: &wgpu::Device, low: Vec3, high: Vec3) -> bool {
        let grid = Grid::over(low, high, self.budget);
        if grid == self.grid {
            return false;
        }
        let same_cells = grid.cells == self.grid.cells;
        self.grid = grid;
        self.next = 0;
        self.at_once = true;
        self.touch();
        if same_cells {
            return false;
        }
        self.ready = false;
        self.light = light_textures(device, &self.grid);
        self.gather_group = gather_group(
            device,
            &self.gather_layout,
            &self.gather_job,
            &self.atlas,
            &self.light,
        );
        true
    }

    pub fn busy(&self) -> bool {
        self.left > 0 || self.cube_due
    }
    /// Is it time for a few more probes?
    pub fn due(&self) -> bool {
        self.busy() && (self.at_once || self.last.elapsed() >= PAUSE)
    }

    /// The eyes of the next few probes, or of the reflections once all probes are done.
    /// `look` finds what six eyes with this many pixels to a side see, and tells how many triangles that is.
    pub fn plan(&self, time: f32, mut look: impl FnMut(&[Eye], u32) -> usize) -> Vec<Eye> {
        let six = |at: Vec3| (0..6).map(|s| eye(at, s, time)).collect::<Vec<_>>();
        if self.left == 0 {
            let list = if self.cube_due {
                six(self.cube_at)
            } else {
                vec![]
            };
            if !list.is_empty() {
                look(&list, self.raw_size);
            }
            return list;
        }
        let (mut list, mut work) = (vec![], 0);
        for i in self.next..self.grid.count().min(self.next + BATCH) {
            let eyes = six(self.grid.at(i));
            let more = look(&eyes, TILE);
            list.extend(eyes);
            work += more;
            // The next one is likely to be as much work.
            if work + more > TRIANGLES {
                break;
            }
        }
        list
    }

    /// Draw what was planned. `draw` draws the scene for the eye with this number, whose place in the buffer comes second.
    pub fn step(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        eyes: &wgpu::Buffer,
        list: &[Eye],
        draw: &dyn Fn(&mut wgpu::RenderPass, usize, usize),
    ) {
        self.last = Instant::now();
        self.updates += 1;
        for (i, e) in list.iter().enumerate() {
            queue.write_buffer(
                eyes,
                ((FIRST_PROBE_EYE + i) * 256) as u64,
                bytemuck::bytes_of(e),
            );
        }
        let clear = wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            store: wgpu::StoreOp::Store,
        };
        if self.left > 0 {
            let total = self.grid.count();
            let count = list.len() as u32 / 6;
            queue.write_buffer(
                &self.gather_job,
                0,
                bytemuck::bytes_of(&GatherJob {
                    first: self.next,
                    count,
                    tile: TILE,
                    pad: 0,
                    cells: [
                        self.grid.cells[0],
                        self.grid.cells[1],
                        self.grid.cells[2],
                        0,
                    ],
                }),
            );
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("probes"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.atlas,
                        depth_slice: None,
                        resolve_target: None,
                        ops: clear,
                    })],
                    depth_stencil_attachment: Some(depth(&self.atlas_depth)),
                    ..Default::default()
                });
                for i in 0..list.len() {
                    let (x, y) = (i as u32 % 6 * TILE, i as u32 / 6 * TILE);
                    pass.set_viewport(x as f32, y as f32, TILE as f32, TILE as f32, 0.0, 1.0);
                    pass.set_scissor_rect(x, y, TILE, TILE);
                    draw(&mut pass, i, FIRST_PROBE_EYE + i);
                }
            }
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.gather);
            pass.set_bind_group(0, &self.gather_group, &[]);
            pass.dispatch_workgroups(count, 1, 1);
            drop(pass);
            self.next += count;
            self.left = self.left.saturating_sub(count);
            if self.next == total {
                self.next = 0;
                self.ready = true;
            }
            return;
        }
        if std::mem::take(&mut self.cube_due) {
            for (i, view) in self.raw_sides.iter().enumerate() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("reflections"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: clear,
                    })],
                    depth_stencil_attachment: Some(depth(&self.raw_depth)),
                    ..Default::default()
                });
                pass.set_viewport(
                    0.0,
                    0.0,
                    self.raw_size as f32,
                    self.raw_size as f32,
                    0.0,
                    1.0,
                );
                draw(&mut pass, i, FIRST_PROBE_EYE + i);
            }
            for p in &self.cube_passes {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("reflections"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &p.target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: clear,
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.cube_pipelines[p.pipeline]);
                pass.set_bind_group(0, &p.group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

fn depth(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(0.0),
            store: wgpu::StoreOp::Discard,
        }),
        stencil_ops: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_fills_its_box_and_keeps_to_the_budget() {
        for (low, high) in [
            (Vec3::ZERO, Vec3::new(20.0, 5.0, 12.0)),
            (Vec3::splat(-150.0), Vec3::splat(150.0)),
            (Vec3::ZERO, Vec3::ZERO),
        ] {
            let g = Grid::over(low, high, 1600);
            assert!(g.count() <= 1600 && g.count() >= 8);
            assert!((g.at(0) - low).length() < 0.001);
            assert!((g.at(g.count() - 1) - (low + g.size)).length() < 0.01);
        }
    }

    #[test]
    fn cube_sides_see_what_lies_in_front_of_them() {
        for (i, [right, up, forward]) in SIDES.into_iter().enumerate() {
            let at = Vec3::new(1.0, 2.0, 3.0);
            let e = eye(at, i, 0.0);
            let p = glam::Mat4::from_cols_array_2d(&e.view_proj)
                * (at + forward * 2.0 + right + up * 0.5).extend(1.0);
            assert!(
                (p.x / p.w - 0.5).abs() < 1e-5
                    && (p.y / p.w - 0.25).abs() < 1e-5
                    && (p.w - 2.0).abs() < 1e-5
            );
        }
    }
}

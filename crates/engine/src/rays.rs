//! What the graphics card needs to follow rays: every shape once, and where each object stands.
//! Only made while ray tracing is on.

use crate::render::{Part, Placed, Skin, Vertices};
use glam::{Mat3, Quat, Vec3, Vec4Swizzles};
use wgpu::util::DeviceExt;

/// How many different pictures rays can see. Anything after that looks plain.
pub const PICTURES: u32 = 256;
pub const FEATURES: wgpu::Features = wgpu::Features::EXPERIMENTAL_RAY_QUERY
    .union(wgpu::Features::TEXTURE_BINDING_ARRAY)
    .union(wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING);

pub struct Rays {
    shapes: Vec<wgpu::Blas>,
    sizes: Vec<Vec<wgpu::BlasTriangleGeometrySizeDescriptor>>,
    tlas: wgpu::Tlas,
    room: usize,
    used: usize,
    stretches: wgpu::Buffer,
    /// The first stretch of each shape.
    starts: Vec<u32>,
    owners: wgpu::Buffer,
    /// Shapes have to be built, not only places.
    new: bool,
    moved: bool,
}

impl Rays {
    pub fn layout_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
        let entry = |binding, ty, count| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count,
        };
        let list = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        vec![
            entry(
                4,
                wgpu::BindingType::AccelerationStructure {
                    vertex_return: false,
                },
                None,
            ),
            entry(5, list, None),
            entry(6, list, None),
            entry(7, list, None),
            entry(8, list, None),
            entry(9, picture, std::num::NonZeroU32::new(PICTURES)),
        ]
    }

    pub fn new(device: &wgpu::Device, meshes: &[Vec<Part>], skins: &[Skin], corners: u32) -> Self {
        let (mut starts, mut stretches, mut shapes, mut sizes) =
            (vec![], Vec::<[u32; 4]>::new(), vec![], vec![]);
        for parts in meshes {
            starts.push(stretches.len() as u32);
            let size: Vec<_> = parts
                .iter()
                .map(|p| {
                    let own = p.skin.filter(|s| !skins.get(*s).is_some_and(|s| s.living));
                    let skin = own.and_then(|s| skins.get(s));
                    stretches.push([
                        p.range.start,
                        p.base as u32,
                        own.filter(|s| *s < PICTURES as usize)
                            .map_or(0, |s| s as u32 + 1),
                        skin.map_or(1.0f32, |s| s.tile).to_bits(),
                    ]);
                    let solid = !skin.is_some_and(|s| s.cutout);
                    wgpu::BlasTriangleGeometrySizeDescriptor {
                        vertex_format: wgpu::VertexFormat::Float32x3,
                        vertex_count: corners - p.base as u32,
                        index_format: Some(wgpu::IndexFormat::Uint32),
                        index_count: Some(p.range.len() as u32),
                        flags: if solid {
                            wgpu::AccelerationStructureGeometryFlags::OPAQUE
                        } else {
                            wgpu::AccelerationStructureGeometryFlags::empty()
                        },
                    }
                })
                .collect();
            shapes.push(device.create_blas(
                &wgpu::CreateBlasDescriptor {
                    label: Some("shape"),
                    flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
                    update_mode: wgpu::AccelerationStructureUpdateMode::Build,
                },
                wgpu::BlasGeometrySizeDescriptors::Triangles {
                    descriptors: size.clone(),
                },
            ));
            sizes.push(size);
        }
        let stretches = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stretches"),
            contents: bytemuck::cast_slice(&stretches),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let (tlas, owners) = Self::places(device, 256);
        Self {
            shapes,
            sizes,
            tlas,
            room: 256,
            used: 0,
            stretches,
            starts,
            owners,
            new: true,
            moved: true,
        }
    }

    fn places(device: &wgpu::Device, room: usize) -> (wgpu::Tlas, wgpu::Buffer) {
        (
            device.create_tlas(&wgpu::CreateTlasDescriptor {
                label: Some("things"),
                max_instances: room as u32,
                flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            }),
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("owners"),
                size: room as u64 * 16,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        )
    }

    /// Put everything in its place. True when what the shader reads has to be connected again.
    pub fn place(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        things: &[Placed],
        skins: &[Skin],
    ) -> bool {
        let grown = things.len() > self.room;
        if grown {
            self.room = things.len().next_power_of_two();
            (self.tlas, self.owners) = Self::places(device, self.room);
            self.used = 0;
        }
        let owners: Vec<[u32; 4]> = things
            .iter()
            .map(|t| {
                let skin = t.skin.filter(|s| *s < PICTURES as usize);
                [
                    self.starts[t.mesh],
                    skin.map_or(0, |s| s as u32 + 1),
                    t.skin
                        .and_then(|s| skins.get(s))
                        .map_or(1.0f32, |s| s.tile)
                        .to_bits(),
                    0,
                ]
            })
            .collect();
        if !owners.is_empty() {
            queue.write_buffer(&self.owners, 0, bytemuck::cast_slice(&owners));
        }
        for i in 0..things.len().max(self.used) {
            self.tlas[i] = things.get(i).map(|t| {
                let turned = Mat3::from_quat(Quat::from_array(t.gpu.rot))
                    * Mat3::from_diagonal(glam::Vec4::from_array(t.gpu.scale_glow).xyz());
                let at = Vec3::from_slice(&t.gpu.pos[..3]);
                let (r, p) = (turned.transpose(), at.to_array());
                let row = |v: Vec3, p: f32| [v.x, v.y, v.z, p];
                let rows = [
                    row(r.x_axis, p[0]),
                    row(r.y_axis, p[1]),
                    row(r.z_axis, p[2]),
                ];
                wgpu::TlasInstance::new(&self.shapes[t.mesh], bytemuck::cast(rows), i as u32, 0xff)
            });
        }
        self.used = things.len();
        self.moved = true;
        grown
    }

    /// Only does something after a change.
    /// `bent` are the shapes of figures that have another pose.
    pub fn build(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        v: &Vertices,
        meshes: &[Vec<Part>],
        bent: &[usize],
    ) {
        if !std::mem::take(&mut self.moved) && bent.is_empty() {
            return;
        }
        let new = std::mem::take(&mut self.new);
        let entries: Vec<_> = self
            .shapes
            .iter()
            .zip(&self.sizes)
            .zip(meshes)
            .enumerate()
            .filter(|(i, _)| new || bent.contains(i))
            .map(|(_, ((blas, sizes), parts))| wgpu::BlasBuildEntry {
                blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(
                    sizes
                        .iter()
                        .zip(parts)
                        .map(|(size, p)| wgpu::BlasTriangleGeometry {
                            size,
                            vertex_buffer: &v.corners,
                            first_vertex: p.base as u32,
                            vertex_stride: size_of::<crate::mesh::Vertex>() as u64,
                            index_buffer: Some(&v.order),
                            first_index: Some(p.range.start),
                            transform_buffer: None,
                            transform_buffer_offset: None,
                        })
                        .collect(),
                ),
            })
            .collect();
        encoder.build_acceleration_structures(&entries, [&self.tlas]);
    }

    pub fn resources<'a>(
        &'a self,
        v: &'a Vertices,
        pictures: &'a [&'a wgpu::TextureView],
    ) -> Vec<wgpu::BindingResource<'a>> {
        vec![
            self.tlas.as_binding(),
            v.corners.as_entire_binding(),
            v.order.as_entire_binding(),
            self.stretches.as_entire_binding(),
            self.owners.as_entire_binding(),
            wgpu::BindingResource::TextureViewArray(pictures),
        ]
    }
}

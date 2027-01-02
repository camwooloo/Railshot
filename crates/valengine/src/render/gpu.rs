//! What every part that draws needs from the graphics card: how pipelines, pictures and numbers are made.
use crate::assets::materials::Texture;
use std::num::NonZeroU64;
use wgpu::*;

/// The image of the world, in linear light.
pub const WORLD: TextureFormat = TextureFormat::Rg11b10Ufloat;
/// What is drawn in the colors of the screen, before it goes back to the image of the world.
pub const SCREEN: TextureFormat = TextureFormat::Rgba16Float;
/// Its depth, 1 near and 0 far, and the mask of the weapon and the hands.
pub const DEPTH: TextureFormat = TextureFormat::Depth32FloatStencil8;
/// Without these, nothing can be drawn.
pub const NEEDS: Features = Features::TEXTURE_COMPRESSION_BC
    .union(Features::DEPTH32FLOAT_STENCIL8)
    .union(Features::RG11B10UFLOAT_RENDERABLE)
    .union(Features::DEPTH_CLIP_CONTROL);

/// Color over what is behind it, as much as its opacity says.
pub const OVER: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::SrcAlpha,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent::REPLACE,
};
/// Color that was already multiplied by its opacity.
pub const ADDED: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent::REPLACE,
};

/// How something is drawn: what Direct3D keeps in many small states.
#[derive(Clone)]
pub struct Look<'a> {
    pub name: &'a str,
    pub shader: &'a ShaderModule,
    pub vertex: &'a str,
    pub pixel: Option<&'a str>,
    pub groups: &'a [&'a BindGroupLayout],
    pub buffers: &'a [VertexBufferLayout<'a>],
    pub targets: &'a [(TextureFormat, Option<BlendState>)],
    pub depth: Option<DepthStencilState>,
    pub strip: bool,
    pub cull: Option<Face>,
    /// What is nearer than the image begins is kept, as flat as it gets.
    pub unclipped: bool,
}

/// Depth of the world. `writes`: hides what is behind it.
pub fn depth(writes: bool, compare: CompareFunction) -> Option<DepthStencilState> {
    Some(DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(writes),
        depth_compare: Some(compare),
        stencil: StencilState::default(),
        bias: DepthBiasState::default(),
    })
}

/// The number that is set for the pass is written in the mask, wherever the depth is.
pub fn marks() -> StencilState {
    let face = StencilFaceState {
        pass_op: StencilOperation::Replace,
        ..Default::default()
    };
    StencilState {
        front: face,
        back: face,
        read_mask: 255,
        write_mask: 255,
    }
}

/// One thing that a shader reads.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reads {
    /// Numbers at a place that changes from one draw to the next, with their size.
    Moving(u64),
    Numbers,
    List,
    Picture,
    /// Read point by point, without mixing.
    Points,
    Marks,
    Cube,
    Depth,
    Mixes,
    Compares,
}

/// A layout whose entries have the numbers 0, 1, 2…
pub fn layout(device: &Device, name: &str, reads: &[Reads]) -> BindGroupLayout {
    let picture = |sample_type, view_dimension| BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let buffer = |ty, moves, size| BindingType::Buffer {
        ty,
        has_dynamic_offset: moves,
        min_binding_size: size,
    };
    let mixed = TextureSampleType::Float { filterable: true };
    let entries: Vec<_> = reads
        .iter()
        .enumerate()
        .map(|(k, r)| BindGroupLayoutEntry {
            binding: k as u32,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: match r {
                Reads::Moving(size) => {
                    buffer(BufferBindingType::Uniform, true, NonZeroU64::new(*size))
                }
                Reads::Numbers => buffer(BufferBindingType::Uniform, false, None),
                Reads::List => buffer(BufferBindingType::Storage { read_only: true }, false, None),
                Reads::Picture => picture(mixed, TextureViewDimension::D2),
                Reads::Points => picture(
                    TextureSampleType::Float { filterable: false },
                    TextureViewDimension::D2,
                ),
                Reads::Marks => picture(TextureSampleType::Uint, TextureViewDimension::D2),
                Reads::Cube => picture(mixed, TextureViewDimension::Cube),
                Reads::Depth => picture(TextureSampleType::Depth, TextureViewDimension::D2),
                Reads::Mixes => BindingType::Sampler(SamplerBindingType::Filtering),
                Reads::Compares => BindingType::Sampler(SamplerBindingType::Comparison),
            },
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some(name),
        entries: &entries,
    })
}

/// The things for a layout, in the same order.
pub fn group(
    device: &Device,
    name: &str,
    layout: &BindGroupLayout,
    with: &[BindingResource],
) -> BindGroup {
    let entries: Vec<_> = with
        .iter()
        .enumerate()
        .map(|(k, r)| BindGroupEntry {
            binding: k as u32,
            resource: r.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some(name),
        layout,
        entries: &entries,
    })
}

pub fn see(view: &TextureView) -> BindingResource<'_> {
    BindingResource::TextureView(view)
}

pub fn shader(device: &Device, name: &str, text: &str) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some(name),
        source: ShaderSource::Wgsl(text.into()),
    })
}

pub fn pipeline(device: &Device, look: &Look) -> RenderPipeline {
    let groups: Vec<_> = look.groups.iter().map(|g| Some(*g)).collect();
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some(look.name),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let targets: Vec<_> = look
        .targets
        .iter()
        .map(|&(format, blend)| {
            Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            })
        })
        .collect();
    let buffers: Vec<_> = look.buffers.iter().map(|b| Some(b.clone())).collect();
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(look.name),
        layout: Some(&layout),
        vertex: VertexState {
            module: look.shader,
            entry_point: Some(look.vertex),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        primitive: PrimitiveState {
            topology: if look.strip {
                PrimitiveTopology::TriangleStrip
            } else {
                PrimitiveTopology::TriangleList
            },
            front_face: FrontFace::Cw,
            cull_mode: look.cull,
            unclipped_depth: look.unclipped,
            ..Default::default()
        },
        depth_stencil: look.depth.clone(),
        multisample: MultisampleState::default(),
        fragment: look.pixel.map(|pixel| FragmentState {
            module: look.shader,
            entry_point: Some(pixel),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// An image to draw on and to read from.
pub fn target(device: &Device, name: &str, format: TextureFormat, w: u32, h: u32) -> wgpu::Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(name),
        size: Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC
            | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// The samplers and the empty picture that many parts share.
pub struct Shared {
    /// How the textures of the game are read: by whatever draws a material of the game. Anisotropic even on Low: the menu of VALORANT has
    /// this apart from the quality of the textures. Without it, a surface seen at an angle reads a small mip, where the neighboring
    /// pieces of the texture run into each other: dark grooves turn wide and pale.
    pub game: Sampler,
    /// Smooth, without repeating.
    pub edge: Sampler,
    /// Nothing at all: what a shader reads where no texture is.
    pub nothing: TextureView,
}

impl Shared {
    pub fn new(device: &Device) -> Self {
        let sampler = |name, mode, anisotropy| {
            device.create_sampler(&SamplerDescriptor {
                label: Some(name),
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                lod_max_clamp: 1000.0,
                anisotropy_clamp: anisotropy,
                ..Default::default()
            })
        };
        Self {
            game: sampler("as the game", AddressMode::Repeat, 16),
            edge: sampler("edge", AddressMode::ClampToEdge, 1),
            // a new texture is all zero
            nothing: target(device, "nothing", TextureFormat::Rgba8Unorm, 1, 1)
                .create_view(&Default::default()),
        }
    }
}

fn format_of(t: &Texture) -> TextureFormat {
    match (t.format, t.srgb) {
        (1, true) => TextureFormat::Bc1RgbaUnormSrgb,
        (1, false) => TextureFormat::Bc1RgbaUnorm,
        (3, true) => TextureFormat::Bc3RgbaUnormSrgb,
        (3, false) => TextureFormat::Bc3RgbaUnorm,
        (4, _) => TextureFormat::Bc4RUnorm,
        (6 | 106, _) => TextureFormat::Bc6hRgbUfloat,
        (7, true) => TextureFormat::Bc7RgbaUnormSrgb,
        (7, false) => TextureFormat::Bc7RgbaUnorm,
        (61, _) => TextureFormat::R8Unorm,
        (56, _) => TextureFormat::R16Unorm,
        (87, true) => TextureFormat::Bgra8UnormSrgb,
        (87, false) => TextureFormat::Bgra8Unorm,
        (10 | 110, _) => TextureFormat::Rgba16Float,
        _ => TextureFormat::Bc5RgUnorm,
    }
}

/// A half, for the numbers from 0 to 1 only.
fn half(f: f32) -> u16 {
    let bits = f.to_bits();
    let power = (bits >> 23) as i32 - 112;
    if power <= 0 {
        0
    } else {
        ((power as u32) << 10 | (bits >> 13 & 1023)) as u16
    }
}

/// A texture of a file, with all its smaller images.
pub fn picture(device: &Device, queue: &Queue, t: &Texture) -> Option<TextureView> {
    let mut format = format_of(t);
    let halves;
    let mut t = t;
    if format == TextureFormat::R16Unorm
        && !device
            .features()
            .contains(Features::TEXTURE_FORMAT_16BIT_NORM)
    {
        format = TextureFormat::R16Float;
        let mut h = t.clone();
        for c in h.mips.iter_mut().flat_map(|m| m.as_chunks_mut::<2>().0) {
            *c = half(f32::from(u16::from_le_bytes(*c)) / 65535.0).to_le_bytes();
        }
        halves = h;
        t = &halves;
    }
    let (block, _) = format.block_dimensions();
    if t.mips.is_empty() || !t.w.is_multiple_of(block) || !t.h.is_multiple_of(block) {
        return None;
    }
    let cube = matches!(t.format, 106 | 110);
    let faces = if cube { 6 } else { 1 };
    let data: Vec<u8>;
    // one face after the other, each with all its images
    let all = if cube {
        let mut by_face = Vec::new();
        for f in 0..6 {
            for m in &t.mips {
                by_face.extend_from_slice(&m[m.len() / 6 * f..m.len() / 6 * (f + 1)]);
            }
        }
        data = by_face;
        &data
    } else {
        data = t
            .mips
            .iter()
            .enumerate()
            .flat_map(|(k, m)| {
                let (w, h) = t.size(k);
                let size = w.div_ceil(block)
                    * h.div_ceil(block)
                    * format.block_copy_size(None).unwrap_or(4);
                m[..size as usize].iter().copied()
            })
            .collect();
        &data
    };
    let texture = util::DeviceExt::create_texture_with_data(
        device,
        queue,
        &TextureDescriptor {
            label: None,
            size: Extent3d {
                width: t.w,
                height: t.h,
                depth_or_array_layers: faces,
            },
            mip_level_count: t.mips.len() as u32,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        util::TextureDataOrder::LayerMajor,
        all,
    );
    Some(texture.create_view(&TextureViewDescriptor {
        dimension: Some(if cube {
            TextureViewDimension::Cube
        } else {
            TextureViewDimension::D2
        }),
        ..Default::default()
    }))
}

pub fn buffer(device: &Device, name: &str, data: &[u8], usage: BufferUsages) -> Buffer {
    util::DeviceExt::create_buffer_init(
        device,
        &util::BufferInitDescriptor {
            label: Some(name),
            contents: data,
            usage,
        },
    )
}

/// A future that is ready at once, as all of them are outside of the web.
pub fn now<T>(f: impl Future<Output = T>) -> Option<T> {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

/// What went wrong since the scope began.
pub fn error_of(errors: ErrorScopeGuard) -> Option<String> {
    let e = now(errors.pop()).flatten()?;
    let mut why = e.to_string();
    let mut next = std::error::Error::source(&e);
    while let Some(e) = next {
        why = format!("{why}: {e}");
        next = e.source();
    }
    Some(why)
}

/// How a texture of a paint repeats: 1 and 2 stop it at its edges, 8 and 16 mirror it, 4 leaves its points as they are.
pub fn repeats(device: &Device, k: usize) -> Sampler {
    let way = |clamps, mirrors| {
        if k & clamps != 0 {
            AddressMode::ClampToEdge
        } else if k & mirrors != 0 {
            AddressMode::MirrorRepeat
        } else {
            AddressMode::Repeat
        }
    };
    let filter = if k & 4 != 0 {
        FilterMode::Nearest
    } else {
        FilterMode::Linear
    };
    device.create_sampler(&SamplerDescriptor {
        label: Some("paint"),
        address_mode_u: way(1, 8),
        address_mode_v: way(2, 16),
        address_mode_w: way(1, 8),
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: if k & 4 != 0 {
            MipmapFilterMode::Nearest
        } else {
            MipmapFilterMode::Linear
        },
        lod_max_clamp: 1000.0,
        anisotropy_clamp: if k & 4 != 0 { 1 } else { 16 },
        ..Default::default()
    })
}

/// What a shader reads where no cube is.
pub fn no_cube(device: &Device) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("no cube"),
            size: Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        })
}

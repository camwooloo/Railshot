//! A line of text in relief in the air, facing -x, with the first letter in another color. It exists in the world: it has depth,
//! perspective and stays behind bots and walls.
use crate::math::{Vec3, clamp};
use crate::render::gpu::{self, Look, Reads, see};
use crate::render::renderer::{Camera, Renderer, Target, camera_matrix};
use bytemuck::{Pod, Zeroable};
use rayon::prelude::*;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use wgpu::*;

/// The shape of the letters, in straight lines, with y down.
#[derive(Clone, Debug, Default)]
pub struct Letters {
    pub shapes: Vec<Vec<[f32; 2]>>,
    /// Width of the first letter.
    pub first: f32,
}

/// Turns the curves of a font into straight lines, for letters 1000 units high.
struct Pen<'a> {
    to: &'a mut Vec<Vec<[f32; 2]>>,
    x: f32,
    at: [f32; 2],
}

impl Pen<'_> {
    fn put(&mut self, p: [f32; 2]) {
        self.at = p;
        // whole units, as Windows gives them
        let p = [(p[0] + self.x).round(), (-p[1]).round()];
        if let Some(shape) = self.to.last_mut()
            && shape.last() != Some(&p)
        {
            shape.push(p);
        }
    }

    fn curve(&mut self, of: impl Fn(f32) -> [f32; 2]) {
        const STEPS: usize = 12;
        for k in 1..=STEPS {
            self.put(of(k as f32 / STEPS as f32));
        }
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.to.push(Vec::new());
        self.put([x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.put([x, y]);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let a = self.at;
        self.curve(|t| {
            let s = 1.0 - t;
            let (p, q, r) = (s * s, 2.0 * s * t, t * t);
            [p * a[0] + q * cx + r * x, p * a[1] + q * cy + r * y]
        });
    }

    fn curve_to(&mut self, cx: f32, cy: f32, dx: f32, dy: f32, x: f32, y: f32) {
        let a = self.at;
        self.curve(|t| {
            let s = 1.0 - t;
            let (p, q, r, u) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
            [
                p * a[0] + q * cx + r * dx + u * x,
                p * a[1] + q * cy + r * dy + u * y,
            ]
        });
    }

    fn close(&mut self) {}
}

impl Letters {
    /// `font`: a whole TrueType or OpenType file.
    pub fn of(font: &[u8], text: &str) -> Option<Self> {
        let font = FontRef::from_index(font, 0).ok()?;
        let (size, place) = (Size::new(1000.0), LocationRef::default());
        let (map, all) = (font.charmap(), font.outline_glyphs());
        let widths = font.glyph_metrics(size, place);
        let mut letters = Self::default();
        let mut x = 0.0;
        for (k, c) in text.chars().enumerate() {
            let id = map.map(c).unwrap_or_default();
            if let Some(shape) = all.get(id) {
                let mut pen = Pen {
                    to: &mut letters.shapes,
                    x,
                    at: [0.0; 2],
                };
                shape
                    .draw(DrawSettings::unhinted(size, place), &mut pen)
                    .ok()?;
            }
            x += widths.advance_width(id).unwrap_or(0.0).round();
            if k == 0 {
                letters.first = x;
            }
        }
        letters.shapes.retain(|c| c.len() >= 3);
        (!letters.shapes.is_empty()).then_some(letters)
    }

    /// From the font that every Windows has, and otherwise from `other`.
    pub fn of_windows(text: &str, other: &[u8]) -> Option<Self> {
        let folder = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        let file = std::path::Path::new(&folder).join("Fonts/segoeuib.ttf");
        let own = std::fs::read(file).ok();
        own.and_then(|font| Self::of(&font, text))
            .or_else(|| Self::of(other, text))
    }
}

/// How much of each pixel the letters cover, filled by rows with the "nonzero" rule.
fn fill(
    shapes: &[Vec<[f32; 2]>],
    [x0, y0]: [f32; 2],
    px: f32,
    py: f32,
    w: usize,
    h: usize,
) -> Vec<u8> {
    /// Rows per pixel.
    const S: usize = 4;
    let mut image = vec![0u8; w * h];
    image.par_chunks_mut(w).enumerate().for_each(|(row, to)| {
        let mut sum = vec![0f32; w];
        let mut crosses: Vec<(f32, i32)> = Vec::new();
        for k in row * S..(row + 1) * S {
            let y = y0 + (k as f32 + 0.5) / S as f32 / py;
            crosses.clear();
            for c in shapes {
                for (i, a) in c.iter().enumerate() {
                    let b = c[(i + 1) % c.len()];
                    if (a[1] <= y) != (b[1] <= y) {
                        let x = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                        crosses.push(((x - x0) * px, if a[1] < b[1] { 1 } else { -1 }));
                    }
                }
            }
            crosses.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut inside = 0;
            for two in crosses.windows(2) {
                inside += two[0].1;
                if inside == 0 {
                    continue;
                }
                let (a, b) = (
                    clamp(two[0].0, 0.0, w as f32),
                    clamp(two[1].0, 0.0, w as f32),
                );
                let mut x = a as usize;
                while x < w && (x as f32) < b {
                    sum[x] += 0f32.max(b.min((x + 1) as f32) - a.max(x as f32)) / S as f32;
                    x += 1;
                }
            }
        }
        for (to, sum) in to.iter_mut().zip(sum) {
            *to = (clamp(sum, 0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    });
    image
}

/// The image and all its smaller sizes, to avoid jagged edges from afar.
fn smaller_sizes(image: Vec<u8>, mut w: usize, mut h: usize) -> Vec<Vec<u8>> {
    let mut all = vec![image];
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let from = &all[all.len() - 1];
        let mut to = Vec::with_capacity(nw * nh);
        for y in 0..nh {
            for x in 0..nw {
                let at = |k: usize| {
                    from[(y * 2 + k / 2).min(h - 1) * w + (x * 2 + k % 2).min(w - 1)] as u32
                };
                to.push(((2 + at(0) + at(1) + at(2) + at(3)) / 4) as u8);
            }
        }
        all.push(to);
        (w, h) = (nw, nh);
    }
    all
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Corner {
    p: [f32; 3],
    /// Place in the image, -1 for the sides, and how much light.
    t: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    vp: [f32; 16],
    q: [f32; 4],
}

pub struct Sign {
    pipeline: RenderPipeline,
    numbers: BindGroup,
    reads: BindGroup,
    corners: Buffer,
    count: u32,
    boundary: f32,
}

impl Sign {
    /// `center`: middle of its back. Nothing without letters.
    pub fn new(
        v: &mut Renderer,
        letters: &Letters,
        center: Vec3,
        width: f32,
        relief: f32,
    ) -> Option<Self> {
        const W: usize = 2048;
        let shapes = &letters.shapes;
        let first = shapes.first()?.first()?;
        let (mut lo, mut hi) = (*first, *first);
        for p in shapes.iter().flatten() {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k] - 12.0);
                hi[k] = hi[k].max(p[k] + 12.0);
            }
        }
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        let h = ((W as f32 * size[1] / size[0]) as usize).max(4);
        let image = fill(shapes, lo, W as f32 / size[0], h as f32 / size[1], W, h);

        // Relief sides: a strip per outline segment. The front is a rectangle with the shape in the texture.
        let scale = width / size[0];
        let (my, mz) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
        let front = center.x - relief;
        let wy = |x: f32| center.y + (x - my) * scale;
        let wz = |y: f32| center.z - (y - mz) * scale;
        let mut corners = Vec::new();
        let mut put = |q: [Corner; 4]| corners.extend([0, 1, 2, 0, 2, 3].map(|k: usize| q[k]));
        for c in shapes {
            for (i, a) in c.iter().enumerate() {
                let b = c[(i + 1) % c.len()];
                let n = (b[0] - a[0]).hypot(b[1] - a[1]);
                if n < 1e-5 {
                    continue;
                }
                let light = 0.22 + 0.16 * (b[0] - a[0]).abs() / n;
                let at = |x: f32, p: &[f32; 2], light: f32| Corner {
                    p: [x, wy(p[0]), wz(p[1])],
                    t: [-1.0, 0.0, light],
                };
                put([
                    at(front, a, light),
                    at(front, &b, light),
                    at(center.x, &b, light * 0.5),
                    at(center.x, a, light * 0.5),
                ]);
            }
        }
        let at = |x: f32, y: f32, u: f32, v: f32| Corner {
            p: [front - 0.2, wy(x), wz(y)],
            t: [u, v, 1.0],
        };
        put([
            at(lo[0], lo[1], 0.0, 0.0),
            at(hi[0], lo[1], 1.0, 0.0),
            at(hi[0], hi[1], 1.0, 1.0),
            at(lo[0], hi[1], 0.0, 1.0),
        ]);

        let (layout, numbers) = v.moving(size_of::<Numbers>() as u64);
        let d = &v.device;
        let levels = smaller_sizes(image, W, h);
        let texture = util::DeviceExt::create_texture_with_data(
            d,
            &v.queue,
            &TextureDescriptor {
                label: Some("sign"),
                size: Extent3d {
                    width: W as u32,
                    height: h as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels.len() as u32,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::R8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            &levels.concat(),
        );
        let sampler = d.create_sampler(&SamplerDescriptor {
            label: Some("sign"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let reads = gpu::layout(d, "sign", &[Reads::Picture, Reads::Mixes]);
        let view = texture.create_view(&Default::default());
        let with = [see(&view), BindingResource::Sampler(&sampler)];
        let pipeline = gpu::pipeline(
            d,
            &Look {
                name: "sign",
                shader: &gpu::shader(d, "sign", include_str!("sign.wgsl")),
                vertex: "vs",
                pixel: Some("ps"),
                groups: &[&layout, &reads],
                buffers: &[VertexBufferLayout {
                    array_stride: size_of::<Corner>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                }],
                targets: &[(gpu::WORLD, Some(gpu::OVER))],
                depth: gpu::depth(true, CompareFunction::Greater),
                strip: false,
                cull: None,
                unclipped: false,
            },
        );
        Some(Self {
            pipeline,
            numbers,
            reads: gpu::group(d, "sign", &reads, &with),
            count: corners.len() as u32,
            corners: gpu::buffer(
                d,
                "sign",
                bytemuck::cast_slice(&corners),
                BufferUsages::VERTEX,
            ),
            boundary: wy(letters.first),
        })
    }

    pub fn draw(&self, v: &mut Renderer, cam: &Camera, exposure: f32, time: f32) {
        // it floats
        let up = (time * 0.9).sin() * 9.0;
        let at = v.put(&Numbers {
            vp: camera_matrix(cam, v.aspect()),
            q: [self.boundary, exposure.max(0.05), up, 0.0],
        });
        v.draw_on(Target::World);
        let pass = v.pass();
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.numbers, &[at]);
        pass.set_bind_group(1, &self.reads, &[]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(0..self.count, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_come_from_a_font() {
        let font = include_bytes!("../../../engine/src/menu/fonts/marcellus.ttf");
        let l = Letters::of(font, "oI").unwrap();
        // the ring has an inside
        assert!(l.shapes.len() >= 3 && l.first > 300.0);
        let all = || l.shapes.iter().flatten();
        // the second letter stands after the first, both on the line
        assert!(all().any(|p| p[0] > l.first) && all().all(|p| p[1] > -1000.0 && p[1] < 50.0));
        let image = fill(&l.shapes, [0.0, -1000.0], 0.1, 0.1, 200, 110);
        let middle = (l.first / 20.0) as usize;
        let row = |y: usize| &image[y * 200..][..200];
        assert_eq!(row(74)[middle], 0, "the inside of the o stays empty");
        assert!(row(74).contains(&255));
        assert!(Letters::of(font, " ").is_none() && Letters::of(b"no font", "a").is_none());
    }
}

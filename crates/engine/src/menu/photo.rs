//! Pictures of screens without a window or a graphics card, for AI tools and for the shelf of the designer.

use super::paint;
use super::values::Values;
use super::{Screen, run};
use egui::epaint::{ImageDelta, Primitive, Vertex};
use egui::{Color32, Pos2, Rect, TextureId, Ui, vec2};
use image::{Rgba, RgbaImage};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

type Pictures = HashMap<TextureId, (usize, usize, Vec<Color32>)>;

/// Draw an interface by hand. It runs three times, so that fonts and sizes have settled.
pub fn take(
    size: (u32, u32),
    behind: Option<&RgbaImage>,
    mut paint: impl FnMut(&mut Ui),
) -> RgbaImage {
    let ctx = egui::Context::default();
    // Icons of another window are no use here.
    railshot_front::look::forget();
    railshot_front::look::dress(&ctx);
    paint::dress(&ctx);
    let area = Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32));
    let mut pictures = Pictures::new();
    let mut shapes = vec![];
    for i in 0..3 {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(area),
                time: Some(i as f64),
                max_texture_side: Some(8192),
                ..Default::default()
            },
            |ui| paint(ui),
        );
        for (id, d) in out.textures_delta.set.drain() {
            d.into_iter().for_each(|d| receive(&mut pictures, id, d));
        }
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    let mut image = match behind {
        Some(b) => {
            image::imageops::resize(b, size.0, size.1, image::imageops::FilterType::Triangle)
        }
        None => backdrop(size),
    };
    railshot_front::look::forget();
    for job in ctx.tessellate(shapes, 1.0) {
        if let Primitive::Mesh(m) = job.primitive
            && let Some(t) = pictures.get(&m.texture_id)
        {
            let clip = job.clip_rect.intersect(area);
            for i in m.indices.chunks_exact(3) {
                triangle(
                    &mut image,
                    clip,
                    t,
                    [0, 1, 2].map(|k| &m.vertices[i[k] as usize]),
                );
            }
        }
    }
    image
}

/// Something like a place in a game, so that what lets it show through can be judged.
pub fn backdrop(size: (u32, u32)) -> RgbaImage {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    RgbaImage::from_fn(size.0, size.1, |x, y| {
        let (u, v) = (x as f32 / size.0 as f32, y as f32 / size.1 as f32);
        let hill = |k: f32, off: f32, high: f32| {
            high + 0.05 * (u * k + off).sin() + 0.03 * (u * k * 2.3 + off * 1.7).sin()
        };
        let mut c = mix(
            [88.0, 126.0, 168.0],
            [226.0, 196.0, 164.0],
            (v / 0.62).min(1.0),
        );
        for (k, off, high, color) in [
            (5.0, 1.0, 0.55, [112.0, 128.0, 146.0]),
            (8.0, 3.0, 0.66, [74.0, 98.0, 100.0]),
            (4.0, 5.2, 0.78, [44.0, 66.0, 56.0]),
        ] {
            if v > hill(k, off, high) {
                c = mix(
                    color,
                    [26.0, 34.0, 32.0],
                    ((v - high) * 1.6).clamp(0.0, 0.8),
                );
            }
        }
        Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255])
    })
}

fn receive(all: &mut Pictures, id: TextureId, d: ImageDelta) {
    let egui::ImageData::Color(image) = d.image;
    let [w, h] = image.resolution();
    match d.pos {
        None => drop(all.insert(id, (w, h, image.pixels().to_vec()))),
        Some([x, y]) => {
            if let Some((wide, _, pixels)) = all.get_mut(&id) {
                for row in 0..h {
                    pixels[(y + row) * *wide + x..][..w]
                        .copy_from_slice(&image.pixels()[row * w..][..w]);
                }
            }
        }
    }
}

fn triangle(
    image: &mut RgbaImage,
    clip: Rect,
    (tw, th, pixels): &(usize, usize, Vec<Color32>),
    [a, b, c]: [&Vertex; 3],
) {
    let cross = |p: Pos2, q: Pos2, r: Pos2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let whole = cross(a.pos, b.pos, c.pos);
    if whole.abs() < 1.0e-6 {
        return;
    }
    let r = Rect::from_points(&[a.pos, b.pos, c.pos]).intersect(clip);
    let (x0, x1, y0, y1) = (
        (r.left() - 0.5).ceil().max(0.0) as u32,
        (r.right() - 0.5).ceil().max(0.0) as u32,
        (r.top() - 0.5).ceil().max(0.0) as u32,
        (r.bottom() - 0.5).ceil().max(0.0) as u32,
    );
    let floats = |c: Color32| c.to_array().map(|v| v as f32);
    let (ca, cb, cc) = (floats(a.color), floats(b.color), floats(c.color));
    // Each pixel belongs to one of two neighbours: to the left and upper edges, as on a graphics card.
    let owns = |p: Pos2, q: Pos2| {
        let (p, q) = if whole > 0.0 { (p, q) } else { (q, p) };
        q.y < p.y || q.y == p.y && q.x > p.x
    };
    let keeps = [owns(b.pos, c.pos), owns(c.pos, a.pos), owns(a.pos, b.pos)];
    let plain = a.uv == b.uv && b.uv == c.uv;
    let texel = |x: isize, y: isize| {
        floats(
            pixels[y.clamp(0, *th as isize - 1) as usize * tw
                + x.clamp(0, *tw as isize - 1) as usize],
        )
    };
    for y in y0..y1.min(image.height()) {
        for x in x0..x1.min(image.width()) {
            let p = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            let w = [
                cross(b.pos, c.pos, p) / whole,
                cross(c.pos, a.pos, p) / whole,
                cross(a.pos, b.pos, p) / whole,
            ];
            if (0..3).any(|i| w[i] < 0.0 || w[i] == 0.0 && !keeps[i]) {
                continue;
            }
            let (u, v) = if plain {
                (a.uv.x, a.uv.y)
            } else {
                (
                    a.uv.x * w[0] + b.uv.x * w[1] + c.uv.x * w[2],
                    a.uv.y * w[0] + b.uv.y * w[1] + c.uv.y * w[2],
                )
            };
            let (fx, fy) = (u * *tw as f32 - 0.5, v * *th as f32 - 0.5);
            let (ix, iy) = (fx.floor(), fy.floor());
            let (tx, ty) = (fx - ix, fy - iy);
            let (ix, iy) = (ix as isize, iy as isize);
            let (p00, p10, p01, p11) = (
                texel(ix, iy),
                texel(ix + 1, iy),
                texel(ix, iy + 1),
                texel(ix + 1, iy + 1),
            );
            let mut s = [0.0; 4];
            for i in 0..4 {
                let t = (p00[i] * (1.0 - tx) + p10[i] * tx) * (1.0 - ty)
                    + (p01[i] * (1.0 - tx) + p11[i] * tx) * ty;
                s[i] = t * (ca[i] * w[0] + cb[i] * w[1] + cc[i] * w[2]) / 255.0;
            }
            let under = image.get_pixel_mut(x, y);
            for i in 0..3 {
                under[i] = (s[i] + under[i] as f32 * (1.0 - s[3] / 255.0))
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// A screen with its example values, as it is at rest.
pub fn of(
    s: &Screen,
    theme: &str,
    root: &Path,
    size: (u32, u32),
    behind: Option<&RgbaImage>,
    known: &(BTreeMap<String, String>, Values),
) -> RgbaImage {
    let area = Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32));
    take(size, behind, |ui| {
        drop(run::still(
            ui.painter(),
            area,
            s,
            theme,
            root,
            &known.0,
            &known.1,
            &[],
            1.0,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{READY, theme};

    /// Every ready-made screen in a theme. Writes them as files when MENU_PICTURES names a folder.
    #[test]
    fn ready_screens_can_be_seen() {
        let folder = std::env::var("MENU_PICTURES").ok();
        let only = std::env::var("MENU_ONLY").unwrap_or_default();
        let known = run::examples();
        let size = if folder.is_some() {
            (960, 540)
        } else {
            (320, 180)
        };
        for (i, r) in READY.iter().enumerate() {
            for (j, t) in theme::ALL.iter().enumerate() {
                let wanted = match &folder {
                    Some(_) => {
                        only.is_empty() && i % theme::ALL.len() == j
                            || only.split(',').any(|o| o == r.name || o == t.name)
                    }
                    None => i % theme::ALL.len() == j,
                };
                if wanted {
                    let p = of(
                        &r.screen().unwrap(),
                        t.name,
                        Path::new("no-project"),
                        size,
                        None,
                        &known,
                    );
                    let same = p
                        .pixels()
                        .zip(backdrop(size).pixels())
                        .filter(|(a, b)| a == b)
                        .count();
                    assert!(
                        same < p.pixels().len() * 999 / 1000,
                        "{} shows nothing",
                        r.name
                    );
                    if let Some(f) = &folder {
                        p.save(Path::new(f).join(format!("{}-{}.png", r.name, t.name)))
                            .unwrap();
                    }
                }
            }
        }
    }
}

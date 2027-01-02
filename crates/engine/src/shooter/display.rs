//! What the tactical shooter shows over the picture, made by ourselves: its symbols, the pictures of our guns and of the crew, its letters and the sounds of its menus.

use super::arms::{GUNS, KNIFE, Listener, crowd, hits};
use super::own::material_of;
use crate::assets::Model;
use crate::render::MATERIALS;
use crate::scene::{Material, Rgb};
use crate::surface::Surface;
use glam::{Mat3, Vec2, Vec3, Vec4, vec2, vec3};
use image::{Rgba, RgbaImage};
use resvg::{tiny_skia, usvg};
use std::path::Path;
use valengine::make::display::{Drawing, write_display, write_icons};
use valengine::make::weapon::Heard;

const DRAWINGS: &str = include_str!("display/drawings.svg.txt");
/// Onest, the letters of the program, under the SIL Open Font License.
const LETTERS: [(&str, &[u8]); 5] = [
    ("Light", include_bytes!("display/onest-light.ttf")),
    ("Regular", include_bytes!("display/onest-regular.ttf")),
    ("Medium", include_bytes!("display/onest-medium.ttf")),
    ("Bold", include_bytes!("display/onest-bold.ttf")),
    ("Title", include_bytes!("display/onest-title.ttf")),
];
/// In the order of `HudSound`: what is heard and how loud.
const SOUNDS: [(&str, f32); 20] = [
    ("round-won", 0.45),
    ("round-lost", 0.45),
    (":message", 0.3),
    (":hover", 0.25),
    ("ui-tap", 0.4),
    (":hover", 0.25),
    (":hover", 0.25),
    ("ui-confirm", 0.4),
    ("reload-in", 0.5),
    (":hover", 0.25),
    ("ui-confirm", 0.4),
    (":switch", 0.4),
    ("ui-back", 0.4),
    (":hover", 0.25),
    ("reload-bolt", 0.5),
    ("ui-tap", 0.35),
    ("ui-tap", 0.35),
    ("ui-back", 0.35),
    ("ui-tap", 0.35),
    ("round-start", 0.4),
];

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What can't be seen gets the colour of the rest, so that no dark edge comes from it in smaller sizes.
fn filled(mut p: RgbaImage) -> RgbaImage {
    let (mut sum, mut all) = ([0u64; 3], 0u64);
    for c in p.pixels() {
        let a = u64::from(c[3]);
        (0..3).for_each(|k| sum[k] += u64::from(c[k]) * a);
        all += a;
    }
    let usual = sum.map(|s| (s / all.max(1)) as u8);
    p.pixels_mut().filter(|c| c[3] == 0).for_each(|c| *c = Rgba([usual[0], usual[1], usual[2], 0]));
    p
}

/// One of the symbols, in three times its size, so that it stays sharp on large screens.
fn drawn(art: &str, (w, h): (u32, u32), upside_down: bool) -> Result<RgbaImage, String> {
    const SHARP: u32 = 3;
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{art}</svg>"#);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| e.to_string())?;
    let mut map = tiny_skia::Pixmap::new(w * SHARP, h * SHARP).ok_or("a symbol without a size")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale((w * SHARP) as f32 / tree.size().width(), (h * SHARP) as f32 / tree.size().height()), &mut map.as_mut());
    let mut p = RgbaImage::from_fn(map.width(), map.height(), |x, y| {
        let c = map.pixel(x, y).map(|c| c.demultiply()).unwrap_or_else(|| tiny_skia::ColorU8::from_rgba(0, 0, 0, 0));
        Rgba([c.red(), c.green(), c.blue(), c.alpha()])
    });
    if upside_down {
        image::imageops::flip_vertical_in_place(&mut p);
    }
    Ok(filled(p))
}

fn shown(name: &str, p: RgbaImage) -> Drawing {
    Drawing { name: name.into(), linear: false, w: p.width(), h: p.height(), rgba: p.into_raw() }
}

fn symbols() -> Result<Vec<Drawing>, String> {
    let mut all = vec![];
    for one in DRAWINGS.split("\n= ").skip(1) {
        let (head, art) = one.split_once('\n').ok_or("a symbol without a shape")?;
        let head: Vec<&str> = head.split(' ').collect();
        let size = |k: usize| head.get(k).and_then(|v| v.parse().ok()).ok_or_else(|| format!("{}: no size", head[0]));
        let p = drawn(art, (size(1)?, size(2)?), head.get(3) == Some(&"down")).map_err(|e| format!("{}: {e}", head[0]))?;
        all.push(shown(head[0], p));
    }
    Ok(all)
}

/// White that covers so much at places from 0 to 1.
fn veil(w: u32, h: u32, at: impl Fn(Vec2) -> f32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| Rgba([255, 255, 255, (at(vec2((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32)).clamp(0.0, 1.0) * 255.0) as u8]))
}

/// A piece of a ring around the middle of the screen, as large on the screen as `size` and so far above its middle.
fn ring(size: Vec2, up: f32, thick: f32, blurred: f32) -> RgbaImage {
    veil((size.x * 2.0) as u32, (size.y * 2.0) as u32, |p| {
        let q = (p - 0.5) * size - vec2(0.0, up);
        let (r, side) = (q.length(), (q.x / size.x * 2.0).abs());
        let wide = thick * (1.0 - side * side).max(0.0).sqrt();
        smooth(wide + blurred, (wide - blurred).max(0.0), (r - up).abs()) * smooth(1.0, 0.55, side) * smooth(0.0, 0.3, wide / thick)
    })
}

/// Soft noise that goes on without a seam after so many steps.
fn noise(p: Vec2, every: u32, seed: u32) -> f32 {
    let (c, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let luck = |x: i32, y: i32| {
        let of = |v: f32, by: i32| (v as i32 + by).rem_euclid(every as i32) as u32;
        let n = of(c.x, x).wrapping_mul(0x8da6_b343) ^ of(c.y, y).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
        let n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
        ((n ^ n >> 12) & 0xffff) as f32 / 65535.0
    };
    let line = |y| luck(0, y) * (1.0 - f.x) + luck(1, y) * f.x;
    line(0) * (1.0 - f.y) + line(1) * f.y
}
fn cloudy(p: Vec2, every: u32, seed: u32) -> f32 {
    (0..3).map(|k| noise(p * (1 << k) as f32, every << k, seed + k) / (2 << k) as f32).sum::<f32>() / 0.875
}

/// The same as grey that covers all.
fn grey(w: u32, h: u32, at: &dyn Fn(Vec2) -> f32) -> RgbaImage {
    let mut p = veil(w, h, at);
    p.pixels_mut().for_each(|c| *c = Rgba([c[3], c[3], c[3], 255]));
    p
}

/// What the flame behind somebody's row of kills is made of: two films of it, noise and its shape.
fn fire() -> [Drawing; 4] {
    // Each cell of a film is a moment of one cloud that goes past.
    let film = |columns: f32, rows: f32, seed: u32, from: f32| {
        veil(256, 256, |p| {
            let q = p * vec2(columns, rows);
            let (cell, at) = (q.floor(), q - q.floor());
            let moment = cell.y * columns + cell.x;
            let n = cloudy(at * 4.0 + vec2(-moment * 4.0 / (columns * rows), 0.0) + 40.0, 4, seed);
            smooth(from, 0.95, n)
        })
    };
    let noisy = grey(128, 128, &|p| cloudy(p * 6.0, 6, 3));
    // High where the row begins, and lower and thinner away from it.
    let shape = grey(128, 84, &|p| {
        let (x, y) = (p.x, (p.y - 0.5).abs() * 2.0);
        smooth(0.02, 0.6, x) * smooth(1.0, 0.45, x) * smooth(1.0, 0.25, y)
    });
    [("fire_flames", film(4.0, 4.0, 11, 0.45)), ("fire_noise", noisy), ("fire_smoke", film(4.0, 3.0, 23, 0.5)), ("fire_shape", shape)].map(|(name, p)| shown(name, p))
}

/// A triangle on a picture: places with the depth towards who looks, and for each corner what the colour is worked out from.
struct Face {
    p: [Vec3; 3],
    n: [Vec3; 3],
    uv: [Vec2; 3],
    from: usize,
}

/// Draws without a graphics card. `color`: from the surface, the place in its picture and where it faces, or nothing where it is cut away.
fn painted(faces: &[Face], (w, h): (u32, u32), color: impl Fn(usize, Vec2, Vec3) -> Option<Vec3>) -> RgbaImage {
    const FINE: u32 = 3;
    let (wide, high) = ((w * FINE) as usize, (h * FINE) as usize);
    let mut all = vec![(f32::NEG_INFINITY, Vec3::ZERO); wide * high];
    for f in faces {
        let p = f.p.map(|p| vec3(p.x * FINE as f32, p.y * FINE as f32, p.z));
        let area = (p[1] - p[0]).truncate().perp_dot((p[2] - p[0]).truncate());
        if area.abs() < 1e-6 {
            continue;
        }
        let (low, top) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        for y in low.y.max(0.0) as usize..(top.y.ceil().max(0.0) as usize).min(high) {
            for x in low.x.max(0.0) as usize..(top.x.ceil().max(0.0) as usize).min(wide) {
                let q = vec2(x as f32 + 0.5, y as f32 + 0.5);
                let part = |a: Vec3, b: Vec3| (b.truncate() - a.truncate()).perp_dot(q - a.truncate()) / area;
                let k = [part(p[1], p[2]), part(p[2], p[0]), part(p[0], p[1])];
                if k.iter().any(|v| *v < 0.0) {
                    continue;
                }
                let deep: f32 = (0..3).map(|i| p[i].z * k[i]).sum();
                let spot = &mut all[y * wide + x];
                if deep > spot.0
                    && let Some(c) = color(f.from, (0..3).map(|i| f.uv[i] * k[i]).sum(), (0..3).map(|i| f.n[i] * k[i]).sum::<Vec3>().normalize_or(Vec3::Z))
                {
                    *spot = (deep, c);
                }
            }
        }
    }
    let p = RgbaImage::from_fn(w, h, |x, y| {
        let (mut sum, mut seen) = (Vec3::ZERO, 0.0);
        for k in 0..FINE * FINE {
            let (deep, c) = all[((y * FINE + k / FINE) * w * FINE + x * FINE + k % FINE) as usize];
            if deep.is_finite() {
                (sum, seen) = (sum + c, seen + 1.0);
            }
        }
        let c = Rgb::from_linear(sum / f32::max(seen, 1.0)).0;
        Rgba([c[0], c[1], c[2], (seen / (FINE * FINE) as f32 * 255.0) as u8])
    });
    filled(p)
}

/// What a picture that goes on without an end has at a place, between its points.
fn taken_from(p: &RgbaImage, uv: Vec2) -> Vec4 {
    let (w, h) = (p.width() as i32, p.height() as i32);
    let at = uv * vec2(w as f32, h as f32) - 0.5;
    let (c, f) = (at.floor().as_ivec2(), at - at.floor());
    let one = |x: i32, y: i32| Vec4::from(p.get_pixel((c.x + x).rem_euclid(w) as u32, (c.y + y).rem_euclid(h) as u32).0.map(f32::from));
    one(0, 0).lerp(one(1, 0), f.x).lerp(one(0, 1).lerp(one(1, 1), f.x), f.y) / 255.0
}
fn linear(c: Vec4) -> Vec3 {
    Rgb((c.truncate() * 255.0).to_array().map(|v| v as u8)).linear()
}
/// Of a surface with patterns, which are left out: these pictures stand still.
fn sculpted(s: &Surface, uv: Vec2, own: Vec3) -> Option<(Vec3, f32)> {
    let n = s.living.as_ref()?.data();
    let (Some(tint), Some(marks)) = (&s.color, &s.extra) else { return Some((own, 0.3)) };
    let m = taken_from(marks, uv);
    let laid = |k: usize| Vec4::from(n[k]).truncate();
    let c = (own * linear(taken_from(tint, uv)) * 2.0).lerp(vec3(0.5, 0.51, 0.53), m.x).lerp(laid(8), m.y);
    Some((c + laid(9) * m.z * 1.5, m.x.max(m.y).max(0.2)))
}

/// A weapon from its left side, with its muzzle to the left. `plain`: only its light and its dark parts, for what is tinted. None: a white shadow of it.
pub fn side(parts: &[Model], most: (u32, u32), plain: Option<bool>) -> RgbaImage {
    const EDGE: f32 = 2.0;
    let place = |m: &Model, p: [f32; 3]| {
        let p = Vec3::from(p) * m.size + m.centre;
        vec3(-p.z, -p.y, p.x)
    };
    let places = || parts.iter().flat_map(|m| m.mesh.indices.iter().map(move |i| place(m, m.mesh.vertices[*i as usize].pos)));
    let (low, high) = places().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(l, h), p| (l.min(p), h.max(p)));
    let size = (high - low).max(Vec3::splat(1e-3));
    let k = ((most.0 as f32 - 2.0 * EDGE) / size.x).min((most.1 as f32 - 2.0 * EDGE) / size.y);
    // Blocks of 4 x 4 can be packed.
    let whole = |v: f32| ((v * k + 2.0 * EDGE).ceil() as u32).next_multiple_of(4);
    let (w, h) = (whole(size.x), whole(size.y));
    let off = vec2((w as f32 - size.x * k) / 2.0, (h as f32 - size.y * k) / 2.0);
    let (mut faces, mut paints) = (vec![], vec![]);
    for m in parts {
        for (range, which) in if m.mesh.groups.is_empty() { vec![(0..m.mesh.indices.len() as u32, 0)] } else { m.mesh.groups.clone() } {
            let mut last = None;
            for t in m.mesh.indices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
                let c = t.map(|i| m.mesh.vertices[i as usize]);
                if last != Some(c[0].part) {
                    last = Some(c[0].part);
                    paints.push((m.surfaces.get(which).filter(|s| s.living.is_some() || s.color.is_some() || c[0].part == 0), c[0].part));
                }
                faces.push(Face {
                    p: c.map(|c| { let p = (place(m, c.pos) - low) * k; vec3(p.x + off.x, p.y + off.y, p.z) }),
                    n: c.map(|c| (Vec3::from(c.normal) / m.size.max(Vec3::splat(1e-4))).normalize_or(Vec3::Y)),
                    uv: c.map(|c| c.uv.into()),
                    from: paints.len() - 1,
                });
            }
        }
    }
    // From above, a bit from the front and from who looks.
    let sun = vec3(0.62, 0.72, 0.3).normalize();
    painted(&faces, (w, h), |from, uv, n| {
        let Some(plain) = plain else { return Some(Vec3::ONE) };
        let (surface, code) = paints[from];
        let (m, own) = (material_of(code), Rgb([(code >> 16) as u8, (code >> 8) as u8, code as u8]).linear());
        let usual = || (own, MATERIALS[m as usize][1]);
        let (mut c, mut metal) = surface.map_or_else(usual, |s| sculpted(s, uv, own).unwrap_or_else(|| (s.color.as_ref().map_or(s.info.color.into(), |p| linear(taken_from(p, uv))), s.info.metal)));
        let shines = surface.map_or(m == Material::Glowing, |s| s.info.glow > 0.0) && !plain;
        let light = n.dot(sun).max(0.0);
        // What is bright behind who looks shows in metal as a soft line.
        let glance = (2.0 * n.x * n - Vec3::X).dot(sun).max(0.0).powi(24);
        if plain {
            let grey = c.dot(vec3(0.2126, 0.7152, 0.0722)).powf(0.4);
            (c, metal) = (Vec3::splat(0.16 + 0.62 * grey), 0.5);
        }
        Some(if shines { c * 1.3 } else { c * (0.28 + 0.9 * light) + (c * 0.6 + 0.1) * glance * (0.35 + metal) })
    })
}

/// The parts of one of our weapons that are seen from the side.
pub fn parts_of(arm: &str, skin: &str, root: &Path) -> Vec<Model> {
    ["body", "magazine", "action"].iter().filter_map(|p| crate::arms::make(&format!("arms/{arm}-{p}/{skin}"), root).ok()).collect()
}

/// Somebody of the crew down to the shoulders. `high`: how much of them, in metres.
fn portrait(name: &str, (w, h): (u32, u32), high: f32, turned: f32) -> Result<RgbaImage, String> {
    let m = crowd::someone(name)?;
    let rig = m.rig.as_deref().ok_or("somebody without bones")?;
    let head = rig.bones.iter().position(|b| b.name == "Head").ok_or("somebody without a head")?;
    let head = rig.globals(&rig.rest)[head].w_axis.truncate() + m.centre;
    let (turn, k) = (Mat3::from_rotation_y(turned), h as f32 / high);
    let middle = head + Vec3::Y * high * 0.12;
    let mut faces = vec![];
    for (range, from) in &m.mesh.groups {
        let many = m.surfaces.get(*from).and_then(|s| s.info.toon.as_ref()).is_some_and(|t| t.faces.len() > 1);
        for t in m.mesh.indices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
            let c = t.map(|i| m.mesh.vertices[i as usize]);
            faces.push(Face {
                p: c.map(|c| {
                    let p = turn * (Vec3::from(c.pos) * m.size + m.centre - middle) * k;
                    vec3(w as f32 / 2.0 + p.x, h as f32 / 2.0 - p.y, p.z)
                }),
                n: c.map(|c| turn * (Vec3::from(c.normal) / m.size).normalize_or(Vec3::Y)),
                uv: c.map(|c| if many { Vec2::from(c.uv).clamp(Vec2::splat(0.002), Vec2::splat(0.998)) } else { c.uv.into() }),
                from: *from,
            });
        }
    }
    let looks: Vec<_> = m.surfaces.iter().map(crowd::face_of).collect();
    let sun = vec3(-0.45, 0.55, 0.7).normalize();
    Ok(painted(&faces, (w, h), |from, uv, n| {
        let s = &m.surfaces[from];
        let (c, seen) = looks[from].as_deref().map_or((Vec3::from(s.info.color), 1.0), |p| { let c = taken_from(p, uv); (linear(c), c.w) });
        if s.info.cutout && seen < 0.5 {
            return None;
        }
        let light = n.dot(sun);
        let shade = s.info.toon.as_ref().map_or(Vec3::splat(0.45), |t| t.shade.into());
        let lit = smooth(-0.02, 0.08, light);
        let rim = smooth(0.62, 0.8, 1.0 - n.z.abs()) * smooth(0.0, 0.4, n.x) * 0.5;
        Some(c * (shade * (1.0 - lit) + lit) * (0.9 + 0.25 * light.max(0.0)) + rim * (c * 0.7 + 0.06))
    }))
}

/// What the player looks like to themselves, by the name of the file.
pub const PLAYER: &str = "trooper";

fn countdown(sound: Listener) -> Result<Vec<i16>, String> {
    const SECOND: usize = 48_000 * 2;
    let [tick, go] = ["charge-beep", "round-start"].map(|n| sound(n, 1).and_then(|mut v| v.pop().ok_or_else(|| format!("{n}: nothing to hear"))));
    let (tick, go) = (tick?, go?);
    let mut all = vec![0; SECOND * 4];
    for (k, one) in [&tick, &tick, &tick, &go].into_iter().enumerate() {
        let n = one.len().min(SECOND);
        all[k * SECOND..k * SECOND + n].copy_from_slice(&one[..n]);
    }
    Ok(all)
}

/// The file with everything that is drawn over the picture.
pub fn display(sound: Listener) -> Result<Vec<u8>, String> {
    let mut all = symbols()?;
    let mut add = |name: &str, linear: bool, picture: RgbaImage| all.push(Drawing { linear, ..shown(name, picture) });
    add("low", false, veil(245, 91, |p| {
        let q = (p - vec2(0.5, 1.0)) * vec2(2.0, 1.0);
        smooth(1.0, 0.1, q.length())
    }));
    add("backing", false, veil(342, 106, |p| smooth(0.0, 0.25, p.x) * smooth(1.0, 0.75, p.x) * 0.9));
    add("feed_line", false, veil(256, 2, |p| smooth(1.0, 0.25, p.x)));
    add("damage", false, ring(vec2(190.0, 48.0), 300.0, 7.0, 2.0));
    add("threat", false, ring(vec2(330.0, 65.0), 270.0, 10.0, 9.0));
    add("hit_side", false, veil(128, 256, |p| (1.0 - p.x).powi(2) * smooth(0.0, 0.35, p.y) * smooth(1.0, 0.65, p.y)));
    add("hit_bottom", false, veil(256, 128, |p| p.y * p.y * smooth(0.0, 0.3, p.x) * smooth(1.0, 0.7, p.x)));
    // Streaks of different lengths, one over the other.
    add("glitch", false, veil(512, 143, |p| {
        let row = (p.y * 143.0 / 4.0).floor();
        let n = noise(vec2(p.x * 7.0 + row * 3.7, row), 64, 5);
        smooth(0.45, 0.6, n) * (0.35 + 0.65 * noise(vec2(row * 0.9, 0.5), 64, 9))
    }));
    // Red is the line of the shield, and blue where it is inside.
    let shield = |grow: f32| format!(r##"<path d="M19 {}L{} 8V19Q{} 30 19 {}Q{} 30 {} 19V8Z" fill="#fff"/>"##, 3.0 - grow, 32.0 + grow, 32.0 + grow, 35.0 + grow, 6.0 - grow, 6.0 - grow);
    let (outer, inner) = (drawn(&shield(0.0), (38, 38), false)?, drawn(&shield(-2.0), (38, 38), false)?);
    add("shield", true, RgbaImage::from_fn(outer.width(), outer.height(), |x, y| {
        let (o, i) = (outer.get_pixel(x, y)[3], inner.get_pixel(x, y)[3]);
        Rgba([o.saturating_sub(i), 0, o, 255])
    }));
    for (gun, arm) in GUNS.iter().map(|g| (g.name, g.arm)).chain([(KNIFE, "knife")]) {
        let parts = parts_of(arm, "1", Path::new(""));
        add(&format!("gun:{gun}"), false, side(&parts, (1000, 400), Some(true)));
        add(&format!("kill:{gun}"), false, side(&parts, (390, 72), None));
    }
    for (_, file) in crowd::CREW {
        add(&format!("face:{file}"), false, portrait(file, (256, 256), 0.5, 0.45)?);
        // Darker behind it, over the whole strip.
        add(&format!("agent:{file}"), false, portrait(file, (272, 136), 0.36, 0.35)?);
    }
    // What lights up behind an ability that is taken, and the sparks in front of one that is spent: each cell is a moment.
    add("ability_back", false, grey(6 * 64, 2 * 80, &|p| {
        let q = p * vec2(6.0, 2.0);
        let (cell, at) = (q.floor(), q - q.floor());
        let t = (cell.y * 6.0 + cell.x) / 12.0;
        let side = smooth(0.0, 0.18, at.x) * smooth(1.0, 0.82, at.x);
        (1.0 - t).powi(2) * smooth(0.15 + 0.5 * t, 1.0, at.y) * side * 0.9
    }));
    add("ability_front", false, grey(4 * 96, 4 * 88, &|p| {
        let q = p * 4.0;
        let (cell, at) = (q.floor(), q - q.floor());
        let t = (cell.y * 4.0 + cell.x) / 16.0;
        (0..9).map(|k| {
            let k = k as f32;
            let luck = |s: f32| ((k * 12.99 + s * 78.23).sin() * 43758.547).rem_euclid(1.0);
            let goal = vec2(0.5 + (luck(1.0) - 0.5) * (0.25 + 0.75 * t), 0.9 - (0.25 + 0.65 * luck(2.0)) * t.sqrt());
            let d = (at - goal) * vec2(96.0, 88.0);
            smooth(3.2 * (1.0 - t) + 0.5, 0.0, d.x.abs() + d.y.abs()) * (1.0 - t)
        }).sum::<f32>()
    }));
    all.extend(fire());
    let mut sounds = vec![Heard { name: "countdown".into(), gain: 0.4, versions: vec![countdown(sound)?] }];
    for (name, gain) in SOUNDS {
        sounds.push(Heard { name: name.trim_start_matches(':').into(), gain, versions: hits::taken(name, 1, sound)? });
    }
    Ok(write_display(&all, &LETTERS, &sounds))
}

/// The pictures of all skins on one weapon for the collection.
pub fn icons(weapon: &str, arm: &str, skins: &[String], root: &Path) -> Vec<u8> {
    let all: Vec<_> = skins.iter().map(|s| shown(&super::pack::skin_called(weapon, s), side(&parts_of(arm, s, root), (640, 256), Some(false)))).collect();
    write_icons(&all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With DISPLAY_PICTURES=folder they are written there.
    #[test]
    fn everything_on_the_display_can_be_drawn() {
        let quiet = |_: &str, n: u32| Ok(vec![vec![0; 64]; n as usize]);
        let all = symbols().unwrap();
        for d in &all {
            let seen = d.rgba.chunks(4).filter(|p| p[3] > 100).count();
            assert!(seen > 20, "{} can't be seen", d.name);
        }
        let parts = parts_of("rifle", "1", Path::new(""));
        let p = side(&parts, (400, 160), Some(true));
        assert!(p.width() > p.height() * 2);
        if let Some(to) = std::env::var_os("DISPLAY_PICTURES") {
            let save = |n: &str, p: &RgbaImage| p.save(Path::new(&to).join(format!("{}.png", n.replace(':', "-")))).unwrap();
            all.iter().chain(&fire()).for_each(|d| save(&d.name, &RgbaImage::from_raw(d.w, d.h, d.rgba.clone()).unwrap()));
            for (_, f) in crowd::CREW {
                save(&format!("face-{f}"), &portrait(f, (256, 256), 0.5, 0.45).unwrap());
                save(&format!("agent-{f}"), &portrait(f, (272, 136), 0.36, 0.35).unwrap());
            }
            for g in &GUNS {
                save(&format!("gun-{}", g.name), &side(&parts_of(g.arm, "1", Path::new("")), (1000, 400), Some(true)));
            }
            for s in ["night-orrery", "ember-vein", "first-print", "pixel-pop", "jade-serpent", "frost-bloom", "storm-coil", "paper-crane"] {
                let t = std::time::Instant::now();
                save(&format!("skin-{s}"), &side(&parts_of("rifle", s, Path::new("")), (640, 256), Some(false)));
                println!("{s} {:?}", t.elapsed());
            }
            save("threat", &ring(vec2(330.0, 65.0), 270.0, 10.0, 9.0));
        } else {
            assert_eq!(&display(&quiet).unwrap()[..4], b"TRUl");
        }
    }
}

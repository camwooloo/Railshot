//! Painted plants: blossom, leaves and grass as pictures on many small cards, for a soft, drawn look with few triangles.

use super::brush::{Canvas, hex, luck, smooth};
use super::*;
use crate::surface::{Info, Surface, Toon, ToonKind};
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block { name: "leafy-tree", theme: "painted", about: "Tree with soft, painted leaves for drawn looks, 7 m. Variants are fresh green, deep green, golden and autumn red", make: leafy_tree },
    Block { name: "leafy-bush", theme: "painted", about: "Round bush with painted leaves, 1.3 m. Variants are fresh green, deep green, pink blossom and white blossom", make: bush },
    Block { name: "soft-hill", theme: "painted", about: "Smooth green hill with painted trees on it, 44 m wide, for the background. Variants 3 and 4 also have cherry trees", make: hill },
    Block { name: "far-peak", theme: "painted", about: "Far mountain with sharp ridges, blue shade and snow in its gullies, 80 m wide. Make it larger with scale", make: peak },
    Block { name: "soft-grass", theme: "painted", about: "Patch of fine painted grass, 1.8 m wide, very light to draw. Variants 1 and 2 are plain, 3 has white and pink flowers, 4 blue and yellow ones. Scatter many", make: grass },
];

/// What a crown is made of.
#[derive(Clone, Copy, PartialEq)]
pub enum Spray {
    Blossom,
    Leaves,
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn leaf_surface(name: &str, color: Canvas, shade: [f32; 3], soft: f32) -> Surface {
    let toon = Toon { kind: ToonKind::Leaf, shade, edge: 0.04, soft, line_width: 0.0, rim: 0.0, shine: 0.0, ..Default::default() };
    let info = Info { about: name.into(), tile: 1.0, normal_strength: 0.0, cutout: true, toon: Some(toon), ..Default::default() };
    let mut fine = Canvas::new(8, vec3(0.5, 0.5, 1.0));
    fine.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 1.0);
    Surface { info, color: Some(color.picture()), fine: Some(fine.picture()), extra: None }
}

/// Four round sprays, two by two: two in full light, one between and one for the shade. `c` goes from dark to light.
pub fn sprays(kind: Spray, c: &[u32]) -> Surface {
    let c: Vec<Vec3> = c.iter().map(|c| hex(*c)).collect();
    let last = c.len() - 1;
    let mut a = Canvas::new(1024, c[last / 2]);
    a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
    for q in 0..4 {
        let home = vec2((q % 2) as f32, (q / 2) as f32) * 0.5 + 0.25;
        let tone = [1.0, 0.92, 0.62, 0.30][q as usize];
        let at = |t: f32| {
            let x = (t * tone * last as f32).clamp(0.0, last as f32 - 0.001);
            c[x as usize].lerp(c[x as usize + 1], x.fract())
        };
        let count = if kind == Spray::Blossom { 74 } else { 150 };
        for i in 0..count {
            let r = |k: i32| luck(i * 31 + k * 977 + q * 5501);
            let turn = r(1) * TAU;
            let reach = r(2).sqrt() * (0.165 + 0.035 * (turn * 3.0 + q as f32).sin());
            let place = home + vec2(turn.cos(), turn.sin()) * reach;
            // Later ones lie on top and are lighter, most of all towards the upper side.
            let height = i as f32 / count as f32;
            let light = 0.30 + 0.55 * height + 0.9 * (home.y - place.y) + 0.12 * (r(3) - 0.5);
            let (color, deep) = (at(light), at(light * 0.55));
            let spin = r(4) * TAU;
            if kind == Spray::Blossom {
                let size = 0.026 + 0.013 * r(5);
                let flat = 0.68 + 0.32 * r(6);
                let tilt = vec2(spin.cos(), spin.sin());
                // The shade that it throws on those below.
                a.layer(place - size * 1.5, place + size * 1.8, |p| {
                    let d = (p - place - vec2(0.004, 0.008)).length() / size;
                    (deep, 0.45 * smooth(1.25, 0.7, d))
                });
                a.stamp(place - size * 1.1, place + size * 1.1, |p| {
                    let d = p - place;
                    let d = vec2(d.dot(tilt), d.dot(tilt.perp()) / flat) / size;
                    let (far, angle) = (d.length(), d.y.atan2(d.x) + spin * 3.0);
                    let k = ((angle / TAU * 5.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    // Round petals with a notch at the end.
                    let edge = 0.52 + 0.48 * (1.0 - k * k).max(0.0).sqrt() - 0.13 * smooth(0.22, 0.0, k);
                    let mut o = mix(deep * vec3(1.02, 0.86, 0.95), color, smooth(0.05, 0.62, far));
                    o = mix(o, deep, 0.55 * smooth(0.80, 1.0, k) * smooth(0.2, 0.5, far));
                    o = mix(o, deep, 0.5 * smooth(edge - 0.10, edge, far));
                    let rays = smooth(0.42, 0.30, far) * smooth(0.75, 0.95, (angle * 7.0).sin());
                    o = mix(o, vec3(0.82, 0.30, 0.42), rays * 0.7);
                    o = mix(o, vec3(0.98, 0.86, 0.52), smooth(0.15, 0.08, far));
                    (o, smooth(edge, edge - 0.06, far))
                });
            } else {
                let (long, wide) = (0.036 + 0.018 * r(5), 0.013 + 0.006 * r(6));
                // They hang a little and point away from the middle.
                let way = (vec2(turn.cos(), turn.sin()) + vec2(spin.cos(), spin.sin()) * 0.8 + vec2(0.0, 0.45)).normalize_or(Vec2::Y);
                a.layer(place - long * 1.4, place + long * 1.5, |p| {
                    let d = p - place - vec2(0.003, 0.007);
                    (deep, 0.4 * smooth(1.3, 0.6, vec2(d.dot(way) / long, d.dot(way.perp()) / (wide * 1.4)).length()))
                });
                a.stamp(place - long, place + long, |p| {
                    let d = p - place;
                    let (u, v) = (d.dot(way) / long, d.dot(way.perp()));
                    let edge = wide * (1.0 - u * u).max(0.0) * (1.0 - 0.35 * u);
                    let mut o = mix(color, deep, 0.45 * smooth(0.0, wide * 0.3, v));
                    o = mix(o, at(light + 0.25), 0.6 * smooth(0.0016, 0.0004, v.abs()));
                    o = mix(o, deep, 0.35 * smooth(0.2, -1.0, u));
                    (o, smooth(0.0, 0.0016, edge - v.abs()))
                });
            }
        }
    }
    let (name, shade) = if kind == Spray::Blossom { ("Blossom", [0.78, 0.66, 0.84]) } else { ("Leaves", [0.46, 0.60, 0.66]) };
    leaf_surface(name, a, shade, 0.10)
}

/// A soft cloud of sprays around `at`. `heart` is the middle of the whole tree: light falls on it as on one body.
pub fn cloud(m: &mut Maker, sheet: usize, at: Vec3, radius: Vec3, heart: Vec3, size: f32, core: u32) {
    m.leaf_paint(core);
    m.lump(at, radius * 0.5, 1, 0.15, false);
    let area = radius.x * radius.z + 2.0 * radius.y * radius.x;
    let count = (area / (size * size) * 11.0) as usize;
    for i in 0..count {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let a = i as f32 * 2.399_963 + m.r(-0.5, 0.5);
        let r = (1.0 - y * y).sqrt();
        let d = vec3(a.cos() * r, y, a.sin() * r);
        if d.y < -0.85 {
            continue;
        }
        let middle = at + d * radius * m.r(0.55, 0.98);
        let face = (d + vec3(m.r(-1.1, 1.1), m.r(-0.8, 1.0), m.r(-1.1, 1.1))).normalize_or(Vec3::Y);
        let (u, v) = face.any_orthonormal_pair();
        let turn = m.r(0.0, TAU);
        let s = size * m.r(0.75, 1.2) * 0.5;
        let (u, v) = ((u * turn.cos() + v * turn.sin()) * s, (v * turn.cos() - u * turn.sin()) * s);
        let p = [middle - u - v, middle + u - v, middle + u + v, middle - u + v];
        let n = p.map(|p| (((p - at) / radius).normalize_or(d) * 1.1 + (p - heart).normalize_or(d) * 0.6).normalize_or(Vec3::Y));
        let light = d.y * 0.5 + 0.5 + m.r(-0.22, 0.22);
        let q = if light > 0.62 { m.chance(0.5) as u32 } else if light > 0.30 { 2 } else { 3 };
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        m.card(sheet, p, n, low, low + 0.5);
    }
}

fn leafy_tree(m: &mut Maker) {
    let colors = m.choose::<&[u32]>(&[&[0x2c5a34, 0x3f7f3a, 0x62a544, 0x93c957, 0xc4e27a], &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078], &[0x7a5a1e, 0xb08228, 0xdcae3a, 0xf2d060, 0xfbe89a], &[0x7a2420, 0xb03a26, 0xdc5e30, 0xf28a48, 0xfbb878]]);
    let sheet = m.sheet(sprays(Spray::Leaves, colors));
    let high = m.r(2.5, 3.1);
    m.paint(Walnut, 0x6e5140);
    m.tube(&[(vec3(0.0, -0.2, 0.0), 0.46), (vec3(0.0, 0.15, 0.0), 0.32), (vec3(0.06, 1.2, 0.02), 0.24), (vec3(-0.04, high, 0.05), 0.20)], 12);
    for (_, a) in ring(6) {
        let (a, far) = (a + m.r(-0.3, 0.3), m.r(0.7, 1.0));
        m.tube(&[(vec3(0.0, 0.35, 0.0), 0.16), (polar(0.42, a) + Vec3::Y * 0.1, 0.10), (polar(far, a) - Vec3::Y * 0.1, 0.03)], 6);
    }
    let from = vec3(-0.04, high - 0.1, 0.05);
    let heart = vec3(0.0, high + 1.5, 0.0);
    for (i, a) in ring(6) {
        let a = a + m.r(-0.3, 0.3);
        let end = from + polar(m.r(1.2, 1.7), a) + Vec3::Y * if i % 2 == 0 { m.r(0.5, 0.9) } else { m.r(1.3, 1.9) };
        m.paint(Walnut, 0x6e5140);
        m.tube(&[(from, 0.15), (from.lerp(end, 0.5) + Vec3::Y * 0.12, 0.10), (end, 0.04)], 8);
        let r = m.r(1.05, 1.35);
        cloud(m, sheet, end + Vec3::Y * 0.25, vec3(r, r * 0.82, r), heart, 0.82, colors[1]);
    }
    let r = m.r(1.35, 1.6);
    cloud(m, sheet, from + Vec3::Y * 2.5, vec3(r, r * 0.85, r), heart, 0.85, colors[1]);
}

fn bush(m: &mut Maker) {
    let (kind, colors) = m.choose::<(Spray, &[u32])>(&[
        (Spray::Leaves, &[0x2c5a34, 0x3f7f3a, 0x62a544, 0x93c957, 0xc4e27a]), (Spray::Leaves, &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078]),
        (Spray::Blossom, &[0xa04a78, 0xcf6f9c, 0xea98ba, 0xf8c2d6, 0xffe2ec]), (Spray::Blossom, &[0x8a92b4, 0xb8c0d8, 0xdde2ee, 0xf4f5fa, 0xffffff]),
    ]);
    let sheet = m.sheet(sprays(kind, colors));
    let green = m.sheet(sprays(Spray::Leaves, &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078]));
    for (i, a) in ring(4) {
        let (p, r) = (polar(m.r(0.26, 0.4), a + m.r(-0.4, 0.4)) + Vec3::Y * m.r(0.36, 0.5), m.r(0.42, 0.54));
        cloud(m, if i % 2 == 0 { sheet } else { green }, p, vec3(r, r * 0.86, r), Vec3::Y * 0.2, 0.42, 0x2d6a46);
    }
}

/// A piece of land: `height` for places from -1 to 1, and the paint for each triangle from its place and how steep it is.
fn land(m: &mut Maker, half: f32, cells: usize, height: impl Fn(Vec2) -> f32, paint: impl Fn(&mut Maker, Vec3, Vec3)) {
    let side = cells + 1;
    let place = |k: usize| vec2((k % side) as f32, (k / side) as f32) / cells as f32 * 2.0 - 1.0;
    let e = 0.6 / cells as f32;
    let all: Vec<(Vec3, Vec3)> = (0..side * side).map(|k| {
        let p = place(k);
        let n = vec3(height(p - Vec2::X * e) - height(p + Vec2::X * e), 2.0 * e * half, height(p - Vec2::Y * e) - height(p + Vec2::Y * e));
        (vec3(p.x * half, height(p), p.y * half), n.normalize())
    }).collect();
    for j in 0..cells {
        for i in 0..cells {
            let k = j * side + i;
            for t in [[k, k + side, k + side + 1], [k, k + side + 1, k + 1]] {
                let c = t.map(|k| all[k]);
                if c.iter().all(|c| c.0.y < -0.5) {
                    continue;
                }
                paint(m, (c[0].0 + c[1].0 + c[2].0) / 3.0, (c[0].1 + c[1].1 + c[2].1) / 3.0);
                m.tri(c.map(|c| c.0), c.map(|c| c.1));
            }
        }
    }
}

fn hill(m: &mut Maker) {
    let s = vec3(m.r(0.0, 90.0), 0.0, m.r(0.0, 90.0));
    let top = m.r(6.0, 10.0);
    let height = move |p: Vec2| {
        let d = 1.0 - p.length_squared();
        if d <= 0.0 { -1.0 } else { d * d * top * (0.7 + 0.6 * noise(vec3(p.x, 0.0, p.y) * 2.5 + s)) }
    };
    land(m, 22.0, 44, height, |m, _, _| m.paint(Grass, 0x5f8f42));
    let green = m.sheet(sprays(Spray::Leaves, &[0x2c5a34, 0x3f7f3a, 0x62a544, 0x93c957, 0xc4e27a]));
    let other = if m.variant % 4 >= 2 { m.sheet(sprays(Spray::Blossom, &[0xb86a8c, 0xdd8fae, 0xf3b3c8, 0xfbd0dc, 0xffeaf0])) } else { m.sheet(sprays(Spray::Leaves, &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078])) };
    for i in 0..16 {
        let p = polar(m.r(2.0, 15.0), i as f32 * 2.4);
        let at = p + Vec3::Y * height(vec2(p.x, p.z) / 22.0);
        let r = m.r(1.3, 2.1);
        m.paint(Walnut, 0x6e5140);
        m.post(at - Vec3::Y * 0.2, 0.16, 0.12, r * 1.2, 6);
        for _ in 0..3 {
            let q = at + vec3(m.r(-0.7, 0.7), r * m.r(0.9, 1.5), m.r(-0.7, 0.7));
            cloud(m, if i % 3 == 0 { other } else { green }, q, vec3(r, r * 0.8, r) * 0.8, at + Vec3::Y * r, 1.5, 0x3f7f3a);
        }
    }
}

fn peak(m: &mut Maker) {
    let s = vec3(m.r(0.0, 90.0), 0.0, m.r(0.0, 90.0));
    let top = m.r(34.0, 44.0);
    let ridge = move |p: Vec2, k: f32| 1.0 - (noise(vec3(p.x, 0.0, p.y) * k + s) * 2.0 - 1.0).abs();
    let height = move |p: Vec2| {
        // Bent a little, so that it isn't a cone.
        let q = p + vec2(noise(vec3(p.x, 3.0, p.y) * 2.0 + s), noise(vec3(p.x, 9.0, p.y) * 2.0 + s)) * 0.24 - 0.12;
        let d = 1.0 - q.length() * 1.06;
        if d <= 0.0 || p.length() > 0.98 { return -1.0; }
        // Ridges that run down from the top.
        let a = q.y.atan2(q.x);
        let rib = (a * 3.0 + s.x + noise(vec3(q.x, 0.0, q.y) * 5.0 + s) * 2.2).sin() * 0.5 + (a * 7.0 + s.z + noise(vec3(q.x, 5.0, q.y) * 9.0) * 2.6).sin() * 0.25;
        d.powf(1.35) * top * (1.0 + rib * 0.30 * (1.0 - d) + (ridge(q, 5.0) - 0.5) * 0.22 + (ridge(q, 11.0) - 0.5) * 0.10) + d * 2.0
    };
    land(m, 40.0, 110, height, |m, p, n| {
        let t = p.y / top + noise(p * 0.22 + s) * 0.10 - 0.05 + (n.y - 0.55) * 0.22;
        if t > 0.50 { m.paint(Plaster, 0xf4f7ff) } else if t < 0.17 { m.paint(Grass, 0x5d8a5a) } else { m.paint(Stone, if t > 0.36 { 0x8088a4 } else { 0x6c7690 }) }
    });
}

/// Four tufts of grass, side by side in two rows.
fn tufts(flowers: &[u32]) -> Surface {
    let ramp = [0x35693a, 0x4a823f, 0x6ca24a, 0x9cc264].map(hex);
    let mut a = Canvas::new(1024, ramp[1]);
    a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
    for q in 0..4 {
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        for i in 0..96 {
            let r = |k: i32| luck(i * 37 + k * 811 + q * 4001);
            let back = i as f32 / 96.0;
            let foot = low + vec2(0.05 + 0.40 * r(1), 0.499);
            let high = 0.47 * (0.40 + 0.55 * r(2)) * (1.12 - 0.35 * back);
            let lean = (r(3) - 0.5) * 0.16 + (foot.x - low.x - 0.25) * 0.22;
            let wide = 0.0042 + 0.0030 * r(4);
            let (dark, light) = (mix(ramp[0], ramp[1], back), mix(ramp[2], ramp[3], back * 0.7 + 0.3 * r(5)));
            let reach = lean.abs() + wide * 2.0;
            // Stay inside this tuft's quarter, or a tip would show up on the next card.
            let (from, to) = (vec2((foot.x - reach).max(low.x + 0.003), foot.y - high), vec2((foot.x + reach).min(low.x + 0.497), foot.y));
            a.stamp(from, to, |p| {
                let t = (foot.y - p.y) / high;
                let d = p.x - foot.x - lean * t * t;
                let half = wide * (1.0 - t).max(0.0).powf(0.55) * (0.75 + 0.5 * t);
                let o = mix(dark, light, smooth(0.05, 0.95, t));
                (mix(o, dark, 0.35 * smooth(0.0, half, d)), smooth(0.0, 0.0012, half - d.abs()))
            });
        }
        for i in 0..if flowers.is_empty() { 0 } else { 9 } {
            let r = |k: i32| luck(i * 53 + k * 619 + q * 7001);
            let place = low + vec2(0.07 + 0.36 * r(1), 0.06 + 0.22 * r(2));
            let foot = vec2(place.x * 0.7 + (low.x + 0.25) * 0.3, low.y + 0.499);
            a.stamp(vec2(place.x.min(foot.x) - 0.01, place.y), vec2(place.x.max(foot.x) + 0.01, foot.y), |p| {
                let t = (foot.y - p.y) / (foot.y - place.y);
                (mix(ramp[0], ramp[2], t), smooth(0.0032, 0.0018, (p.x - foot.x - (place.x - foot.x) * t * t).abs()))
            });
            let (c, size) = (hex(flowers[(r(3) * flowers.len() as f32) as usize % flowers.len()]), 0.020 + 0.010 * r(4));
            a.stamp(place - size, place + size, |p| {
                let d = (p - place) / size * vec2(1.0, 1.25);
                let (far, k) = (d.length(), (((d.y.atan2(d.x) + r(5) * 6.0) / TAU * 5.0).rem_euclid(1.0) - 0.5).abs() * 2.0);
                let edge = 0.45 + 0.5 * (1.0 - k * k).max(0.0).sqrt();
                let o = mix(mix(c * 0.78, c, smooth(0.1, 0.6, far)), c * 0.72, 0.5 * smooth(0.8, 1.0, k));
                (mix(o, vec3(0.98, 0.80, 0.30), smooth(0.24, 0.16, far)), smooth(edge, edge - 0.08, far))
            });
        }
    }
    leaf_surface("Grass", a, [0.50, 0.62, 0.72], 0.12)
}

fn grass(m: &mut Maker) {
    let flowers = m.choose::<&[u32]>(&[&[], &[], &[0xffffff, 0xf8bcd2, 0xffe9f0], &[0x7fa2f0, 0xf8dc6a, 0xa9b8fa]]);
    let sheet = m.sheet(tufts(flowers));
    let tall = if m.variant % 4 == 2 { 1.25 } else { 1.0 };
    for i in 0..20 {
        let p = polar(0.78 * ((i as f32 + 0.5) / 20.0).sqrt(), i as f32 * 2.4 + m.r(-0.3, 0.3)) - Vec3::Y * 0.02;
        let turn = m.r(0.0, TAU);
        let (w, h) = (m.r(0.30, 0.40), m.r(0.30, 0.46) * tall);
        let side = vec3(turn.cos(), 0.0, turn.sin()) * w;
        // Leaning cards cover the ground when seen from above.
        let up = vec3(-turn.sin(), 0.0, turn.cos()) * h * m.r(-0.55, 0.55) + Vec3::Y * h;
        let q = m.r(0.0, 4.0) as u32 % 4;
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        m.card(sheet, [p - side, p + side, p + side + up, p - side + up], [Vec3::Y; 4], low, low + 0.5);
    }
    // Something solid has to be there, so a few small stems stand in the middle.
    for _ in 0..5 {
        m.leaf_paint(0x4a823f);
        let foot = polar(m.r(0.0, 0.5), m.r(0.0, TAU));
        let tip = foot + vec3(m.r(-0.05, 0.05), m.r(0.14, 0.24), m.r(-0.05, 0.05));
        m.blade(foot, tip, 0.012);
    }
}

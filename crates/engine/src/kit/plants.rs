//! Painted plants: blossom, leaves and grass as pictures on many small cards, for a soft, drawn look with few triangles.

use super::brush::{Canvas, hex, luck, smooth};
use super::*;
use crate::surface::{Info, Surface, Toon, ToonKind};
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "leafy-tree",
        theme: "painted",
        about: "Tree with soft, painted leaves for drawn looks, 7 m. Variants are fresh green, deep green, golden and autumn red",
        make: leafy_tree,
    },
    Block {
        name: "leafy-bush",
        theme: "painted",
        about: "Round bush with painted leaves, 1.3 m. Variants are fresh green, deep green, pink blossom and white blossom",
        make: bush,
    },
    Block {
        name: "soft-hill",
        theme: "painted",
        about: "Smooth green hill with painted trees on it, 44 m wide, for the background. Variants 3 and 4 also have cherry trees",
        make: hill,
    },
    Block {
        name: "far-peak",
        theme: "painted",
        about: "Far mountain with sharp ridges, blue shade and snow in its gullies, 80 m wide. Make it larger with scale",
        make: peak,
    },
    Block {
        name: "soft-grass",
        theme: "painted",
        about: "Patch of fine painted grass, 1.8 m wide, very light to draw. Variants 1 and 2 are plain, 3 has white and pink flowers, 4 blue and yellow ones. Scatter many",
        make: grass,
    },
    Block {
        name: "soft-fern",
        theme: "painted",
        about: "Fern with finely cut, painted fronds, 1.5 m wide",
        make: soft_fern,
    },
];

/// What a crown is made of.
#[derive(Clone, Copy, PartialEq)]
pub enum Spray {
    Blossom,
    Leaves,
}

pub fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

/// Chance on a grid of `nx` by `ny` that closes at the edges of the picture.
pub fn tiled(p: Vec2, nx: i32, ny: i32, seed: i32) -> f32 {
    let q = p * vec2(nx as f32, ny as f32);
    let (i, f) = (q.floor(), q - q.floor());
    let f = f * f * (Vec2::splat(3.0) - f * 2.0);
    let at = |x: i32, y: i32| {
        luck(
            (i.x as i32 + x).rem_euclid(nx) * 7919
                + (i.y as i32 + y).rem_euclid(ny) * 104_729
                + seed * 15_485_863,
        )
    };
    (at(0, 0) * (1.0 - f.x) + at(1, 0) * f.x) * (1.0 - f.y)
        + (at(0, 1) * (1.0 - f.x) + at(1, 1) * f.x) * f.y
}
/// Paint a sheet once, however many blocks want it, also when several are being made at the same time.
pub fn once(key: String, paint: impl FnOnce() -> Surface) -> Surface {
    use std::sync::{Arc, Mutex, OnceLock};
    type Shared = Arc<OnceLock<Surface>>;
    static ALL: Mutex<std::collections::BTreeMap<String, Shared>> =
        Mutex::new(std::collections::BTreeMap::new());
    let one = ALL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_default()
        .clone();
    one.get_or_init(paint).clone()
}
/// Bark with deep cracks along the trunk, scales between them, fine grain, and moss and lichen here and there. About 0.95 m wide.
pub fn bark(color: u32, moss: f32) -> Surface {
    once(format!("bark {color} {moss}"), || paint_bark(color, moss))
}
fn paint_bark(color: u32, moss: f32) -> Surface {
    let base = hex(color);
    let height = |p: Vec2| {
        let bend = vec2(tiled(p, 5, 4, 1) - 0.5, tiled(p, 4, 6, 2) - 0.5);
        let p = p + bend * vec2(0.10, 0.05);
        let ridge = |nx, ny, s| 1.0 - (tiled(p, nx, ny, s) * 2.0 - 1.0).abs();
        let crack =
            smooth(0.97, 0.60, ridge(11, 3, 3)) * 0.62 + smooth(0.98, 0.70, ridge(23, 7, 4)) * 0.25;
        let split = smooth(0.985, 0.80, ridge(6, 15, 5)) * 0.10;
        crack
            + split
            + 0.10 * tiled(p, 60, 18, 6)
            + 0.07 * tiled(p, 150, 60, 7)
            + 0.05 * tiled(p, 300, 240, 8)
    };
    let mut c = Canvas::new(1024, base);
    // The height is asked for many times, so work it out only once.
    let size = c.size();
    let mut heights = Canvas::new(1024, Vec3::ZERO);
    heights.change(Vec2::ZERO, Vec2::ONE, |p, o| o[0] = height(p));
    let height = |p: Vec2| {
        let at = |v: f32| (v * size as f32).floor() as i32;
        heights.at(
            at(p.x).rem_euclid(size as i32) as usize,
            at(p.y).rem_euclid(size as i32) as usize,
        )[0]
    };
    c.all(|p| {
        let h = height(p);
        let tone = 0.75 + 0.5 * tiled(p, 7, 9, 11);
        let warm = mix(
            vec3(1.08, 0.98, 0.88),
            vec3(0.92, 1.0, 1.08),
            tiled(p, 5, 5, 12),
        );
        let mut o = base * warm * tone * (0.16 + 0.95 * smooth(0.15, 1.05, h));
        let grey = smooth(
            0.60,
            0.78,
            tiled(p, 6, 8, 13) * 0.7 + tiled(p, 40, 44, 14) * 0.3,
        ) * smooth(0.5, 0.9, h);
        o = mix(
            o,
            vec3(0.36, 0.38, 0.32) * (0.7 + 0.5 * tiled(p, 90, 90, 15)),
            grey * 0.45,
        );
        let green = smooth(
            0.50,
            0.72,
            tiled(p, 4, 5, 16) * 0.65 + tiled(p, 50, 50, 17) * 0.35,
        );
        (
            mix(
                o,
                vec3(0.085, 0.125, 0.028) * (0.6 + 0.8 * tiled(p, 160, 160, 18)),
                green * moss,
            ),
            1.0,
        )
    });
    let mut f = Canvas::new(1024, vec3(0.5, 0.5, 0.85));
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let e = 1.0 / size as f32;
        let h = height(p);
        let x = (height(p - vec2(e, 0.0)) - height(p + vec2(e, 0.0))) * 7.0;
        let y = (height(p - vec2(0.0, e)) - height(p + vec2(0.0, e))) * 7.0;
        let n = vec3(x, y, 1.0).normalize();
        *o = [
            0.5 + 0.5 * n.x,
            0.5 + 0.5 * n.y,
            0.92 - 0.16 * smooth(0.5, 1.1, h),
            0.25 + 0.75 * smooth(0.1, 0.8, h),
        ];
    });
    let info = Info {
        about: "Bark".into(),
        tile: 1.0,
        normal_strength: 1.0,
        ..Default::default()
    };
    Surface {
        info,
        color: Some(c.picture()),
        fine: Some(f.picture()),
        extra: None,
        living: None,
    }
}
pub fn leaf_surface(name: &str, color: Canvas, shade: [f32; 3], soft: f32) -> Surface {
    let toon = Toon {
        kind: ToonKind::Leaf,
        shade,
        edge: 0.04,
        soft,
        line_width: 0.0,
        rim: 0.0,
        shine: 0.0,
        real: 0.75,
        ..Default::default()
    };
    let info = Info {
        about: name.into(),
        tile: 1.0,
        normal_strength: 0.0,
        cutout: true,
        toon: Some(toon),
        ..Default::default()
    };
    let mut fine = Canvas::new(8, vec3(0.5, 0.5, 1.0));
    fine.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 1.0);
    Surface {
        info,
        color: Some(color.picture()),
        fine: Some(fine.picture()),
        extra: None,
        living: None,
    }
}

/// Four round sprays, two by two: two in full light, one between and one for the shade. `c` goes from dark to light.
pub fn sprays(kind: Spray, c: &[u32]) -> Surface {
    once(format!("sprays {} {c:?}", kind as u8), || {
        paint_sprays(kind, c)
    })
}
fn paint_sprays(kind: Spray, c: &[u32]) -> Surface {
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
                    let edge =
                        0.52 + 0.48 * (1.0 - k * k).max(0.0).sqrt() - 0.13 * smooth(0.22, 0.0, k);
                    let mut o = mix(
                        deep * vec3(1.02, 0.86, 0.95),
                        color,
                        smooth(0.05, 0.62, far),
                    );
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
                let way = (vec2(turn.cos(), turn.sin())
                    + vec2(spin.cos(), spin.sin()) * 0.8
                    + vec2(0.0, 0.45))
                .normalize_or(Vec2::Y);
                a.layer(place - long * 1.4, place + long * 1.5, |p| {
                    let d = p - place - vec2(0.003, 0.007);
                    (
                        deep,
                        0.4 * smooth(
                            1.3,
                            0.6,
                            vec2(d.dot(way) / long, d.dot(way.perp()) / (wide * 1.4)).length(),
                        ),
                    )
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
    let (name, shade) = if kind == Spray::Blossom {
        ("Blossom", [0.86, 0.72, 0.80])
    } else {
        ("Leaves", [0.46, 0.60, 0.66])
    };
    leaf_surface(name, a, shade, 0.10)
}

/// A soft cloud of sprays around `at`. `heart` is the middle of the whole tree: light falls on it as on one body.
pub fn cloud(
    m: &mut Maker,
    sheet: usize,
    at: Vec3,
    radius: Vec3,
    heart: Vec3,
    size: f32,
    core: u32,
) {
    m.leaf_paint(core);
    m.lump(at, radius * 0.34, 1, 0.15, false);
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
        let (u, v) = (
            (u * turn.cos() + v * turn.sin()) * s,
            (v * turn.cos() - u * turn.sin()) * s,
        );
        let p = [
            middle - u - v,
            middle + u - v,
            middle + u + v,
            middle - u + v,
        ];
        let n = p.map(|p| {
            (((p - at) / radius).normalize_or(d) * 1.1 + (p - heart).normalize_or(d) * 0.6)
                .normalize_or(Vec3::Y)
        });
        let light = d.y * 0.5 + 0.5 + m.r(-0.22, 0.22);
        let q = if light > 0.62 {
            m.chance(0.5) as u32
        } else if light > 0.30 {
            2
        } else {
            3
        };
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        m.card(sheet, p, n, low, low + 0.5);
    }
}

fn leafy_tree(m: &mut Maker) {
    let colors = m.choose::<&[u32]>(&[
        &[0x2c5a34, 0x3f7f3a, 0x62a544, 0x93c957, 0xc4e27a],
        &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078],
        &[0x7a5a1e, 0xb08228, 0xdcae3a, 0xf2d060, 0xfbe89a],
        &[0x7a2420, 0xb03a26, 0xdc5e30, 0xf28a48, 0xfbb878],
    ]);
    let sheet = m.sheet(sprays(Spray::Leaves, colors));
    let high = m.r(2.5, 3.1);
    let trunk = m.sheet(bark(0xa68a72, 0.55));
    m.bough(
        trunk,
        &[
            (vec3(0.0, -0.2, 0.0), 0.46),
            (vec3(0.0, 0.15, 0.0), 0.32),
            (vec3(0.06, 1.2, 0.02), 0.24),
            (vec3(-0.04, high, 0.05), 0.20),
        ],
        12,
    );
    for (_, a) in ring(6) {
        let (a, far) = (a + m.r(-0.3, 0.3), m.r(0.7, 1.0));
        m.bough(
            trunk,
            &[
                (vec3(0.0, 0.35, 0.0), 0.16),
                (polar(0.42, a) + Vec3::Y * 0.1, 0.10),
                (polar(far, a) - Vec3::Y * 0.1, 0.03),
            ],
            6,
        );
    }
    let from = vec3(-0.04, high - 0.1, 0.05);
    let heart = vec3(0.0, high + 1.5, 0.0);
    for (i, a) in ring(6) {
        let a = a + m.r(-0.3, 0.3);
        let end = from
            + polar(m.r(1.2, 1.7), a)
            + Vec3::Y
                * if i % 2 == 0 {
                    m.r(0.5, 0.9)
                } else {
                    m.r(1.3, 1.9)
                };
        m.bough(
            trunk,
            &[
                (from, 0.15),
                (from.lerp(end, 0.5) + Vec3::Y * 0.12, 0.10),
                (end, 0.04),
            ],
            8,
        );
        let r = m.r(1.05, 1.35);
        cloud(
            m,
            sheet,
            end + Vec3::Y * 0.25,
            vec3(r, r * 0.82, r),
            heart,
            0.82,
            colors[1],
        );
    }
    let r = m.r(1.35, 1.6);
    cloud(
        m,
        sheet,
        from + Vec3::Y * 2.5,
        vec3(r, r * 0.85, r),
        heart,
        0.85,
        colors[1],
    );
}

fn bush(m: &mut Maker) {
    let (kind, colors) = m.choose::<(Spray, &[u32])>(&[
        (
            Spray::Leaves,
            &[0x2c5a34, 0x3f7f3a, 0x62a544, 0x93c957, 0xc4e27a],
        ),
        (
            Spray::Leaves,
            &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078],
        ),
        (
            Spray::Blossom,
            &[0xa04a78, 0xcf6f9c, 0xea98ba, 0xf8c2d6, 0xffe2ec],
        ),
        (
            Spray::Blossom,
            &[0x8a92b4, 0xb8c0d8, 0xdde2ee, 0xf4f5fa, 0xffffff],
        ),
    ]);
    let sheet = m.sheet(sprays(kind, colors));
    let green = m.sheet(sprays(
        Spray::Leaves,
        &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078],
    ));
    for (i, a) in ring(4) {
        let (p, r) = (
            polar(m.r(0.26, 0.4), a + m.r(-0.4, 0.4)) + Vec3::Y * m.r(0.36, 0.5),
            m.r(0.42, 0.54),
        );
        cloud(
            m,
            if i % 2 == 0 { sheet } else { green },
            p,
            vec3(r, r * 0.86, r),
            Vec3::Y * 0.2,
            0.42,
            0x2d6a46,
        );
    }
}

/// A piece of land: `height` for places from -1 to 1, and the paint for each triangle from its place and how steep it is.
fn land(
    m: &mut Maker,
    half: f32,
    cells: usize,
    height: impl Fn(Vec2) -> f32,
    paint: impl Fn(&mut Maker, Vec3, Vec3),
) {
    let side = cells + 1;
    let place = |k: usize| vec2((k % side) as f32, (k / side) as f32) / cells as f32 * 2.0 - 1.0;
    let e = 0.6 / cells as f32;
    let all: Vec<(Vec3, Vec3)> = (0..side * side)
        .map(|k| {
            let p = place(k);
            let n = vec3(
                height(p - Vec2::X * e) - height(p + Vec2::X * e),
                2.0 * e * half,
                height(p - Vec2::Y * e) - height(p + Vec2::Y * e),
            );
            (vec3(p.x * half, height(p), p.y * half), n.normalize())
        })
        .collect();
    for j in 0..cells {
        for i in 0..cells {
            let k = j * side + i;
            for t in [[k, k + side, k + side + 1], [k, k + side + 1, k + 1]] {
                let c = t.map(|k| all[k]);
                if c.iter().all(|c| c.0.y < -0.5) {
                    continue;
                }
                paint(
                    m,
                    (c[0].0 + c[1].0 + c[2].0) / 3.0,
                    (c[0].1 + c[1].1 + c[2].1) / 3.0,
                );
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
        if d <= 0.0 {
            -1.0
        } else {
            d * d * top * (0.7 + 0.6 * noise(vec3(p.x, 0.0, p.y) * 2.5 + s))
        }
    };
    land(m, 22.0, 44, height, |m, _, _| m.paint(Grass, 0x5f8f42));
    let green = m.sheet(sprays(
        Spray::Leaves,
        &[0x2c5a34, 0x3f7f3a, 0x62a544, 0x93c957, 0xc4e27a],
    ));
    let other = if m.variant % 4 >= 2 {
        m.sheet(sprays(
            Spray::Blossom,
            &[0xb86a8c, 0xdd8fae, 0xf3b3c8, 0xfbd0dc, 0xffeaf0],
        ))
    } else {
        m.sheet(sprays(
            Spray::Leaves,
            &[0x1f4a3c, 0x2d6a46, 0x468c4e, 0x6fb05c, 0xa3d078],
        ))
    };
    for i in 0..16 {
        let p = polar(m.r(2.0, 15.0), i as f32 * 2.4);
        let at = p + Vec3::Y * height(vec2(p.x, p.z) / 22.0);
        let r = m.r(1.3, 2.1);
        m.paint(Walnut, 0x6e5140);
        m.post(at - Vec3::Y * 0.2, 0.16, 0.12, r * 1.2, 6);
        for _ in 0..3 {
            let q = at + vec3(m.r(-0.7, 0.7), r * m.r(0.9, 1.5), m.r(-0.7, 0.7));
            cloud(
                m,
                if i % 3 == 0 { other } else { green },
                q,
                vec3(r, r * 0.8, r) * 0.8,
                at + Vec3::Y * r,
                1.5,
                0x3f7f3a,
            );
        }
    }
}

fn peak(m: &mut Maker) {
    let s = vec3(m.r(0.0, 90.0), 0.0, m.r(0.0, 90.0));
    let top = m.r(34.0, 44.0);
    let ridge = move |p: Vec2, k: f32| 1.0 - (noise(vec3(p.x, 0.0, p.y) * k + s) * 2.0 - 1.0).abs();
    let height = move |p: Vec2| {
        // Bent a little, so that it isn't a cone.
        let q = p + vec2(
            noise(vec3(p.x, 3.0, p.y) * 2.0 + s),
            noise(vec3(p.x, 9.0, p.y) * 2.0 + s),
        ) * 0.24
            - 0.12;
        let d = 1.0 - q.length() * 1.06;
        if d <= 0.0 || p.length() > 0.98 {
            return -1.0;
        }
        // Ridges that run down from the top.
        let a = q.y.atan2(q.x);
        let rib = (a * 3.0 + s.x + noise(vec3(q.x, 0.0, q.y) * 5.0 + s) * 2.2).sin() * 0.5
            + (a * 7.0 + s.z + noise(vec3(q.x, 5.0, q.y) * 9.0) * 2.6).sin() * 0.25;
        d.powf(1.35)
            * top
            * (1.0
                + rib * 0.30 * (1.0 - d)
                + (ridge(q, 5.0) - 0.5) * 0.22
                + (ridge(q, 11.0) - 0.5) * 0.10)
            + d * 2.0
    };
    land(m, 40.0, 110, height, |m, p, n| {
        // Snow reaches far down in the gullies and leaves the ridges bare.
        let t = p.y / top + noise(p * 0.22 + s) * 0.16 - 0.08
            + (n.y - 0.55) * 0.5
            + (noise(vec3(p.x * 0.55, p.y * 0.06, p.z * 0.55) + s) - 0.5) * 0.42;
        let blend = |a: u32, b: u32, k: f32| {
            let c = mix(hex(a), hex(b), k) * 255.0;
            (c.x as u32) << 16 | (c.y as u32) << 8 | c.z as u32
        };
        let rock = blend(0x5b6c74, 0x7f8aa8, smooth(0.15, 0.5, t));
        let ground = blend(0x5d8a5a, rock, smooth(0.10, 0.24, t));
        m.paint(Plain, blend(ground, 0xf6f8ff, smooth(0.50, 0.60, t)));
    });
}

/// Four tufts of grass, side by side in two rows.
fn tufts(flowers: &[u32]) -> Surface {
    let ramp = [0x2c5230, 0x44703a, 0x6a9446, 0xa0b862].map(hex);
    let mut a = Canvas::new(1024, ramp[1]);
    a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
    for q in 0..4 {
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        for i in 0..96 {
            let r = |k: i32| luck(i * 37 + k * 811 + q * 4001);
            let back = i as f32 / 96.0;
            let foot = low + vec2(0.05 + 0.40 * r(1), 0.499);
            // Lower and thinner towards the sides, so that a tuft has no straight edge.
            let middle = 1.0 - ((foot.x - low.x - 0.25) / 0.205).powi(2);
            let high = 0.47
                * (0.40 + 0.55 * r(2))
                * (1.12 - 0.35 * back)
                * (0.16 + 0.84 * middle.max(0.0).sqrt());
            let lean = (r(3) - 0.5) * 0.16 + (foot.x - low.x - 0.25) * 0.22;
            let wide = 0.0042 + 0.0030 * r(4);
            let (dark, light) = (
                mix(ramp[0], ramp[1], back),
                mix(ramp[2], ramp[3], back * 0.7 + 0.3 * r(5)),
            );
            // Every blade has its own green, and some are dry.
            let own = vec3(0.86 + 0.30 * r(6), 0.92 + 0.14 * r(7), 0.80 + 0.30 * r(8));
            let dry = if r(9) > 0.90 { 0.6 } else { 0.0 };
            let (dark, light) = (dark * own, mix(light * own, hex(0xc2ae72), dry));
            let reach = lean.abs() + wide * 2.0;
            // Stay inside this tuft's quarter, or a tip would show up on the next card.
            let (from, to) = (
                vec2((foot.x - reach).max(low.x + 0.003), foot.y - high),
                vec2((foot.x + reach).min(low.x + 0.497), foot.y),
            );
            a.stamp(from, to, |p| {
                let t = (foot.y - p.y) / high;
                let d = p.x - foot.x - lean * t * t;
                let half = wide * (1.0 - t).max(0.0).powf(0.55) * (0.75 + 0.5 * t);
                let o = mix(dark, light, smooth(0.05, 0.95, t));
                // A bright rib and a darker side.
                let o = mix(
                    mix(o, dark, 0.45 * smooth(0.0, half, d)),
                    light * 1.12,
                    0.4 * smooth(0.0011, 0.0003, d.abs()),
                );
                (o, smooth(0.0, 0.0012, half - d.abs()))
            });
        }
        for i in 0..if flowers.is_empty() { 0 } else { 9 } {
            let r = |k: i32| luck(i * 53 + k * 619 + q * 7001);
            let place = low + vec2(0.07 + 0.36 * r(1), 0.06 + 0.22 * r(2));
            let foot = vec2(place.x * 0.7 + (low.x + 0.25) * 0.3, low.y + 0.499);
            a.stamp(
                vec2(place.x.min(foot.x) - 0.01, place.y),
                vec2(place.x.max(foot.x) + 0.01, foot.y),
                |p| {
                    let t = (foot.y - p.y) / (foot.y - place.y);
                    (
                        mix(ramp[0], ramp[2], t),
                        smooth(
                            0.0032,
                            0.0018,
                            (p.x - foot.x - (place.x - foot.x) * t * t).abs(),
                        ),
                    )
                },
            );
            let (c, size) = (
                hex(flowers[(r(3) * flowers.len() as f32) as usize % flowers.len()]),
                0.020 + 0.010 * r(4),
            );
            a.stamp(place - size, place + size, |p| {
                let d = (p - place) / size * vec2(1.0, 1.25);
                let (far, k) = (
                    d.length(),
                    (((d.y.atan2(d.x) + r(5) * 6.0) / TAU * 5.0).rem_euclid(1.0) - 0.5).abs() * 2.0,
                );
                let edge = 0.45 + 0.5 * (1.0 - k * k).max(0.0).sqrt();
                let o = mix(
                    mix(c * 0.78, c, smooth(0.1, 0.6, far)),
                    c * 0.72,
                    0.5 * smooth(0.8, 1.0, k),
                );
                (
                    mix(o, vec3(0.98, 0.80, 0.30), smooth(0.24, 0.16, far)),
                    smooth(edge, edge - 0.08, far),
                )
            });
        }
    }
    leaf_surface("Grass", a, [0.50, 0.62, 0.72], 0.12)
}

/// Clover, small leaves and short grass seen from above, with ragged edges.
fn carpet() -> Surface {
    let mut a = Canvas::new(1024, hex(0x3c6434));
    a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
    for i in 0..1500 {
        let r = |k: i32| luck(i * 41 + k * 733 + 90_001);
        let turn = r(1) * TAU;
        let far = r(2).sqrt() * (0.40 + 0.07 * (turn * 5.0).sin() + 0.03 * (turn * 11.0).sin());
        let place = vec2(0.5, 0.5) + vec2(turn.cos(), turn.sin()) * far;
        let (up, spin) = (i as f32 / 1500.0, r(3) * TAU);
        let color = mix(
            hex(0x274a2a),
            if r(4) > 0.5 {
                hex(0x6b9446)
            } else {
                hex(0x527f48)
            },
            0.15 + 0.85 * up,
        ) * (0.85 + 0.3 * r(5));
        if r(6) > 0.45 {
            let size = 0.011 + 0.010 * r(7);
            a.stamp(place - size, place + size, |p| {
                let d = (p - place) / size;
                let k = (((d.y.atan2(d.x) + spin) / TAU * 3.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
                let edge = 0.30 + 0.68 * (1.0 - k * k).max(0.0).sqrt() - 0.12 * smooth(0.2, 0.0, k);
                let pale = smooth(0.12, 0.05, (d.length() - 0.55 + 0.12 * k).abs());
                (
                    mix(
                        mix(color, color * 0.55, smooth(0.75, 1.0, k)),
                        color * 1.35,
                        pale * 0.6,
                    ),
                    smooth(edge, edge - 0.08, d.length()),
                )
            });
        } else {
            let (way, long) = (Vec2::from_angle(spin), 0.022 + 0.030 * r(7));
            a.stamp(place - long, place + long, |p| {
                let d = p - place;
                let (u, v) = (d.dot(way) / long, d.dot(way.perp()));
                let half = 0.0036 * (1.0 - u * u).max(0.0).sqrt();
                (
                    mix(color * 0.75, color * 1.25, smooth(-1.0, 1.0, u)),
                    smooth(0.0, 0.0012, half - v.abs()),
                )
            });
        }
    }
    leaf_surface("Clover", a, [0.58, 0.66, 0.70], 0.16)
}
/// One frond of a fern in each quarter, from its foot below to its tip above.
fn fronds() -> Surface {
    let mut a = Canvas::new(1024, hex(0x3c6434));
    a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
    for q in 0..4 {
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        let bend = |t: f32| {
            low + vec2(
                0.25 + 0.05 * (t * 2.2 + q as f32 * 1.7).sin() - 0.05 * (q as f32 * 1.7).sin(),
                0.494 - 0.47 * t,
            )
        };
        for k in (0..34).rev() {
            let t = 0.10 + 0.88 * k as f32 / 34.0;
            let long = 0.185 * (1.0 - t).powf(0.75) * smooth(0.0, 0.22, t).max(0.25);
            for s in [-1.0f32, 1.0] {
                let r = |n: i32| luck(k * 97 + n * 331 + q * 1009 + if s > 0.0 { 5 } else { 0 });
                let way = vec2(s, -0.42 - 0.3 * t + 0.10 * (r(1) - 0.5)).normalize();
                let foot = bend(t);
                let color = mix(hex(0x2f5c2c), hex(0x8cb04c), 0.25 + 0.55 * t + 0.2 * r(2));
                let tip = foot + way * long;
                a.stamp(foot.min(tip) - 0.016, foot.max(tip) + 0.016, |p| {
                    let d = p - foot;
                    let (u, v) = (d.dot(way) / long, d.dot(way.perp()));
                    // Each leaf is cut into small lobes itself.
                    let lobes = 0.62 + 0.38 * ((u * 9.0 + v.signum() * 0.1).fract() * PI).sin();
                    let half =
                        0.0125 * (1.0 - u).max(0.0).powf(0.6) * lobes * smooth(-0.01, 0.06, u);
                    let o = mix(
                        mix(color * 0.62, color, smooth(0.0, 0.5, u)),
                        color * 1.35,
                        0.6 * smooth(0.0013, 0.0004, v.abs()),
                    );
                    (o, smooth(0.0, 0.0012, half - v.abs()))
                });
            }
        }
        for k in 0..60 {
            let place = bend(k as f32 / 62.0);
            let wide = 0.0034 * (1.0 - k as f32 / 75.0);
            a.stamp(place - 0.008, place + 0.008, |p| {
                (
                    hex(0x7f8f48),
                    smooth(wide, wide - 0.001, (p - place).length()),
                )
            });
        }
    }
    leaf_surface("Fern", a, [0.52, 0.62, 0.68], 0.14)
}
fn soft_fern(m: &mut Maker) {
    let sheet = m.sheet(once("fronds".into(), fronds));
    let count = 9 + m.variant as i32 % 3 * 2;
    for (i, a) in ring(count as usize) {
        let a = a + m.r(-0.22, 0.22);
        let (out, long, rise) = (
            polar(1.0, a),
            m.r(0.55, 0.85),
            if i % 3 == 0 { 1.15 } else { m.r(0.6, 0.95) },
        );
        let side = out.cross(Vec3::Y) * long * 0.36;
        let p = |t: f32| out * long * t * 0.95 + Vec3::Y * (rise * t - 0.72 * t * t) * long;
        let q = m.r(0.0, 4.0) as u32 % 4;
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        for k in 0..5 {
            let (t0, t1) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
            let up = |t: f32| {
                ((p(t + 0.05) - p(t - 0.05)).cross(-side))
                    .normalize_or(Vec3::Y)
                    .lerp(Vec3::Y, 0.4)
                    .normalize()
            };
            let (n0, n1) = (up(t0), up(t1));
            m.card(
                sheet,
                [p(t0) - side, p(t0) + side, p(t1) + side, p(t1) - side],
                [n0, n0, n1, n1],
                low + vec2(0.0, 0.5 * (1.0 - t1)),
                low + vec2(0.5, 0.5 * (1.0 - t0)),
            );
        }
    }
    m.leaf_paint(0x4a6a38);
    m.lump(Vec3::Y * 0.02, vec3(0.07, 0.05, 0.07), 1, 0.2, false);
}
fn grass(m: &mut Maker) {
    let floor = m.sheet(once("carpet".into(), carpet));
    for i in 0..3 {
        let p = polar(0.42, i as f32 * 2.1 + m.r(-0.3, 0.3)) + Vec3::Y * (0.022 + i as f32 * 0.012);
        let (a, s) = (m.r(0.0, TAU), m.r(0.72, 0.92));
        let (u, v) = (
            vec3(a.cos(), m.r(-0.02, 0.02), a.sin()) * s,
            vec3(a.sin(), m.r(-0.02, 0.02), -a.cos()) * s,
        );
        m.card(
            floor,
            [p - u - v, p + u - v, p + u + v, p - u + v],
            [Vec3::Y; 4],
            Vec2::ZERO,
            Vec2::ONE,
        );
    }
    let flowers = m.choose::<&[u32]>(&[
        &[],
        &[],
        &[0xffffff, 0xf8bcd2, 0xffe9f0],
        &[0x7fa2f0, 0xf8dc6a, 0xa9b8fa],
    ]);
    let sheet = m.sheet(once(format!("tufts {flowers:?}"), || tufts(flowers)));
    let tall = if m.variant % 4 == 2 { 1.25 } else { 1.0 };
    for i in 0..20 {
        let p = polar(
            0.78 * ((i as f32 + 0.5) / 20.0).sqrt(),
            i as f32 * 2.4 + m.r(-0.3, 0.3),
        ) - Vec3::Y * 0.02;
        let turn = m.r(0.0, TAU);
        let (w, h) = (m.r(0.30, 0.40), m.r(0.30, 0.46) * tall);
        let side = vec3(turn.cos(), 0.0, turn.sin()) * w;
        // Leaning cards cover the ground when seen from above.
        let up = vec3(-turn.sin(), 0.0, turn.cos()) * h * m.r(-0.55, 0.55) + Vec3::Y * h;
        let q = m.r(0.0, 4.0) as u32 % 4;
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        m.card(
            sheet,
            [p - side, p + side, p + side + up, p - side + up],
            [Vec3::Y; 4],
            low,
            low + 0.5,
        );
    }
    // Something solid has to be there, so a few small stems stand in the middle.
    for _ in 0..5 {
        m.leaf_paint(0x4a823f);
        let foot = polar(m.r(0.0, 0.5), m.r(0.0, TAU));
        let tip = foot + vec3(m.r(-0.05, 0.05), m.r(0.14, 0.24), m.r(-0.05, 0.05));
        m.blade(foot, tip, 0.012);
    }
}

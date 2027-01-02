//! Map pieces for arenas where teams meet: a sunny harbour town in clean shapes and strong colours.
//! They fit a grid of 4 m, walls are 4 m high and 0.4 m thick, and raised ground comes in steps of 1 m, which a jump reaches.
//! Variants 1 to 4 are colours that go together, so that every quarter of a map can have its own.

use super::ruins::{quarter, twigs};
use super::slab::{band, rounded};
use super::*;
use Material::*;

const fn t(name: &'static str, about: &'static str, make: fn(&mut Maker)) -> Block {
    Block {
        name,
        theme: "tactical",
        about,
        make,
    }
}

pub const BLOCKS: &[Block] = &[
    t(
        "tac-wall",
        "Plaster wall, 4 m wide, 4 m high and 0.4 m thick. Runs along X. Variants 1 to 4 are colours for all pieces of this theme",
        wall,
    ),
    t("tac-wall-half", "The same wall, 2 m wide", wall_half),
    t(
        "tac-wall-upper",
        "The same wall without a foot, to stand on top of another one at a height of 4 m",
        wall_upper,
    ),
    t(
        "tac-doorway",
        "Wall with an opening 1.8 m wide and 2.7 m high, with a strong frame",
        doorway,
    ),
    t(
        "tac-gateway",
        "Wall with a wide arch, 3 m wide and 3.2 m high, for main ways",
        gateway,
    ),
    t(
        "tac-window",
        "Wall with a window to look and shoot through, its sill at 1.2 m",
        window,
    ),
    t(
        "tac-shutter",
        "Wall with a closed rolling door, 3 m wide",
        shutter,
    ),
    t(
        "tac-corner",
        "Pillar 0.6 m wide and 4.2 m high, for corners and the ends of walls",
        corner,
    ),
    t(
        "tac-low-wall",
        "Wall to crouch behind, 4 m wide and 1.1 m high",
        low_wall,
    ),
    t(
        "tac-column",
        "Round column, 4 m high, to hide behind",
        column,
    ),
    t(
        "tac-floor",
        "Ground of large tiles, 4 x 4 m. Its top is at the height of 0, so it lies in the ground",
        floor,
    ),
    t(
        "tac-platform",
        "Raised ground, 4 x 4 m and 1 m high. Stack two for 2 m",
        platform,
    ),
    t(
        "tac-stairs",
        "Stairs, 4 m wide, that rise 2 m over 4 m towards -Z",
        stairs,
    ),
    t(
        "tac-ramp",
        "Ramp, 4 m wide, that rises 1 m over 4 m towards -Z",
        ramp,
    ),
    t(
        "tac-railing",
        "Railing with panels, 4 m long and 1 m high",
        railing,
    ),
    t(
        "tac-balcony",
        "Balcony to put on a wall at any height, 4 m wide and 1.4 m deep. Its floor is at the height of 0",
        balcony,
    ),
    t(
        "tac-canopy",
        "Striped cloth roof on two posts, 4 m wide, to put against a wall",
        canopy,
    ),
    t(
        "tac-house",
        "House for behind the walls, 8 x 8 m and 9 to 12 m high, with windows, balconies and a flat roof",
        house,
    ),
    t(
        "tac-crate",
        "Crate to jump on, 1.05 m in each direction",
        crate_small,
    ),
    t(
        "tac-crate-large",
        "Large crate for full cover, 1.7 m wide and 2 m high",
        crate_large,
    ),
    t(
        "tac-crate-stack",
        "Three crates that are stacked as steps, up to 2.1 m",
        crate_stack,
    ),
    t(
        "tac-case",
        "Long supply case with clasps, 1.5 m wide and 0.6 m high",
        case,
    ),
    t("tac-barrel", "Metal barrel, 1.1 m high", barrel),
    t(
        "tac-barrier",
        "Movable barrier to crouch behind, 2 m wide and 1.15 m high",
        barrier,
    ),
    t(
        "tac-planter",
        "Large planter with a bush, 2 m wide, as low cover",
        planter,
    ),
    t(
        "tac-generator",
        "Generator with vents, a panel and lights, 2.4 m wide and 1.7 m high",
        generator,
    ),
    t(
        "tac-reel",
        "Cable drum that lies on its side, 1 m high",
        reel,
    ),
    t(
        "tac-pipes",
        "Pipes with a wheel for a wall, 4 m wide and 1 to 3 m high. Its back is at the front of a wall",
        pipes,
    ),
    t("tac-cooler", "Cooling unit for a wall, 1 m wide", cooler),
    t(
        "tac-lamp",
        "Lamp for a wall, to put at a height of 3 m",
        lamp,
    ),
    t(
        "tac-site",
        "Ground with a painted letter, 4 x 4 m, for a place to attack. Variants 1 to 4 are A, B, C and D",
        site,
    ),
    t(
        "tac-sign",
        "Sign with a letter and an arrow for a wall. Variants 1 to 4 are A, B, C and D",
        sign,
    ),
    t(
        "tac-target",
        "Practice figure on a stand, 1.8 m high, with a marked head and chest",
        target,
    ),
    t(
        "tac-target-round",
        "Round practice target on a stand, 1.7 m high",
        target_round,
    ),
];

/// The colours of one quarter.
#[derive(Clone, Copy)]
struct Look {
    wall: u32,
    foot: u32,
    trim: u32,
    accent: u32,
    second: u32,
    tile: u32,
}

const METAL: u32 = 0x5b6470;
const DARK: u32 = 0x23272f;

fn look(m: &Maker) -> Look {
    let l = |wall, foot, trim, accent, second, tile| Look {
        wall,
        foot,
        trim,
        accent,
        second,
        tile,
    };
    m.choose(&[
        l(0xe3cfa8, 0x9a7f63, 0xf2e6cd, 0x2c9c94, 0xd8694a, 0xc2a888),
        l(0xe9e4da, 0x6d7f92, 0xfaf6ec, 0xe0624e, 0x3c5f86, 0xb9b6ae),
        l(0xcf8e74, 0x7c5350, 0xf0d9c0, 0x35527e, 0xe0a94c, 0xb58f7c),
        l(0x9fb0b4, 0x4e5f6c, 0xdfe6e4, 0xeeb03c, 0x3a8a80, 0x98a2a6),
    ])
}

/// A box that stands on y.
fn on(m: &mut Maker, x: f32, y: f32, z: f32, size: Vec3, bevel: f32) {
    m.block(vec3(x, y + size.y * 0.5, z), size, bevel);
}

/// A flat painted shape on the front of a wall, 2 cm thick.
fn flat(m: &mut Maker, color: u32, z: f32, p: &[(f32, f32)]) {
    m.paint(Plaster, color);
    let p: Vec<Vec2> = p.iter().map(|p| (*p).into()).collect();
    m.slab(&p, Vec3::Z * z, 0.03, 0.006);
}

const THICK: f32 = 0.4;

/// Details of a solid that is already written down, with edges that wear.
fn fine(m: &mut Maker, f: impl FnOnce(&mut Maker)) {
    let old = m.wears;
    m.inside += 1;
    m.wears = true;
    f(m);
    m.wears = old;
    m.inside -= 1;
}
/// A moulding that runs around something with four sides: (out, up) from below to the top, out from half its size.
fn ring_of(m: &mut Maker, hx: f32, hz: f32, line: &[(f32, f32)]) {
    let paint = m.part;
    for w in line.windows(2) {
        let at = |p: (f32, f32)| {
            [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
                .map(|s: (f32, f32)| vec3(s.0 * (hx + p.0), p.1, s.1 * (hz + p.0)))
        };
        let (a, b) = (at(w[0]), at(w[1]));
        if m.wears && (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) < 0.03 {
            m.part |= crate::assets::WORN;
        }
        for k in 0..4 {
            let n = (k + 1) % 4;
            m.quad([a[k], a[n], b[n], b[k]], [Vec3::ZERO; 4]);
        }
        m.part = paint;
    }
}
/// A screw head that looks along +Z.
fn stud(m: &mut Maker, at: Vec3, r: f32) {
    m.turned(at, Quat::from_rotation_x(FRAC), |m| {
        m.lathe(
            &[(r, 0.0), (r, r * 0.5), (r * 0.7, r * 0.8), (0.0, r * 0.8)],
            8,
        )
    });
}

/// A strip with the same outline all along, from x0 to x1: corners of one side as (out, up, rounding) from below to the top.
/// The other side is its mirror, and the middle is filled.
fn moulding(m: &mut Maker, x0: f32, x1: f32, side: &[(f32, f32, f32)]) {
    let all: Vec<(f32, f32, f32)> = side
        .iter()
        .copied()
        .chain(side.iter().rev().map(|p| (-p.0, p.1, p.2)))
        .collect();
    m.turned(
        vec3((x0 + x1) * 0.5, 0.0, 0.0),
        Quat::from_rotation_y(FRAC),
        |m| m.slab(&rounded(&all), Vec3::ZERO, x1 - x0, 0.0),
    );
}

/// What every wall has: a foot of hewn stones with a moulded rim, from x0 to x1.
fn foot_of(m: &mut Maker, l: &Look, x0: f32, x1: f32) {
    m.paint(Stone, l.foot);
    m.edge_paint(0.55);
    on(
        m,
        (x0 + x1) * 0.5,
        0.0,
        0.0,
        vec3(x1 - x0, 0.5, THICK + 0.05),
        0.0,
    );
    m.note(
        super::solids::Form::Box,
        vec3((x0 + x1) * 0.5, 0.25, 0.0),
        Quat::IDENTITY,
        vec3(x1 - x0, 0.5, THICK + 0.14),
    );
    m.inside += 1;
    m.wears = true;
    for (y, h, shift) in [(0.0, 0.27, 0.0), (0.27, 0.22, 0.31)] {
        let mut x = x0;
        while x < x1 - 0.01 {
            let mut w = if x == x0 && shift > 0.0 {
                shift
            } else {
                m.r(0.42, 0.78)
            };
            if x1 - x - w < 0.3 {
                w = x1 - x;
            }
            m.paint(Stone, l.foot);
            m.vary(0.16);
            let out = m.r(0.0, 0.022);
            on(
                m,
                x + w * 0.5,
                y + 0.005,
                0.0,
                vec3(w - 0.014, h - 0.012, THICK + 0.11 + out * 2.0),
                0.022,
            );
            x += w;
        }
    }
    m.inside -= 1;
    m.paint(Plaster, l.trim);
    let h = THICK * 0.5;
    moulding(
        m,
        x0,
        x1,
        &[
            (h, 0.49, 0.0),
            (h + 0.095, 0.49, 0.0),
            (h + 0.1, 0.535, 0.012),
            (h + 0.075, 0.56, 0.02),
            (h + 0.05, 0.60, 0.05),
            (h + 0.02, 0.645, 0.02),
            (h, 0.65, 0.0),
        ],
    );
    m.wears = false;
}
/// The moulded rim at the top of a wall, with a row of small blocks below it.
fn cap_of(m: &mut Maker, l: &Look, x0: f32, x1: f32, y: f32) {
    let h = THICK * 0.5;
    m.wears = true;
    m.paint(Plaster, l.trim);
    moulding(
        m,
        x0,
        x1,
        &[
            (h, y - 0.46, 0.0),
            (h + 0.03, y - 0.46, 0.01),
            (h + 0.03, y - 0.42, 0.01),
            (h + 0.012, y - 0.40, 0.01),
            (h + 0.02, y - 0.24, 0.0),
            (h + 0.06, y - 0.235, 0.015),
            (h + 0.07, y - 0.19, 0.03),
            (h + 0.14, y - 0.13, 0.06),
            (h + 0.17, y - 0.125, 0.008),
            (h + 0.17, y - 0.06, 0.008),
            (h + 0.19, y - 0.05, 0.01),
            (h + 0.195, y - 0.012, 0.012),
            (h + 0.16, y, 0.0),
        ],
    );
    m.note(
        super::solids::Form::Box,
        vec3((x0 + x1) * 0.5, y - 0.3, 0.0),
        Quat::IDENTITY,
        vec3(x1 - x0, 0.09, THICK + 0.12),
    );
    m.inside += 1;
    let n = ((x1 - x0) / 0.2).round().max(1.0);
    for i in 0..n as usize {
        let x = x0 + (i as f32 + 0.5) * (x1 - x0) / n;
        m.block(
            vec3(x, y - 0.30, 0.0),
            vec3(0.095, 0.10, THICK + 0.12),
            0.01,
        );
    }
    m.inside -= 1;
    m.wears = false;
}
fn body_of(m: &mut Maker, l: &Look, x0: f32, x1: f32, y0: f32, y1: f32) {
    m.paint(Plaster, l.wall);
    m.block(
        vec3((x0 + x1) * 0.5, (y0 + y1) * 0.5, 0.0),
        vec3(x1 - x0, y1 - y0, THICK),
        0.0,
    );
}
/// An uneven outline around a place where plaster has come off.
fn bare(m: &mut Maker, x: f32, y: f32, size: f32) -> Vec<Vec2> {
    let n = 17;
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * TAU;
            let r = size * m.r(0.72, 1.0) * if i % 4 == 1 { 0.78 } else { 1.0 };
            vec2(x + a.cos() * r * 1.35, y + a.sin() * r * 0.8)
        })
        .collect()
}
/// A wall of plaster over bricks, from x0 to x1. Where plaster is missing, single bricks look out.
fn old_body(m: &mut Maker, l: &Look, x0: f32, x1: f32, y0: f32, y1: f32, spots: usize) {
    let (mid, size) = (
        vec3((x0 + x1) * 0.5, (y0 + y1) * 0.5, 0.0),
        vec3(x1 - x0, y1 - y0, THICK),
    );
    if spots == 0 {
        return body_of(m, l, x0, x1, y0, y1);
    }
    m.note(super::solids::Form::Box, mid, Quat::IDENTITY, size);
    m.inside += 1;
    let coat = 0.022;
    m.paint(Stone, l.foot);
    m.edge_paint(0.7);
    m.block(mid, size - vec3(0.0, 0.0, coat * 2.0 + 0.012), 0.0);
    for s in [-1.0f32, 1.0] {
        let mut holes: Vec<Vec<Vec2>> = vec![];
        for i in 0..spots {
            let w = (x1 - x0) / spots as f32;
            let r = m.r(0.17, 0.34);
            let x = x0 + (i as f32 + 0.5) * w + m.r(-0.2, 0.2) * w * 0.6;
            let y = if (i + (s > 0.0) as usize).is_multiple_of(2) {
                y0 + r + m.r(0.02, 0.12)
            } else {
                m.r(y0 + 0.9, y1 - 0.8)
            };
            holes.push(bare(m, x, y, r));
        }
        m.paint(Plaster, l.wall);
        m.carved(
            &[vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)],
            &holes,
            Vec3::Z * s * (THICK - coat) * 0.5,
            coat,
            0.006,
            1,
        );
        // The bricks in them, in rows that are shifted by half.
        for h in &holes {
            let (low, high) = h
                .iter()
                .fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let (bw, bh) = (0.235, 0.08);
            let (i0, i1) = ((low.y / bh).floor() as i32, (high.y / bh).ceil() as i32);
            for j in i0..i1 {
                let shift = if j % 2 == 0 { 0.0 } else { bw * 0.5 };
                for i in
                    ((low.x - shift) / bw).floor() as i32..((high.x - shift) / bw).ceil() as i32
                {
                    let p = vec2((i as f32 + 0.5) * bw + shift, (j as f32 + 0.5) * bh);
                    if p.x - bw * 0.5 < x0
                        || p.x + bw * 0.5 > x1
                        || p.y + bh * 0.5 > y1
                        || p.y - bh * 0.5 < y0
                    {
                        continue;
                    }
                    m.paint(Stone, 0xa8634a);
                    m.vary(0.24);
                    let out = m.r(0.006, 0.02);
                    m.block(
                        p.extend(s * (THICK * 0.5 - coat - 0.035 + out)),
                        vec3(bw - 0.014, bh - 0.012, 0.07),
                        0.008,
                    );
                }
            }
        }
    }
    m.inside -= 1;
}
/// A field on a wall: a moulded frame, a bead inside it, a plate of a lighter tone, fine cracks, and an iron tie that holds the wall.
fn field(m: &mut Maker, x: f32, y0: f32, w: f32, h: f32, side: f32) {
    let q = |g: f32, r: f32| {
        vec![
            (x - w * 0.5 + g, y0 + g, r),
            (x + w * 0.5 - g, y0 + g, r),
            (x + w * 0.5 - g, y0 + h - g, r),
            (x - w * 0.5 + g, y0 + h - g, r),
        ]
    };
    // Inner corners that are cut out round, as plasterers make them.
    let cut = |g: f32, r: f32| -> Vec<Vec2> {
        let (a, b) = (
            vec2(x - w * 0.5 + g, y0 + g),
            vec2(x + w * 0.5 - g, y0 + h - g),
        );
        let mut p = vec![];
        for (c, from) in [
            (a, 90.0f32),
            (vec2(b.x, a.y), 180.0),
            (b, 270.0),
            (vec2(a.x, b.y), 0.0),
        ] {
            for i in 0..=5 {
                let t = (from - i as f32 * 18.0).to_radians();
                p.push(c + vec2(t.cos(), t.sin()) * r);
            }
        }
        p
    };
    let z = side * THICK * 0.5;
    let l = look(m);
    m.carved(
        &rounded(&q(0.0, 0.0)),
        &[rounded(&q(0.085, 0.0))],
        Vec3::Z * z,
        0.05,
        0.014,
        2,
    );
    m.carved(
        &cut(0.15, 0.13),
        &[cut(0.185, 0.13)],
        Vec3::Z * z,
        0.03,
        0.009,
        1,
    );
    m.paint(Plaster, l.wall);
    m.edge_paint(1.07);
    m.slab(&cut(0.24, 0.13), Vec3::Z * z, 0.012, 0.004);
    // Cracks that start at an edge and split.
    for _ in 0..2 {
        m.paint(Plaster, l.wall);
        m.edge_paint(0.5);
        let mut at = vec2(
            x + m.r(-0.3, 0.3) * w,
            if m.chance(0.5) {
                y0 + 0.26
            } else {
                y0 + h - 0.26
            },
        );
        let up = if at.y < y0 + h * 0.5 { 1.0 } else { -1.0 };
        let mut way = vec2(m.r(-0.5, 0.5), up).normalize();
        let mut line = vec![at];
        for _ in 0..9 {
            way = (way + vec2(m.r(-0.9, 0.9), m.r(-0.35, 0.35))).normalize();
            if way.y * up < 0.15 {
                way.y = 0.3 * up;
            }
            at += way * m.r(0.05, 0.12);
            line.push(at);
        }
        for i in 0..line.len() - 1 {
            let thick = 0.007 * (1.0 - i as f32 / line.len() as f32) + 0.0015;
            m.slab(&band(&line[i..i + 2], thick), Vec3::Z * z, 0.0145, 0.0);
        }
        let (a, b) = (
            line[4],
            line[4] + vec2(-way.y, way.x).normalize() * 0.14 + Vec2::Y * up * 0.06,
        );
        m.slab(&band(&[a, b], 0.003), Vec3::Z * z, 0.0145, 0.0);
    }
    m.paint(Plaster, l.trim);
}
/// Bands of colour that run on from wall to wall, with an edge that a brush has left.
fn bands(m: &mut Maker, l: &Look, x0: f32, x1: f32) {
    for s in [-1.0f32, 1.0] {
        for (low, high, c) in [(1.24, 1.44, l.accent), (1.17, 1.205, l.second)] {
            let n = ((x1 - x0) / 0.12).ceil() as usize;
            let mut at = |i: usize, y: f32| {
                vec2(
                    x0 + (x1 - x0) * i as f32 / n as f32,
                    y + if i == 0 || i == n {
                        0.0
                    } else {
                        m.r(-0.005, 0.005)
                    },
                )
            };
            let mut p: Vec<Vec2> = (0..=n).map(|i| at(i, low)).collect();
            p.extend((0..=n).rev().map(|i| at(i, high)));
            m.paint(Plaster, c);
            m.slab(&p, Vec3::Z * s * THICK * 0.5, 0.008, 0.0);
        }
    }
}
/// A cable below the rim, held by clips.
fn cable(m: &mut Maker, x0: f32, x1: f32) {
    let n = ((x1 - x0) / 1.0).round().max(1.0) as usize;
    let z = THICK * 0.5 + 0.02;
    for i in 0..n {
        let (a, b) = (
            x0 + (x1 - x0) * i as f32 / n as f32,
            x0 + (x1 - x0) * (i + 1) as f32 / n as f32,
        );
        m.paint(Polymer, DARK);
        for (k, low) in [(0.0, 0.05), (0.03, 0.085)] {
            let line: Vec<(Vec3, f32)> = (0..=8)
                .map(|j| {
                    let t = j as f32 / 8.0;
                    (
                        vec3(a + (b - a) * t, 3.44 - k - low * 4.0 * t * (1.0 - t), z),
                        0.011,
                    )
                })
                .collect();
            m.tube(&line, 6);
        }
        m.paint(Steel, METAL);
        m.block(vec3(a + 0.02, 3.425, z), vec3(0.03, 0.08, 0.045), 0.006);
    }
}

fn wall_of(m: &mut Maker, w: f32, foot: bool) {
    let l = look(m);
    let h = w * 0.5;
    let low = if foot { 0.64 } else { 0.0 };
    old_body(
        m,
        &l,
        -h,
        h,
        low,
        3.75,
        if foot { (w * 0.5) as usize } else { 0 },
    );
    if foot {
        foot_of(m, &l, -h, h);
        bands(m, &l, -h, h);
        cable(m, -h, h);
    } else {
        m.paint(Plaster, l.trim);
        let k = THICK * 0.5;
        moulding(
            m,
            -h,
            h,
            &[
                (k, 0.0, 0.0),
                (k + 0.07, 0.0, 0.0),
                (k + 0.075, 0.05, 0.01),
                (k + 0.04, 0.08, 0.03),
                (k + 0.015, 0.13, 0.02),
                (k, 0.14, 0.0),
            ],
        );
    }
    cap_of(m, &l, -h, h, 4.0);
    m.paint(Plaster, l.trim);
    m.wears = true;
    let fields: &[f32] = if w > 3.0 { &[-1.0, 1.0] } else { &[0.0] };
    let (y0, y1) = if foot { (1.62, 3.32) } else { (0.35, 3.35) };
    for s in [-1.0, 1.0] {
        for x in fields {
            field(m, *x, y0, 1.7, y1 - y0, s);
        }
        let z = s * (THICK * 0.5 + 0.012);
        if w > 3.0 {
            // An iron tie between the fields, and a grille to let air through.
            m.paint(Iron, DARK);
            for a in [-0.7f32, 0.7] {
                m.turned(vec3(0.0, y1 - 0.42, z), Quat::from_rotation_z(a), |m| {
                    m.block(Vec3::ZERO, vec3(0.045, 0.5, 0.022), 0.006)
                });
            }
            m.turned(
                vec3(0.0, y1 - 0.42, z),
                Quat::from_rotation_x(FRAC * s),
                |m| {
                    m.lathe(
                        &[(0.045, 0.0), (0.045, 0.022), (0.03, 0.035), (0.0, 0.035)],
                        6,
                    )
                },
            );
            m.paint(Iron, METAL);
            let (gx, gy) = (if s > 0.0 { 1.0 } else { -1.0 }, y0 + 0.52);
            let slits: Vec<Vec<Vec2>> = (0..5)
                .map(|i| {
                    rounded(&[
                        (gx - 0.13, gy - 0.085 + i as f32 * 0.04, 0.008),
                        (gx + 0.13, gy - 0.085 + i as f32 * 0.04, 0.008),
                        (gx + 0.13, gy - 0.065 + i as f32 * 0.04, 0.008),
                        (gx - 0.13, gy - 0.065 + i as f32 * 0.04, 0.008),
                    ])
                })
                .collect();
            m.carved(
                &rounded(&[
                    (gx - 0.17, gy - 0.13, 0.02),
                    (gx + 0.17, gy - 0.13, 0.02),
                    (gx + 0.17, gy + 0.15, 0.02),
                    (gx - 0.17, gy + 0.15, 0.02),
                ]),
                &slits,
                Vec3::Z * z,
                0.03,
                0.005,
                1,
            );
            m.paint(Polymer, 0x0c0e11);
            m.block(
                vec3(gx, gy + 0.01, z - s * 0.004),
                vec3(0.3, 0.24, 0.02),
                0.0,
            );
        }
    }
    m.wears = false;
}
fn wall(m: &mut Maker) {
    wall_of(m, 4.0, true);
}
fn wall_half(m: &mut Maker) {
    wall_of(m, 2.0, true);
}
fn wall_upper(m: &mut Maker) {
    wall_of(m, 4.0, false);
}

/// A wall around an opening from -w to w, up to y.
fn around(m: &mut Maker, l: &Look, w: f32, y: f32) {
    for (a, b) in [(-2.0, -w), (w, 2.0)] {
        old_body(m, l, a, b, 0.64, 3.75, (b - a > 0.7) as usize);
        foot_of(m, l, a, b);
        bands(m, l, a, b);
    }
    body_of(m, l, -w, w, y, 3.75);
    cap_of(m, l, -2.0, 2.0, 4.0);
    cable(m, -2.0, 2.0);
}

fn doorway(m: &mut Maker) {
    let l = look(m);
    around(m, &l, 0.9, 2.7);
    let k = THICK * 0.5;
    for s in [-1.0, 1.0] {
        m.note(
            super::solids::Form::Box,
            vec3(s * 0.99, 1.35, 0.0),
            Quat::IDENTITY,
            vec3(0.2, 2.7, THICK + 0.18),
        );
    }
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 2.87, 0.0),
        Quat::IDENTITY,
        vec3(2.3, 0.34, THICK + 0.24),
    );
    fine(m, |m| {
        for s in [-1.0, 1.0] {
            // A post on a stone, with a hollow along its front and a small moulded head.
            m.paint(Stone, l.foot);
            on(m, s * 1.0, 0.0, 0.0, vec3(0.27, 0.6, THICK + 0.24), 0.025);
            m.paint(Plaster, l.trim);
            on(m, s * 0.99, 0.6, 0.0, vec3(0.2, 1.94, THICK + 0.1), 0.012);
            for z in [-1.0, 1.0] {
                let (a, b) = (s * 0.99 - 0.1, s * 0.99 + 0.1);
                let hole = rounded(&[
                    (a + 0.05, 0.78, 0.045),
                    (b - 0.05, 0.78, 0.045),
                    (b - 0.05, 2.36, 0.045),
                    (a + 0.05, 2.36, 0.045),
                ]);
                m.carved(
                    &rounded(&[(a, 0.6, 0.0), (b, 0.6, 0.0), (b, 2.54, 0.0), (a, 2.54, 0.0)]),
                    &[hole],
                    Vec3::Z * z * (k + 0.06),
                    0.06,
                    0.012,
                    2,
                );
            }
            m.at(vec3(s * 0.99, 0.0, 0.0), 0.0, |m| {
                ring_of(
                    m,
                    0.1,
                    k + 0.05,
                    &[
                        (0.0, 2.5),
                        (0.03, 2.52),
                        (0.03, 2.55),
                        (0.05, 2.58),
                        (0.07, 2.64),
                        (0.07, 2.7),
                        (0.0, 2.7),
                    ],
                )
            });
        }
        // The beam with its moulding, and a stone in the middle.
        on(m, 0.0, 2.7, 0.0, vec3(2.3, 0.2, THICK + 0.14), 0.015);
        ring_of(
            m,
            1.15,
            k + 0.07,
            &[
                (0.0, 2.86),
                (0.02, 2.88),
                (0.05, 2.90),
                (0.10, 2.95),
                (0.12, 2.955),
                (0.12, 3.0),
                (0.14, 3.01),
                (0.14, 3.035),
                (0.0, 3.06),
            ],
        );
        m.carved(
            &rounded(&[
                (-0.11, 2.64, 0.015),
                (0.11, 2.64, 0.015),
                (0.16, 3.1, 0.015),
                (-0.16, 3.1, 0.015),
            ]),
            &[],
            Vec3::ZERO,
            THICK + 0.34,
            0.025,
            3,
        );
        for z in [-1.0, 1.0] {
            m.paint(Stone, l.accent);
            m.carved(
                &rounded(&[
                    (0.0, 2.78, 0.01),
                    (0.07, 2.88, 0.01),
                    (0.0, 2.98, 0.01),
                    (-0.07, 2.88, 0.01),
                ]),
                &[],
                Vec3::Z * z * (k + 0.17),
                0.03,
                0.01,
                2,
            );
        }
        m.paint(Stone, l.foot);
        on(m, 0.0, 0.0, 0.0, vec3(1.76, 0.025, THICK + 0.16), 0.01);
    });
}

fn gateway(m: &mut Maker) {
    let l = look(m);
    let (w, spring, top) = (1.5, 2.3, 3.2);
    for s in [-1.0, 1.0] {
        let (a, b) = if s < 0.0 { (-2.0, -w) } else { (w, 2.0) };
        foot_of(m, &l, a, b);
        body_of(m, &l, a, b, 0.64, spring);
    }
    // The wall above is one piece with the arch cut out.
    let n = 14;
    let arch = |i: usize, r: f32| {
        let a = PI * i as f32 / n as f32;
        vec2(-a.cos() * (w + r), spring + a.sin() * (top - spring + r))
    };
    let mut p: Vec<Vec2> = vec![
        vec2(2.0, spring),
        vec2(2.0, 3.75),
        vec2(-2.0, 3.75),
        vec2(-2.0, spring),
    ];
    p.extend((0..=n).map(|i| arch(i, 0.0)));
    m.paint(Plaster, l.wall);
    m.slab(&p, Vec3::ZERO, THICK, 0.0);
    // Hewn stones around it, each a little different, with a large one at the top.
    m.wears = true;
    for i in 0..n {
        m.paint(Stone, if i % 2 == 0 { l.trim } else { l.accent });
        m.vary(0.07);
        let (out, g) = (0.27 + m.r(-0.015, 0.015), 0.004);
        let (a, b, c, d) = (
            arch(i, -0.02),
            arch(i, out),
            arch(i + 1, out),
            arch(i + 1, -0.02),
        );
        let (u, v) = ((d - a).normalize() * g, (c - b).normalize() * g);
        let wide = THICK + 0.14 + m.r(0.0, 0.03);
        m.carved(
            &[a + u, b + v, c - v, d - u],
            &[],
            Vec3::ZERO,
            wide,
            0.02,
            2,
        );
    }
    m.paint(Stone, l.trim);
    m.carved(
        &rounded(&[
            (-0.13, top - 0.07, 0.02),
            (0.13, top - 0.07, 0.02),
            (0.2, top + 0.36, 0.02),
            (-0.2, top + 0.36, 0.02),
        ]),
        &[],
        Vec3::ZERO,
        THICK + 0.26,
        0.03,
        3,
    );
    for z in [-1.0, 1.0] {
        m.paint(Stone, l.second);
        m.carved(
            &rounded(&[
                (0.0, top + 0.02, 0.01),
                (0.075, top + 0.14, 0.01),
                (0.0, top + 0.26, 0.01),
                (-0.075, top + 0.14, 0.01),
            ]),
            &[],
            Vec3::Z * z * (THICK * 0.5 + 0.13),
            0.03,
            0.01,
            2,
        );
    }
    for s in [-1.0, 1.0] {
        // The posts in single stones, and a moulded rest for the arch.
        let mut y = 0.62;
        for i in 0..4 {
            let h = (spring - 0.2 - 0.62) / 4.0;
            m.paint(Stone, l.trim);
            m.vary(0.06);
            let w = if i % 2 == 0 { 0.36 } else { 0.26 };
            let deep = THICK + 0.1 + m.r(0.0, 0.02);
            on(
                m,
                s * (w * 0.5 + 1.48),
                y,
                0.0,
                vec3(w, h - 0.008, deep),
                0.018,
            );
            y += h;
        }
        m.paint(Plaster, l.trim);
        let k = THICK * 0.5;
        let (a, b) = if s < 0.0 {
            (-1.92, -1.44)
        } else {
            (1.44, 1.92)
        };
        moulding(
            m,
            a,
            b,
            &[
                (k, spring - 0.2, 0.0),
                (k + 0.06, spring - 0.2, 0.01),
                (k + 0.07, spring - 0.15, 0.02),
                (k + 0.12, spring - 0.09, 0.04),
                (k + 0.15, spring - 0.08, 0.005),
                (k + 0.15, spring - 0.01, 0.01),
                (k + 0.12, spring, 0.0),
            ],
        );
    }
    m.wears = false;
    cap_of(m, &l, -2.0, 2.0, 4.0);
}

fn window(m: &mut Maker) {
    let l = look(m);
    let (w, y0, y1) = (1.1, 1.2, 2.6);
    around(m, &l, w, y1);
    body_of(m, &l, -w, w, 0.64, y0);
    foot_of(m, &l, -w, w);
    for s in [-1.0, 1.0] {
        m.note(
            super::solids::Form::Box,
            vec3(s * (w + 0.07), (y0 + y1) * 0.5, 0.0),
            Quat::IDENTITY,
            vec3(0.18, y1 - y0, THICK + 0.12),
        );
    }
    fine(m, |m| {
        let k = THICK * 0.5;
        m.paint(Plaster, l.trim);
        for s in [-1.0, 1.0] {
            on(
                m,
                s * (w + 0.07),
                y0,
                0.0,
                vec3(0.18, y1 - y0, THICK + 0.08),
                0.012,
            );
        }
        for z in [-1.0, 1.0] {
            let q = |g: f32, r: f32| {
                rounded(&[
                    (-w - 0.16 + g, y0, r),
                    (w + 0.16 - g, y0, r),
                    (w + 0.16 - g, y1 + 0.16 - g, r),
                    (-w - 0.16 + g, y1 + 0.16 - g, r),
                ])
            };
            m.carved(
                &q(0.0, 0.0),
                &[q(0.07, 0.0)
                    .into_iter()
                    .map(|p| vec2(p.x, p.y.max(y0 + 0.01)))
                    .collect()],
                Vec3::Z * z * (k + 0.05),
                0.05,
                0.014,
                2,
            );
        }
        on(
            m,
            0.0,
            y1,
            0.0,
            vec3(w * 2.0 + 0.3, 0.16, THICK + 0.08),
            0.01,
        );
        ring_of(
            m,
            w + 0.16,
            k + 0.06,
            &[
                (0.0, y1 + 0.14),
                (0.03, y1 + 0.16),
                (0.04, y1 + 0.19),
                (0.10, y1 + 0.24),
                (0.12, y1 + 0.245),
                (0.12, y1 + 0.285),
                (0.0, y1 + 0.32),
            ],
        );
        ring_of(
            m,
            w + 0.16,
            k + 0.05,
            &[
                (0.0, y0 - 0.13),
                (0.03, y0 - 0.12),
                (0.05, y0 - 0.07),
                (0.10, y0 - 0.06),
                (0.10, y0 - 0.01),
                (0.09, y0 + 0.005),
                (0.0, y0 + 0.02),
            ],
        );
        on(
            m,
            0.0,
            y0 - 0.1,
            0.0,
            vec3(w * 2.0 + 0.3, 0.12, THICK + 0.1),
            0.0,
        );
    });
    m.wears = false;
    // A box with leaves below the window, on two irons.
    m.paint(Walnut, l.second);
    m.grain(Vec3::X);
    on(
        m,
        0.0,
        y0 - 0.34,
        THICK * 0.5 + 0.17,
        vec3(1.7, 0.2, 0.22),
        0.015,
    );
    m.paint(Iron, DARK);
    for x in [-0.6, 0.6] {
        m.tube(
            &[
                (vec3(x, y0 - 0.15, THICK * 0.5), 0.012),
                (vec3(x, y0 - 0.36, THICK * 0.5 + 0.03), 0.012),
                (vec3(x, y0 - 0.36, THICK * 0.5 + 0.28), 0.012),
                (vec3(x, y0 - 0.14, THICK * 0.5 + 0.3), 0.012),
            ],
            8,
        );
    }
    let sheet = m.sheet(twigs(LEAVES));
    for i in 0..7 {
        let (x, r) = (-0.72 + i as f32 * 0.24, m.r(0.17, 0.25));
        bush(
            m,
            sheet,
            vec3(x, y0 - 0.16, THICK * 0.5 + 0.17),
            vec3(0.2, r * 1.3, 0.2),
            15,
        );
    }
    for _ in 0..16 {
        m.paint(Plain, l.accent);
        let c = vec3(
            m.r(-0.8, 0.8),
            y0 + m.r(-0.08, 0.06),
            THICK * 0.5 + m.r(0.2, 0.32),
        );
        for k in 0..5 {
            let a = k as f32 / 5.0 * TAU;
            m.lump(
                c + vec3(a.cos(), a.sin(), 0.0) * 0.018,
                vec3(0.014, 0.014, 0.006),
                1,
                0.0,
                false,
            );
        }
        m.paint(Plain, 0xf2c84a);
        m.lump(c + Vec3::Z * 0.006, Vec3::splat(0.009), 1, 0.0, false);
    }
    // Shutters that stand open on the front.
    for s in [-1.0, 1.0] {
        m.at(
            vec3(s * (w + 0.5), y0 + 0.02, THICK * 0.5 + 0.06),
            s * 7.0,
            |m| {
                m.paint(Walnut, l.accent);
                for (x, y, sx, sy) in [
                    (-0.3, 0.69, 0.08, 1.38),
                    (0.3, 0.69, 0.08, 1.38),
                    (0.0, 0.05, 0.52, 0.1),
                    (0.0, 0.69, 0.52, 0.08),
                    (0.0, 1.33, 0.52, 0.1),
                ] {
                    m.block(vec3(x, y, 0.0), vec3(sx, sy, 0.06), 0.01);
                }
                for i in 0..14 {
                    let y = 0.14 + i as f32 * 0.085;
                    if (i as f32 - 6.4).abs() > 0.6 {
                        m.turned(vec3(0.0, y, 0.0), Quat::from_rotation_x(0.6), |m| {
                            m.block(Vec3::ZERO, vec3(0.53, 0.085, 0.014), 0.0)
                        });
                    }
                }
            },
        );
    }
}

fn shutter(m: &mut Maker) {
    let l = look(m);
    around(m, &l, 1.5, 3.0);
    m.paint(Polymer, l.accent);
    for i in 0..18 {
        // Slats with a round back each.
        let y = 0.1 + i as f32 * 0.161;
        m.turned(
            vec3(0.0, y + 0.08, 0.0),
            Quat::from_rotation_z(-FRAC),
            |m| m.lathe(&[(0.088, -1.5), (0.088, 1.5)], 12),
        );
    }
    m.paint(Steel, DARK);
    on(m, 0.0, 0.0, 0.0, vec3(3.0, 0.14, 0.22), 0.02);
    fine(m, |m| {
        m.paint(Steel, 0x9aa2ab);
        for z in [-1.0, 1.0] {
            m.tube(
                &[
                    (vec3(-0.22, 0.38, z * 0.07), 0.014),
                    (vec3(-0.2, 0.38, z * 0.15), 0.014),
                    (vec3(0.2, 0.38, z * 0.15), 0.014),
                    (vec3(0.22, 0.38, z * 0.07), 0.014),
                ],
                8,
            );
            on(m, 0.0, 0.05, z * 0.115, vec3(0.3, 0.06, 0.03), 0.006);
        }
        // Screws up both guides, and along the box that the slats roll into.
        m.paint(Steel, 0x8a919b);
        for z in [0.0f32, 180.0] {
            m.at(Vec3::ZERO, z, |m| {
                for s in [-1.0, 1.0] {
                    for i in 0..7 {
                        stud(
                            m,
                            vec3(s * 1.55, 0.25 + i as f32 * 0.42, THICK * 0.5 + 0.05),
                            0.022,
                        );
                    }
                }
                for i in 0..8 {
                    stud(
                        m,
                        vec3(-1.5 + i as f32 * 0.4286, 3.24, THICK * 0.5 + 0.12),
                        0.022,
                    );
                }
            });
        }
    });
    m.paint(Steel, METAL);
    for s in [-1.0, 1.0] {
        on(m, s * 1.55, 0.0, 0.0, vec3(0.16, 3.0, THICK + 0.1), 0.02);
    }
    on(m, 0.0, 2.9, 0.0, vec3(3.3, 0.42, THICK + 0.24), 0.05);
    for z in [-1.0, 1.0] {
        for i in 0..6 {
            m.paint(Polymer, if i % 2 == 0 { l.second } else { l.trim });
            let x = -1.5 + i as f32 * 0.5;
            m.slab(
                &[
                    vec2(x, 2.96),
                    vec2(x + 0.5, 2.96),
                    vec2(x + 0.5, 3.08),
                    vec2(x, 3.08),
                ],
                Vec3::Z * z * (THICK * 0.5 + 0.125),
                0.02,
                0.0,
            );
        }
    }
}
const FRAC: f32 = std::f32::consts::FRAC_PI_2;

fn corner(m: &mut Maker) {
    let l = look(m);
    m.wears = true;
    m.paint(Stone, l.foot);
    on(m, 0.0, 0.0, 0.0, vec3(0.76, 0.5, 0.76), 0.035);
    // Long and short stones take turns on each side.
    let mut y = 0.5;
    for i in 0..9 {
        let h = 0.36;
        m.paint(Stone, if i == 2 { l.accent } else { l.trim });
        m.vary(0.06);
        let (a, b) = if i % 2 == 0 {
            (0.64, 0.58)
        } else {
            (0.58, 0.64)
        };
        on(m, 0.0, y, 0.0, vec3(a, h - 0.01, b), 0.022);
        y += h;
    }
    m.paint(Plaster, l.trim);
    for (low, h, w) in [
        (y, 0.06, 0.66),
        (y + 0.06, 0.1, 0.74),
        (y + 0.16, 0.06, 0.82),
        (y + 0.22, 0.09, 0.78),
    ] {
        on(m, 0.0, low, 0.0, vec3(w, h, w), 0.022);
    }
    m.paint(Stone, l.trim);
    m.lathe_at(
        Vec3::Y * (y + 0.3),
        &[
            (0.24, 0.0),
            (0.25, 0.04),
            (0.16, 0.07),
            (0.11, 0.1),
            (0.13, 0.14),
            (0.2, 0.22),
            (0.21, 0.3),
            (0.16, 0.38),
            (0.08, 0.43),
            (0.0, 0.44),
        ],
        24,
    );
    m.wears = false;
}

fn low_wall(m: &mut Maker) {
    let l = look(m);
    foot_of(m, &l, -2.0, 2.0);
    old_body(m, &l, -2.0, 2.0, 0.6, 0.95, 1);
    let k = THICK * 0.5;
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 1.02, 0.0),
        Quat::IDENTITY,
        vec3(4.0, 0.15, 0.58),
    );
    fine(m, |m| {
        m.paint(Plaster, l.trim);
        moulding(
            m,
            -2.0,
            2.0,
            &[
                (k, 0.86, 0.0),
                (k + 0.02, 0.86, 0.006),
                (k + 0.03, 0.9, 0.02),
                (k + 0.07, 0.935, 0.01),
                (k + 0.07, 0.95, 0.0),
            ],
        );
        // Cover stones, rounded above, no two quite the same.
        for i in 0..5 {
            m.paint(Stone, l.trim);
            m.vary(0.07);
            let (x, lift) = (-1.6 + i as f32 * 0.8, m.r(0.0, 0.008));
            m.turned(vec3(x, 0.0, 0.0), Quat::from_rotation_y(FRAC), |m| {
                m.carved(
                    &rounded(&[
                        (-0.29, 0.95, 0.015),
                        (0.29, 0.95, 0.015),
                        (0.29, 1.03, 0.03),
                        (0.14, 1.09 + lift, 0.1),
                        (-0.14, 1.09 + lift, 0.1),
                        (-0.29, 1.03, 0.03),
                    ]),
                    &[],
                    Vec3::ZERO,
                    0.79,
                    0.014,
                    2,
                )
            });
        }
        for s in [-1.0, 1.0] {
            flat(
                m,
                l.accent,
                s * k,
                &[(-2.0, 0.7), (2.0, 0.7), (2.0, 0.78), (-2.0, 0.78)],
            );
        }
    });
}

fn column(m: &mut Maker) {
    let l = look(m);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.17,
        Quat::IDENTITY,
        vec3(1.1, 0.34, 1.1),
    );
    m.note(
        super::solids::Form::Cylinder,
        Vec3::Y * 2.0,
        Quat::IDENTITY,
        vec3(0.86, 3.4, 0.86),
    );
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 3.86,
        Quat::IDENTITY,
        vec3(1.2, 0.28, 1.2),
    );
    fine(m, |m| {
        m.paint(Stone, l.foot);
        on(m, 0.0, 0.0, 0.0, vec3(1.1, 0.2, 1.1), 0.03);
        on(m, 0.0, 0.2, 0.0, vec3(1.0, 0.12, 1.0), 0.02);
        m.paint(Stone, l.trim);
        m.lathe(
            &[
                (0.5, 0.32),
                (0.53, 0.35),
                (0.54, 0.4),
                (0.52, 0.45),
                (0.47, 0.47),
                (0.455, 0.5),
                (0.47, 0.53),
                (0.49, 0.56),
                (0.48, 0.6),
                (0.44, 0.62),
            ],
            36,
        );
        // The shaft, hollowed in twenty long flutes that end in round heads. It swells a little.
        m.paint(Plaster, l.wall);
        let rows = [
            (0.62f32, 0.0f32),
            (0.74, 0.0),
            (0.82, 1.0),
            (1.34, 1.0),
            (1.35, 0.0),
            (1.62, 0.0),
            (1.63, 1.0),
            (3.1, 1.0),
            (3.18, 0.0),
            (3.3, 0.0),
        ];
        let skin: Vec<Vec<Vec3>> = rows
            .iter()
            .map(|(y, deep)| {
                let r = 0.435 - 0.055 * ((y - 0.9) / 2.4).max(0.0).powf(1.6);
                (0..120)
                    .map(|k| {
                        let a = k as f32 / 120.0 * TAU;
                        let d = (a * 10.0).sin().abs();
                        let q = r - 0.034 * deep * (d * 1.15 - 0.15).max(0.0);
                        vec3(-a.cos() * q, *y, a.sin() * q)
                    })
                    .collect()
            })
            .collect();
        m.skin(&skin, 50.0, false);
        m.paint(Plaster, l.accent);
        m.lathe(
            &[
                (0.42, 1.36),
                (0.45, 1.37),
                (0.455, 1.39),
                (0.455, 1.58),
                (0.45, 1.6),
                (0.42, 1.61),
            ],
            36,
        );
        // The head: a ring of leaves below a plate with hollow sides.
        m.paint(Plaster, l.trim);
        m.lathe(
            &[
                (0.38, 3.28),
                (0.42, 3.29),
                (0.44, 3.32),
                (0.42, 3.35),
                (0.385, 3.36),
                (0.385, 3.44),
                (0.42, 3.56),
                (0.5, 3.68),
                (0.54, 3.72),
            ],
            36,
        );
        for i in 0..12 {
            m.at(Vec3::ZERO, i as f32 * 30.0, |m| {
                let leaf: Vec<Vec<Vec3>> = (0..=7)
                    .map(|j| {
                        let t = j as f32 / 7.0;
                        let w = 0.105
                            * (1.0 - t.powi(3)).sqrt()
                            * (1.0 - 0.12 * ((t * 9.0).sin()).abs())
                            + 0.002;
                        let out = 0.39 + 0.06 * t + 0.09 * t.powi(4);
                        let y = 3.38 + 0.27 * t - 0.05 * t.powi(6);
                        (0..6)
                            .map(|k| {
                                let u = k as f32 / 2.5 - 1.0;
                                vec3(u * w, y, out + 0.022 * (1.0 - u * u))
                            })
                            .chain((0..6).rev().map(|k| {
                                let u = k as f32 / 2.5 - 1.0;
                                vec3(u * w, y, out - 0.012)
                            }))
                            .collect()
                    })
                    .collect();
                m.skin(&leaf, 60.0, true);
            });
        }
        ring_of(
            m,
            0.5,
            0.5,
            &[
                (0.0, 3.72),
                (0.02, 3.74),
                (0.03, 3.78),
                (0.08, 3.83),
                (0.085, 3.85),
                (0.085, 3.91),
                (0.1, 3.92),
                (0.1, 3.99),
                (0.08, 4.0),
                (-0.5, 4.0),
            ],
        );
        on(m, 0.0, 3.7, 0.0, vec3(1.0, 0.1, 1.0), 0.0);
    });
}

fn tiles(m: &mut Maker, l: &Look, y: f32) {
    m.paint(Stone, l.foot);
    m.edge_paint(0.6);
    m.block(vec3(0.0, y - 0.14, 0.0), vec3(4.0, 0.2, 4.0), 0.0);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, y - 0.02, 0.0),
        Quat::IDENTITY,
        vec3(4.0, 0.04, 4.0),
    );
    m.inside += 1;
    m.wears = true;
    // Fields of half a metre that grow together into slabs of several sizes.
    const N: usize = 8;
    let mut taken = [[false; N]; N];
    for j in 0..N {
        for i in 0..N {
            if taken[j][i] {
                continue;
            }
            let free = |w: usize, h: usize, taken: &[[bool; N]; N]| {
                i + w <= N && j + h <= N && (j..j + h).all(|b| (i..i + w).all(|a| !taken[b][a]))
            };
            let wish = m.pick(&[
                (2, 2),
                (2, 2),
                (3, 2),
                (2, 1),
                (1, 2),
                (2, 3),
                (1, 1),
                (3, 3),
            ]);
            let (w, h) = [wish, (2, 2), (2, 1), (1, 2), (1, 1)]
                .into_iter()
                .find(|s| free(s.0, s.1, &taken))
                .unwrap_or((1, 1));
            taken[j..j + h]
                .iter_mut()
                .for_each(|r| r[i..i + w].iter_mut().for_each(|c| *c = true));
            let (x0, z0) = (i as f32 * 0.5 - 2.0, j as f32 * 0.5 - 2.0);
            let (x1, z1) = (x0 + w as f32 * 0.5, z0 + h as f32 * 0.5);
            let g = 0.009;
            let mut k = |x: f32, z: f32| {
                (
                    x + m.r(-0.004, 0.004),
                    -(z + m.r(-0.004, 0.004)),
                    m.r(0.008, 0.035),
                )
            };
            let p = [
                k(x0 + g, z1 - g),
                k(x1 - g, z1 - g),
                k(x1 - g, z0 + g),
                k(x0 + g, z0 + g),
            ];
            m.paint(Stone, l.tile);
            m.vary(0.13);
            let low = m.r(0.0, 0.009);
            let lay = |m: &mut Maker, p: &[Vec2]| {
                m.turned(
                    Vec3::Y * (y - 0.03 - low),
                    Quat::from_rotation_x(-FRAC),
                    |m| m.carved(p, &[], Vec3::ZERO, 0.06, 0.009, 2),
                )
            };
            if w * h >= 4 && m.chance(0.22) {
                // Broken from one side to the other, along a jagged line.
                let t = m.r(0.3, 0.7);
                let (a, b) = (
                    vec2(x0 + g + (x1 - x0) * t, -(z0 + g)),
                    vec2(x0 + g + (x1 - x0) * (1.0 - t * 0.8), -(z1 - g)),
                );
                let line: Vec<Vec2> = (0..=6)
                    .map(|i| {
                        let s = i as f32 / 6.0;
                        a.lerp(b, s)
                            + if i % 6 == 0 {
                                Vec2::ZERO
                            } else {
                                vec2(m.r(-0.05, 0.05), 0.0)
                            }
                    })
                    .collect();
                let c = |i: usize| vec2(p[i].0, p[i].1);
                let gap = Vec2::X * 0.005;
                let left: Vec<Vec2> = [c(3), c(0)]
                    .into_iter()
                    .chain(line.iter().rev().map(|q| *q - gap))
                    .collect();
                let right: Vec<Vec2> = [c(1), c(2)]
                    .into_iter()
                    .chain(line.iter().map(|q| *q + gap))
                    .collect();
                lay(m, &left);
                m.vary(0.05);
                lay(m, &right);
            } else {
                lay(m, &rounded(&p));
            }
        }
    }
    m.wears = false;
    // Small weeds grow out of the joints, and a few crumbs lie about.
    for _ in 0..9 {
        let (i, along) = ((m.r(-3.99, 3.99)).round() * 0.5, m.r(-1.9, 1.9));
        let c = if m.chance(0.5) {
            vec3(i, y - 0.01, along)
        } else {
            vec3(along, y - 0.01, i)
        };
        for _ in 0..7 {
            m.paint(Plain, 0x5f7a38);
            m.vary(0.3);
            let (foot, way) = (
                c + vec3(m.r(-0.035, 0.035), 0.0, m.r(-0.035, 0.035)),
                vec3(m.r(-0.06, 0.06), m.r(0.03, 0.085), m.r(-0.06, 0.06)),
            );
            m.blade(foot, foot + way, 0.008);
        }
        m.paint(Stone, l.tile);
        let (p, s) = (
            c + vec3(m.r(-0.3, 0.3), 0.012, m.r(-0.3, 0.3)),
            m.r(0.008, 0.02),
        );
        m.lump(p, vec3(s * 1.4, s, s), 1, 0.25, true);
    }
    m.inside -= 1;
}
fn floor(m: &mut Maker) {
    let l = look(m);
    tiles(m, &l, 0.0);
}

fn platform(m: &mut Maker) {
    let l = look(m);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.49,
        Quat::IDENTITY,
        vec3(4.0, 0.98, 4.0),
    );
    fine(m, |m| {
        m.paint(Stone, l.foot);
        m.edge_paint(0.7);
        on(m, 0.0, 0.0, 0.0, vec3(3.86, 0.9, 3.86), 0.0);
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            m.at(Vec3::ZERO, yaw, |m| {
                // Hewn stones below, then fields of plaster between posts.
                let mut x = -2.0;
                while x < 1.99 {
                    let mut w = m.r(0.45, 0.8);
                    if 2.0 - x - w < 0.3 {
                        w = 2.0 - x;
                    }
                    m.paint(Stone, l.foot);
                    m.vary(0.16);
                    let out = m.r(0.0, 0.015);
                    on(
                        m,
                        x + w * 0.5,
                        0.004,
                        1.9 + out,
                        vec3(w - 0.012, 0.24, 0.2),
                        0.02,
                    );
                    x += w;
                }
                m.paint(Plaster, l.trim);
                for x in [-1.87, 0.0, 1.87] {
                    on(m, x, 0.24, 1.93, vec3(0.26, 0.6, 0.12), 0.016);
                }
                for x in [-0.935, 0.935] {
                    m.paint(Plaster, l.wall);
                    on(m, x, 0.24, 1.9, vec3(1.64, 0.6, 0.08), 0.0);
                    m.paint(Plaster, l.trim);
                    let q = |g: f32| {
                        rounded(&[
                            (x - 0.74 + g, 0.3 + g, 0.02),
                            (x + 0.74 - g, 0.3 + g, 0.02),
                            (x + 0.74 - g, 0.78 - g, 0.02),
                            (x - 0.74 + g, 0.78 - g, 0.02),
                        ])
                    };
                    m.carved(&q(0.0), &[q(0.045)], Vec3::Z * 1.945, 0.03, 0.01, 2);
                    m.paint(Plaster, l.accent);
                    m.carved(&q(0.1), &[], Vec3::Z * 1.94, 0.022, 0.008, 1);
                }
            });
        }
        m.paint(Plaster, l.trim);
        ring_of(
            m,
            1.9,
            1.9,
            &[
                (0.0, 0.8),
                (0.04, 0.81),
                (0.05, 0.84),
                (0.08, 0.87),
                (0.112, 0.875),
                (0.112, 0.95),
                (0.1, 0.962),
                (0.0, 0.962),
            ],
        );
    });
    fine(m, |m| tiles(m, &l, 1.0));
}

fn stairs(m: &mut Maker) {
    let l = look(m);
    let n = 12;
    let (rise, run) = (2.0 / n as f32, 4.0 / n as f32);
    // For other engines one slope is enough to walk on. The steps are details of it.
    m.paint(Stone, l.tile);
    m.note(
        super::solids::Form::Wedge,
        Vec3::Y,
        Quat::from_rotation_y(PI),
        vec3(4.0, 2.0, 4.0),
    );
    fine(m, |m| {
        for i in 0..n {
            let z = 2.0 - (i as f32 + 0.5) * run;
            let y = (i + 1) as f32 * rise;
            m.paint(Stone, l.foot);
            m.vary(0.06);
            on(m, 0.0, 0.0, z, vec3(3.7, y - 0.05, run), 0.0);
            // Each step is laid of two or three stones with a rounded nose and a hollow below it.
            let cut = m.r(-0.9, 0.9);
            for (a, b) in [(-1.82, cut), (cut, 1.82)] {
                m.paint(Stone, l.tile);
                m.vary(0.1);
                let low = m.r(0.0, 0.006);
                m.turned(
                    vec3((a + b) * 0.5, y - low, z),
                    Quat::from_rotation_y(-FRAC),
                    |m| {
                        m.carved(
                            &rounded(&[
                                (-run * 0.5, -0.06, 0.0),
                                (run * 0.5 + 0.03, -0.06, 0.012),
                                (run * 0.5 + 0.035, 0.0, 0.026),
                                (-run * 0.5, 0.0, 0.0),
                            ]),
                            &[],
                            Vec3::ZERO,
                            b - a - 0.008,
                            0.008,
                            1,
                        )
                    },
                );
            }
            m.paint(Stone, l.trim);
            m.turned(Vec3::ZERO, Quat::IDENTITY, |m| {
                m.block(
                    vec3(0.0, y - 0.085, z + run * 0.5),
                    vec3(3.64, 0.05, 0.03),
                    0.01,
                )
            });
        }
        // Sides that climb along: plaster with a sunk field, a moulded rail, and a post at both ends.
        for s in [-1.0, 1.0] {
            m.turned(vec3(s * 1.9, 0.0, 0.0), Quat::from_rotation_y(FRAC), |m| {
                m.paint(Plaster, l.wall);
                m.carved(
                    &rounded(&[
                        (-2.0, 0.0, 0.0),
                        (2.0, 0.0, 0.0),
                        (2.0, 2.06, 0.0),
                        (1.8, 2.06, 0.0),
                        (-1.86, 0.24, 0.0),
                        (-2.0, 0.24, 0.0),
                    ]),
                    &[],
                    Vec3::ZERO,
                    0.2,
                    0.01,
                    1,
                );
                m.paint(Plaster, l.trim);
                let out = |g: f32| {
                    rounded(&[
                        (-0.9 + g * 2.4, 0.3 + g, 0.02),
                        (1.72 - g, 0.3 + g, 0.02),
                        (1.72 - g, 1.62 - g * 1.6, 0.02),
                    ])
                };
                for z in [-1.0, 1.0] {
                    m.carved(&out(0.0), &[out(0.06)], Vec3::Z * z * 0.1, 0.036, 0.01, 2);
                    m.paint(Stone, l.foot);
                    m.slab(
                        &[
                            vec2(-2.0, 0.0),
                            vec2(2.0, 0.0),
                            vec2(2.0, 0.2),
                            vec2(-2.0, 0.2),
                        ],
                        Vec3::Z * z * 0.1,
                        0.04,
                        0.012,
                    );
                    m.paint(Plaster, l.trim);
                }
                m.carved(
                    &rounded(&[
                        (-2.0, 0.22, 0.0),
                        (-1.84, 0.22, 0.05),
                        (1.82, 2.04, 0.05),
                        (2.0, 2.04, 0.0),
                        (2.0, 2.15, 0.0),
                        (1.79, 2.15, 0.05),
                        (-1.88, 0.33, 0.05),
                        (-2.0, 0.33, 0.0),
                    ]),
                    &[],
                    Vec3::ZERO,
                    0.27,
                    0.03,
                    3,
                );
                m.carved(
                    &rounded(&[
                        (-2.0, 0.17, 0.0),
                        (-1.84, 0.17, 0.05),
                        (1.82, 1.99, 0.05),
                        (2.0, 1.99, 0.0),
                        (2.0, 2.06, 0.0),
                        (1.8, 2.06, 0.05),
                        (-1.86, 0.24, 0.05),
                        (-2.0, 0.24, 0.0),
                    ]),
                    &[],
                    Vec3::ZERO,
                    0.235,
                    0.012,
                    1,
                );
            });
        }
    });
}

fn ramp(m: &mut Maker) {
    let l = look(m);
    m.turned(Vec3::ZERO, Quat::from_rotation_y(FRAC), |m| {
        m.paint(Plaster, l.wall);
        m.slab(
            &[
                vec2(-2.0, 0.0),
                vec2(2.0, 0.0),
                vec2(2.0, 0.95),
                vec2(-2.0, 0.0),
            ][..3],
            Vec3::ZERO,
            3.96,
            0.0,
        );
        m.paint(Stone, l.tile);
        let d = vec2(4.0, 1.0).normalize();
        let up = vec2(-d.y, d.x);
        m.note(
            super::solids::Form::Wedge,
            Vec3::Y * 0.5,
            Quat::from_rotation_y(-FRAC),
            vec3(4.0, 1.0, 4.0),
        );
        fine(m, |m| {
            for i in 0..8 {
                let at = |t: f32| vec2(-2.0, 0.0) + vec2(4.0, 1.0) * t;
                let (a, b) = (
                    at(i as f32 / 8.0) + d * 0.005,
                    at((i + 1) as f32 / 8.0) - d * 0.005,
                );
                let cut = m.r(-0.7, 0.7);
                for (z0, z1) in [(-1.84, cut - 0.005), (cut + 0.005, 1.84)] {
                    m.paint(Stone, l.tile);
                    m.vary(0.12);
                    let low = up * m.r(0.0, 0.006);
                    m.carved(
                        &[a - up * 0.07 - low, b - up * 0.07 - low, b - low, a - low],
                        &[],
                        Vec3::Z * (z0 + z1) * 0.5,
                        z1 - z0,
                        0.009,
                        2,
                    );
                }
                // Ribs across, so that nobody slips.
                m.paint(Stone, l.foot);
                for k in 1..3 {
                    let c = a.lerp(b, k as f32 / 3.0);
                    m.turned(c.extend(0.0), Quat::from_rotation_z(d.y.atan2(d.x)), |m| {
                        m.block(Vec3::ZERO, vec3(0.03, 0.02, 3.3), 0.006)
                    });
                }
            }
            for s in [-1.0, 1.0] {
                m.paint(Plaster, l.trim);
                m.carved(
                    &rounded(&[
                        (-2.0, 0.0, 0.0),
                        (2.0, 0.9, 0.0),
                        (2.0, 1.05, 0.02),
                        (-2.0, 0.05, 0.02),
                    ]),
                    &[],
                    Vec3::Z * s * 1.92,
                    0.17,
                    0.03,
                    3,
                );
                m.paint(Stone, l.foot);
                m.carved(
                    &rounded(&[
                        (-1.3, 0.0, 0.0),
                        (2.0, 0.0, 0.0),
                        (2.0, 0.2, 0.0),
                        (-1.1, 0.2, 0.0),
                    ]),
                    &[],
                    Vec3::Z * s * 1.97,
                    0.05,
                    0.014,
                    1,
                );
                let out = |g: f32| {
                    rounded(&[
                        (-0.2 + g * 2.6, 0.27 + g, 0.02),
                        (1.85 - g, 0.27 + g, 0.02),
                        (1.85 - g, 0.78 - g, 0.02),
                    ])
                };
                m.paint(Plaster, l.trim);
                m.carved(&out(0.0), &[out(0.05)], Vec3::Z * s * 1.985, 0.03, 0.008, 1);
            }
        });
        m.paint(Plaster, l.accent);
        for i in 0..3 {
            // Arrows that point up.
            let c = vec2(-0.9 + i as f32 * 0.9, 0.0);
            let at = |x: f32, z: f32| {
                let x = c.x + x;
                vec3(x, (x + 2.0) * 0.25 + 0.011, z)
            };
            for s in [-1.0, 1.0] {
                let p = [
                    at(0.3, 0.0),
                    at(0.12, 0.0),
                    at(-0.28, s * 0.5),
                    at(-0.1, s * 0.5),
                ];
                let n = Vec3::new(-d.y, d.x, 0.0);
                if s > 0.0 {
                    m.quad([p[0], p[1], p[2], p[3]], [n; 4])
                } else {
                    m.quad([p[3], p[2], p[1], p[0]], [n; 4])
                }
            }
        }
    });
}

/// A railing. `far` is a plainer one, for houses that stand in the background.
fn rail(m: &mut Maker, l: &Look, w: f32, far: bool) {
    m.paint(Steel, METAL);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.52,
        Quat::IDENTITY,
        vec3(w, 1.04, 0.08),
    );
    fine(m, |m| {
        let n = (w / 1.0).round() as usize;
        for i in 0..=n {
            // Posts with a foot that is screwed down, rings and a ball on top.
            let x = -w * 0.5 + 0.06 + i as f32 * (w - 0.12) / n as f32;
            m.paint(Iron, METAL);
            m.lathe_at(
                vec3(x, 0.0, 0.0),
                &[
                    (0.075, 0.0),
                    (0.075, 0.018),
                    (0.06, 0.025),
                    (0.035, 0.03),
                    (0.03, 0.06),
                    (0.036, 0.07),
                    (0.036, 0.09),
                    (0.026, 0.1),
                    (0.026, 0.5),
                    (0.034, 0.51),
                    (0.034, 0.54),
                    (0.026, 0.55),
                    (0.026, 0.9),
                    (0.036, 0.92),
                    (0.036, 0.96),
                    (0.03, 0.98),
                    (0.03, 1.0),
                ],
                if far { 7 } else { 14 },
            );
            for k in 0..if far { 0 } else { 4 } {
                let a = k as f32 * FRAC + 0.785;
                m.lathe_at(
                    vec3(x + a.cos() * 0.056, 0.016, a.sin() * 0.056),
                    &[(0.011, 0.0), (0.011, 0.012), (0.0, 0.014)],
                    6,
                );
            }
        }
        // A wooden rail that fits the hand, on a flat iron.
        m.paint(Iron, METAL);
        on(m, 0.0, 0.985, 0.0, vec3(w, 0.014, 0.06), 0.0);
        m.paint(Walnut, l.second);
        m.grain(Vec3::X);
        m.turned(Vec3::ZERO, Quat::from_rotation_y(FRAC), |m| {
            m.carved(
                &rounded(&[
                    (-0.045, 0.998, 0.012),
                    (0.045, 0.998, 0.012),
                    (0.05, 1.03, 0.015),
                    (0.062, 1.045, 0.015),
                    (0.05, 1.08, 0.03),
                    (-0.05, 1.08, 0.03),
                    (-0.062, 1.045, 0.015),
                    (-0.05, 1.03, 0.015),
                ]),
                &[],
                Vec3::ZERO,
                w,
                0.01,
                1,
            )
        });
        for i in 0..n {
            let step = (w - 0.12) / n as f32;
            let x = -w * 0.5 + 0.06 + (i as f32 + 0.5) * step;
            let h = step * 0.5 - 0.05;
            // A plate with openings that lean, in a frame that holds on to the posts.
            m.paint(Polymer, l.accent);
            let o = if far { 0.0 } else { 0.022 };
            let cuts = ((h * 2.0 - 0.2) / 0.12) as usize;
            let holes: Vec<Vec<Vec2>> = (0..cuts)
                .map(|k| {
                    let q = x - cuts as f32 * 0.06 - 0.03 + k as f32 * 0.12;
                    rounded(&[
                        (q, 0.28, o),
                        (q + 0.05, 0.28, o),
                        (q + 0.13, 0.72, o),
                        (q + 0.08, 0.72, o),
                    ])
                })
                .collect();
            m.carved(
                &rounded(&[
                    (x - h, 0.14, 0.05),
                    (x + h, 0.14, 0.05),
                    (x + h, 0.86, 0.05),
                    (x - h, 0.86, 0.05),
                ]),
                &holes,
                Vec3::ZERO,
                0.026,
                0.006,
                1,
            );
            m.paint(Iron, METAL);
            for y in [0.2, 0.8] {
                for s in [-1.0, 1.0] {
                    m.block(
                        vec3(x + s * (h + 0.01), y, 0.0),
                        vec3(0.09, 0.05, 0.04),
                        0.008,
                    );
                }
            }
        }
    });
}
fn railing(m: &mut Maker) {
    let l = look(m);
    rail(m, &l, 4.0, false);
}

fn balcony(m: &mut Maker) {
    let l = look(m);
    floor_out(m, &l, 4.0, 1.4, 4);
    m.at(vec3(0.0, 0.0, 1.32), 0.0, |m| rail(m, &l, 4.0, false));
    for s in [-1.0, 1.0] {
        m.at(vec3(s * 1.95, 0.0, 0.64), 90.0, |m| {
            rail(m, &l, 1.28, false)
        });
    }
}
/// The floor of a balcony with its moulded edge, on curled stones.
fn floor_out(m: &mut Maker, l: &Look, w: f32, deep: f32, stones: usize) {
    m.paint(Plaster, l.trim);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, -0.1, deep * 0.5),
        Quat::IDENTITY,
        vec3(w, 0.2, deep),
    );
    fine(m, |m| {
        m.at(vec3(0.0, 0.0, deep * 0.5), 0.0, |m| {
            ring_of(
                m,
                w * 0.5 - 0.1,
                deep * 0.5 - 0.1,
                &[
                    (-0.3, -0.2),
                    (0.0, -0.2),
                    (0.01, -0.17),
                    (0.04, -0.13),
                    (0.045, -0.12),
                    (0.08, -0.115),
                    (0.085, -0.03),
                    (0.1, -0.025),
                    (0.1, -0.005),
                    (0.09, 0.0),
                    (-0.3, 0.0),
                ],
            );
            m.paint(Stone, l.tile);
            on(m, 0.0, -0.15, 0.0, vec3(w - 0.3, 0.152, deep - 0.3), 0.0);
        });
        for i in 0..stones {
            let x = (i as f32 / (stones - 1) as f32 - 0.5) * (w - 0.5);
            let k = deep / 1.4;
            m.paint(Plaster, l.trim);
            m.turned(vec3(x, 0.0, 0.0), Quat::from_rotation_y(-FRAC), |m| {
                m.carved(
                    &rounded(&[
                        (0.0, -0.8 * k, 0.0),
                        (0.12, -0.84 * k, 0.05),
                        (0.24, -0.74 * k, 0.1),
                        (0.3, -0.52 * k, 0.15),
                        (0.7 * k, -0.42 * k, 0.2),
                        (1.12 * k, -0.4 * k, 0.07),
                        (1.17 * k, -0.2, 0.02),
                        (0.0, -0.2, 0.0),
                    ]),
                    &[],
                    Vec3::ZERO,
                    0.17,
                    0.022,
                    3,
                );
                m.paint(Plaster, l.accent);
                for s in [-1.0, 1.0] {
                    m.turned(
                        vec3(0.14, -0.66 * k, s * 0.08),
                        Quat::from_rotation_x(FRAC * s),
                        |m| {
                            m.lathe(
                                &[
                                    (0.075, 0.0),
                                    (0.075, 0.014),
                                    (0.05, 0.02),
                                    (0.045, 0.008),
                                    (0.025, 0.008),
                                    (0.02, 0.022),
                                    (0.0, 0.022),
                                ],
                                16,
                            )
                        },
                    );
                }
            });
        }
    });
}

fn canopy(m: &mut Maker) {
    let l = look(m);
    let (back, front, deep) = (3.1f32, 2.55f32, 2.0f32);
    // Cloth between two bars: it hangs through between the ribs that carry it, and has waves at its end.
    let rows = 9;
    let y = |x: f32, t: f32| {
        let rib = ((x + 2.0) / 4.0 * 3.0 * PI).sin().abs();
        back + (front - back) * t - (t * PI).sin() * (0.03 + 0.07 * rib)
            + 0.01 * (x * 9.0).sin() * (t * PI).sin()
    };
    for i in 0..10 {
        let x = -2.0 + i as f32 * 0.4;
        let c = if i % 2 == 0 { l.accent } else { l.trim };
        for (under, lift) in [(false, 0.0), (true, -0.016)] {
            m.paint(Plaster, c);
            if under {
                m.edge_paint(0.72);
            }
            let p = |u: f32, t: f32| vec3(x + u * 0.4, y(x + u * 0.4, t) + lift, t * deep);
            let n = |u: f32, t: f32| {
                let e = 0.02;
                let v = (p(u, t + e) - p(u, t - e))
                    .cross(p(u + e, t) - p(u - e, t))
                    .normalize();
                if under { -v } else { v }
            };
            for k in 0..rows {
                for j in 0..3 {
                    let (t0, t1, u0, u1) = (
                        k as f32 / rows as f32,
                        (k + 1) as f32 / rows as f32,
                        j as f32 / 3.0,
                        (j + 1) as f32 / 3.0,
                    );
                    let mut q = [(u0, t0), (u0, t1), (u1, t1), (u1, t0)];
                    if under {
                        q.reverse();
                    }
                    m.quad(q.map(|(u, t)| p(u, t)), q.map(|(u, t)| n(u, t)));
                }
            }
        }
        // The edge that hangs down in front, in scallops with a seam of the other colour.
        m.paint(Plaster, c);
        let hang = |u: f32| 0.03 * ((x + u) * 11.0).sin();
        for side in [-1.0f32, 1.0] {
            for j in 0..8 {
                let (u0, u1) = (j as f32 / 8.0, (j + 1) as f32 / 8.0);
                let low = |u: f32| front - 0.17 - 0.12 * (u * PI).sin();
                let q = |u: f32, top: bool| {
                    vec3(
                        x + u * 0.4,
                        if top { front } else { low(u) },
                        deep + side * 0.006 + if top { 0.0 } else { hang(u * 0.4) },
                    )
                };
                let mut p = [q(u0, false), q(u1, false), q(u1, true), q(u0, true)];
                if side < 0.0 {
                    p.reverse();
                }
                m.quad(p, [Vec3::ZERO; 4]);
            }
        }
        m.paint(Plaster, l.second);
        let seam: Vec<(Vec3, f32)> = (0..=8)
            .map(|j| {
                let u = j as f32 / 8.0;
                (
                    vec3(
                        x + u * 0.4,
                        front - 0.17 - 0.12 * (u * PI).sin(),
                        deep + hang(u * 0.4),
                    ),
                    0.011,
                )
            })
            .collect();
        m.inside += 1;
        m.tube(&seam, 5);
        m.inside -= 1;
    }
    m.paint(Iron, METAL);
    for s in [-1.0, 1.0] {
        m.post(
            vec3(s * 1.85, 0.0, deep - 0.05),
            0.04,
            0.036,
            front - 0.02,
            14,
        );
        m.bar(
            vec3(s * 1.85, front - 0.03, deep - 0.05),
            vec3(s * 1.85, back - 0.12, 0.02),
            0.02,
            8,
        );
        fine(m, |m| {
            m.lathe_at(
                vec3(s * 1.85, 0.0, deep - 0.05),
                &[
                    (0.14, 0.0),
                    (0.14, 0.015),
                    (0.12, 0.025),
                    (0.07, 0.035),
                    (0.055, 0.09),
                    (0.062, 0.1),
                    (0.062, 0.13),
                    (0.042, 0.15),
                ],
                18,
            );
            for y in [1.1, 1.18, 2.2] {
                m.lathe_at(
                    vec3(s * 1.85, y, deep - 0.05),
                    &[(0.038, 0.0), (0.05, 0.008), (0.05, 0.03), (0.038, 0.038)],
                    16,
                );
            }
            for k in 0..4 {
                let a = k as f32 * FRAC + 0.785;
                m.lathe_at(
                    vec3(
                        s * 1.85 + a.cos() * 0.105,
                        0.015,
                        deep - 0.05 + a.sin() * 0.105,
                    ),
                    &[(0.016, 0.0), (0.016, 0.018), (0.0, 0.02)],
                    6,
                );
            }
            // A curled iron between the post and the bar in front.
            let curl: Vec<(Vec3, f32)> = (0..=26)
                .map(|i| {
                    let t = i as f32 / 26.0;
                    let a = t * 7.2;
                    let r = 0.16 * (1.0 - t * 0.78);
                    (
                        vec3(
                            s * (1.85 - 0.02 - 0.17 + a.cos() * r),
                            front - 0.2 + a.sin() * r,
                            deep - 0.05,
                        ),
                        0.01,
                    )
                })
                .collect();
            m.tube(&curl, 6);
            m.block(
                vec3(s * 1.85, back - 0.02, 0.02),
                vec3(0.1, 0.16, 0.05),
                0.012,
            );
        });
    }
    m.bar(
        vec3(-2.0, front - 0.01, deep - 0.05),
        vec3(2.0, front - 0.01, deep - 0.05),
        0.028,
        12,
    );
    fine(m, |m| {
        for x in [-0.667, 0.667] {
            m.bar(
                vec3(x, front - 0.03, deep - 0.05),
                vec3(x, back - 0.14, 0.02),
                0.014,
                8,
            );
        }
        on(m, 0.0, back - 0.05, 0.03, vec3(4.0, 0.07, 0.06), 0.01);
    });
}

/// A window of a house on the wall at z = 0, its sill at y = 0: glass behind bars, a frame, a sill on two stones and a moulded head.
fn sash(m: &mut Maker, l: &Look, w: f32, h: f32, door: bool) {
    let x = w * 0.5;
    m.paint(Polymer, 0x35505e);
    m.block(vec3(0.0, h * 0.5, 0.0), vec3(w, h, 0.05), 0.0);
    // Curtains that stand behind the glass.
    for s in [-1.0, 1.0] {
        m.paint(Polymer, 0x8f9a98);
        let t = m.r(0.16, 0.34) * w;
        let mut p = vec![
            vec2(s * x, 0.02),
            vec2(s * x, h * 0.98),
            vec2(s * (x - t * 0.5), h * 0.98),
            vec2(s * (x - t), h * 0.55),
            vec2(s * (x - t * 0.7), 0.02),
        ];
        if s < 0.0 {
            p.reverse();
        }
        m.slab(&p, Vec3::Z * 0.026, 0.004, 0.0);
    }
    m.paint(Walnut, l.trim);
    let q = |x0: f32, y0: f32, x1: f32, y1: f32| {
        rounded(&[(x0, y0, 0.0), (x1, y0, 0.0), (x1, y1, 0.0), (x0, y1, 0.0)])
    };
    let (bar, mid) = (0.025, h * if door { 0.72 } else { 0.64 });
    let holes = [
        q(-x + 0.06, 0.07, -bar - 0.03, mid - bar),
        q(bar + 0.03, 0.07, x - 0.06, mid - bar),
        q(-x + 0.06, mid + bar, -bar - 0.03, h - 0.06),
        q(bar + 0.03, mid + bar, x - 0.06, h - 0.06),
    ];
    m.carved(&q(-x, 0.0, x, h), &holes, Vec3::Z * 0.035, 0.05, 0.01, 1);
    for s in [-1.0, 1.0] {
        m.block(
            vec3(s * (x * 0.5 + 0.01), mid * 0.5, 0.035),
            vec3(x - 0.1, 0.022, 0.03),
            0.0,
        );
    }
    // The frame around it, in two steps.
    m.paint(Plaster, l.trim);
    let o = |g: f32, low: f32| {
        rounded(&[
            (-x - g, low, 0.0),
            (x + g, low, 0.0),
            (x + g, h + g, 0.0),
            (-x - g, h + g, 0.0),
        ])
    };
    m.carved(
        &o(0.15, 0.0),
        &[o(0.0, 0.004)],
        Vec3::Z * 0.05,
        0.13,
        0.015,
        1,
    );
    m.carved(
        &o(0.15, 0.0),
        &[o(0.08, 0.004)],
        Vec3::Z * 0.1,
        0.05,
        0.012,
        1,
    );
    let ledge = |m: &mut Maker, low: f32, soft: f32, line: &[(f32, f32)]| {
        let p: Vec<(f32, f32, f32)> = std::iter::once((0.0, line[0].1, 0.0))
            .chain(line.iter().map(|p| (p.0, p.1, 0.0)))
            .chain(std::iter::once((0.0, line[line.len() - 1].1, 0.0)))
            .collect();
        m.turned(Vec3::Y * low, Quat::from_rotation_y(-FRAC), |m| {
            m.carved(&rounded(&p), &[], Vec3::ZERO, w + 0.52, soft, 1)
        });
    };
    ledge(
        m,
        h + 0.13,
        0.0,
        &[
            (0.12, 0.0),
            (0.13, 0.04),
            (0.2, 0.09),
            (0.22, 0.095),
            (0.22, 0.135),
            (0.1, 0.17),
        ],
    );
    if !door {
        ledge(
            m,
            -0.13,
            0.01,
            &[
                (0.14, 0.0),
                (0.16, 0.05),
                (0.24, 0.07),
                (0.24, 0.115),
                (0.2, 0.13),
            ],
        );
        for s in [-1.0, 1.0] {
            m.turned(
                vec3(s * (x + 0.02), -0.13, 0.0),
                Quat::from_rotation_y(-FRAC),
                |m| {
                    m.carved(
                        &rounded(&[
                            (0.0, -0.22, 0.0),
                            (0.06, -0.19, 0.0),
                            (0.1, -0.09, 0.0),
                            (0.17, 0.0, 0.0),
                            (0.0, 0.0, 0.0),
                        ]),
                        &[],
                        Vec3::ZERO,
                        0.12,
                        0.014,
                        1,
                    )
                },
            );
        }
    }
}
/// A pair of shutters that stand open beside a window.
fn leaves(m: &mut Maker, color: u32, w: f32, h: f32) {
    for s in [-1.0, 1.0] {
        m.at(vec3(s * (w * 0.5 + 0.46), 0.0, 0.07), s * 5.0, |m| {
            m.paint(Walnut, color);
            m.vary(0.08);
            let q = |x0: f32, y0: f32, x1: f32, y1: f32| {
                rounded(&[(x0, y0, 0.0), (x1, y0, 0.0), (x1, y1, 0.0), (x0, y1, 0.0)])
            };
            m.carved(
                &q(-0.28, 0.0, 0.28, h),
                &[
                    q(-0.21, 0.09, 0.21, h * 0.5 - 0.04),
                    q(-0.21, h * 0.5 + 0.04, 0.21, h - 0.08),
                ],
                Vec3::ZERO,
                0.05,
                0.008,
                1,
            );
            let n = (h / 0.1) as usize;
            for i in 1..n {
                let y = i as f32 * h / n as f32;
                if (y - h * 0.5).abs() > 0.06 {
                    // Its front and its lower edge. Nobody sees the back.
                    let (a, b, c) = (
                        vec3(0.215, 0.037, 0.0),
                        vec3(0.215, -0.037, 0.0),
                        vec3(0.215, -0.037, -0.012),
                    );
                    let flip = |p: Vec3| vec3(-p.x, p.y, p.z);
                    m.turned(vec3(0.0, y, 0.0), Quat::from_rotation_x(0.6), |m| {
                        m.quad([flip(b), b, a, flip(a)], [Vec3::ZERO; 4]);
                        m.quad([flip(c), c, b, flip(b)], [Vec3::ZERO; 4]);
                    });
                }
            }
            m.paint(Iron, DARK);
            for y in [h * 0.15, h * 0.85] {
                m.block(vec3(-s * 0.2, y, 0.028), vec3(0.22, 0.03, 0.012), 0.0);
            }
        });
    }
}

fn house(m: &mut Maker) {
    use super::solids::Form;
    let l = look(m);
    let floors = 2 + (m.variant as usize % 2);
    let h = 4.0 + floors as f32 * 3.1;
    m.paint(Plaster, l.wall);
    m.note(
        Form::Box,
        Vec3::Y * h * 0.5,
        Quat::IDENTITY,
        vec3(8.0, h, 8.0),
    );
    m.paint(Plaster, l.trim);
    for (y, out) in [(4.1, 0.14), (h - 0.1, 0.4)] {
        m.note(
            Form::Box,
            Vec3::Y * y,
            Quat::IDENTITY,
            vec3(8.0 + out, 0.24, 8.0 + out),
        );
    }
    fine(m, |m| {
        m.paint(Plaster, l.wall);
        on(m, 0.0, 3.9, 0.0, vec3(8.0, h - 3.9, 8.0), 0.0);
        // The lowest floor is laid in large courses with deep joints.
        m.paint(Stone, l.foot);
        m.edge_paint(0.6);
        on(m, 0.0, 0.0, 0.0, vec3(7.94, 4.0, 7.94), 0.0);
        m.paint(Stone, l.foot);
        ring_of(
            m,
            4.0,
            4.0,
            &[
                (0.09, 0.0),
                (0.09, 0.56),
                (0.07, 0.6),
                (0.04, 0.64),
                (0.03, 0.7),
                (-0.05, 0.7),
            ],
        );
        for j in 0..6 {
            let (y, t) = (0.71 + j as f32 * 0.53, 0.51);
            m.paint(Plaster, l.wall);
            m.vary(0.03);
            ring_of(
                m,
                4.0,
                4.0,
                &[
                    (-0.04, y),
                    (-0.015, y),
                    (0.01, y + 0.025),
                    (0.01, y + t - 0.025),
                    (-0.015, y + t),
                    (-0.04, y + t),
                ],
            );
        }
        // Upright joints, every second course shifted.
        m.paint(Stone, l.foot);
        m.edge_paint(0.75);
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            m.at(Vec3::ZERO, yaw, |m| {
                for j in 0..6 {
                    for i in 0..5 {
                        let x = -3.2 + i as f32 * 1.6 + if j % 2 == 0 { 0.0 } else { 0.8 };
                        if x < 3.8 {
                            m.block(
                                vec3(x, 0.965 + j as f32 * 0.53, 4.0),
                                vec3(0.022, 0.5, 0.024),
                                0.0,
                            );
                        }
                    }
                }
            });
        }
        m.paint(Plaster, l.trim);
        ring_of(
            m,
            4.0,
            4.0,
            &[
                (0.0, 3.9),
                (0.03, 3.91),
                (0.04, 3.96),
                (0.1, 4.03),
                (0.12, 4.035),
                (0.12, 4.12),
                (0.14, 4.13),
                (0.14, 4.17),
                (0.0, 4.22),
            ],
        );
        for j in 1..floors {
            let y = 4.0 + j as f32 * 3.1;
            ring_of(
                m,
                4.0,
                4.0,
                &[
                    (0.0, y - 0.07),
                    (0.03, y - 0.06),
                    (0.05, y - 0.01),
                    (0.05, y + 0.05),
                    (0.0, y + 0.07),
                ],
            );
        }
        // The great cornice: a plain band, small blocks, and a wide moulding.
        ring_of(
            m,
            4.0,
            4.0,
            &[
                (0.0, h - 0.62),
                (0.04, h - 0.61),
                (0.04, h - 0.56),
                (0.025, h - 0.55),
                (0.025, h - 0.34),
                (0.06, h - 0.32),
                (0.07, h - 0.28),
                (0.07, h - 0.16),
                (0.24, h - 0.15),
                (0.25, h - 0.06),
                (0.3, h),
                (0.32, h + 0.005),
                (0.32, h + 0.05),
                (-0.1, h + 0.09),
            ],
        );
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            // Long and short stones up the corners.
            let n = ((h - 4.9) / 0.42) as usize;
            for i in 0..n {
                let (a, b) = if i % 2 == 0 { (0.62, 0.4) } else { (0.4, 0.62) };
                m.paint(Plaster, l.trim);
                m.vary(0.04);
                on(
                    m,
                    x * (4.03 - a * 0.5),
                    4.24 + i as f32 * 0.42,
                    z * (4.03 - b * 0.5),
                    vec3(a, 0.4, b),
                    0.016,
                );
            }
        }
        for yaw in [0.0f32, 90.0, 180.0, 270.0] {
            m.at(Vec3::ZERO, yaw, |m| {
                m.paint(Plaster, l.trim);
                for i in 0..27 {
                    m.block(
                        vec3((i as f32 - 13.0) * 0.305, h - 0.22, 4.13),
                        vec3(0.14, 0.13, 0.14),
                        0.0,
                    );
                }
                // The low wall of the roof, with openings between short posts.
                for i in 0..5 {
                    on(
                        m,
                        (i as f32 - 2.0) * 1.97,
                        h + 0.05,
                        3.97,
                        vec3(0.3, 0.72, 0.3),
                        0.014,
                    );
                }
                for i in 0..4 {
                    for k in 0..6 {
                        let x = (i as f32 - 1.5) * 1.97 + (k as f32 - 2.5) * 0.255;
                        m.lathe_at(
                            vec3(x, h + 0.12, 3.97),
                            &[
                                (0.055, 0.0),
                                (0.035, 0.06),
                                (0.072, 0.18),
                                (0.035, 0.4),
                                (0.055, 0.5),
                            ],
                            8,
                        );
                    }
                }
                on(m, 0.0, h + 0.05, 3.97, vec3(7.9, 0.08, 0.24), 0.0);
                on(m, 0.0, h + 0.6, 3.97, vec3(8.2, 0.07, 0.28), 0.012);
                on(m, 0.0, h + 0.67, 3.97, vec3(8.3, 0.05, 0.36), 0.012);
                for j in 0..floors {
                    let y = 5.0 + j as f32 * 3.1;
                    let door = yaw == 0.0 && (j + m.variant as usize).is_multiple_of(2);
                    for (i, x) in [-2.5f32, 0.0, 2.5].into_iter().enumerate() {
                        let out = door && i == 1;
                        let (low, tall) = if out { (y - 0.55, 2.1) } else { (y, 1.5) };
                        let shut = m.chance(0.75);
                        let extra = m.r(0.0, 1.0);
                        m.at(vec3(x, low, 4.0), 0.0, |m| {
                            sash(m, &l, 1.1, tall, out);
                            if shut && !out {
                                leaves(m, l.accent, 1.1, tall);
                            }
                            if extra > 0.72 && !out {
                                // A small roof of cloth above the window.
                                for k in 0..6 {
                                    m.paint(Plaster, if k % 2 == 0 { l.second } else { l.trim });
                                    let (a, b) = (-0.66 + k as f32 * 0.22, -0.44 + k as f32 * 0.22);
                                    let (t, f, z) = (tall + 0.12, tall - 0.28, 0.75);
                                    m.quad(
                                        [
                                            vec3(a, f, z),
                                            vec3(b, f, z),
                                            vec3(b, t, 0.05),
                                            vec3(a, t, 0.05),
                                        ],
                                        [Vec3::ZERO; 4],
                                    );
                                    m.quad(
                                        [
                                            vec3(a, t - 0.01, 0.05),
                                            vec3(b, t - 0.01, 0.05),
                                            vec3(b, f - 0.01, z),
                                            vec3(a, f - 0.01, z),
                                        ],
                                        [Vec3::ZERO; 4],
                                    );
                                    m.slab(
                                        &rounded(&[
                                            (a, f - 0.16, 0.1),
                                            (b, f - 0.16, 0.1),
                                            (b, f, 0.0),
                                            (a, f, 0.0),
                                        ]),
                                        Vec3::Z * z,
                                        0.012,
                                        0.0,
                                    );
                                }
                                m.paint(Iron, METAL);
                                for s in [-1.0, 1.0] {
                                    m.bar(
                                        vec3(s * 0.65, tall - 0.3, 0.74),
                                        vec3(s * 0.65, tall - 0.3, 0.02),
                                        0.012,
                                        6,
                                    );
                                }
                            } else if extra < 0.3 && !out && !(door && i == 1) {
                                // Or a box with leaves below it.
                                m.paint(Walnut, l.second);
                                on(m, 0.0, -0.05, 0.3, vec3(1.0, 0.16, 0.18), 0.01);
                                let sheet = m.sheet(twigs(LEAVES));
                                for k in 0..4 {
                                    bush(
                                        m,
                                        sheet,
                                        vec3(-0.36 + k as f32 * 0.24, 0.08, 0.3),
                                        vec3(0.18, 0.26, 0.17),
                                        7,
                                    );
                                }
                            }
                        });
                        if out {
                            m.at(vec3(0.0, low - 0.02, 4.0), 0.0, balcony_small);
                        }
                    }
                }
                // A pipe for the rain down one corner, and now and then a cooling unit.
                if yaw != 180.0 {
                    m.paint(Iron, METAL);
                    let x = 3.15;
                    m.tube(
                        &[
                            (vec3(x, h - 0.5, 4.0), 0.055),
                            (vec3(x, h - 0.62, 4.1), 0.055),
                            (vec3(x, h - 0.9, 4.1), 0.055),
                            (vec3(x, 0.2, 4.13), 0.055),
                        ],
                        10,
                    );
                    for k in 0..(h / 1.6) as usize {
                        on(
                            m,
                            x,
                            0.6 + k as f32 * 1.6,
                            4.07,
                            vec3(0.16, 0.05, 0.16),
                            0.0,
                        );
                    }
                }
            });
        }
        // What stands on the roof: a house for the stairs, pipes, and a tank on legs.
        m.paint(Stone, l.tile);
        on(m, 0.0, h - 0.05, 0.0, vec3(7.8, 0.14, 7.8), 0.0);
        m.paint(Steel, METAL);
        m.paint(Polymer, METAL);
        on(m, 1.8, h + 0.1, -1.2, vec3(1.6, 1.0, 1.2), 0.03);
        m.paint(Polymer, DARK);
        for i in 0..7 {
            m.turned(
                vec3(1.8, h + 0.28 + i as f32 * 0.1, -0.59),
                Quat::from_rotation_x(0.6),
                |m| m.block(Vec3::ZERO, vec3(1.3, 0.08, 0.014), 0.0),
            );
        }
        m.paint(Polymer, METAL);
        m.lathe_at(
            vec3(1.8, h + 1.1, -1.2),
            &[
                (0.45, 0.0),
                (0.45, 0.12),
                (0.4, 0.14),
                (0.38, 0.06),
                (0.1, 0.06),
                (0.1, 0.12),
                (0.0, 0.12),
            ],
            24,
        );
        m.paint(Polymer, l.accent);
        m.lathe_at(
            vec3(-2.0, h, -1.6),
            &[
                (0.8, 0.55),
                (0.85, 0.58),
                (0.85, 0.9),
                (0.875, 0.92),
                (0.875, 0.97),
                (0.85, 0.99),
                (0.85, 1.4),
                (0.875, 1.42),
                (0.875, 1.47),
                (0.85, 1.49),
                (0.85, 1.9),
                (0.89, 1.92),
                (0.89, 1.98),
                (0.1, 2.35),
                (0.1, 2.42),
                (0.0, 2.42),
            ],
            20,
        );
        m.paint(Iron, METAL);
        for a in 0..4 {
            let d = polar(0.7, a as f32 * FRAC + 0.7);
            let e = polar(0.7, (a + 1) as f32 * FRAC + 0.7);
            let c = vec3(-2.0, h, -1.6);
            m.bar(c + d, c + d + Vec3::Y * 0.58, 0.045, 8);
            m.bar(c + d + Vec3::Y * 0.1, c + e + Vec3::Y * 0.5, 0.018, 6);
        }
        for s in 0..10 {
            m.bar(
                vec3(-2.14, h + 0.2 + s as f32 * 0.19, -0.66),
                vec3(-1.86, h + 0.2 + s as f32 * 0.19, -0.66),
                0.012,
                6,
            );
        }
        for x in [-2.14, -1.86] {
            m.bar(vec3(x, h, -0.66), vec3(x, h + 2.0, -0.66), 0.016, 6);
        }
        // An aerial.
        m.bar(vec3(2.9, h, 1.6), vec3(2.9, h + 2.4, 1.6), 0.02, 8);
        for i in 0..6 {
            let w = 0.5 - i as f32 * 0.05;
            m.bar(
                vec3(2.9 - w, h + 2.3, 1.1 + i as f32 * 0.2),
                vec3(2.9 + w, h + 2.3, 1.1 + i as f32 * 0.2),
                0.008,
                5,
            );
        }
        m.bar(vec3(2.9, h + 2.3, 1.0), vec3(2.9, h + 2.3, 2.2), 0.01, 5);
    });
    m.paint(Polymer, l.accent);
    m.note(
        Form::Cylinder,
        vec3(-2.0, h + 1.2, -1.6),
        Quat::IDENTITY,
        vec3(1.7, 2.4, 1.7),
    );
    m.paint(Polymer, METAL);
    m.note(
        Form::Box,
        vec3(1.8, h + 0.6, -1.2),
        Quat::IDENTITY,
        vec3(1.6, 1.0, 1.2),
    );
}
fn balcony_small(m: &mut Maker) {
    let l = look(m);
    floor_out(m, &l, 2.6, 1.0, 3);
    m.at(vec3(0.0, 0.0, 0.94), 0.0, |m| rail(m, &l, 2.6, true));
    for s in [-1.0, 1.0] {
        m.at(vec3(s * 1.26, 0.0, 0.48), 90.0, |m| rail(m, &l, 0.94, true));
    }
}

/// A transport box: pressed sides in a welded frame, corners that lock, catches, handles and stencilled marks. It stands on y = 0.
fn crate_of(m: &mut Maker, size: Vec3, main: u32, stripe: u32) {
    m.note(
        super::solids::Form::Box,
        Vec3::Y * size.y * 0.5,
        Quat::IDENTITY,
        size,
    );
    m.inside += 1;
    m.wears = true;
    let e = (size.min_element() * 0.085).clamp(0.06, 0.13);
    let h = size * 0.5;
    m.paint(Polymer, main);
    m.edge_paint(0.82);
    m.block(Vec3::Y * h.y, size - Vec3::splat(e * 1.1), 0.0);
    let which = m.pick(&[0, 1, 2, 3]);
    for (yaw, w, d) in [
        (0.0, size.x, size.z),
        (90.0, size.z, size.x),
        (180.0, size.x, size.z),
        (270.0, size.z, size.x),
    ] {
        m.at(Vec3::ZERO, yaw, |m| {
            let (z, x, y) = (d * 0.5, w * 0.5, size.y);
            // The frame of the side, with its opening.
            m.paint(Polymer, main);
            let q = |g: f32, r: f32| {
                rounded(&[
                    (-x + g, g, r),
                    (x - g, g, r),
                    (x - g, y - g, r),
                    (-x + g, y - g, r),
                ])
            };
            m.carved(
                &q(e * 0.35, 0.01),
                &[q(e, e * 0.35)],
                Vec3::Z * (z - e * 0.5),
                e * 0.8,
                0.008,
                2,
            );
            // Pressed ribs in the sheet, left and right of a flat plate.
            let n = ((w - e * 2.0) / 0.13).round().max(3.0) as usize;
            let step = (w - e * 2.4) / n as f32;
            for i in 0..n {
                let c = -x + e * 1.2 + (i as f32 + 0.5) * step;
                m.paint(Polymer, main);
                m.carved(
                    &rounded(&[
                        (c - step * 0.33, e * 1.35, 0.03),
                        (c + step * 0.33, e * 1.35, 0.03),
                        (c + step * 0.33, y - e * 1.35, 0.03),
                        (c - step * 0.33, y - e * 1.35, 0.03),
                    ]),
                    &[],
                    Vec3::Z * (z - e * 0.52),
                    0.03,
                    0.013,
                    2,
                );
            }
            let (pw, ph) = ((w * 0.27).min(0.42), (y * 0.19).min(0.3));
            let py = y * 0.56;
            m.paint(Polymer, stripe);
            m.carved(
                &rounded(&[
                    (-pw, py - ph, 0.03),
                    (pw, py - ph, 0.03),
                    (pw, py + ph, 0.03),
                    (-pw, py + ph, 0.03),
                ]),
                &[],
                Vec3::Z * (z - e * 0.36),
                0.026,
                0.007,
                2,
            );
            m.paint(Polymer, main);
            letter(
                m,
                which,
                vec3(-pw * 0.5, py + ph * 0.12, z - e * 0.36 + 0.013),
                ph * 0.95,
                0.004,
            );
            m.paint(Polymer, DARK);
            for i in 0..4 {
                let t = [1.0, 0.72, 0.9, 0.5][i] * pw * 0.72;
                m.slab(
                    &[
                        vec2(0.03, 0.0),
                        vec2(0.03 + t, 0.0),
                        vec2(0.03 + t, 0.022),
                        vec2(0.03, 0.022),
                    ]
                    .map(|q| q + vec2(0.0, py + ph * (0.5 - i as f32 * 0.24))),
                    Vec3::Z * (z - e * 0.36 + 0.013),
                    0.004,
                    0.0,
                );
            }
            for i in 0..5 {
                let a = vec2(-pw * 0.85 + i as f32 * pw * 0.34, py - ph * 0.84);
                m.slab(
                    &[
                        a,
                        a + vec2(pw * 0.17, 0.0),
                        a + vec2(pw * 0.27, ph * 0.18),
                        a + vec2(pw * 0.10, ph * 0.18),
                    ],
                    Vec3::Z * (z - e * 0.36 + 0.013),
                    0.004,
                    0.0,
                );
            }
            // A bar to carry it by, in its shell.
            let hy = y * 0.2;
            m.paint(Steel, DARK);
            m.carved(
                &rounded(&[
                    (-0.14, hy - 0.05, 0.03),
                    (0.14, hy - 0.05, 0.03),
                    (0.14, hy + 0.05, 0.03),
                    (-0.14, hy + 0.05, 0.03),
                ]),
                &[],
                Vec3::Z * (z - e * 0.4),
                0.02,
                0.005,
                1,
            );
            m.paint(Steel, 0xaab0b8);
            m.tube(
                &[
                    (vec3(-0.11, hy, z - e * 0.4), 0.011),
                    (vec3(-0.105, hy, z - 0.004), 0.011),
                    (vec3(0.105, hy, z - 0.004), 0.011),
                    (vec3(0.11, hy, z - e * 0.4), 0.011),
                ],
                10,
            );
            // Two catches that hold the lid.
            for s in [-1.0, 1.0] {
                let c = vec3(s * w * 0.29, y - e * 1.1, z - e * 0.1);
                m.paint(Steel, METAL);
                m.block(c, vec3(0.085, 0.14, 0.03), 0.008);
                m.paint(Steel, 0xaab0b8);
                m.block(c + vec3(0.0, -0.012, 0.018), vec3(0.05, 0.1, 0.016), 0.006);
                m.bar(
                    c + vec3(-0.035, 0.045, 0.02),
                    c + vec3(0.035, 0.045, 0.02),
                    0.008,
                    8,
                );
            }
            // The seam of the lid.
            m.paint(Polymer, DARK);
            m.block(
                vec3(0.0, y - e * 1.02, z - e * 0.1),
                vec3(w - e * 2.0, 0.008, 0.006),
                0.0,
            );
        });
    }
    // The lid with its raised cross, and feet below.
    m.paint(Polymer, main);
    m.turned(
        Vec3::Y * (size.y - e * 0.28),
        Quat::from_rotation_x(-FRAC),
        |m| {
            let q = |g: f32, r: f32| {
                rounded(&[
                    (-h.x + g, -h.z + g, r),
                    (h.x - g, -h.z + g, r),
                    (h.x - g, h.z - g, r),
                    (-h.x + g, h.z - g, r),
                ])
            };
            m.carved(
                &q(e * 0.4, 0.02),
                &[q(e * 1.3, 0.05)],
                Vec3::ZERO,
                e * 0.5,
                0.01,
                2,
            );
            for s in [-1.0, 1.0] {
                let a = vec2(h.x - e * 1.6, (h.z - e * 1.6) * s);
                m.carved(
                    &band(&[-a, a], e * 0.7),
                    &[],
                    Vec3::Z * -0.012,
                    0.03,
                    0.01,
                    2,
                );
            }
        },
    );
    m.paint(Steel, METAL);
    for i in 0..8 {
        let s = vec3(
            if i & 1 > 0 { 1.0 } else { -1.0 },
            if i & 2 > 0 { 1.0 } else { 0.0 },
            if i & 4 > 0 { 1.0 } else { -1.0 },
        );
        let c = vec3(
            s.x * (h.x - e * 0.6),
            if s.y > 0.0 { size.y - e * 0.6 } else { e * 0.6 },
            s.z * (h.z - e * 0.6),
        );
        m.paint(Steel, METAL);
        m.block(c, Vec3::splat(e * 1.24), e * 0.24);
        // Oval holes for a hook.
        m.paint(Polymer, 0x0c0e11);
        for yaw in [0.0f32, 90.0] {
            let n = if yaw == 0.0 {
                Vec3::Z * s.z
            } else {
                Vec3::X * s.x
            };
            m.turned(
                c + n * e * 0.621,
                Quat::from_rotation_arc(Vec3::Z, n),
                |m| {
                    m.shape(
                        &[
                            (-e * 0.17, -e * 0.3, e * 0.16),
                            (e * 0.17, -e * 0.3, e * 0.16),
                            (e * 0.17, e * 0.3, e * 0.16),
                            (-e * 0.17, e * 0.3, e * 0.16),
                        ],
                        Vec3::ZERO,
                        0.004,
                        0.0,
                    )
                },
            );
        }
    }
    m.wears = false;
    m.inside -= 1;
}
fn crate_small(m: &mut Maker) {
    let l = look(m);
    crate_of(m, Vec3::splat(1.05), l.accent, l.trim);
}
fn crate_large(m: &mut Maker) {
    let l = look(m);
    crate_of(m, vec3(1.7, 2.0, 1.7), l.second, l.trim);
}
fn crate_stack(m: &mut Maker) {
    let l = look(m);
    m.at(vec3(-0.56, 0.0, 0.0), 0.0, |m| {
        crate_of(m, Vec3::splat(1.05), l.accent, l.trim)
    });
    m.at(vec3(0.58, 0.0, 0.03), 4.0, |m| {
        crate_of(m, Vec3::splat(1.05), l.second, l.trim)
    });
    m.at(vec3(-0.53, 1.05, 0.0), -7.0, |m| {
        crate_of(m, Vec3::splat(1.05), METAL, l.accent)
    });
}

fn case(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.second);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.31,
        Quat::IDENTITY,
        vec3(1.5, 0.58, 0.72),
    );
    fine(m, |m| {
        // Two shells with ribs, a seal between them, and strong corners.
        let plan = |g: f32| {
            [
                (-0.75 + g, -0.35 + g, 0.07),
                (0.75 - g, -0.35 + g, 0.07),
                (0.75 - g, 0.35 - g, 0.07),
                (-0.75 + g, 0.35 - g, 0.07),
            ]
        };
        let layer = |m: &mut Maker, g: f32, low: f32, high: f32, soft: f32| {
            m.turned(
                Vec3::Y * (low + high) * 0.5,
                Quat::from_rotation_x(-FRAC),
                |m| m.carved(&rounded(&plan(g)), &[], Vec3::ZERO, high - low, soft, 3),
            )
        };
        m.paint(Polymer, l.second);
        layer(m, 0.012, 0.05, 0.34, 0.03);
        layer(m, 0.012, 0.365, 0.58, 0.04);
        layer(m, 0.0, 0.29, 0.342, 0.012);
        layer(m, 0.0, 0.363, 0.41, 0.012);
        m.paint(Polymer, 0x15181c);
        layer(m, 0.02, 0.33, 0.375, 0.0);
        m.paint(Polymer, l.second);
        for (yaw, n, z) in [
            (0.0, 9, 0.338),
            (90.0, 3, 0.738),
            (180.0, 9, 0.338),
            (270.0, 3, 0.738),
        ] {
            m.at(Vec3::ZERO, yaw, |m| {
                for i in 0..n {
                    let x = (i as f32 - (n - 1) as f32 * 0.5) * 0.15;
                    if yaw % 180.0 == 90.0 || (i != 4 && i != 3 && i != 5) {
                        m.carved(
                            &rounded(&[
                                (x - 0.03, 0.08, 0.02),
                                (x + 0.03, 0.08, 0.02),
                                (x + 0.03, 0.27, 0.02),
                                (x - 0.03, 0.27, 0.02),
                            ]),
                            &[],
                            Vec3::Z * z,
                            0.03,
                            0.01,
                            2,
                        );
                    }
                    m.carved(
                        &rounded(&[
                            (x - 0.03, 0.43, 0.02),
                            (x + 0.03, 0.43, 0.02),
                            (x + 0.03, 0.53, 0.02),
                            (x - 0.03, 0.53, 0.02),
                        ]),
                        &[],
                        Vec3::Z * z,
                        0.03,
                        0.01,
                        2,
                    );
                }
                if yaw % 180.0 == 0.0 {
                    m.paint(Polymer, l.trim);
                    m.carved(
                        &rounded(&[
                            (-0.21, 0.09, 0.02),
                            (0.21, 0.09, 0.02),
                            (0.21, 0.26, 0.02),
                            (-0.21, 0.26, 0.02),
                        ]),
                        &[],
                        Vec3::Z * 0.342,
                        0.02,
                        0.006,
                        2,
                    );
                    letter(m, 0, vec3(-0.13, 0.175, 0.352), 0.1, 0.004);
                    m.paint(Polymer, DARK);
                    for i in 0..3 {
                        let w = [0.2, 0.13, 0.17][i];
                        m.slab(
                            &[
                                vec2(-0.04, 0.0),
                                vec2(-0.04 + w, 0.0),
                                vec2(-0.04 + w, 0.016),
                                vec2(-0.04, 0.016),
                            ]
                            .map(|q| q + vec2(0.0, 0.205 - i as f32 * 0.035)),
                            Vec3::Z * 0.352,
                            0.004,
                            0.0,
                        );
                    }
                    for x in [-0.56, 0.56] {
                        // A catch: its plate, the lever and the bow that it pulls.
                        m.paint(Steel, 0x8a919b);
                        m.block(vec3(x, 0.27, 0.352), vec3(0.11, 0.13, 0.02), 0.006);
                        m.paint(Steel, 0xc0c7cf);
                        m.turned(vec3(x, 0.275, 0.372), Quat::from_rotation_x(0.08), |m| {
                            m.block(Vec3::ZERO, vec3(0.075, 0.12, 0.014), 0.005)
                        });
                        m.tube(
                            &[
                                (vec3(x - 0.032, 0.31, 0.375), 0.006),
                                (vec3(x - 0.032, 0.42, 0.375), 0.006),
                                (vec3(x + 0.032, 0.42, 0.375), 0.006),
                                (vec3(x + 0.032, 0.31, 0.375), 0.006),
                            ],
                            6,
                        );
                        m.block(vec3(x, 0.43, 0.36), vec3(0.09, 0.03, 0.04), 0.008);
                    }
                } else {
                    // A handle that folds down.
                    m.paint(Polymer, DARK);
                    for x in [-0.15, 0.15] {
                        m.block(vec3(x, 0.255, 0.765), vec3(0.04, 0.07, 0.05), 0.01);
                    }
                    m.tube(
                        &[
                            (vec3(-0.15, 0.25, 0.775), 0.013),
                            (vec3(-0.14, 0.17, 0.805), 0.013),
                            (vec3(-0.1, 0.15, 0.81), 0.02),
                            (vec3(0.1, 0.15, 0.81), 0.02),
                            (vec3(0.14, 0.17, 0.805), 0.013),
                            (vec3(0.15, 0.25, 0.775), 0.013),
                        ],
                        10,
                    );
                }
                m.paint(Polymer, l.second);
            });
        }
        m.paint(Polymer, DARK);
        for i in 0..8 {
            let s = vec3(
                if i & 1 > 0 { 1.0 } else { -1.0 },
                if i & 2 > 0 { 1.0 } else { 0.0 },
                if i & 4 > 0 { 1.0 } else { -1.0 },
            );
            m.block(
                vec3(s.x * 0.69, 0.095 + s.y * 0.44, s.z * 0.29),
                vec3(0.15, 0.11, 0.15),
                0.045,
            );
        }
        for x in [-0.45, 0.45] {
            on(m, x, 0.0, 0.0, vec3(0.12, 0.07, 0.6), 0.015);
            on(m, x, 0.57, 0.0, vec3(0.1, 0.025, 0.55), 0.01);
        }
    });
}

fn barrel(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.accent);
    m.note(
        super::solids::Form::Cylinder,
        Vec3::Y * 0.55,
        Quat::IDENTITY,
        vec3(0.7, 1.1, 0.7),
    );
    fine(m, |m| {
        // Rolled steel: two thick hoops, fine waves between them, and a rim at both ends.
        let mut line = vec![
            (0.0, 0.02),
            (0.31, 0.02),
            (0.32, 0.0),
            (0.34, 0.0),
            (0.35, 0.015),
            (0.35, 0.035),
            (0.332, 0.05),
        ];
        let wave = |line: &mut Vec<(f32, f32)>, a: f32, b: f32, n: usize| {
            for i in 0..=n * 4 {
                let t = i as f32 / (n * 4) as f32;
                line.push((
                    0.33 - 0.0045 * (1.0 - (t * n as f32 * TAU).cos()),
                    a + (b - a) * t,
                ));
            }
        };
        let hoop = |line: &mut Vec<(f32, f32)>, y: f32| {
            line.extend([
                (0.33, y - 0.045),
                (0.339, y - 0.035),
                (0.351, y - 0.018),
                (0.354, y),
                (0.351, y + 0.018),
                (0.339, y + 0.035),
                (0.33, y + 0.045),
            ])
        };
        wave(&mut line, 0.07, 0.32, 3);
        hoop(&mut line, 0.38);
        line.extend([(0.33, 0.45), (0.33, 0.66)]);
        hoop(&mut line, 0.72);
        wave(&mut line, 0.78, 1.03, 3);
        line.extend([
            (0.332, 1.05),
            (0.35, 1.065),
            (0.352, 1.085),
            (0.345, 1.1),
            (0.33, 1.1),
            (0.322, 1.085),
            (0.318, 1.06),
            (0.3, 1.055),
            (0.26, 1.06),
            (0.25, 1.068),
            (0.0, 1.068),
        ]);
        m.lathe(&line, 40);
        m.paint(Polymer, l.trim);
        m.lathe(
            &[(0.33, 0.475), (0.3335, 0.48), (0.3335, 0.63), (0.33, 0.635)],
            40,
        );
        // The seam of the sheet, a label around the front, and a warning.
        m.paint(Polymer, l.accent);
        for (a, b) in [(0.06, 0.33), (0.44, 0.67), (0.77, 1.04)] {
            m.block(
                vec3(0.0, (a + b) * 0.5, -0.331),
                vec3(0.016, b - a, 0.006),
                0.0,
            );
        }
        let bent = |m: &mut Maker, from: f32, to: f32, y0: f32, y1: f32, r: f32| {
            let n = ((to - from) / 0.08).ceil() as usize;
            for i in 0..n {
                let at = |k: usize, y: f32| {
                    let a = from + (to - from) * k as f32 / n as f32;
                    vec3(a.sin() * r, y, a.cos() * r)
                };
                let out = |p: Vec3| vec3(p.x, 0.0, p.z).normalize();
                let p = [at(i, y0), at(i + 1, y0), at(i + 1, y1), at(i, y1)];
                m.quad(p, p.map(out));
            }
        };
        for turn in [0.0f32, PI] {
            m.paint(Polymer, l.accent);
            for i in 0..3 {
                let t = [0.42, 0.28, 0.36][i];
                bent(
                    m,
                    turn - 0.05,
                    turn - 0.05 + t,
                    0.585 - i as f32 * 0.035,
                    0.603 - i as f32 * 0.035,
                    0.336,
                );
            }
            m.paint(Polymer, l.second);
            bent(m, turn - 0.42, turn - 0.12, 0.505, 0.605, 0.336);
            m.paint(Polymer, DARK);
            for i in 0..4 {
                bent(
                    m,
                    turn - 0.40 + i as f32 * 0.075,
                    turn - 0.36 + i as f32 * 0.075,
                    0.52,
                    0.59,
                    0.337,
                );
            }
        }
        // Two caps with six edges in the lid, and a ring with its bolt around the rim.
        m.paint(Steel, 0x8a919b);
        for (x, z, r) in [(0.17, 0.08, 0.05), (-0.18, -0.1, 0.03)] {
            m.lathe_at(
                vec3(x, 1.066, z),
                &[
                    (r * 1.3, 0.0),
                    (r * 1.3, 0.008),
                    (r, 0.012),
                    (r, 0.022),
                    (r * 0.9, 0.028),
                    (r * 0.5, 0.028),
                    (r * 0.5, 0.014),
                    (0.0, 0.014),
                ],
                20,
            );
            m.block(vec3(x, 1.085, z), vec3(r * 1.1, 0.012, r * 0.25), 0.003);
        }
        m.lathe(
            &[(0.35, 1.045), (0.362, 1.05), (0.362, 1.09), (0.35, 1.098)],
            40,
        );
        m.block(vec3(0.0, 1.07, 0.375), vec3(0.09, 0.035, 0.03), 0.006);
        m.bar(vec3(-0.06, 1.07, 0.378), vec3(0.06, 1.07, 0.378), 0.008, 8);
    });
}

fn barrier(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.trim);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.2,
        Quat::IDENTITY,
        vec3(2.0, 0.4, 0.7),
    );
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.77,
        Quat::IDENTITY,
        vec3(2.0, 0.76, 0.3),
    );
    fine(m, |m| {
        m.turned(Vec3::ZERO, Quat::from_rotation_y(FRAC), |m| {
            // Its outline from the side: a broad foot and a narrow top. It is made of parts of different widths, so that grooves run across it.
            let side = |g: f32| {
                rounded(&[
                    (-0.36 - g, 0.0, 0.02),
                    (0.36 + g, 0.0, 0.02),
                    (0.36 + g, 0.13 + g, 0.05),
                    (0.17 + g, 0.44 + g, 0.12),
                    (0.13 + g, 1.13 + g, 0.06),
                    (-0.13 - g, 1.13 + g, 0.06),
                    (-0.17 - g, 0.44 + g, 0.12),
                    (-0.36 - g, 0.13 + g, 0.05),
                ])
            };
            m.paint(Polymer, l.trim);
            for (z, w) in [(-0.36, 0.5), (0.0, 0.18), (0.36, 0.5)] {
                m.carved(&side(0.0), &[], Vec3::Z * z, w, 0.03, 3);
            }
            m.carved(&side(-0.02), &[], Vec3::ZERO, 1.9, 0.0, 1);
            m.paint(Polymer, l.accent);
            for z in [-0.79, 0.79] {
                m.carved(&side(0.016), &[], Vec3::Z * z, 0.3, 0.03, 3);
            }
            for z in [-0.965, 0.965] {
                m.carved(&side(0.0), &[], Vec3::Z * z, 0.07, 0.02, 2);
            }
            // Dark feet of rubber, hooks at the ends, and bolts through it.
            m.paint(Polymer, 0x15181c);
            for z in [-0.79, 0.79] {
                m.block(vec3(0.0, 0.03, z), vec3(0.82, 0.06, 0.24), 0.02);
            }
            m.paint(Steel, 0x8a919b);
            for z in [-0.79, 0.79] {
                for s in [-1.0, 1.0] {
                    m.turned(
                        vec3(s * 0.163, 0.83, z),
                        Quat::from_rotation_z(-s * (FRAC - 0.05)),
                        |m| {
                            m.lathe(
                                &[
                                    (0.06, 0.0),
                                    (0.06, 0.012),
                                    (0.045, 0.02),
                                    (0.03, 0.02),
                                    (0.028, 0.006),
                                    (0.0, 0.006),
                                ],
                                16,
                            )
                        },
                    );
                }
            }
            for s in [-1.0, 1.0] {
                let ring: Vec<(Vec3, f32)> = (0..=16)
                    .map(|i| {
                        let a = i as f32 / 16.0 * TAU;
                        (
                            vec3(
                                0.0,
                                0.72 + a.sin() * 0.06,
                                s * (1.0 + 0.0 * a) + s * a.cos() * 0.035,
                            ),
                            0.012,
                        )
                    })
                    .collect();
                m.tube(&ring, 8);
            }
            // A handle on top, set into the plastic.
            m.paint(Polymer, DARK);
            m.tube(
                &[
                    (vec3(0.0, 1.11, -0.16), 0.016),
                    (vec3(0.0, 1.16, -0.14), 0.018),
                    (vec3(0.0, 1.16, 0.14), 0.018),
                    (vec3(0.0, 1.11, 0.16), 0.016),
                ],
                10,
            );
        })
    });
    for s in [-1.0, 1.0] {
        fine(m, |m| {
            m.at(Vec3::ZERO, if s > 0.0 { 0.0 } else { 180.0 }, |m| {
                m.turned(vec3(0.0, 0.0, 0.193), Quat::from_rotation_x(-0.056), |m| {
                    // Stripes that lean, each in one of the wide parts.
                    m.paint(Polymer, l.second);
                    for c in [-0.36, 0.36] {
                        for i in 0..2 {
                            let x = c - 0.21 + i as f32 * 0.19;
                            m.carved(
                                &rounded(&[
                                    (x, 0.62, 0.015),
                                    (x + 0.09, 0.62, 0.015),
                                    (x + 0.24, 0.98, 0.015),
                                    (x + 0.15, 0.98, 0.015),
                                ]),
                                &[],
                                Vec3::ZERO,
                                0.02,
                                0.005,
                                1,
                            );
                        }
                    }
                })
            })
        });
    }
}

const LEAVES: &[u32] = &[0x1f3320, 0x35552c, 0x537a38, 0x7fa048, 0xb4c868];
/// Twigs with single leaves, growing up and out of one spot.
fn bush(m: &mut Maker, sheet: usize, foot: Vec3, size: Vec3, count: usize) {
    m.note(
        super::solids::Form::Ball,
        foot + Vec3::Y * size.y * 0.45,
        Quat::IDENTITY,
        size * 1.7,
    );
    m.inside += 1;
    m.leaf_paint(0x22341f);
    m.lump(
        foot + Vec3::Y * size.y * 0.12,
        size * vec3(0.4, 0.2, 0.4),
        1,
        0.2,
        false,
    );
    for i in 0..count {
        let t = (i as f32 + 0.5) / count as f32;
        let a = i as f32 * 2.399_963 + m.r(-0.4, 0.4);
        // From those that stand upright in the middle to those that hang over the rim.
        let lean = t.sqrt() * 1.45;
        let out = vec3(a.sin(), 0.0, a.cos());
        let d =
            (Vec3::Y * lean.cos() + out * lean.sin() + vec3(m.r(-0.2, 0.2), 0.0, m.r(-0.2, 0.2)))
                .normalize();
        let p = foot + out * size * t.sqrt() * 0.42 + Vec3::Y * size.y * m.r(0.05, 0.3);
        let long = size.y * m.r(0.75, 1.05) * (1.15 - 0.35 * t);
        let side = d
            .cross(vec3(m.r(-1.0, 1.0), 0.3, m.r(-1.0, 1.0)))
            .normalize_or(Vec3::X)
            * long
            * 0.5;
        let low = quarter(m);
        let n = (out * (0.3 + t) + Vec3::Y * 0.9).normalize();
        let top = d * long * size / size.y;
        m.card(
            sheet,
            [p + side, p - side, p - side + top, p + side + top],
            [n; 4],
            low,
            low + 0.5,
        );
    }
    m.inside -= 1;
}

fn planter(m: &mut Maker) {
    let l = look(m);
    m.paint(Plaster, l.trim);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.34,
        Quat::IDENTITY,
        vec3(2.05, 0.68, 1.05),
    );
    fine(m, |m| {
        m.paint(Stone, l.foot);
        ring_of(m, 0.95, 0.45, &[(0.0, 0.0), (0.0, 0.08), (-0.02, 0.1)]);
        m.paint(Plaster, l.trim);
        ring_of(
            m,
            0.95,
            0.45,
            &[
                (-0.04, 0.07),
                (0.03, 0.08),
                (0.05, 0.11),
                (0.04, 0.15),
                (0.015, 0.17),
                (0.01, 0.2),
                (0.035, 0.46),
                (0.045, 0.5),
                (0.05, 0.53),
                (0.09, 0.57),
                (0.11, 0.575),
                (0.115, 0.59),
                (0.115, 0.645),
                (0.1, 0.665),
                (0.02, 0.67),
                (0.0, 0.66),
                (-0.02, 0.58),
            ],
        );
        for (yaw, w, z) in [
            (0.0, 1.9, 0.475),
            (90.0, 0.9, 0.975),
            (180.0, 1.9, 0.475),
            (270.0, 0.9, 0.975),
        ] {
            m.at(Vec3::ZERO, yaw, |m| {
                let n = if w > 1.0 { 3 } else { 1 };
                for i in 0..n {
                    let x = (i as f32 - (n - 1) as f32 * 0.5) * w / n as f32;
                    let h = w / n as f32 * 0.5 - 0.05;
                    let q = |g: f32| {
                        rounded(&[
                            (x - h + g, 0.22 + g, 0.01),
                            (x + h - g, 0.22 + g, 0.01),
                            (x + h - g, 0.46 - g, 0.01),
                            (x - h + g, 0.46 - g, 0.01),
                        ])
                    };
                    m.paint(Plaster, l.trim);
                    m.carved(&q(0.0), &[q(0.035)], Vec3::Z * z, 0.04, 0.009, 2);
                    m.paint(Plaster, l.accent);
                    m.carved(&q(0.06), &[], Vec3::Z * (z - 0.006), 0.036, 0.008, 1);
                }
                for s in [-1.0, 1.0] {
                    m.paint(Plaster, l.trim);
                    on(
                        m,
                        s * (w * 0.5 + 0.0),
                        0.17,
                        z - 0.03,
                        vec3(0.1, 0.36, 0.1),
                        0.012,
                    );
                }
            });
        }
        m.paint(Plain, 0x3e2f24);
        on(m, 0.0, 0.5, 0.0, vec3(1.86, 0.1, 0.86), 0.0);
        for _ in 0..40 {
            m.paint(Plain, 0x4b3a2c);
            m.vary(0.3);
            let (p, r) = (
                vec3(m.r(-0.88, 0.88), 0.6, m.r(-0.38, 0.38)),
                m.r(0.012, 0.03),
            );
            m.lump(p, vec3(r, r * 0.7, r), 1, 0.3, true);
        }
    });
    let sheet = m.sheet(twigs(LEAVES));
    for i in 0..5 {
        let x = -0.72 + i as f32 * 0.36;
        let r = m.r(0.28, 0.4);
        let z = m.r(-0.08, 0.08);
        bush(m, sheet, vec3(x, 0.6, z), vec3(r, r * 1.35, 0.36), 34);
    }
}

fn generator(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.second);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.78,
        Quat::IDENTITY,
        vec3(2.38, 1.56, 1.08),
    );
    fine(m, |m| {
        // A frame of strong beams to stand on, with tunnels for a fork.
        m.paint(Iron, METAL);
        for z in [-0.48, 0.48] {
            m.carved(
                &rounded(&[
                    (-1.2, 0.0, 0.01),
                    (1.2, 0.0, 0.01),
                    (1.2, 0.17, 0.01),
                    (-1.2, 0.17, 0.01),
                ]),
                &[
                    rounded(&[
                        (-0.72, 0.04, 0.02),
                        (-0.38, 0.04, 0.02),
                        (-0.38, 0.13, 0.02),
                        (-0.72, 0.13, 0.02),
                    ]),
                    rounded(&[
                        (0.38, 0.04, 0.02),
                        (0.72, 0.04, 0.02),
                        (0.72, 0.13, 0.02),
                        (0.38, 0.13, 0.02),
                    ]),
                ],
                Vec3::Z * z,
                0.12,
                0.012,
                2,
            );
        }
        for x in [-1.14, 1.14] {
            on(m, x, 0.0, 0.0, vec3(0.12, 0.17, 0.9), 0.012);
        }
        // The body with round corners, and a lid that stands out over it.
        let plan = |g: f32, r: f32| {
            rounded(&[
                (-1.15 + g, -0.5 + g, r),
                (1.15 - g, -0.5 + g, r),
                (1.15 - g, 0.5 - g, r),
                (-1.15 + g, 0.5 - g, r),
            ])
        };
        let layer = |m: &mut Maker, g: f32, low: f32, high: f32, soft: f32| {
            m.turned(
                Vec3::Y * (low + high) * 0.5,
                Quat::from_rotation_x(-FRAC),
                |m| m.carved(&plan(g, 0.1), &[], Vec3::ZERO, high - low, soft, 3),
            )
        };
        m.paint(Polymer, l.second);
        layer(m, 0.0, 0.17, 1.44, 0.02);
        m.paint(Polymer, l.trim);
        layer(m, -0.035, 1.42, 1.55, 0.035);
        layer(m, 0.1, 1.54, 1.575, 0.015);
        m.paint(Polymer, 0x15181c);
        layer(m, -0.006, 1.395, 1.425, 0.0);
        layer(m, -0.006, 0.17, 0.2, 0.0);
        // On the lid: a grille over a fan, the pipe with its flap, and eyes to lift it.
        m.paint(Polymer, DARK);
        m.lathe_at(
            vec3(0.5, 1.565, 0.0),
            &[
                (0.36, 0.0),
                (0.36, 0.05),
                (0.34, 0.06),
                (0.32, 0.06),
                (0.31, 0.02),
                (0.0, 0.02),
            ],
            32,
        );
        m.paint(Steel, 0x8a919b);
        for i in 0..7 {
            m.turned(
                vec3(0.5, 1.6, 0.0),
                Quat::from_rotation_y(i as f32 / 7.0 * TAU),
                |m| {
                    m.turned(vec3(0.16, 0.0, 0.0), Quat::from_rotation_x(0.5), |m| {
                        m.block(Vec3::ZERO, vec3(0.24, 0.008, 0.11), 0.0)
                    })
                },
            );
        }
        for i in 0..4 {
            let r = 0.08 + i as f32 * 0.07;
            let ring: Vec<(Vec3, f32)> = (0..=28)
                .map(|k| {
                    let a = k as f32 / 28.0 * TAU;
                    (vec3(0.5 + a.cos() * r, 1.632, a.sin() * r), 0.006)
                })
                .collect();
            m.tube(&ring, 5);
        }
        for i in 0..4 {
            let d = polar(0.33, i as f32 * PI / 4.0);
            m.bar(
                vec3(0.5, 1.632, 0.0) - d,
                vec3(0.5, 1.632, 0.0) + d,
                0.007,
                6,
            );
        }
        m.lathe_at(
            vec3(-0.8, 1.56, -0.2),
            &[
                (0.16, 0.0),
                (0.16, 0.02),
                (0.1, 0.03),
                (0.08, 0.04),
                (0.08, 0.12),
                (0.095, 0.13),
                (0.095, 0.15),
                (0.08, 0.16),
                (0.08, 0.2),
                (0.065, 0.2),
                (0.06, 0.1),
                (0.0, 0.1),
            ],
            24,
        );
        m.turned(vec3(-0.8, 1.765, -0.28), Quat::from_rotation_x(-0.5), |m| {
            m.lathe_at(
                Vec3::Z * 0.08,
                &[(0.0, 0.0), (0.088, 0.0), (0.088, 0.012), (0.0, 0.016)],
                24,
            )
        });
        for x in [-1.0, 1.0] {
            let ring: Vec<(Vec3, f32)> = (0..=18)
                .map(|k| {
                    let a = k as f32 / 18.0 * TAU;
                    (vec3(x, 1.63 + a.sin() * 0.05, 0.33 + a.cos() * 0.05), 0.013)
                })
                .collect();
            m.tube(&ring, 8);
            m.lathe_at(
                vec3(x, 1.55, 0.33),
                &[(0.045, 0.0), (0.045, 0.02), (0.025, 0.035), (0.0, 0.035)],
                12,
            );
        }
        for yaw in [0.0, 180.0] {
            m.at(Vec3::ZERO, yaw, |m| {
                let q = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
                    rounded(&[(x0, y0, r), (x1, y0, r), (x1, y1, r), (x0, y1, r)])
                };
                // A door with slats in a frame, its hinges and its lock.
                m.paint(Polymer, 0x15181c);
                m.slab(&q(-1.0, 0.42, 0.12, 1.3, 0.04), Vec3::Z * 0.5, 0.006, 0.0);
                m.paint(Polymer, l.second);
                m.carved(
                    &q(-0.99, 0.43, 0.11, 1.29, 0.04),
                    &[q(-0.9, 0.52, 0.02, 1.2, 0.03)],
                    Vec3::Z * 0.51,
                    0.035,
                    0.01,
                    3,
                );
                m.paint(Polymer, DARK);
                for i in 0..9 {
                    m.turned(
                        vec3(-0.44, 0.565 + i as f32 * 0.075, 0.508),
                        Quat::from_rotation_x(0.6),
                        |m| m.block(Vec3::ZERO, vec3(0.93, 0.07, 0.012), 0.0),
                    );
                }
                m.paint(Steel, 0x8a919b);
                for y in [0.56, 1.16] {
                    m.bar(
                        vec3(-1.0, y - 0.05, 0.52),
                        vec3(-1.0, y + 0.05, 0.52),
                        0.016,
                        10,
                    );
                }
                m.turned(vec3(0.066, 0.86, 0.525), Quat::from_rotation_x(FRAC), |m| {
                    m.lathe(
                        &[(0.03, 0.0), (0.03, 0.01), (0.022, 0.016), (0.0, 0.016)],
                        16,
                    )
                });
                m.block(vec3(0.066, 0.86, 0.545), vec3(0.014, 0.05, 0.012), 0.004);
                // The panel, sunk into a frame: a dial, a screen, lamps, switches and a red button under a guard.
                m.paint(Polymer, l.trim);
                m.carved(
                    &q(0.24, 0.56, 1.0, 1.3, 0.05),
                    &[q(0.29, 0.61, 0.95, 1.25, 0.03)],
                    Vec3::Z * 0.512,
                    0.045,
                    0.012,
                    3,
                );
                m.paint(Polymer, DARK);
                m.slab(&q(0.27, 0.59, 0.97, 1.27, 0.03), Vec3::Z * 0.5, 0.012, 0.0);
                m.paint(Polymer, METAL);
                m.carved(
                    &q(0.33, 0.99, 0.66, 1.21, 0.02),
                    &[q(0.35, 1.01, 0.64, 1.19, 0.012)],
                    Vec3::Z * 0.512,
                    0.02,
                    0.005,
                    1,
                );
                m.paint(Glowing, 0x2f9a80);
                m.slab(
                    &q(0.345, 1.005, 0.645, 1.195, 0.01),
                    Vec3::Z * 0.505,
                    0.008,
                    0.0,
                );
                m.paint(Glowing, 0x9affe4);
                let wave: Vec<Vec2> = (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0;
                        vec2(
                            0.37 + t * 0.25,
                            1.1 + (t * 11.0).sin() * 0.05 * (1.0 - t * 0.5),
                        )
                    })
                    .collect();
                m.slab(&band(&wave, 0.008), Vec3::Z * 0.511, 0.004, 0.0);
                m.turned(vec3(0.81, 1.1, 0.505), Quat::from_rotation_x(FRAC), |m| {
                    m.paint(Steel, 0x8a919b);
                    m.lathe(
                        &[
                            (0.1, 0.0),
                            (0.1, 0.022),
                            (0.092, 0.028),
                            (0.084, 0.024),
                            (0.084, 0.008),
                        ],
                        28,
                    );
                    m.paint(Polymer, 0xe8ecef);
                    m.lathe(&[(0.085, 0.01), (0.0, 0.01)], 24);
                });
                m.paint(Polymer, DARK);
                for i in 0..9 {
                    let a = (i as f32 / 8.0 - 0.5) * 4.2;
                    m.turned(vec3(0.81, 1.1, 0.517), Quat::from_rotation_z(-a), |m| {
                        m.block(vec3(0.0, 0.068, 0.0), vec3(0.005, 0.018, 0.003), 0.0)
                    });
                }
                m.paint(Polymer, 0xd0402c);
                m.turned(vec3(0.81, 1.1, 0.52), Quat::from_rotation_z(-0.7), |m| {
                    m.block(vec3(0.0, 0.025, 0.0), vec3(0.007, 0.075, 0.003), 0.0)
                });
                for i in 0..4 {
                    let x = 0.37 + i as f32 * 0.09;
                    m.paint(Glowing, [0xffc24a, 0x54ffd4, 0x54ffd4, 0xff5a4a][i]);
                    m.turned(vec3(x, 0.92, 0.505), Quat::from_rotation_x(FRAC), |m| {
                        m.lathe(
                            &[(0.016, 0.0), (0.016, 0.01), (0.01, 0.017), (0.0, 0.019)],
                            12,
                        )
                    });
                    m.paint(Steel, 0x8a919b);
                    m.turned(vec3(x, 0.92, 0.505), Quat::from_rotation_x(FRAC), |m| {
                        m.lathe(&[(0.024, 0.0), (0.024, 0.01), (0.017, 0.012)], 14)
                    });
                    m.turned(vec3(x, 0.8, 0.505), Quat::from_rotation_x(FRAC), |m| {
                        m.lathe(
                            &[(0.02, 0.0), (0.02, 0.01), (0.012, 0.014), (0.0, 0.014)],
                            8,
                        )
                    });
                    m.turned(
                        vec3(x, 0.8, 0.515),
                        Quat::from_rotation_x(if i % 2 == 0 { 0.9 } else { 2.2 }),
                        |m| m.lathe(&[(0.005, 0.0), (0.008, 0.045), (0.0, 0.05)], 8),
                    );
                }
                m.turned(vec3(0.83, 0.82, 0.505), Quat::from_rotation_x(FRAC), |m| {
                    m.paint(Polymer, 0xe8b83c);
                    m.lathe(
                        &[(0.07, 0.0), (0.07, 0.012), (0.06, 0.018), (0.04, 0.018)],
                        24,
                    );
                    m.paint(Polymer, 0xd0402c);
                    m.lathe(
                        &[
                            (0.026, 0.01),
                            (0.026, 0.035),
                            (0.042, 0.04),
                            (0.042, 0.052),
                            (0.03, 0.06),
                            (0.0, 0.062),
                        ],
                        20,
                    );
                });
                m.paint(Polymer, 0xd8dce0);
                for i in 0..3 {
                    m.slab(
                        &q(
                            0.37,
                            0.64 + i as f32 * 0.032,
                            0.37 + [0.3, 0.44, 0.38][i],
                            0.652 + i as f32 * 0.032,
                            0.0,
                        ),
                        Vec3::Z * 0.505,
                        0.006,
                        0.0,
                    );
                }
                // Warning stripes along the foot, and bolts at the corners.
                m.paint(Polymer, l.accent);
                m.slab(&q(-1.03, 0.23, 1.03, 0.33, 0.01), Vec3::Z * 0.5, 0.008, 0.0);
                m.paint(Polymer, DARK);
                for i in 0..17 {
                    let x = -1.02 + i as f32 * 0.12;
                    m.slab(
                        &[
                            vec2(x, 0.23),
                            vec2(x + 0.05, 0.23),
                            vec2(x + 0.1, 0.33),
                            vec2(x + 0.05, 0.33),
                        ],
                        Vec3::Z * 0.5,
                        0.011,
                        0.0,
                    );
                }
                m.paint(Steel, 0x8a919b);
                for (x, y) in [
                    (-1.06, 0.38),
                    (-1.06, 1.34),
                    (0.18, 1.34),
                    (0.18, 0.38),
                    (1.06, 0.38),
                    (1.06, 1.34),
                ] {
                    stud(m, vec3(x, y, 0.5), 0.02);
                }
            });
        }
        // Sockets at one end with a cable, and ribs to cool it at the other.
        m.at(Vec3::ZERO, 90.0, |m| {
            for i in 0..3 {
                let c = vec3(-0.24 + i as f32 * 0.24, 0.72, 1.15);
                m.turned(c, Quat::from_rotation_x(FRAC), |m| {
                    m.paint(Polymer, [0x2f6fb0, 0xc8402c, 0x2f6fb0][i]);
                    m.lathe(
                        &[
                            (0.085, 0.0),
                            (0.085, 0.03),
                            (0.07, 0.045),
                            (0.07, 0.07),
                            (0.055, 0.075),
                            (0.05, 0.03),
                            (0.0, 0.03),
                        ],
                        20,
                    );
                });
            }
            m.paint(Polymer, 0x15181c);
            let line = [
                vec3(0.0, 0.72, 1.2),
                vec3(0.0, 0.68, 1.34),
                vec3(0.03, 0.3, 1.4),
                vec3(0.1, 0.03, 1.48),
                vec3(0.3, 0.025, 1.62),
                vec3(0.52, 0.025, 1.5),
            ];
            let wire: Vec<(Vec3, f32)> = (0..=30)
                .map(|i| (super::brush::through(&line, i as f32 / 30.0), 0.024))
                .collect();
            m.tube(&wire, 10);
        });
        m.at(Vec3::ZERO, 270.0, |m| {
            m.paint(Polymer, DARK);
            for i in 0..13 {
                m.block(
                    vec3(-0.36 + i as f32 * 0.06, 0.82, 1.16),
                    vec3(0.016, 0.8, 0.07),
                    0.005,
                );
            }
        });
    });
}

fn reel(m: &mut Maker) {
    let l = look(m);
    m.paint(Walnut, l.trim);
    m.note(
        super::solids::Form::Cylinder,
        Vec3::Y * 0.5,
        Quat::IDENTITY,
        vec3(1.48, 1.02, 1.48),
    );
    fine(m, |m| {
        for (y, up) in [(0.0, false), (0.92, true)] {
            // Single boards, cut to a circle, and two across that hold them.
            let n = 9;
            for i in 0..n {
                let (a, b) = (
                    -0.72 + i as f32 * 0.16 + 0.003,
                    -0.72 + (i + 1) as f32 * 0.16 - 0.003,
                );
                let at = |x: f32| (0.73f32 * 0.73 - x * x).max(0.0).sqrt();
                let mut p: Vec<Vec2> = (0..=5)
                    .map(|k| {
                        let x = a + (b - a) * k as f32 / 5.0;
                        vec2(x, -at(x))
                    })
                    .collect();
                p.extend((0..=5).rev().map(|k| {
                    let x = a + (b - a) * k as f32 / 5.0;
                    vec2(x, at(x))
                }));
                p.dedup_by(|a, b| a.distance(*b) < 1e-3);
                m.paint(Walnut, l.trim);
                m.vary(0.16);
                m.grain(Vec3::Z);
                let lift = m.r(-0.003, 0.003);
                m.turned(
                    Vec3::Y * (y + 0.04 + lift),
                    Quat::from_rotation_x(-FRAC),
                    |m| m.carved(&p, &[], Vec3::ZERO, 0.06, 0.006, 1),
                );
            }
            m.paint(Walnut, l.trim);
            m.vary(0.1);
            m.grain(Vec3::X);
            for z in [-0.36, 0.36] {
                on(
                    m,
                    0.0,
                    if up { y + 0.07 } else { y + 0.065 },
                    z,
                    vec3(1.16, 0.028, 0.15),
                    0.006,
                );
                m.paint(Steel, 0x8a919b);
                for k in 0..8 {
                    m.lathe_at(
                        vec3(
                            -0.5 + k as f32 / 7.0,
                            y + 0.095,
                            z + if k % 2 == 0 { 0.04 } else { -0.04 },
                        ),
                        &[(0.012, 0.0), (0.012, 0.004), (0.0, 0.007)],
                        8,
                    );
                }
                m.paint(Walnut, l.trim);
            }
            m.paint(Iron, METAL);
            m.lathe_at(
                Vec3::Y * y,
                &[(0.731, 0.015), (0.742, 0.02), (0.742, 0.06), (0.731, 0.065)],
                44,
            );
        }
        // The cable: turn upon turn, and its end that hangs out.
        m.paint(Polymer, l.accent);
        let rows: Vec<(f32, f32)> = (0..19)
            .flat_map(|i| {
                let y = 0.1 + i as f32 * 0.0431;
                let g = if i % 7 == 3 { 0.012 } else { 0.0 };
                [
                    (0.52, y),
                    (0.545 + g, y + 0.008),
                    (0.553 + g, y + 0.0215),
                    (0.545 + g, y + 0.035),
                ]
            })
            .collect();
        m.lathe(&rows, 36);
        let line = [
            vec3(0.1, 0.52, 0.55),
            vec3(0.34, 0.46, 0.53),
            vec3(0.62, 0.28, 0.5),
            vec3(0.78, 0.06, 0.52),
            vec3(0.92, 0.022, 0.62),
            vec3(1.0, 0.022, 0.8),
            vec3(0.88, 0.022, 0.94),
        ];
        let wire: Vec<(Vec3, f32)> = (0..=36)
            .map(|i| (super::brush::through(&line, i as f32 / 36.0), 0.021))
            .collect();
        m.tube(&wire, 10);
        m.paint(Polymer, DARK);
        m.turned(
            vec3(0.88, 0.024, 0.94),
            Quat::from_rotation_arc(Vec3::Y, vec3(-0.75, 0.0, 0.6).normalize()),
            |m| {
                m.lathe(
                    &[
                        (0.022, -0.02),
                        (0.034, 0.0),
                        (0.036, 0.1),
                        (0.03, 0.12),
                        (0.03, 0.17),
                        (0.0, 0.17),
                    ],
                    14,
                )
            },
        );
        // The hub with its bolts.
        m.paint(Iron, METAL);
        m.lathe_at(
            Vec3::Y * 0.985,
            &[
                (0.19, 0.0),
                (0.19, 0.03),
                (0.17, 0.045),
                (0.1, 0.045),
                (0.09, 0.01),
                (0.0, 0.01),
            ],
            28,
        );
        for i in 0..6 {
            m.paint(Steel, 0x8a919b);
            let c = polar(0.3, i as f32 * TAU / 6.0);
            m.lathe_at(
                c + Vec3::Y * 0.985,
                &[(0.05, 0.0), (0.05, 0.008), (0.03, 0.01)],
                16,
            );
            m.lathe_at(
                c + Vec3::Y * 0.993,
                &[
                    (0.03, 0.0),
                    (0.03, 0.022),
                    (0.014, 0.026),
                    (0.014, 0.04),
                    (0.0, 0.042),
                ],
                6,
            );
        }
        m.paint(Walnut, l.accent);
        m.turned(vec3(0.0, 0.9855, -0.5), Quat::from_rotation_x(-FRAC), |m| {
            letter(m, 2, Vec3::ZERO, 0.17, 0.003)
        });
    });
}

fn pipes(m: &mut Maker) {
    let l = look(m);
    let x = m.choose(&[-0.7, 0.8, 0.45, -0.45]);
    m.paint(Polymer, l.accent);
    m.note(
        super::solids::Form::Cylinder,
        vec3(0.0, 2.9, 0.2),
        Quat::from_rotation_z(FRAC),
        vec3(0.22, 4.0, 0.22),
    );
    m.note(
        super::solids::Form::Cylinder,
        vec3(x, 1.45, 0.2),
        Quat::IDENTITY,
        vec3(0.2, 2.9, 0.2),
    );
    m.paint(Polymer, l.second);
    m.note(
        super::solids::Form::Cylinder,
        vec3(0.0, 2.6, 0.2),
        Quat::from_rotation_z(FRAC),
        vec3(0.13, 4.0, 0.13),
    );
    fine(m, |m| {
        // A joint: two flanges with a seal between them and bolts around.
        let joint = |m: &mut Maker, r: f32, color: u32| {
            m.paint(Polymer, color);
            for (a, b) in [(-0.034, -0.004), (0.004, 0.034)] {
                m.lathe(
                    &[
                        (r, a),
                        (r * 1.4, a),
                        (r * 1.45, a + 0.005),
                        (r * 1.45, b - 0.005),
                        (r * 1.4, b),
                        (r, b),
                    ],
                    24,
                );
            }
            m.paint(Polymer, 0x15181c);
            m.lathe(&[(r * 1.3, -0.005), (r * 1.3, 0.005)], 20);
            m.paint(Steel, 0x8a919b);
            for i in 0..6 {
                let c = polar(r * 1.24, i as f32 * TAU / 6.0);
                m.lathe_at(
                    c - Vec3::Y * 0.052,
                    &[
                        (0.0, 0.0),
                        (0.013, 0.0),
                        (0.013, 0.018),
                        (0.008, 0.02),
                        (0.008, 0.084),
                        (0.013, 0.086),
                        (0.013, 0.1),
                        (0.0, 0.104),
                    ],
                    6,
                );
            }
        };
        let side = Quat::from_rotation_z(-FRAC);
        for (y, r, c) in [(2.9, 0.11, l.accent), (2.6, 0.065, l.second)] {
            m.paint(Polymer, c);
            m.turned(vec3(0.0, y, 0.2), side, |m| {
                m.lathe(&[(r, -2.0), (r, 2.0)], 24)
            });
            for x in [-1.4, 1.4] {
                m.turned(vec3(x, y, 0.2), side, |m| joint(m, r, c));
            }
            // Holders: a foot on the wall, an arm, and a band around the pipe.
            for x in [-1.75, 0.0, 1.75] {
                m.paint(Iron, METAL);
                m.block(vec3(x, y, 0.012), vec3(0.1, 0.24, 0.024), 0.006);
                m.block(vec3(x, y - r - 0.012, 0.11), vec3(0.05, 0.03, 0.2), 0.006);
                m.turned(vec3(x, y, 0.2), side, |m| {
                    m.lathe(
                        &[(r, -0.03), (r + 0.01, -0.028), (r + 0.01, 0.028), (r, 0.03)],
                        24,
                    )
                });
                m.paint(Steel, 0x8a919b);
                for s in [-0.09, 0.09] {
                    stud(m, vec3(x, y + s, 0.024), 0.014);
                }
            }
            // Arrows that show which way it flows.
            m.paint(Polymer, l.trim);
            for x in [-0.9, 0.9] {
                m.turned(vec3(x, y, 0.2), side, |m| {
                    m.lathe(
                        &[
                            (r, -0.13),
                            (r + 0.002, -0.128),
                            (r + 0.002, 0.128),
                            (r, 0.13),
                        ],
                        24,
                    )
                });
                m.paint(Polymer, DARK);
                m.slab(
                    &[
                        vec2(x - 0.07, y - 0.012),
                        vec2(x + 0.01, y - 0.012),
                        vec2(x + 0.01, y - 0.034),
                        vec2(x + 0.07, y),
                        vec2(x + 0.01, y + 0.034),
                        vec2(x + 0.01, y + 0.012),
                        vec2(x - 0.07, y + 0.012),
                    ],
                    Vec3::Z * (0.2 + r),
                    0.008,
                    0.0,
                );
                m.paint(Polymer, l.trim);
            }
        }
        // One goes down the wall through a valve, with a dial beside it.
        m.paint(Polymer, l.accent);
        m.turned(vec3(x, 2.9, 0.2), side, |m| {
            m.lathe(
                &[
                    (0.115, -0.17),
                    (0.135, -0.16),
                    (0.135, -0.13),
                    (0.118, -0.12),
                    (0.118, 0.12),
                    (0.135, 0.13),
                    (0.135, 0.16),
                    (0.115, 0.17),
                ],
                24,
            )
        });
        m.lathe_at(
            vec3(x, 0.0, 0.2),
            &[
                (0.1, 0.05),
                (0.1, 2.68),
                (0.122, 2.69),
                (0.122, 2.73),
                (0.112, 2.75),
                (0.112, 2.82),
            ],
            24,
        );
        m.paint(Iron, METAL);
        m.lathe_at(
            vec3(x, 0.0, 0.2),
            &[
                (0.19, 0.0),
                (0.19, 0.02),
                (0.16, 0.03),
                (0.125, 0.04),
                (0.115, 0.08),
                (0.1, 0.085),
            ],
            24,
        );
        for y in [1.05, 1.61, 2.25] {
            m.at(vec3(x, y, 0.2), 0.0, |m| joint(m, 0.1, l.accent));
        }
        for y in [0.55, 1.95] {
            m.paint(Iron, METAL);
            m.block(vec3(x, y, 0.012), vec3(0.32, 0.1, 0.024), 0.006);
            m.block(vec3(x, y, 0.06), vec3(0.06, 0.05, 0.1), 0.006);
            m.lathe_at(
                vec3(x, y, 0.2),
                &[(0.1, -0.03), (0.11, -0.028), (0.11, 0.028), (0.1, 0.03)],
                24,
            );
            m.paint(Steel, 0x8a919b);
            for s in [-0.12, 0.12] {
                stud(m, vec3(x + s, y, 0.024), 0.016);
            }
        }
        m.paint(Iron, 0x3a4048);
        m.lathe_at(
            vec3(x, 1.33, 0.2),
            &[
                (0.1, -0.24),
                (0.115, -0.2),
                (0.15, -0.14),
                (0.162, -0.06),
                (0.162, 0.06),
                (0.15, 0.14),
                (0.115, 0.2),
                (0.1, 0.24),
            ],
            24,
        );
        m.turned(vec3(x, 1.33, 0.2), Quat::from_rotation_x(FRAC), |m| {
            m.lathe(
                &[
                    (0.12, 0.08),
                    (0.12, 0.17),
                    (0.15, 0.175),
                    (0.15, 0.2),
                    (0.09, 0.21),
                    (0.055, 0.25),
                    (0.05, 0.3),
                    (0.035, 0.305),
                ],
                20,
            );
            m.paint(Steel, 0xa8b0b8);
            m.lathe(&[(0.02, 0.2), (0.02, 0.37), (0.0, 0.375)], 12);
            m.paint(Steel, 0x8a919b);
            for i in 0..6 {
                m.lathe_at(
                    polar(0.132, i as f32 * TAU / 6.0) + Vec3::Y * 0.2,
                    &[(0.013, 0.0), (0.013, 0.012), (0.0, 0.014)],
                    6,
                );
            }
            // The wheel, with spokes that lie a little deeper.
            m.paint(Polymer, l.second);
            m.lathe(
                &[
                    (0.04, 0.3),
                    (0.045, 0.31),
                    (0.045, 0.345),
                    (0.035, 0.355),
                    (0.02, 0.355),
                ],
                16,
            );
            let ring: Vec<(Vec3, f32)> = (0..=32)
                .map(|i| {
                    let a = i as f32 / 32.0 * TAU;
                    (
                        vec3(a.cos() * 0.19, 0.345, a.sin() * 0.19),
                        0.019 + 0.003 * (a * 8.0).cos(),
                    )
                })
                .collect();
            m.tube(&ring, 10);
            for i in 0..5 {
                let d = polar(1.0, i as f32 * TAU / 5.0);
                m.tube(
                    &[
                        (d * 0.03 + Vec3::Y * 0.325, 0.014),
                        (d * 0.1 + Vec3::Y * 0.322, 0.011),
                        (d * 0.185 + Vec3::Y * 0.345, 0.012),
                    ],
                    8,
                );
            }
        });
        m.paint(Steel, 0x8a919b);
        m.bar(vec3(x, 1.78, 0.28), vec3(x, 1.78, 0.36), 0.016, 10);
        m.turned(vec3(x, 1.78, 0.35), Quat::from_rotation_x(FRAC), |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.068, 0.0),
                    (0.072, 0.006),
                    (0.072, 0.034),
                    (0.064, 0.038),
                    (0.06, 0.03),
                ],
                24,
            );
            m.paint(Polymer, 0xe8ecef);
            m.lathe(&[(0.061, 0.028), (0.0, 0.028)], 24);
        });
        for i in 0..7 {
            m.paint(Polymer, if i > 4 { 0xd0402c } else { DARK });
            m.turned(
                vec3(x, 1.78, 0.378),
                Quat::from_rotation_z(2.0 - i as f32 * 0.67),
                |m| m.block(vec3(0.0, 0.048, 0.0), vec3(0.005, 0.014, 0.003), 0.0),
            );
        }
        m.paint(Polymer, 0xd0402c);
        m.turned(vec3(x, 1.78, 0.381), Quat::from_rotation_z(0.6), |m| {
            m.block(vec3(0.0, 0.018, 0.0), vec3(0.006, 0.055, 0.003), 0.0)
        });
    });
}

fn cooler(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.trim);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 0.36, 0.24),
        Quat::IDENTITY,
        vec3(1.0, 0.72, 0.42),
    );
    fine(m, |m| {
        let q = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
            rounded(&[(x0, y0, r), (x1, y0, r), (x1, y1, r), (x0, y1, r)])
        };
        let disc = |c: Vec2, r: f32| -> Vec<Vec2> {
            (0..32)
                .map(|i| {
                    let a = i as f32 / 32.0 * TAU;
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect()
        };
        let c = vec2(-0.17, 0.36);
        // The body, and in front of it a plate with a real opening for the fan.
        m.carved(
            &q(-0.5, 0.0, 0.5, 0.7, 0.03),
            &[],
            Vec3::Z * 0.2,
            0.32,
            0.012,
            2,
        );
        m.carved(
            &q(-0.5, 0.0, 0.5, 0.7, 0.03),
            &[disc(c, 0.285), q(0.18, 0.08, 0.44, 0.44, 0.02)],
            Vec3::Z * 0.4,
            0.08,
            0.012,
            2,
        );
        m.paint(Polymer, l.accent);
        m.turned(vec3(0.0, 0.715, 0.24), Quat::from_rotation_x(-FRAC), |m| {
            m.carved(
                &q(-0.52, -0.22, 0.52, 0.22, 0.04),
                &[],
                Vec3::ZERO,
                0.04,
                0.014,
                2,
            )
        });
        // The fan: five wings that twist, a hub, and a guard of rings over them.
        m.paint(Polymer, 0x15181c);
        m.slab(&disc(c, 0.287), Vec3::Z * 0.362, 0.002, 0.0);
        m.turned(vec3(c.x, c.y, 0.385), Quat::from_rotation_x(FRAC), |m| {
            m.paint(Polymer, 0x59636d);
            for i in 0..5 {
                let a = i as f32 * TAU / 5.0;
                m.turned(Vec3::ZERO, Quat::from_rotation_y(a), |m| {
                    m.turned(vec3(0.155, 0.0, 0.0), Quat::from_rotation_x(0.45), |m| {
                        m.turned(Vec3::ZERO, Quat::from_rotation_x(-FRAC), |m| {
                            m.slab(
                                &rounded(&[
                                    (-0.11, -0.035, 0.01),
                                    (0.1, -0.09, 0.05),
                                    (0.11, 0.08, 0.05),
                                    (-0.11, 0.035, 0.01),
                                ]),
                                Vec3::ZERO,
                                0.006,
                                0.0,
                            )
                        })
                    })
                });
            }
            m.paint(Polymer, DARK);
            m.lathe(
                &[(0.06, -0.01), (0.06, 0.02), (0.045, 0.034), (0.0, 0.036)],
                20,
            );
        });
        m.paint(Steel, 0x8a919b);
        for i in 0..6 {
            let r = 0.06 + i as f32 * 0.046;
            let ring: Vec<(Vec3, f32)> = (0..=28)
                .map(|k| {
                    let a = k as f32 / 28.0 * TAU;
                    (
                        vec3(
                            c.x + a.cos() * r,
                            c.y + a.sin() * r,
                            0.448 + 0.02 * (1.0 - (r / 0.29).powi(2)),
                        ),
                        0.0045,
                    )
                })
                .collect();
            m.tube(&ring, 5);
        }
        for i in 0..4 {
            let a = (i as f32 + 0.5) * TAU / 4.0;
            let d = vec3(a.cos(), a.sin(), 0.0);
            let o = vec3(c.x, c.y, 0.0);
            m.tube(
                &[
                    (o + d * 0.05 + Vec3::Z * 0.462, 0.006),
                    (o + d * 0.2 + Vec3::Z * 0.453, 0.006),
                    (o + d * 0.3 + Vec3::Z * 0.442, 0.006),
                ],
                6,
            );
            stud(m, o + d * 0.305 + Vec3::Z * 0.44, 0.012);
        }
        // Slats at the side, a label, and the feet on their arms.
        m.paint(Polymer, DARK);
        m.slab(&q(0.18, 0.08, 0.44, 0.44, 0.0), Vec3::Z * 0.362, 0.002, 0.0);
        m.paint(Polymer, l.trim);
        for i in 0..8 {
            m.turned(
                vec3(0.31, 0.11 + i as f32 * 0.043, 0.405),
                Quat::from_rotation_x(0.6),
                |m| m.block(Vec3::ZERO, vec3(0.262, 0.042, 0.007), 0.0),
            );
        }
        m.paint(Polymer, l.second);
        m.carved(
            &q(0.2, 0.52, 0.42, 0.62, 0.015),
            &[],
            Vec3::Z * 0.442,
            0.012,
            0.003,
            1,
        );
        m.paint(Polymer, 0xe8ecef);
        for i in 0..3 {
            m.slab(
                &q(
                    0.22,
                    0.542 + i as f32 * 0.022,
                    0.22 + [0.1, 0.17, 0.14][i],
                    0.551 + i as f32 * 0.022,
                    0.0,
                ),
                Vec3::Z * 0.449,
                0.002,
                0.0,
            );
        }
        m.paint(Iron, METAL);
        for s in [-0.36, 0.36] {
            m.block(vec3(s, -0.02, 0.22), vec3(0.05, 0.035, 0.44), 0.006);
            m.block(vec3(s, -0.13, 0.015), vec3(0.05, 0.24, 0.03), 0.006);
            m.bar(vec3(s, -0.22, 0.03), vec3(s, -0.03, 0.34), 0.012, 8);
        }
        // Two hoses go into the wall.
        for (y, r, c) in [(0.2, 0.022, DARK), (0.29, 0.016, 0xb0764a)] {
            m.paint(Polymer, c);
            m.tube(
                &[
                    (vec3(0.48, y, 0.22), r),
                    (vec3(0.56, y, 0.22), r),
                    (vec3(0.6, y, 0.18), r),
                    (vec3(0.6, y, 0.0), r),
                ],
                10,
            );
            m.paint(Steel, 0xc0a060);
            m.turned(vec3(0.5, y, 0.22), Quat::from_rotation_z(-FRAC), |m| {
                m.lathe(
                    &[
                        (r * 1.7, 0.0),
                        (r * 1.7, 0.02),
                        (r * 1.3, 0.025),
                        (r * 1.3, 0.035),
                        (r, 0.036),
                    ],
                    6,
                )
            });
        }
    });
}

fn lamp(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.accent);
    m.note(
        super::solids::Form::Cylinder,
        vec3(0.0, -0.04, 0.4),
        Quat::IDENTITY,
        vec3(0.44, 0.12, 0.44),
    );
    m.paint(Polymer, DARK);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 0.08, 0.2),
        Quat::IDENTITY,
        vec3(0.06, 0.2, 0.4),
    );
    fine(m, |m| {
        m.paint(Polymer, DARK);
        m.carved(
            &rounded(&[
                (-0.08, -0.19, 0.06),
                (0.08, -0.19, 0.06),
                (0.08, 0.19, 0.06),
                (-0.08, 0.19, 0.06),
            ]),
            &[],
            Vec3::Z * 0.014,
            0.028,
            0.008,
            2,
        );
        m.carved(
            &rounded(&[
                (-0.05, -0.13, 0.04),
                (0.05, -0.13, 0.04),
                (0.05, 0.13, 0.04),
                (-0.05, 0.13, 0.04),
            ]),
            &[],
            Vec3::Z * 0.034,
            0.02,
            0.008,
            2,
        );
        for y in [-0.155, 0.155] {
            stud(m, vec3(0.0, y, 0.028), 0.013);
        }
        // A swan's neck, a scroll under it, and the shade with its ring.
        let neck = [
            vec3(0.0, 0.02, 0.04),
            vec3(0.0, 0.1, 0.1),
            vec3(0.0, 0.2, 0.2),
            vec3(0.0, 0.21, 0.31),
            vec3(0.0, 0.15, 0.39),
            vec3(0.0, 0.06, 0.4),
        ];
        let line: Vec<(Vec3, f32)> = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.0;
                (super::brush::through(&neck, t), 0.019 - 0.005 * t)
            })
            .collect();
        m.tube(&line, 12);
        let curl: Vec<(Vec3, f32)> = (0..=26)
            .map(|i| {
                let t = i as f32 / 26.0;
                let a = -1.9 + t * 7.0;
                let r = 0.075 * (1.0 - t * 0.75);
                (
                    vec3(0.0, 0.01 + a.sin() * r, 0.13 - a.cos() * r * 0.9),
                    0.009,
                )
            })
            .collect();
        m.tube(&curl, 8);
        m.lathe_at(
            vec3(0.0, -0.1, 0.4),
            &[
                (0.05, 0.1),
                (0.058, 0.11),
                (0.058, 0.135),
                (0.04, 0.15),
                (0.03, 0.17),
                (0.016, 0.18),
            ],
            20,
        );
        m.paint(Polymer, l.accent);
        m.lathe_at(
            vec3(0.0, -0.1, 0.4),
            &[
                (0.06, 0.1),
                (0.205, 0.006),
                (0.212, -0.006),
                (0.222, -0.008),
                (0.226, 0.0),
                (0.222, 0.01),
                (0.15, 0.075),
                (0.1, 0.1),
                (0.07, 0.125),
                (0.05, 0.128),
            ],
            32,
        );
        m.paint(Polymer, 0xf2ead8);
        m.lathe_at(
            vec3(0.0, -0.1, 0.4),
            &[(0.0, 0.1), (0.062, 0.096), (0.204, 0.003)],
            32,
        );
        m.paint(Glowing, 0xffe2b0);
        m.lathe_at(
            vec3(0.0, -0.17, 0.4),
            &[
                (0.0, 0.0),
                (0.03, 0.006),
                (0.052, 0.03),
                (0.055, 0.06),
                (0.04, 0.1),
                (0.028, 0.13),
                (0.028, 0.16),
            ],
            20,
        );
        // A cage of wire around the bulb.
        m.paint(Steel, 0x8a919b);
        for i in 0..4 {
            let d = polar(1.0, (i as f32 + 0.5) * TAU / 4.0);
            let at = |r: f32, y: f32| (vec3(0.0, y - 0.1, 0.4) + d * r, 0.0045);
            m.tube(
                &[
                    at(0.1, 0.06),
                    at(0.095, -0.03),
                    at(0.06, -0.085),
                    at(0.0, -0.1),
                ],
                6,
            );
        }
        let ring: Vec<(Vec3, f32)> = (0..=24)
            .map(|k| {
                let a = k as f32 / 24.0 * TAU;
                (vec3(a.cos() * 0.095, -0.13, 0.4 + a.sin() * 0.095), 0.0045)
            })
            .collect();
        m.tube(&ring, 6);
    });
    m.lamp(vec3(0.0, -0.3, 0.5), 0xffd9a0, 5.0, 8.0);
}

/// Strokes of the letters A to D in a field one unit high and 0.7 wide, from its middle.
fn letter(m: &mut Maker, which: u32, at: Vec3, size: f32, deep: f32) {
    let bar = |a: (f32, f32), b: (f32, f32)| {
        super::slab::band(&[Vec2::from(a) * size, Vec2::from(b) * size], 0.16 * size)
    };
    let bow = |m: &mut Maker, c: (f32, f32), r: (f32, f32), from: f32, to: f32| {
        let n = 12;
        let line: Vec<Vec2> = (0..=n)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / n as f32).to_radians();
                vec2(c.0 + a.cos() * r.0, c.1 + a.sin() * r.1) * size
            })
            .collect();
        m.slab(&super::slab::band(&line, 0.16 * size), at, deep, 0.0);
    };
    match which % 4 {
        0 => {
            // Its legs meet under a flat top.
            m.slab(
                &[
                    vec2(-0.4, -0.5),
                    vec2(-0.22, -0.5),
                    vec2(0.0, 0.2),
                    vec2(0.22, -0.5),
                    vec2(0.4, -0.5),
                    vec2(0.1, 0.5),
                    vec2(-0.1, 0.5),
                ]
                .map(|p| p * size),
                at,
                deep,
                0.0,
            );
            m.slab(
                &bar((-0.2, -0.2), (0.2, -0.2)),
                at + Vec3::Z * 0.001,
                deep,
                0.0,
            );
        }
        1 => {
            m.slab(&bar((-0.25, -0.5), (-0.25, 0.5)), at, deep, 0.0);
            bow(m, (0.0, 0.22), (0.22, 0.2), -90.0, 90.0);
            bow(m, (0.02, -0.2), (0.25, 0.22), -90.0, 90.0);
            for y in [0.42, 0.02, -0.42] {
                m.slab(&bar((-0.2, y), (0.03, y)), at + Vec3::Z * 0.001, deep, 0.0);
            }
        }
        2 => bow(m, (0.06, 0.0), (0.32, 0.42), 50.0, 310.0),
        _ => {
            m.slab(&bar((-0.25, -0.5), (-0.25, 0.5)), at, deep, 0.0);
            bow(m, (-0.05, 0.0), (0.36, 0.42), -90.0, 90.0);
            for y in [0.42, -0.42] {
                m.slab(&bar((-0.2, y), (-0.03, y)), at + Vec3::Z * 0.001, deep, 0.0);
            }
        }
    }
}

fn site(m: &mut Maker) {
    let l = look(m);
    tiles(m, &l, 0.0);
    let which = m.variant - 1;
    m.turned(Vec3::Y * 0.002, Quat::from_rotation_x(-FRAC), |m| {
        m.paint(Plaster, l.accent);
        for yaw in 0..4 {
            m.turned(Vec3::ZERO, Quat::from_rotation_z(yaw as f32 * FRAC), |m| {
                m.slab(
                    &[
                        vec2(-1.8, 1.62),
                        vec2(-0.5, 1.62),
                        vec2(-0.35, 1.8),
                        vec2(-1.8, 1.8),
                    ],
                    Vec3::ZERO,
                    0.012,
                    0.0,
                );
                m.slab(
                    &[
                        vec2(0.5, 1.62),
                        vec2(1.62, 1.62),
                        vec2(1.62, 1.8),
                        vec2(0.35, 1.8),
                    ],
                    Vec3::ZERO,
                    0.012,
                    0.0,
                );
            });
        }
        m.paint(Plaster, l.trim);
        letter(m, which, Vec3::ZERO, 2.2, 0.014);
    });
}

fn sign(m: &mut Maker) {
    let l = look(m);
    let which = m.variant - 1;
    m.paint(Polymer, l.accent);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 0.0, 0.08),
        Quat::IDENTITY,
        vec3(1.85, 0.68, 0.14),
    );
    fine(m, |m| {
        m.paint(Iron, METAL);
        for x in [-0.55, 0.45] {
            m.block(vec3(x, 0.0, 0.01), vec3(0.14, 0.5, 0.02), 0.006);
            m.block(vec3(x, 0.0, 0.035), vec3(0.05, 0.42, 0.05), 0.006);
        }
        // A box with a raised rim, and a lighter board set into it.
        let arrow = |g: f32| {
            rounded(&[
                (-0.9 + g, -0.34 + g, 0.06),
                (0.62 - g * 0.45, -0.34 + g, 0.06),
                (0.95 - g * 1.35, 0.0, 0.04),
                (0.62 - g * 0.45, 0.34 - g, 0.06),
                (-0.9 + g, 0.34 - g, 0.06),
            ])
        };
        m.paint(Polymer, l.accent);
        m.carved(
            &arrow(0.0),
            &[arrow(0.035)],
            Vec3::Z * 0.095,
            0.09,
            0.012,
            3,
        );
        m.slab(&arrow(0.01), Vec3::Z * 0.085, 0.05, 0.0);
        m.paint(Polymer, l.trim);
        m.carved(
            &arrow(0.075),
            &[arrow(0.088)],
            Vec3::Z * 0.112,
            0.008,
            0.0,
            1,
        );
        m.carved(
            &rounded(&[
                (-0.79, -0.235, 0.05),
                (-0.23, -0.235, 0.05),
                (-0.23, 0.235, 0.05),
                (-0.79, 0.235, 0.05),
            ]),
            &[],
            Vec3::Z * 0.116,
            0.02,
            0.007,
            2,
        );
        m.paint(Polymer, l.accent);
        letter(m, which, vec3(-0.51, 0.0, 0.13), 0.34, 0.016);
        m.paint(Polymer, l.trim);
        for i in 0..3 {
            let x = -0.05 + i as f32 * 0.2;
            m.slab(
                &[
                    vec2(x - 0.06, -0.15),
                    vec2(x + 0.03, -0.15),
                    vec2(x + 0.15, 0.0),
                    vec2(x + 0.03, 0.15),
                    vec2(x - 0.06, 0.15),
                    vec2(x + 0.06, 0.0),
                ],
                Vec3::Z * 0.118,
                0.016,
                0.0,
            );
        }
        m.paint(Steel, 0x8a919b);
        for (x, y) in [(-0.84, -0.28), (-0.84, 0.28), (0.57, 0.28), (0.57, -0.28)] {
            stud(m, vec3(x, y, 0.11), 0.014);
        }
        // A lamp on an arm lights it from above.
        m.paint(Iron, METAL);
        for x in [-0.5, 0.35] {
            m.tube(
                &[
                    (vec3(x, 0.3, 0.05), 0.011),
                    (vec3(x, 0.42, 0.07), 0.011),
                    (vec3(x, 0.45, 0.17), 0.011),
                    (vec3(x, 0.44, 0.24), 0.011),
                ],
                8,
            );
        }
        m.block(vec3(-0.075, 0.445, 0.25), vec3(1.2, 0.05, 0.07), 0.018);
        m.paint(Glowing, 0xfff0d0);
        m.block(vec3(-0.075, 0.417, 0.25), vec3(1.12, 0.012, 0.04), 0.0);
    });
}

fn target(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.trim);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 1.0, 0.0),
        Quat::IDENTITY,
        vec3(0.52, 1.02, 0.06),
    );
    m.paint(Polymer, l.accent);
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 1.64, 0.0),
        Quat::IDENTITY,
        vec3(0.22, 0.28, 0.07),
    );
    m.paint(Polymer, METAL);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.02,
        Quat::IDENTITY,
        vec3(0.72, 0.04, 0.52),
    );
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 0.27, -0.04),
        Quat::IDENTITY,
        vec3(0.3, 0.48, 0.04),
    );
    fine(m, |m| {
        stand(m, &l, 0.36, 0.26);
        m.paint(Iron, METAL);
        for x in [-0.14, 0.14] {
            m.block(vec3(x, 0.49, -0.045), vec3(0.045, 0.86, 0.03), 0.006);
            m.block(vec3(x, 0.49, -0.06), vec3(0.015, 0.86, 0.03), 0.004);
            m.bar(vec3(x, 0.45, -0.05), vec3(x, 0.07, -0.2), 0.012, 8);
        }
        m.block(vec3(0.0, 0.46, -0.05), vec3(0.36, 0.04, 0.03), 0.006);
        // A flat figure with shoulders and a head, without a face: a board, a lighter one on it, and grooves that count.
        let trunk = |g: f32| {
            rounded(&[
                (-0.2 + g, 0.5 + g, 0.05),
                (0.2 - g, 0.5 + g, 0.05),
                (0.24 - g, 0.95, 0.1),
                (0.3 - g, 1.38, 0.12),
                (0.2 - g * 0.5, 1.5 - g, 0.1),
                (0.07, 1.53 - g, 0.03),
                (-0.07, 1.53 - g, 0.03),
                (-0.2 + g * 0.5, 1.5 - g, 0.1),
                (-0.3 + g, 1.38, 0.12),
                (-0.24 + g, 0.95, 0.1),
            ])
        };
        let head = |g: f32| {
            rounded(&[
                (-0.085 + g, 1.5 + g, 0.04),
                (0.085 - g, 1.5 + g, 0.04),
                (0.12 - g, 1.62, 0.08),
                (0.105 - g, 1.78 - g, 0.1),
                (-0.105 + g, 1.78 - g, 0.1),
                (-0.12 + g, 1.62, 0.08),
            ])
        };
        m.paint(Polymer, l.second);
        m.carved(&trunk(0.0), &[], Vec3::ZERO, 0.05, 0.01, 2);
        m.carved(&head(0.0), &[], Vec3::ZERO, 0.06, 0.012, 3);
        m.paint(Polymer, l.trim);
        m.carved(&trunk(0.022), &[], Vec3::Z * 0.026, 0.02, 0.006, 2);
        m.paint(Polymer, l.accent);
        m.carved(&head(0.018), &[], Vec3::Z * 0.032, 0.02, 0.006, 2);
        m.paint(Polymer, l.trim);
        let gem = |r: f32| {
            rounded(&[
                (0.0, 1.2 - r * 1.35, 0.03),
                (r, 1.2, 0.04),
                (0.0, 1.2 + r * 1.35, 0.03),
                (-r, 1.2, 0.04),
            ])
        };
        for (i, r) in [0.16f32, 0.115, 0.07, 0.03].into_iter().enumerate() {
            m.paint(Polymer, if i % 2 == 0 { l.second } else { l.trim });
            m.carved(
                &gem(r),
                &[],
                Vec3::Z * (0.036 + i as f32 * 0.003),
                0.008,
                0.002,
                1,
            );
        }
        m.paint(Polymer, l.second);
        m.carved(
            &trunk(0.05),
            &[trunk(0.057)],
            Vec3::Z * 0.0365,
            0.002,
            0.0,
            1,
        );
        for i in 0..3 {
            let (y, w) = (0.62 + i as f32 * 0.06, 0.12 + i as f32 * 0.012);
            m.slab(
                &[
                    vec2(-w, y),
                    vec2(w, y),
                    vec2(w, y + 0.022),
                    vec2(-w, y + 0.022),
                ],
                Vec3::Z * 0.0365,
                0.003,
                0.0,
            );
        }
        m.paint(Steel, 0x8a919b);
        for (x, y) in [(-0.14, 0.56), (0.14, 0.56), (-0.14, 0.88), (0.14, 0.88)] {
            stud(m, vec3(x, y, 0.035), 0.012);
        }
        for side in [-1.0, 1.0] {
            m.paint(Polymer, l.trim);
            m.slab(
                &band(&[vec2(side * 0.05, 1.66), vec2(0.0, 1.62)], 0.014),
                Vec3::Z * 0.043,
                0.002,
                0.0,
            );
        }
    });
}
/// The foot of a target: a plate with ribs on rubber, and a hinge that it folds down on.
fn stand(m: &mut Maker, l: &Look, x: f32, z: f32) {
    m.paint(Polymer, 0x15181c);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.lathe_at(
            vec3(sx * (x - 0.05), 0.0, sz * (z - 0.05)),
            &[(0.04, 0.0), (0.04, 0.014), (0.0, 0.016)],
            12,
        );
    }
    m.paint(Iron, METAL);
    let plan = |g: f32| {
        rounded(&[
            (-x + g, -z + g, 0.06),
            (x - g, -z + g, 0.06),
            (x - g, z - g, 0.06),
            (-x + g, z - g, 0.06),
        ])
    };
    m.turned(Vec3::Y * 0.027, Quat::from_rotation_x(-FRAC), |m| {
        m.carved(&plan(0.0), &[], Vec3::ZERO, 0.026, 0.008, 2)
    });
    m.paint(Polymer, l.accent);
    m.turned(Vec3::Y * 0.041, Quat::from_rotation_x(-FRAC), |m| {
        m.carved(&plan(0.025), &[plan(0.045)], Vec3::ZERO, 0.006, 0.002, 1)
    });
    m.paint(Steel, 0x8a919b);
    m.bar(vec3(-0.2, 0.065, -0.05), vec3(0.2, 0.065, -0.05), 0.014, 12);
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            m.lathe_at(
                vec3(sx * (x - 0.065), 0.04, sz * (z - 0.065)),
                &[(0.016, 0.0), (0.016, 0.01), (0.0, 0.012)],
                6,
            );
        }
        m.block(vec3(sx * 0.19, 0.06, -0.05), vec3(0.03, 0.05, 0.06), 0.008);
    }
}

fn target_round(m: &mut Maker) {
    let l = look(m);
    m.paint(Polymer, l.accent);
    m.note(
        super::solids::Form::Cylinder,
        vec3(0.0, 1.35, 0.0),
        Quat::from_rotation_x(FRAC),
        vec3(0.7, 0.08, 0.7),
    );
    m.paint(Polymer, METAL);
    m.note(
        super::solids::Form::Box,
        Vec3::Y * 0.02,
        Quat::IDENTITY,
        vec3(0.6, 0.04, 0.5),
    );
    m.note(
        super::solids::Form::Cylinder,
        vec3(0.0, 0.52, -0.05),
        Quat::IDENTITY,
        vec3(0.06, 1.0, 0.06),
    );
    fine(m, |m| {
        stand(m, &l, 0.3, 0.25);
        m.paint(Iron, METAL);
        m.lathe_at(
            vec3(0.0, 0.04, -0.05),
            &[
                (0.06, 0.0),
                (0.055, 0.03),
                (0.034, 0.05),
                (0.03, 0.5),
                (0.04, 0.505),
                (0.04, 0.55),
                (0.025, 0.56),
                (0.025, 1.05),
            ],
            16,
        );
        m.block(vec3(0.0, 1.3, -0.05), vec3(0.06, 0.5, 0.025), 0.006);
        m.paint(Steel, 0x8a919b);
        m.bar(vec3(0.03, 0.565, -0.05), vec3(0.09, 0.565, -0.05), 0.008, 8);
        m.lump(
            vec3(0.1, 0.565, -0.05),
            vec3(0.018, 0.018, 0.018),
            1,
            0.0,
            false,
        );
        m.turned(vec3(0.0, 1.35, 0.0), Quat::from_rotation_x(FRAC), |m| {
            // A thick plate with a rim, and rings that step up to the middle.
            m.paint(Polymer, l.second);
            m.lathe(
                &[
                    (0.0, -0.035),
                    (0.335, -0.035),
                    (0.35, -0.025),
                    (0.352, 0.02),
                    (0.346, 0.034),
                    (0.33, 0.036),
                    (0.322, 0.022),
                ],
                44,
            );
            for (r, y, c) in [
                (0.324, 0.024, l.trim),
                (0.262, 0.029, l.accent),
                (0.2, 0.034, l.trim),
                (0.138, 0.039, l.accent),
                (0.076, 0.044, l.trim),
                (0.032, 0.05, l.second),
            ] {
                m.paint(Polymer, c);
                m.lathe(
                    &[(r, y - 0.009), (r, y - 0.002), (r - 0.003, y), (0.0, y)],
                    44,
                );
            }
            m.paint(Steel, 0x8a919b);
            for i in 0..8 {
                m.lathe_at(
                    polar(0.337, (i as f32 + 0.5) * TAU / 8.0) + Vec3::Y * 0.034,
                    &[(0.007, 0.0), (0.007, 0.004), (0.0, 0.006)],
                    8,
                );
            }
            m.paint(Polymer, DARK);
            for i in 0..12 {
                m.turned(
                    Vec3::ZERO,
                    Quat::from_rotation_y(i as f32 * TAU / 12.0),
                    |m| m.block(vec3(0.3, 0.0245, 0.0), vec3(0.03, 0.002, 0.004), 0.0),
                );
            }
        });
    });
}

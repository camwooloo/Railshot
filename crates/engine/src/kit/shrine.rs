//! A shrine in the hills: gate, lanterns, hall, steps and cherry trees in blossom.

use super::plants::{Spray, bark, cloud, sprays};
use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "torii",
        theme: "shrine",
        about: "Tall shrine gate, 5.6 m wide and 5.2 m high, with a rope and paper streamers. Variant 1 is red, 2 weathered wood, 3 stone",
        make: torii,
    },
    Block {
        name: "stone-lantern",
        theme: "shrine",
        about: "Carved stone lantern, 1.9 m, with moss and a warm light",
        make: lantern,
    },
    Block {
        name: "cherry-tree",
        theme: "shrine",
        about: "Large old cherry tree in full blossom, 8 m, with petals on the ground. Variants differ in shape and in tone, from white to deep pink",
        make: cherry,
    },
    Block {
        name: "shrine-hall",
        theme: "shrine",
        about: "Wooden shrine hall with a sweeping tiled roof, a porch all around, paper doors, rope and lamps. 11 m wide, 9 m deep, 7.5 m high. Its front looks towards +Z",
        make: hall,
    },
    Block {
        name: "stone-stairs",
        theme: "shrine",
        about: "Wide old stone stairs with side walls and moss, 4 m wide, 2 m high and 4.4 m deep. They go up towards -Z",
        make: stairs,
    },
    Block {
        name: "terrace-wall",
        theme: "shrine",
        about: "Mossy wall of fitted stones for terraces, 4 m long and 2 m high. Put them end to end",
        make: terrace,
    },
    Block {
        name: "stepping-stones",
        theme: "shrine",
        about: "Four metres of path with uneven, worn slabs, moss and fallen petals. Runs along Z",
        make: path,
    },
    Block {
        name: "lantern-string",
        theme: "shrine",
        about: "Two posts with a rope of glowing paper lanterns between them, 6 m wide",
        make: string,
    },
    Block {
        name: "wooden-railing",
        theme: "shrine",
        about: "Red wooden railing with dark caps, 2 m long. Put them end to end",
        make: railing,
    },
];

const MOSS: [u32; 3] = [0x5c7a3a, 0x6f8f45, 0x4b6832];
const PINKS: [&[u32]; 4] = [
    &[0xbd7d94, 0xdd9db3, 0xf1bccb, 0xfad6df, 0xffeef2],
    &[0xc496a6, 0xe4bbc8, 0xf5d7de, 0xfceaee, 0xffffff],
    &[0xa85d78, 0xcb7a95, 0xe29ab0, 0xf1b8c8, 0xfbd8e1],
    &[0xb0708a, 0xd798ae, 0xefbccb, 0xfad8e0, 0xfff2f4],
];

/// Petals lying around, thicker near the middle.
fn fallen(m: &mut Maker, reach: f32, count: usize, y: f32) {
    for _ in 0..count {
        let (a, r) = (m.r(0.0, TAU), reach * m.r(0.05, 1.0).powf(0.7));
        let c = m.pick(&[0xf3b3c8, 0xfbd0dc, 0xffe6ee]);
        m.leaf_paint(c);
        let (p, turn, s) = (
            vec3(a.cos() * r, y + m.r(0.0, 0.006), a.sin() * r),
            m.r(0.0, TAU),
            m.r(0.022, 0.040),
        );
        let (u, v) = (
            vec3(turn.cos(), 0.12, turn.sin()) * s,
            vec3(-turn.sin(), 0.1, turn.cos()) * s * 0.7,
        );
        m.quad([p - u, p + v, p + u, p - v], [Vec3::Y; 4]);
    }
}
/// Little cushions of moss.
fn moss(m: &mut Maker, at: Vec3, size: f32) {
    let c = m.pick(&MOSS);
    m.leaf_paint(c);
    m.vary(0.1);
    m.lump(at, vec3(size, size * 0.28, size * 0.8), 1, 0.25, false);
}
/// A twisted rope that hangs between two points, with folded paper streamers.
fn rope(m: &mut Maker, a: Vec3, b: Vec3, thick: f32, sag: f32, papers: usize) {
    let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    for k in 0..3 {
        m.paint(Plaster, 0xd9c48c);
        m.vary(0.06);
        let path: Vec<(Vec3, f32)> = (0..=28)
            .map(|i| {
                let t = i as f32 / 28.0;
                let turn = t * 26.0 + k as f32 / 3.0 * TAU;
                let fat = thick * (0.75 + 0.5 * (t * PI).sin());
                (
                    at(t) + vec3(0.0, turn.sin(), turn.cos()) * fat * 0.5,
                    fat * 0.62,
                )
            })
            .collect();
        m.tube(&path, 6);
    }
    for i in 0..papers {
        let p = at((i as f32 + 1.0) / (papers as f32 + 1.0)) + vec3(0.0, -thick, thick * 0.6);
        m.leaf_paint(0xfaf7f0);
        let (w, h) = (0.085, 0.13);
        for k in 0..4 {
            let q = p + vec3(
                if k % 2 == 0 { -0.022 } else { 0.022 },
                -h * k as f32 * 0.86,
                0.012 * k as f32,
            );
            let c = [
                vec3(-w, -h, 0.012),
                vec3(w * 0.8, -h * 0.85, 0.0),
                vec3(w, 0.0, 0.0),
                vec3(-w * 0.8, -0.02, 0.0),
            ]
            .map(|v| q + vec3(v.x * 0.5, v.y, v.z));
            m.quad(c, [Vec3::Z; 4]);
            m.quad([c[3], c[2], c[1], c[0]], [Vec3::NEG_Z; 4]);
        }
    }
}

fn torii(m: &mut Maker) {
    let (red, dark, wood) = [
        (0xc8372a, 0x26201f, Walnut),
        (0x8a6a4c, 0x4a392c, Walnut),
        (0x9a978e, 0x7d7a72, Stone),
    ][(m.variant as usize - 1) % 3];
    let (half, high) = (2.05, 4.4);
    for s in [-1.0, 1.0f32] {
        // The posts lean in a little.
        let lean = |y: f32| vec3(s * (half + 0.10 - 0.10 * y / high), y, 0.0);
        m.paint(wood, red);
        m.grain(Vec3::Y);
        m.tube(
            &[
                (lean(0.0), 0.225),
                (lean(1.5), 0.215),
                (lean(3.0), 0.205),
                (lean(high), 0.195),
            ],
            20,
        );
        m.paint(if wood == Stone { Stone } else { Plain }, dark);
        m.tube(
            &[(lean(0.0), 0.255), (lean(0.62), 0.25), (lean(0.66), 0.215)],
            20,
        );
        m.lathe_at(
            lean(high - 0.1),
            &[(0.195, 0.0), (0.27, 0.03), (0.28, 0.10), (0.20, 0.13)],
            20,
        );
        m.paint(Stone, 0x8f8c84);
        m.lathe_at(
            lean(0.0),
            &[
                (0.0, -0.3),
                (0.44, -0.3),
                (0.46, 0.0),
                (0.42, 0.13),
                (0.33, 0.19),
                (0.0, 0.19),
            ],
            20,
        );
        for _ in 0..4 {
            let (a, r) = (m.r(0.0, TAU), m.r(0.34, 0.46));
            let size = m.r(0.06, 0.12);
            moss(m, lean(0.0) + vec3(a.sin() * r, 0.12, a.cos() * r), size);
        }
        // Wedges where the lower beam goes through.
        m.paint(wood, red);
        m.cube(
            lean(3.42) + vec3(s * 0.25, 0.20, 0.0),
            vec3(0.16, 0.08, 0.13),
        );
    }
    m.paint(wood, red);
    m.grain(Vec3::X);
    m.block(vec3(0.0, 3.42, 0.0), vec3(5.3, 0.34, 0.17), 0.015);
    // The tablet in the middle.
    m.block(vec3(0.0, 3.93, 0.0), vec3(0.20, 0.70, 0.12), 0.01);
    m.paint(Gold, 0xd8a83c);
    m.block(vec3(0.0, 3.95, 0.09), vec3(0.50, 0.66, 0.05), 0.012);
    m.paint(Plain, 0x23202a);
    m.block(vec3(0.0, 3.95, 0.105), vec3(0.40, 0.56, 0.05), 0.006);
    m.paint(Gold, 0xe8c060);
    for (y, w) in [
        (4.12, 0.20),
        (4.04, 0.26),
        (3.95, 0.16),
        (3.86, 0.24),
        (3.78, 0.18),
    ] {
        m.block(vec3(0.0, y, 0.135), vec3(w, 0.022, 0.012), 0.003);
    }
    m.block(vec3(0.0, 3.95, 0.135), vec3(0.022, 0.42, 0.012), 0.003);
    // Two long beams on top that sweep up at the ends.
    let curve = |x: f32| 0.30 * (x.abs() / 3.4).powf(2.6);
    for (low, tall, deep, long, color, mat) in [
        (4.40, 0.24, 0.28, 3.15, red, wood),
        (4.64, 0.26, 0.40, 3.40, red, wood),
        (
            4.90,
            0.10,
            0.58,
            3.52,
            dark,
            if wood == Stone { Stone } else { RoofTiles },
        ),
    ] {
        m.paint(mat, color);
        m.grain(Vec3::X);
        let n = 20;
        let p = |i: usize, up: f32, z: f32| {
            let x = (i as f32 / n as f32 * 2.0 - 1.0) * (long + up * 0.12);
            vec3(x, low + curve(x) + up * tall, z * deep * 0.5)
        };
        for i in 0..n {
            m.face(&[
                p(i, 0.0, 1.0),
                p(i + 1, 0.0, 1.0),
                p(i + 1, 1.0, 1.0),
                p(i, 1.0, 1.0),
            ]);
            m.face(&[
                p(i + 1, 0.0, -1.0),
                p(i, 0.0, -1.0),
                p(i, 1.0, -1.0),
                p(i + 1, 1.0, -1.0),
            ]);
            m.face(&[
                p(i, 1.0, 1.0),
                p(i + 1, 1.0, 1.0),
                p(i + 1, 1.0, -1.0),
                p(i, 1.0, -1.0),
            ]);
            m.face(&[
                p(i, 0.0, -1.0),
                p(i + 1, 0.0, -1.0),
                p(i + 1, 0.0, 1.0),
                p(i, 0.0, 1.0),
            ]);
        }
        m.face(&[
            p(n, 0.0, 1.0),
            p(n, 0.0, -1.0),
            p(n, 1.0, -1.0),
            p(n, 1.0, 1.0),
        ]);
        m.face(&[
            p(0, 0.0, -1.0),
            p(0, 0.0, 1.0),
            p(0, 1.0, 1.0),
            p(0, 1.0, -1.0),
        ]);
    }
    rope(
        m,
        vec3(-1.82, 3.18, 0.18),
        vec3(1.82, 3.18, 0.18),
        0.095,
        0.26,
        4,
    );
}

fn lantern(m: &mut Maker) {
    let c = m.choose(&[0x9d9a90, 0x8c8a84, 0xa8a294]);
    m.paint(Stone, c);
    let six = |m: &mut Maker, o: &[(f32, f32)]| m.at(Vec3::ZERO, 30.0, |m| m.lathe(o, 6));
    six(
        m,
        &[
            (0.0, -0.1),
            (0.40, -0.1),
            (0.41, 0.10),
            (0.34, 0.15),
            (0.0, 0.15),
        ],
    );
    m.lathe(
        &[
            (0.0, 0.14),
            (0.27, 0.14),
            (0.28, 0.19),
            (0.18, 0.27),
            (0.135, 0.36),
            (0.125, 0.60),
            (0.155, 0.64),
            (0.155, 0.69),
            (0.125, 0.73),
            (0.135, 0.96),
            (0.18, 1.02),
            (0.0, 1.02),
        ],
        18,
    );
    six(
        m,
        &[
            (0.0, 1.0),
            (0.20, 1.0),
            (0.335, 1.09),
            (0.345, 1.17),
            (0.30, 1.19),
            (0.0, 1.19),
        ],
    );
    // The box for the light, open on all six sides.
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 30f32.to_radians();
        m.at(
            vec3(a.sin() * 0.205, 1.18, a.cos() * 0.205),
            a.to_degrees(),
            |m| m.cube(vec3(0.0, 0.15, 0.0), vec3(0.052, 0.30, 0.05)),
        );
        let b = a + PI / 6.0;
        m.at(
            vec3(b.sin() * 0.185, 1.18, b.cos() * 0.185),
            b.to_degrees(),
            |m| {
                m.cube(vec3(0.0, 0.02, 0.0), vec3(0.19, 0.04, 0.035));
                m.cube(vec3(0.0, 0.285, 0.0), vec3(0.19, 0.03, 0.035));
            },
        );
    }
    m.paint(Glowing, 0xffb45a);
    m.post(vec3(0.0, 1.20, 0.0), 0.105, 0.115, 0.25, 12);
    m.lamp(vec3(0.0, 1.32, 0.0), 0xffa850, 2.2, 6.0);
    m.paint(Stone, c);
    // The roof curls up at its six corners.
    let ring = |r: f32, y: f32, lift: f32, i: usize| {
        let a = i as f32 / 24.0 * TAU;
        let k = ((a * 3.0 + PI * 0.5).sin().abs()).powi(6);
        let (s, c) = a.sin_cos();
        vec3(
            s * r * (1.0 + 0.10 * k),
            y + lift * k,
            c * r * (1.0 + 0.10 * k),
        )
    };
    let rows = [
        (0.0, 1.45, 0.0),
        (0.42, 1.45, 0.05),
        (0.45, 1.50, 0.075),
        (0.30, 1.585, 0.03),
        (0.16, 1.665, 0.0),
        (0.10, 1.70, 0.0),
    ];
    for w in rows.windows(2) {
        for i in 0..24 {
            m.face(&[
                ring(w[0].0, w[0].1, w[0].2, i),
                ring(w[0].0, w[0].1, w[0].2, i + 1),
                ring(w[1].0, w[1].1, w[1].2, i + 1),
                ring(w[1].0, w[1].1, w[1].2, i),
            ]);
        }
    }
    m.lathe(
        &[
            (0.10, 1.69),
            (0.125, 1.73),
            (0.10, 1.77),
            (0.085, 1.79),
            (0.115, 1.85),
            (0.085, 1.92),
            (0.0, 1.99),
        ],
        14,
    );
    for _ in 0..9 {
        let (a, r) = (m.r(0.0, TAU), m.r(0.12, 0.40));
        let size = m.r(0.04, 0.10);
        moss(m, vec3(a.sin() * r, 1.70 - r * 0.45, a.cos() * r), size);
    }
    for _ in 0..7 {
        let a = m.r(0.0, TAU);
        let size = m.r(0.06, 0.12);
        moss(m, vec3(a.sin() * 0.36, 0.13, a.cos() * 0.36), size);
    }
}

fn cherry(m: &mut Maker) {
    let colors = m.choose(&PINKS);
    let sheet = m.sheet(sprays(Spray::Blossom, colors));
    // An old trunk that bends and splits low, with long boughs.
    let lean = m.r(0.0, TAU);
    let dir = |a: f32| vec3(a.sin(), 0.0, a.cos());
    let fork = dir(lean) * 0.45 + Vec3::Y * m.r(1.7, 2.1);
    let trunk = m.sheet(bark(0xb59a8c, 0.5));
    m.bough(
        trunk,
        &[
            (vec3(0.0, -0.25, 0.0), 0.62),
            (vec3(0.0, 0.10, 0.0), 0.46),
            (dir(lean) * 0.10 + Vec3::Y * 0.6, 0.35),
            (dir(lean) * 0.32 + Vec3::Y * 1.3, 0.31),
            (fork, 0.33),
            (fork + Vec3::Y * 0.22, 0.16),
        ],
        26,
    );
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU + m.r(-0.3, 0.3);
        let reach = m.r(0.95, 1.35);
        m.bough(
            trunk,
            &[
                (vec3(0.0, 0.62, 0.0) + dir(a) * 0.12, 0.17),
                (dir(a) * 0.42 + Vec3::Y * 0.20, 0.17),
                (dir(a) * 0.75 + Vec3::Y * 0.04, 0.11),
                (dir(a + 0.2) * reach - Vec3::Y * 0.12, 0.05),
            ],
            10,
        );
    }
    let mut ends = vec![];
    for i in 0..5 {
        let a = lean + i as f32 / 5.0 * TAU + m.r(-0.25, 0.25);
        let reach = m.r(1.9, 2.7);
        let up = m.r(1.5, 2.6) + if i == 0 { 0.8 } else { 0.0 };
        let mid = fork + dir(a) * reach * 0.45 + Vec3::Y * up * 0.62;
        let end = fork + dir(a + m.r(-0.3, 0.3)) * reach + Vec3::Y * up;
        m.bough(
            trunk,
            &[
                (fork - Vec3::Y * 0.22, 0.20),
                (fork + dir(a) * 0.16 + Vec3::Y * 0.08, 0.21),
                (fork.lerp(mid, 0.5) + Vec3::Y * 0.08, 0.18),
                (mid, 0.135),
                (end, 0.065),
            ],
            14,
        );
        ends.push((end, 1.0));
        for _ in 0..3 {
            let from = mid.lerp(end, m.r(0.0, 0.7));
            let tip = from + dir(a + m.r(-1.3, 1.3)) * m.r(0.9, 1.6) + Vec3::Y * m.r(-0.15, 0.9);
            m.bough(
                trunk,
                &[
                    (from, 0.075),
                    (from.lerp(tip, 0.5) + Vec3::Y * 0.10, 0.05),
                    (tip, 0.018),
                ],
                6,
            );
            ends.push((tip, 0.72));
        }
    }
    ends.push((fork + Vec3::Y * 2.9, 1.0));
    for (p, k) in ends {
        let r = m.r(1.0, 1.3) * k;
        cloud(
            m,
            sheet,
            p + Vec3::Y * 0.15,
            vec3(r * 1.12, r * 0.74, r * 1.12),
            fork + Vec3::Y,
            0.66,
            colors[1],
        );
        // Sprays that hang down below the clouds of blossom.
        for _ in 0..(5.0 * k) as usize {
            let a = m.r(0.0, TAU);
            let q = p + dir(a) * r * m.r(0.5, 1.0) - Vec3::Y * r * m.r(0.35, 0.75);
            let (side, up) = (
                dir(a + 1.6 + m.r(-0.6, 0.6)) * m.r(0.14, 0.2),
                Vec3::Y * m.r(0.22, 0.36),
            );
            m.card(
                sheet,
                [q - side - up, q + side - up, q + side + up, q - side + up],
                [(dir(a) + Vec3::Y * 0.4).normalize(); 4],
                vec2(0.0, 0.5),
                vec2(0.5, 1.0),
            );
        }
    }
    fallen(m, 3.9, 420, 0.012);
}

/// A sweeping roof of tiles over a rectangle: half the length along X, half the depth, foot of the slope, height, and how far the corners curl.
fn roof(m: &mut Maker, long: f32, deep: f32, foot: f32, high: f32, lift: f32) {
    let at = |x: f32, u: f32, side: f32, up: f32| {
        // u: 0 at the ridge, 1 at the eaves.
        let y = foot + high * (1.0 - u).powf(1.45) + lift * u * u * (x.abs() / long).powf(3.2);
        vec3(x * (1.0 + 0.035 * u), y + up, side * deep * u)
    };
    let (nx, nu) = (28, 9);
    for side in [-1.0, 1.0f32] {
        for i in 0..nx {
            let (x0, x1) = (
                (i as f32 / nx as f32 * 2.0 - 1.0) * long,
                ((i + 1) as f32 / nx as f32 * 2.0 - 1.0) * long,
            );
            let (x0, x1) = if side > 0.0 { (x0, x1) } else { (x1, x0) };
            for j in 0..nu {
                let (u0, u1) = (j as f32 / nu as f32, (j + 1) as f32 / nu as f32);
                m.paint(Ceramic, 0x3c4654);
                m.vary(0.10);
                m.face(&[
                    at(x0, u1, side, 0.0),
                    at(x1, u1, side, 0.0),
                    at(x1, u0, side, 0.0),
                    at(x0, u0, side, 0.0),
                ]);
                m.paint(Walnut, 0x7a4a34);
                m.face(&[
                    at(x0, u0, side, -0.15),
                    at(x1, u0, side, -0.15),
                    at(x1, u1, side, -0.15),
                    at(x0, u1, side, -0.15),
                ]);
            }
            // The edge along the eaves, and rafters below it.
            m.paint(Plaster, 0xe9e2d4);
            m.face(&[
                at(x0, 1.0, side, -0.15),
                at(x1, 1.0, side, -0.15),
                at(x1, 1.0, side, 0.0),
                at(x0, 1.0, side, 0.0),
            ]);
        }
        let rows = (long * 2.0 / 0.27) as usize;
        for i in 0..=rows {
            let x = (i as f32 / rows as f32 * 2.0 - 1.0) * long;
            m.paint(Ceramic, 0x46525f);
            m.vary(0.12);
            let path: Vec<(Vec3, f32)> = (0..=8)
                .map(|j| (at(x, j as f32 / 8.0, side, 0.03), 0.058))
                .collect();
            m.tube(&path, 6);
            let end = at(x, 1.0, side, 0.03);
            m.turned(end, Quat::from_rotation_x(side * PI * 0.5), |m| {
                m.lathe(
                    &[(0.0, -0.01), (0.078, -0.01), (0.078, 0.03), (0.0, 0.045)],
                    10,
                )
            });
            m.paint(Walnut, 0x8a4a34);
            m.beam(
                at(x * 0.985, 0.62, side, -0.21),
                at(x * 0.985, 0.985, side, -0.21),
                0.07,
                0.09,
            );
        }
    }
    // Gables with boards and a gold flower.
    for s in [-1.0, 1.0f32] {
        for j in 0..nu {
            let (u0, u1) = (j as f32 / nu as f32, (j + 1) as f32 / nu as f32);
            for side in [-1.0, 1.0f32] {
                m.paint(Walnut, 0xb23428);
                let x = s * long;
                let mut f = [
                    at(x, u0, side, -0.42 + 0.25 * u0),
                    at(x, u1, side, -0.42 + 0.25 * u1),
                    at(x, u1, side, 0.02),
                    at(x, u0, side, 0.02),
                ];
                if s * side > 0.0 {
                    f.reverse();
                }
                m.face(&f);
                if u1 < 0.75 {
                    m.paint(Plaster, 0xe9e2d4);
                    let base = at(x, 0.72, side, -0.30).y;
                    let p = |u: f32| at(x, u, side, -0.32) - vec3(s * 0.55, 0.0, 0.0);
                    let low = |u: f32| {
                        let q = p(u);
                        vec3(q.x, base.min(q.y), q.z)
                    };
                    let mut f = [low(u0), low(u1), p(u1), p(u0)];
                    if s * side > 0.0 {
                        f.reverse();
                    }
                    m.face(&f);
                }
            }
        }
        m.paint(Gold, 0xe0b04a);
        let top = at(s * long, 0.0, 1.0, -0.34);
        m.turned(top, Quat::from_rotation_z(-s * PI * 0.5), |m| {
            m.lathe(
                &[
                    (0.0, -0.02),
                    (0.17, -0.02),
                    (0.17, 0.03),
                    (0.07, 0.07),
                    (0.0, 0.08),
                ],
                12,
            )
        });
    }
    // The ridge.
    let top = foot + high;
    m.paint(Ceramic, 0x343d49);
    m.block(
        vec3(0.0, top + 0.12, 0.0),
        vec3(long * 2.05, 0.30, 0.30),
        0.03,
    );
    m.paint(Plaster, 0xe9e2d4);
    m.block(
        vec3(0.0, top + 0.10, 0.0),
        vec3(long * 2.052, 0.05, 0.32),
        0.005,
    );
    m.paint(Ceramic, 0x46525f);
    m.bar(
        vec3(-long * 1.04, top + 0.30, 0.0),
        vec3(long * 1.04, top + 0.30, 0.0),
        0.09,
        10,
    );
    for s in [-1.0, 1.0f32] {
        m.paint(Gold, 0xd8a83c);
        m.tube(
            &[
                (vec3(s * long * 1.02, top + 0.2, 0.0), 0.12),
                (vec3(s * long * 1.05, top + 0.5, 0.0), 0.10),
                (vec3(s * long * 1.01, top + 0.78, 0.0), 0.05),
                (vec3(s * long * 0.96, top + 0.92, 0.0), 0.01),
            ],
            8,
        );
    }
}

fn hall(m: &mut Maker) {
    let red = m.choose(&[0xb8382a, 0x8a5a3c, 0xa84030]);
    // A stone foot, and a wooden porch on short posts.
    m.paint(Stone, 0x99958b);
    m.block(vec3(0.0, 0.02, 0.0), vec3(10.6, 0.44, 8.6), 0.05);
    for (x, z) in [
        (-4.8, -3.8),
        (0.0, -3.8),
        (4.8, -3.8),
        (-4.8, 3.8),
        (-1.7, 3.8),
        (1.7, 3.8),
        (4.8, 3.8),
        (-4.8, 0.0),
        (4.8, 0.0),
    ] {
        m.paint(Walnut, 0x6a4632);
        m.post(vec3(x, 0.2, z), 0.12, 0.12, 0.62, 10);
    }
    for i in 0..34 {
        m.paint(Walnut, 0x9a6a48);
        m.vary(0.10);
        m.grain(Vec3::Z);
        m.cube(
            vec3((i as f32 - 16.5) * 0.297, 0.86, 0.0),
            vec3(0.288, 0.09, 8.0),
        );
    }
    m.paint(Walnut, 0x5e3c2a);
    m.grain(Vec3::X);
    for z in [-4.0, 4.0] {
        m.cube(vec3(0.0, 0.78, z), vec3(10.2, 0.16, 0.12));
    }
    // Steps to the porch.
    for i in 0..4 {
        m.paint(Walnut, 0x8a5c3e);
        m.vary(0.08);
        m.grain(Vec3::X);
        m.block(
            vec3(0.0, 0.17 + i as f32 * 0.18, 5.15 - i as f32 * 0.30),
            vec3(3.2, 0.09, 0.36),
            0.012,
        );
    }
    for s in [-1.0, 1.0f32] {
        m.paint(Walnut, 0x5e3c2a);
        m.beam(
            vec3(s * 1.66, 0.05, 5.4),
            vec3(s * 1.66, 0.88, 4.0),
            0.09,
            0.26,
        );
    }
    // Pillars, beams and brackets.
    let (px, pz) = ([-4.0, -1.55, 1.55, 4.0], [-2.7, 2.7]);
    for x in px {
        for z in pz {
            m.paint(Walnut, red);
            m.grain(Vec3::Y);
            m.post(vec3(x, 0.88, z), 0.17, 0.16, 3.1, 16);
            m.paint(Gold, 0xd8a83c);
            for y in [0.96, 3.62] {
                m.at(vec3(x, y, z), 0.0, |m| {
                    m.lathe(
                        &[(0.165, 0.0), (0.185, 0.0), (0.185, 0.13), (0.165, 0.13)],
                        16,
                    )
                });
            }
            m.paint(Walnut, red);
            for (y, w) in [(4.02, 0.5), (4.16, 0.85)] {
                m.block(vec3(x, y, z), vec3(w, 0.13, 0.20), 0.02);
                m.block(vec3(x, y, z), vec3(0.20, 0.13, w), 0.02);
            }
        }
    }
    m.paint(Walnut, red);
    m.grain(Vec3::X);
    for z in pz {
        m.block(vec3(0.0, 3.55, z), vec3(8.6, 0.24, 0.16), 0.015);
        m.block(vec3(0.0, 4.30, z), vec3(9.0, 0.16, 0.24), 0.015);
    }
    m.grain(Vec3::Z);
    for x in [-4.0, 4.0] {
        m.block(vec3(x, 3.55, 0.0), vec3(0.16, 0.24, 5.9), 0.015);
        m.block(vec3(x, 4.30, 0.0), vec3(0.24, 0.16, 6.2), 0.015);
    }
    // Walls: paper doors in front, plaster and boards elsewhere.
    m.paint(Plaster, 0xefe8da);
    m.cube(vec3(0.0, 2.4, -2.65), vec3(7.8, 3.0, 0.08));
    for s in [-1.0, 1.0] {
        m.cube(vec3(s * 3.95, 2.4, 0.0), vec3(0.08, 3.0, 5.3));
        m.paint(Walnut, 0x6a4632);
        for i in 0..14 {
            m.vary(0.08);
            m.cube(
                vec3(s * 3.98, 1.36, -2.45 + i as f32 * 0.377),
                vec3(0.09, 0.95, 0.35),
            );
        }
        m.paint(Plaster, 0xefe8da);
    }
    let door = |m: &mut Maker, x: f32, w: f32, open: bool| {
        let z = if open { 2.48 } else { 2.58 };
        m.paint(Glowing, 0xffe2ae);
        m.cube(vec3(x, 2.42, z), vec3(w - 0.08, 2.0, 0.02));
        m.paint(Walnut, 0x4a3022);
        m.block(vec3(x, 1.16, z), vec3(w, 0.56, 0.06), 0.008);
        m.block(vec3(x, 3.40, z), vec3(w, 0.07, 0.06), 0.008);
        for s in [-1.0, 1.0] {
            m.block(
                vec3(x + s * (w * 0.5 - 0.03), 2.2, z),
                vec3(0.06, 2.46, 0.06),
                0.008,
            );
        }
        let n = (w / 0.19) as usize;
        for i in 1..n {
            m.cube(
                vec3(x - w * 0.5 + w * i as f32 / n as f32, 2.42, z),
                vec3(0.016, 2.0, 0.04),
            );
        }
        for i in 1..8 {
            m.cube(vec3(x, 1.44 + i as f32 * 0.245, z), vec3(w, 0.016, 0.04));
        }
    };
    for s in [-1.0, 1.0f32] {
        door(m, s * 3.35, 1.14, false);
        door(m, s * 2.24, 1.14, false);
        door(m, s * 1.12, 0.88, true);
    }
    // Inside, seen through the open doors: an altar with a mirror and candles.
    m.paint(Walnut, 0x3e281e);
    m.block(vec3(0.0, 1.32, -1.9), vec3(2.0, 0.85, 0.8), 0.02);
    m.paint(Gold, 0xf0cc70);
    m.turned(
        vec3(0.0, 2.25, -1.9),
        Quat::from_rotation_x(PI * 0.5),
        |m| {
            m.lathe(
                &[
                    (0.0, -0.03),
                    (0.34, -0.03),
                    (0.36, 0.0),
                    (0.30, 0.04),
                    (0.0, 0.02),
                ],
                24,
            )
        },
    );
    for s in [-1.0, 1.0] {
        m.paint(Plaster, 0xf6f0e2);
        m.post(vec3(s * 0.7, 1.74, -1.8), 0.035, 0.035, 0.24, 8);
        m.paint(Glowing, 0xffb050);
        m.lump(
            vec3(s * 0.7, 2.02, -1.8),
            vec3(0.022, 0.05, 0.022),
            1,
            0.0,
            false,
        );
    }
    m.lamp(vec3(0.0, 2.4, 0.2), 0xffb866, 7.0, 8.0);
    // The offering box, the bell and its cord.
    m.paint(Walnut, 0x6a4632);
    m.block(vec3(0.0, 1.17, 3.35), vec3(1.4, 0.54, 0.6), 0.02);
    for i in 0..9 {
        m.block(
            vec3(-0.6 + i as f32 * 0.15, 1.45, 3.35),
            vec3(0.05, 0.04, 0.56),
            0.005,
        );
    }
    for k in 0..3 {
        m.paint(Plaster, [0xd84a3a, 0xf3ead6, 0xd84a3a][k]);
        let turn = k as f32 / 3.0 * TAU;
        let path: Vec<(Vec3, f32)> = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.0;
                let a = turn + t * 20.0;
                (
                    vec3(a.sin() * 0.028, 3.95 - t * 2.25, 3.0 + a.cos() * 0.028),
                    0.030,
                )
            })
            .collect();
        m.tube(&path, 6);
    }
    m.paint(Gold, 0xe0b04a);
    m.lump(vec3(0.0, 4.05, 3.0), Vec3::splat(0.17), 2, 0.0, false);
    // Railing of the porch, open at the steps.
    for (a, b) in [
        (vec3(-4.95, 0.9, 3.9), vec3(-1.75, 0.9, 3.9)),
        (vec3(1.75, 0.9, 3.9), vec3(4.95, 0.9, 3.9)),
        (vec3(-4.95, 0.9, -3.9), vec3(-4.95, 0.9, 3.9)),
        (vec3(4.95, 0.9, -3.9), vec3(4.95, 0.9, 3.9)),
    ] {
        rail(m, a, b, red);
    }
    roof(m, 5.7, 5.3, 4.05, 2.75, 0.55);
    // Rope and lanterns under the front eaves.
    rope(
        m,
        vec3(-1.5, 3.72, 2.95),
        vec3(1.5, 3.72, 2.95),
        0.14,
        0.22,
        4,
    );
    for s in [-1.0, 1.0f32] {
        paper_lamp(m, vec3(s * 2.8, 3.40, 3.55), 0.21, 0xf0563c, true);
    }
}

/// A railing from one point to another.
fn rail(m: &mut Maker, a: Vec3, b: Vec3, red: u32) {
    let n = ((b - a).length() / 1.0).round().max(1.0) as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        m.paint(Walnut, red);
        m.post(p, 0.045, 0.045, 0.74, 8);
        m.paint(Gold, 0x3a3230);
        m.at(p + Vec3::Y * 0.72, 0.0, |m| {
            m.lathe(
                &[
                    (0.052, 0.0),
                    (0.058, 0.05),
                    (0.035, 0.08),
                    (0.052, 0.13),
                    (0.0, 0.20),
                ],
                8,
            )
        });
    }
    for y in [0.24, 0.45, 0.66] {
        m.paint(Walnut, red);
        m.beam(a + Vec3::Y * y, b + Vec3::Y * y, 0.055, 0.055);
    }
}
fn railing(m: &mut Maker) {
    let red = m.choose(&[0xb8382a, 0x8a5a3c]);
    rail(m, vec3(-1.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0), red);
}

/// A paper lantern with ribs that glows, hanging below `at`.
fn paper_lamp(m: &mut Maker, at: Vec3, size: f32, color: u32, light: bool) {
    m.paint(Glowing, color);
    let mut o = vec![(size * 0.45, -size * 2.5)];
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        let r = size * (0.5 + 0.5 * (t * PI).sin().powf(0.6));
        o.push((r * 0.955, -size * (2.5 - 2.2 * t) - size * 0.05));
        o.push((r, -size * (2.5 - 2.2 * t)));
    }
    m.at(at, 0.0, |m| m.lathe(&o, 16));
    m.paint(Plain, 0x241c1a);
    for y in [-2.62, -0.36] {
        m.at(at + Vec3::Y * size * y, 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (size * 0.52, 0.0),
                    (size * 0.52, size * 0.16),
                    (0.0, size * 0.16),
                ],
                14,
            )
        });
    }
    m.bar(at - Vec3::Y * size * 0.25, at + Vec3::Y * 0.02, 0.008, 5);
    if light {
        m.lamp(at - Vec3::Y * size * 1.4, 0xff9a50, 1.6, 5.0);
    }
}
fn string(m: &mut Maker) {
    for s in [-1.0, 1.0] {
        m.paint(Walnut, 0x5e3c2a);
        m.post(vec3(s * 3.0, -0.2, 0.0), 0.075, 0.06, 3.5, 10);
        m.paint(Stone, 0x8f8c84);
        m.lump(
            vec3(s * 3.0, 0.02, 0.0),
            vec3(0.24, 0.14, 0.24),
            1,
            0.2,
            true,
        );
    }
    let at = |t: f32| vec3(-3.0 + 6.0 * t, 3.15 - 1.6 * t * (1.0 - t), 0.0);
    m.paint(Plain, 0x2a211e);
    m.tube(
        &(0..=16)
            .map(|i| (at(i as f32 / 16.0), 0.012))
            .collect::<Vec<_>>(),
        5,
    );
    for i in 0..6 {
        let c = [0xf0563c, 0xffd9a0][i % 2];
        paper_lamp(m, at((i as f32 + 0.5) / 6.0), 0.15, c, i == 1 || i == 4);
    }
}

fn stairs(m: &mut Maker) {
    let n = 12;
    for i in 0..n {
        let (y, z) = (i as f32 / n as f32 * 2.0, 2.2 - i as f32 * 4.4 / n as f32);
        // Each step is made of a few worn slabs.
        let mut x = -1.75;
        while x < 1.70 {
            let w = m.r(0.55, 1.05).min(1.75 - x);
            let w = if 1.75 - x - w < 0.3 { 1.75 - x } else { w };
            m.paint(Stone, 0xa29e93);
            m.vary(0.10);
            let sink = m.r(0.0, 0.012);
            m.block(
                vec3(x + w * 0.5, y + 1.0 / n as f32 - 0.10 - sink, z - 0.26),
                vec3(w - 0.012, 0.20 + 2.0 / n as f32, 0.54),
                0.018,
            );
            x += w;
        }
        if i > 0 {
            for _ in 0..3 {
                let (x, s) = (m.r(-1.7, 1.7), m.r(0.04, 0.10));
                moss(m, vec3(x, y + 0.004, z - 0.03), s);
            }
        }
        for _ in 0..7 {
            let c = m.pick(&[0xf3b3c8, 0xfbd0dc, 0xffe6ee]);
            m.leaf_paint(c);
            let p = vec3(
                m.r(-1.7, 1.7),
                y + 2.0 / n as f32 + 0.004,
                z - m.r(0.06, 0.34),
            );
            let s = m.r(0.02, 0.035);
            m.quad(
                [
                    p - Vec3::X * s,
                    p + Vec3::Z * s * 0.7,
                    p + Vec3::X * s,
                    p - Vec3::Z * s * 0.7,
                ],
                [Vec3::Y; 4],
            );
        }
    }
    for s in [-1.0, 1.0f32] {
        for i in 0..6 {
            let t = (i as f32 + 0.5) / 6.0;
            m.paint(Stone, 0x918d83);
            m.vary(0.10);
            let top = t * 2.0 + 0.42;
            m.block(
                vec3(s * 1.90, top * 0.5 - 0.1, 2.2 - t * 4.4),
                vec3(0.32, top + 0.2, 4.4 / 6.0 - 0.012),
                0.03,
            );
            let (dx, dz, size) = (m.r(-0.08, 0.08), m.r(-0.25, 0.25), m.r(0.08, 0.17));
            moss(m, vec3(s * 1.90 + dx, top + 0.01, 2.2 - t * 4.4 + dz), size);
        }
    }
}

fn terrace(m: &mut Maker) {
    m.paint(Stone, 0x7d7a70);
    m.cube(vec3(0.0, 0.93, -0.14), vec3(4.0, 1.86, 0.30));
    let mut y = -0.1;
    while y < 1.80 {
        let h = m.r(0.26, 0.40).min(1.88 - y);
        let mut x = -2.0;
        while x < 1.95 {
            let w = m.r(0.32, 0.72);
            let w = if 2.0 - x - w < 0.25 { 2.0 - x } else { w };
            let c = m.pick(&[0x9a968a, 0x8a877e, 0xa5a093, 0x7f8078]);
            m.paint(Stone, c);
            m.vary(0.08);
            let out = m.r(0.0, 0.05);
            m.block(
                vec3(x + w * 0.5, y + h * 0.5, out),
                vec3(w - 0.018, h - 0.018, 0.22),
                0.035,
            );
            if m.chance(0.30) {
                let (s, k) = (m.r(0.05, 0.13), m.r(0.2, 0.8));
                moss(m, vec3(x + w * k, y + 0.01, 0.12 + out), s);
            }
            x += w;
        }
        y += h;
    }
    for i in 0..4 {
        m.paint(Stone, 0xaaa69a);
        m.vary(0.07);
        m.block(
            vec3(-1.5 + i as f32, 1.93, 0.0),
            vec3(0.99, 0.14, 0.44),
            0.025,
        );
        let (x, s) = (m.r(-0.4, 0.4), m.r(0.08, 0.2));
        moss(m, vec3(-1.5 + i as f32 + x, 2.005, 0.08), s);
    }
    // Ferns and ivy that hang over the edge.
    for _ in 0..26 {
        let x = m.r(-1.95, 1.95);
        let c = m.pick(&[0x3f6a30, 0x55853a, 0x6f9f48]);
        for k in 0..m.r(3.0, 9.0) as usize {
            m.leaf_paint(c);
            m.vary(0.12);
            let p = vec3(
                x + m.r(-0.08, 0.08),
                1.98 - k as f32 * 0.075,
                0.24 + m.r(0.0, 0.03),
            );
            let side = m.r(-0.6, 0.6);
            m.leaf(
                p,
                vec3(side, -1.0, 0.25).normalize(),
                Vec3::Z,
                0.13,
                0.085,
                vec3(0.0, 0.5, 1.0),
            );
        }
    }
}

fn path(m: &mut Maker) {
    let mut z = -2.0;
    while z < 1.95 {
        let d = m.r(0.42, 0.66).min(2.0 - z);
        let split = m.r(-0.35, 0.35);
        for (a, b) in [(-0.98, split), (split, 0.98)] {
            m.paint(Stone, 0xaca798);
            m.vary(0.10);
            let (x0, x1) = (a + m.r(-0.06, 0.06), b);
            let (h, t) = (m.r(0.0, 0.014), m.r(-1.2, 1.2));
            m.at(vec3((x0 + x1) * 0.5, h - 0.07, z + d * 0.5), t, |m| {
                m.block(Vec3::ZERO, vec3(x1 - x0 - 0.035, 0.17, d - 0.035), 0.028)
            });
        }
        for _ in 0..3 {
            let (x, s) = (m.r(-1.0, 1.0), m.r(0.04, 0.09));
            moss(m, vec3(x, 0.0, z), s);
        }
        for s in [-1.0, 1.0f32] {
            for _ in 0..3 {
                let p = vec3(s * m.r(0.98, 1.16), -0.02, z + m.r(0.0, 0.5));
                let c = m.pick(&[0x4c7d2a, 0x6a9a36, 0x8ab648]);
                m.leaf_paint(c);
                let tip = p + vec3(m.r(-0.06, 0.06), m.r(0.08, 0.20), m.r(-0.06, 0.06));
                m.blade(p, tip, 0.02);
            }
        }
        z += d;
    }
    m.scaled(Vec3::ZERO, vec3(0.62, 1.0, 1.0), |m| {
        fallen(m, 2.0, 70, 0.034)
    });
}

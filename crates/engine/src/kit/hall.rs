//! A dark hall for dark fantasy: a round carved floor, a great sealed gate, giant chains, thorns of black stone and rows of candles.

use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "carved-floor",
        theme: "dark-hall",
        about: "Floor of a great hall. Variant 1 is round, 24 m wide, with rings of cut stones and raised bands that cross each other. Variant 2 is a square of large plain stones, 8 by 8 m, to put around it",
        make: floor,
    },
    Block {
        name: "great-gate",
        theme: "dark-hall",
        about: "Huge sealed gate between two buttresses, with a pointed arch, a carved eye that glows and ribs that spread from it, 20 m wide and 19 m high. For the end of a hall or the place of a boss",
        make: gate,
    },
    Block {
        name: "hall-wall",
        theme: "dark-hall",
        about: "Tall dark wall with pilasters and a blind pointed arch, 8 m wide and 15 m high. Variant 2 is broken off",
        make: wall,
    },
    Block {
        name: "great-chain",
        theme: "dark-hall",
        about: "Giant iron chain that hangs from 13 m up down to the ground 12 m away towards +X. Variant 2 hangs level between two points 18 m apart, with its middle on the ground: lift it to where it belongs",
        make: chain,
    },
    Block {
        name: "stone-thorns",
        theme: "dark-hall",
        about: "Curved thorns of black stone that break out of the ground, up to 4 m. Variants differ in number and size",
        make: thorns,
    },
    Block {
        name: "thorn-pillar",
        theme: "dark-hall",
        about: "Broken square pillar with thorns at its foot and glowing cracks, 7 m high",
        make: pillar,
    },
    Block {
        name: "candles",
        theme: "dark-hall",
        about: "Group of 15 burning candles that have melted into each other, 1.3 m wide, with one warm lamp",
        make: candles,
    },
];

const DARK: [u32; 4] = [0x4c4652, 0x443f4a, 0x57505a, 0x3d3843];
const PALE: [u32; 4] = [0x484345, 0x403b3e, 0x4f4a4b, 0x444042];

/// The old stone of the hall's walls, without anything growing on it.
fn hall_stone(m: &mut Maker) {
    m.stone_like(Some(ruins::hewn_stone(
        "hall", 0x5a5462, 0x8e8794, 0x7c7076, 0.0,
    )));
}
fn dark(m: &mut Maker) {
    m.plain = false;
    let c = m.pick(&DARK);
    m.paint(Stone, c);
    m.vary(0.08);
}
fn pale(m: &mut Maker) {
    m.plain = false;
    let c = m.pick(&PALE);
    m.paint(Stone, c);
    m.vary(0.06);
}

/// A stone of a ring: between two distances and two angles, with its top at `y` and softened edges.
fn arc(m: &mut Maker, [r0, r1]: [f32; 2], [a0, a1]: [f32; 2], y: f32, bevel: f32) {
    let steps = (((a1 - a0) * r1 / 0.45).ceil() as usize).max(1);
    let p = |r: f32, a: f32, y: f32| vec3(a.sin() * r, y, a.cos() * r);
    let (i, o) = (r0 + bevel, r1 - bevel);
    let low = y - bevel;
    for k in 0..steps {
        let a = |k: usize| a0 + (a1 - a0) * k as f32 / steps as f32;
        let (a, b) = (a(k), a(k + 1));
        m.face(&[p(o, a, y), p(o, b, y), p(i, b, y), p(i, a, y)]);
        m.face(&[p(r1, a, low), p(r1, b, low), p(o, b, y), p(o, a, y)]);
        m.face(&[p(i, a, y), p(i, b, y), p(r0, b, low), p(r0, a, low)]);
    }
    if a1 - a0 < TAU - 0.01 {
        let d = bevel / ((r0 + r1) * 0.5);
        m.face(&[
            p(i, a0 - d, low),
            p(o, a0 - d, low),
            p(o, a0, y),
            p(i, a0, y),
        ]);
        m.face(&[
            p(i, a1, y),
            p(o, a1, y),
            p(o, a1 + d, low),
            p(i, a1 + d, low),
        ]);
    }
}

fn floor(m: &mut Maker) {
    if m.variant % 2 == 0 {
        m.paint(Stone, 0x2c2830);
        m.cube(vec3(0.0, -0.17, 0.0), vec3(8.0, 0.24, 8.0));
        for row in 0..10 {
            let z = -4.0 + 0.8 * (row as f32 + 0.5);
            let mut x = -4.0 - m.r(0.0, 0.7);
            while x < 4.0 {
                let w = m.r(0.75, 1.15);
                let (a, b) = (x.max(-4.0), (x + w).min(4.0));
                x += w;
                if b - a < 0.25 {
                    continue;
                }
                pale(m);
                let y = m.r(-0.012, 0.004);
                m.block(
                    vec3((a + b) * 0.5, y - 0.06, z),
                    vec3(b - a - 0.016, 0.12, 0.784),
                    0.014,
                );
            }
        }
        return;
    }
    m.paint(Stone, 0x2c2830);
    m.lathe_at(
        Vec3::Y * -0.25,
        &[(0.0, 0.0), (12.0, 0.0), (12.0, 0.215), (0.0, 0.215)],
        72,
    );
    // Rings of stones, with bands between them.
    for (k, (r0, r1, count)) in [
        (1.30, 1.92, 12),
        (1.93, 2.55, 16),
        (3.05, 3.80, 22),
        (3.81, 4.55, 26),
        (4.57, 5.30, 32),
        (5.31, 6.05, 36),
        (6.60, 7.35, 44),
        (7.36, 8.10, 48),
        (8.12, 8.86, 54),
        (8.87, 9.60, 60),
        (10.10, 10.82, 66),
        (10.83, 11.55, 72),
    ]
    .into_iter()
    .enumerate()
    {
        let shift = k as f32 * 0.37;
        for i in 0..count {
            pale(m);
            let step = TAU / count as f32;
            let gap = 0.016 / r1;
            let y = m.r(-0.014, 0.0);
            arc(
                m,
                [r0, r1],
                [
                    shift + i as f32 * step + gap,
                    shift + (i + 1) as f32 * step - gap,
                ],
                y,
                0.014,
            );
        }
    }
    let band = |m: &mut Maker, r0: f32, r1: f32, y: f32, color: u32| {
        m.paint(Stone, color);
        arc(m, [r0, r1], [0.0, TAU], y, 0.02);
    };
    for r in [1.08, 2.60, 6.10, 9.65, 11.60] {
        band(
            m,
            r,
            r + if r > 11.0 { 0.40 } else { 0.12 },
            0.024,
            0x4f4650,
        );
        if r < 11.0 && r > 2.0 {
            band(m, r + 0.24, r + 0.42, 0.016, 0x3e3741);
        }
    }
    // Six bands that cross each other like petals, and a star in the middle.
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        m.at(polar(4.85, a), 0.0, |m| {
            band(m, 4.44, 4.52, 0.018 + i as f32 * 0.0012, 0x4f4650);
            band(m, 4.66, 4.71, 0.015 + i as f32 * 0.0012, 0x3e3741);
        });
        m.at(polar(10.82, a), a.to_degrees(), |m| {
            m.paint(Stone, 0x5e555e);
            m.turned(Vec3::Y * 0.004, Quat::from_rotation_x(-PI / 2.0), |m| {
                m.plate(
                    &[
                        vec2(-0.95, 0.0),
                        vec2(0.0, -0.60),
                        vec2(0.95, 0.0),
                        vec2(0.0, 0.60),
                    ],
                    Vec3::ZERO,
                    0.05,
                )
            });
            m.paint(Stone, 0x4a4547);
            m.turned(Vec3::Y * 0.020, Quat::from_rotation_x(-PI / 2.0), |m| {
                m.plate(
                    &[
                        vec2(-0.55, 0.0),
                        vec2(0.0, -0.34),
                        vec2(0.55, 0.0),
                        vec2(0.0, 0.34),
                    ],
                    Vec3::ZERO,
                    0.05,
                )
            });
        });
    }
    m.paint(Stone, 0x4a4547);
    arc(m, [0.0, 1.06], [0.0, TAU], 0.0, 0.0);
    for i in 0..12 {
        let long = if i % 2 == 0 { 0.98 } else { 0.62 };
        m.paint(Stone, if i % 2 == 0 { 0x3e3741 } else { 0x4f4650 });
        m.at(Vec3::Y * 0.016, i as f32 * 30.0, |m| {
            let (l, r, tip, top) = (
                vec3(-0.10, -0.012, 0.30),
                vec3(0.10, -0.012, 0.30),
                vec3(0.0, -0.012, long),
                vec3(0.0, 0.012, 0.32),
            );
            m.face(&[l, tip, top]);
            m.face(&[tip, r, top]);
        });
    }
}

/// The line of a pointed arch, from the left foot over the point to the right foot.
fn pointed(half: f32, spring: f32, steps: usize) -> Vec<Vec3> {
    let r = half * 1.75;
    let end = ((r - half) / r).acos();
    let mut side: Vec<Vec3> = vec![vec3(half, 0.0, 0.0), vec3(half, spring * 0.5, 0.0)];
    side.extend((0..=steps).map(|i| {
        let a = end * i as f32 / steps as f32;
        vec3(half - r + a.cos() * r, spring + a.sin() * r, 0.0)
    }));
    side.iter()
        .map(|p| vec3(-p.x, p.y, 0.0))
        .chain(side.iter().rev().skip(1).copied())
        .collect()
}
fn ribs(m: &mut Maker, half: f32, spring: f32, at: Vec3, list: &[(f32, f32, f32)]) {
    for &(more, z, r) in list {
        let line: Vec<(Vec3, f32)> = pointed(half + more, spring, 9)
            .into_iter()
            .map(|p| (p + at + Vec3::Z * z, r))
            .collect();
        m.tube(&line, 7);
    }
}

/// One curved thorn: from its foot towards `way`, bending to `bend` at its tip.
pub fn thorn(m: &mut Maker, foot: Vec3, way: Vec3, bend: Vec3, thick: f32) {
    let line: Vec<(Vec3, f32)> = (0..=9)
        .map(|i| {
            let t = i as f32 / 9.0;
            (
                foot + way * t + bend * t * t,
                thick * (1.0 - t).powf(0.85) * (1.0 + 0.10 * (t * 17.0).sin()) + 0.004,
            )
        })
        .collect();
    m.tube(&line, 7);
}
pub fn black(m: &mut Maker) {
    m.plain = true;
    let c = m.pick(&[0x2a252e, 0x342d37, 0x231f28]);
    m.paint(Stone, c);
    m.vary(0.08);
}

fn thorns(m: &mut Maker) {
    let count = 3 + (m.variant - 1) % 4 * 2;
    for i in 0..count {
        black(m);
        let a = i as f32 * 2.4 + m.r(-0.3, 0.3);
        let far = 0.32 * (i as f32).sqrt();
        let high = m.r(2.4, 4.0) * (1.0 - 0.13 * i as f32).max(0.3);
        let out = polar(1.0, a);
        let (lean, back) = (m.r(0.12, 0.35), m.r(-0.10, 0.35));
        thorn(
            m,
            out * far - Vec3::Y * 0.3,
            Vec3::Y * high + out * high * lean,
            out * high * back,
            high * 0.105,
        );
        if high > 1.6 {
            let q = out * (far + high * lean * 0.4) + Vec3::Y * high * 0.38;
            thorn(
                m,
                q,
                (out * 0.6 + polar(0.6, a + 1.5) + Vec3::Y * 0.7) * high * 0.18,
                Vec3::Y * high * 0.08,
                high * 0.035,
            );
        }
    }
    for i in 0..6 {
        black(m);
        let (r, size) = (m.r(0.7, 1.4), m.r(0.08, 0.24));
        m.lump(
            polar(r, i as f32) + Vec3::Y * size * 0.3,
            Vec3::splat(size),
            1,
            0.35,
            true,
        );
    }
}

fn pillar(m: &mut Maker) {
    hall_stone(m);
    let mut y = 0.0;

    while y < 6.4 {
        let h = m.r(0.75, 1.15);
        let w = 1.55 - y * 0.03;
        dark(m);
        let (dx, dz) = (m.r(-0.03, 0.03), m.r(-0.03, 0.03));
        let turn = m.r(-2.0, 2.0);
        m.at(vec3(dx, y + h * 0.5, dz), turn, |m| {
            m.block(Vec3::ZERO, vec3(w, h - 0.03, w), 0.06)
        });
        for side in 0..4 {
            if m.chance(0.45) {
                // A crack that glows from within.
                let mut p = vec2(m.r(-0.5, 0.5), -h * 0.42);
                let a = side as f32 * PI * 0.5;
                m.paint(Glowing, 0xa8100c);
                for _ in 0..4 {
                    let q = p + vec2(m.r(-0.16, 0.16), h * 0.19);
                    let at = |v: Vec2, d: f32| {
                        Quat::from_rotation_y(a) * vec3(v.x + d, v.y, w * 0.5 + 0.004)
                            + vec3(dx, y + h * 0.5, dz)
                    };
                    m.face(&[at(p, -0.012), at(p, 0.016), at(q, 0.014), at(q, -0.010)]);
                    p = q;
                }
            }
        }
        y += h;
    }
    for (i, a) in ring(5) {
        dark(m);
        let tall = m.r(0.2, 0.9);
        m.at(
            polar(0.45, a) + Vec3::Y * (y + tall * 0.35),
            20.0 * i as f32,
            |m| m.lump(Vec3::ZERO, vec3(0.42, tall, 0.38), 1, 0.25, true),
        );
    }
    for (i, a) in ring(9) {
        black(m);
        let high = m.r(0.9, 2.0);
        let out = polar(1.0, a);
        thorn(
            m,
            out * 0.70 - Vec3::Y * 0.1,
            out * high * 0.75 + Vec3::Y * high * 0.45,
            Vec3::Y * high * if i % 2 == 0 { 0.7 } else { 0.35 },
            0.20,
        );
    }
    m.lamp(vec3(0.0, 1.6, 1.6), 0xff3a2a, 2.0, 5.0);
}

fn chain(m: &mut Maker) {
    let (a, b, sag) = if m.variant % 2 == 0 {
        (vec3(-9.0, 4.4, 0.0), vec3(9.0, 4.4, 0.0), 4.2)
    } else {
        (vec3(0.0, 13.0, 0.0), vec3(12.0, 0.15, 0.0), 2.6)
    };
    let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    let long: f32 = (0..200)
        .map(|i| at(i as f32 / 200.0).distance(at((i + 1) as f32 / 200.0)))
        .sum();
    let count = (long / 0.60).round() as usize;
    // Equal steps along the curve.
    let mut t = 0.0;
    for i in 0..count {
        let p = at(t);
        let way = (at((t + 0.002).min(1.0)) - at(t - 0.002)).normalize();
        let speed = at(t + 0.001).distance(at(t)) / 0.001;
        t += long / count as f32 / speed;
        let c = m.pick(&[0x3a3338, 0x443a3c, 0x322c32]);
        m.paint(Iron, c);
        m.vary(0.08);
        let turn = Quat::from_rotation_arc(Vec3::Y, way)
            * Quat::from_rotation_y(if i % 2 == 0 { 0.35 } else { 0.35 + PI * 0.5 });
        let link: Vec<(Vec3, f32)> = (0..=16)
            .map(|k| {
                let (s, c) = (k as f32 / 16.0 * TAU).sin_cos();
                (
                    vec3(
                        s.signum() * s.abs().powf(0.8) * 0.20,
                        c.signum() * c.abs().powf(0.75) * 0.40,
                        0.0,
                    ),
                    0.070,
                )
            })
            .collect();
        m.turned(p, turn, |m| m.tube(&link, 7));
    }
    // Where it is held.
    for p in [a, b] {
        m.paint(Iron, 0x2c272c);
        m.lump(p, Vec3::splat(0.34), 1, 0.08, true);
    }
}

fn candles(m: &mut Maker) {
    for i in 0..15 {
        let a = i as f32 * 2.4;
        let far = 0.155 * (i as f32).sqrt();
        let foot = vec3(a.sin() * far * 1.15, 0.0, a.cos() * far * 0.8);
        let (r, high) = (m.r(0.028, 0.050), m.r(0.07, 0.36) * (1.25 - far));
        let c = m.pick(&[0xd9c3a4, 0xcdb394, 0xe4d2b8]);
        m.paint(Ceramic, c);
        m.vary(0.05);
        m.lathe_at(
            foot,
            &[
                (0.0, 0.0),
                (r * 2.3, 0.0),
                (r * 1.9, 0.010),
                (r * 1.15, 0.030),
                (r, 0.06),
                (r * 0.96, high - 0.012),
                (r * 1.04, high),
                (r * 0.7, high - 0.006),
                (0.0, high - 0.014),
            ],
            9,
        );
        for _ in 0..2 {
            let q = polar(r * 0.98, m.r(0.0, TAU));
            let low = high * m.r(0.35, 0.75);
            m.tube(
                &[
                    (foot + q + Vec3::Y * high * 0.99, 0.006),
                    (foot + q * 1.05 + Vec3::Y * (low + high) * 0.5, 0.007),
                    (foot + q * 1.04 + Vec3::Y * low, 0.010),
                ],
                5,
            );
        }
        m.paint(Glowing, 0xffa040);
        let h = m.r(0.045, 0.070);
        m.lathe_at(
            foot + Vec3::Y * (high - 0.002),
            &[
                (0.0, 0.0),
                (0.009, h * 0.18),
                (0.012, h * 0.36),
                (0.008, h * 0.65),
                (0.0, h),
            ],
            7,
        );
    }
    m.lamp(vec3(0.0, 0.55, 0.0), 0xff9440, 3.0, 5.5);
}

fn wall(m: &mut Maker) {
    hall_stone(m);
    let high = if m.variant % 2 == 0 { 9.0 } else { 15.0 };
    m.masonry(vec3(0.0, 0.0, -0.45), vec3(8.0, high, 0.9), 0.95, &DARK);
    if high < 10.0 {
        for i in 0..7 {
            dark(m);
            let h = m.r(0.4, 2.6);
            m.block(
                vec3(i as f32 * 1.14 - 3.42, high + h * 0.5 - 0.05, -0.45),
                vec3(1.1, h, 0.85),
                0.05,
            );
        }
    }
    for s in [-1.0, 1.0f32] {
        let x = s * 3.55;
        dark(m);
        m.block(vec3(x, 0.55, 0.32), vec3(1.10, 1.1, 0.95), 0.06);
        m.block(vec3(x, 1.25, 0.27), vec3(0.95, 0.30, 0.80), 0.06);
        for dx in [-0.24, 0.0, 0.24] {
            dark(m);
            m.post(
                vec3(x + dx, 1.4, 0.42 + if dx == 0.0 { 0.12 } else { 0.0 }),
                0.16,
                0.16,
                high - 2.4,
                10,
            );
        }
        dark(m);
        m.block(vec3(x, high - 0.75, 0.30), vec3(1.15, 0.5, 0.95), 0.08);
        m.block(vec3(x, high - 0.30, 0.34), vec3(1.35, 0.4, 1.15), 0.06);
    }
    if high > 10.0 {
        dark(m);
        ribs(
            m,
            2.05,
            5.6,
            vec3(0.0, 0.3, 0.05),
            &[(0.0, 0.05, 0.14), (0.26, 0.12, 0.17), (0.56, 0.05, 0.12)],
        );
        m.block(vec3(0.0, high - 0.30, 0.10), vec3(8.0, 0.4, 0.7), 0.06);
        m.block(vec3(0.0, high - 1.65, 0.04), vec3(6.0, 0.22, 0.4), 0.05);
        // A row of small hanging arches below the ledge.
        for i in 0..9 {
            dark(m);
            m.at(vec3(i as f32 * 0.62 - 2.48, high - 2.35, 0.04), 0.0, |m| {
                ribs(m, 0.24, 0.12, Vec3::ZERO, &[(0.0, 0.03, 0.045)])
            });
        }
    }
}

fn gate(m: &mut Maker) {
    hall_stone(m);
    for s in [-1.0, 1.0f32] {
        m.plain = false;
        // Buttresses that get narrower in steps.
        for (w, d, y0, y1, z) in [
            (5.2, 4.2, 0.0, 6.0, 0.6),
            (4.4, 3.5, 6.0, 11.5, 0.3),
            (3.6, 2.9, 11.5, 16.0, 0.0),
        ] {
            m.masonry(
                vec3(s * (7.4 + (5.2 - w) * 0.1), y0, z),
                vec3(w, y1 - y0, d),
                1.0,
                &DARK,
            );
            dark(m);
            m.block(
                vec3(s * (7.4 + (5.2 - w) * 0.1), y1, z),
                vec3(w + 0.4, 0.35, d + 0.4),
                0.08,
            );
        }
        // Thorns that grow around them.
        for (x, y, z, way, bend, thick) in [
            (
                5.0,
                0.0,
                2.6,
                vec3(-0.6, 4.2, 0.7),
                vec3(1.2, 1.2, -0.9),
                0.55,
            ),
            (
                9.6,
                0.0,
                2.6,
                vec3(1.8, 3.4, 0.9),
                vec3(0.6, 2.2, -0.4),
                0.62,
            ),
            (
                7.0,
                0.0,
                3.1,
                vec3(0.2, 2.4, 1.0),
                vec3(0.4, 1.0, 0.3),
                0.42,
            ),
            (
                9.6,
                7.0,
                1.4,
                vec3(2.6, 2.6, 0.4),
                vec3(0.2, 2.8, 0.0),
                0.50,
            ),
            (
                5.4,
                15.8,
                0.4,
                vec3(-0.9, 3.0, 0.6),
                vec3(1.4, 1.6, 0.0),
                0.40,
            ),
            (
                7.4,
                16.0,
                0.4,
                vec3(0.3, 4.0, 0.2),
                vec3(0.7, 1.4, 0.0),
                0.50,
            ),
            (
                9.0,
                15.8,
                0.2,
                vec3(1.8, 2.6, 0.0),
                vec3(0.8, 2.2, 0.0),
                0.42,
            ),
        ] {
            black(m);
            let f = vec3(s, 1.0, 1.0);
            thorn(m, vec3(x, y, z) * f, way * f, bend * f, thick);
        }
    }
    // The wall above the arch, and the leaves of the gate.
    m.plain = false;
    m.masonry(vec3(0.0, 0.0, -0.9), vec3(10.4, 16.0, 0.8), 1.0, &DARK);
    m.plain = true;
    m.paint(Stone, 0x332d38);
    m.block(vec3(0.0, 5.6, -0.42), vec3(8.4, 11.2, 0.25), 0.05);
    dark(m);
    ribs(
        m,
        4.1,
        5.0,
        vec3(0.0, 0.0, -0.2),
        &[(0.0, 0.0, 0.26), (0.42, 0.22, 0.32), (0.92, 0.42, 0.26)],
    );
    m.block(vec3(0.0, 14.2, 0.0), vec3(10.4, 0.5, 1.4), 0.1);
    for i in 0..13 {
        dark(m);
        m.at(vec3(i as f32 * 0.76 - 4.56, 13.0, -0.35), 0.0, |m| {
            ribs(m, 0.30, 0.2, Vec3::ZERO, &[(0.0, 0.05, 0.07)])
        });
    }
    // The seam of the two leaves, and bands of iron.
    m.paint(Iron, 0x2c272c);
    m.cube(vec3(0.0, 5.0, -0.27), vec3(0.10, 10.0, 0.08));
    for y in [1.1, 9.3] {
        m.block(
            vec3(0.0, y, -0.25),
            vec3(8.0 - (y - 5.0).max(0.0) * 0.55, 0.42, 0.14),
            0.04,
        );
        for i in 0..9 {
            m.lump(
                vec3(i as f32 * 0.72 - 2.88, y, -0.15),
                Vec3::splat(0.09),
                1,
                0.0,
                false,
            );
        }
    }
    // The eye: lids of stone around a slit of light, with ribs that spread from it like roots.
    let eye = vec3(0.0, 5.4, -0.16);
    for (i, a) in ring(18) {
        black(m);
        let out = vec3(a.sin(), a.cos(), 0.0);
        let long = [2.9, 1.7, 2.3][i % 3] * if out.y.abs() > 0.8 { 1.15 } else { 1.0 };
        let around = vec3(out.y, -out.x, 0.0) * if i % 2 == 0 { 0.45 } else { -0.45 };
        thorn(
            m,
            eye + out * vec3(1.45, 0.80, 0.0),
            out * long,
            around,
            0.17,
        );
    }
    for (more, z, r) in [(0.0, 0.10, 0.17), (0.24, 0.04, 0.15), (0.45, -0.02, 0.12)] {
        dark(m);
        let lid: Vec<(Vec3, f32)> = (0..=32)
            .map(|k| {
                let (s, c) = (k as f32 / 32.0 * TAU).sin_cos();
                (
                    eye + vec3(
                        c * (1.45 + more),
                        s.signum() * s.abs().powf(1.35) * (0.62 + more),
                        z,
                    ),
                    r * (0.65 + 0.35 * s.abs()),
                )
            })
            .collect();
        m.tube(&lid, 7);
    }
    m.plain = true;
    m.paint(Stone, 0x1c181f);
    m.lump(eye - Vec3::Z * 0.06, vec3(1.35, 0.60, 0.18), 3, 0.0, false);
    m.paint(Glowing, 0xa00c10);
    m.lump(eye + Vec3::Z * 0.06, vec3(0.42, 0.44, 0.10), 2, 0.0, false);
    m.paint(Stone, 0x120e14);
    m.lump(eye + Vec3::Z * 0.12, vec3(0.09, 0.40, 0.08), 2, 0.0, false);
    m.lamp(eye + Vec3::Z * 1.6, 0xff3428, 9.0, 13.0);
}

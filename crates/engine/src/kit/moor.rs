//! A moor under a dead sky: thorned spires, leaning shards of black stone and stalks with glowing heads.

use super::brush::smooth;
use super::hall::{black, thorn};
use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "thorn-spire",
        theme: "red-moor",
        about: "Great mound of black stone that ends in long curved thorns, with glowing cracks, 22 m wide and up to 26 m high. For the haze in the background. Variants differ in shape. Make it larger with scale",
        make: spire,
    },
    Block {
        name: "black-shards",
        theme: "red-moor",
        about: "Sharp slabs of black stone that lean out of the ground, 3 m wide and up to 3 m high",
        make: shards,
    },
    Block {
        name: "ember-stalks",
        theme: "red-moor",
        about: "Thin dry stalks with small flat heads that glow like embers, 2 m wide and 0.9 m high. Variants are red, orange and pale. They stand well in tall grass",
        make: stalks,
    },
    Block {
        name: "ember-vent",
        theme: "red-moor",
        about: "Low heap of cracked black rock with heat in its joints and a red light, 1.6 m wide",
        make: vent,
    },
];

fn spire(m: &mut Maker) {
    let s = vec3(m.r(0.0, 90.0), m.r(0.0, 90.0), m.r(0.0, 90.0));
    let high = m.r(8.0, 11.0);
    // The mound: folds of stone that run together towards the top, like roots.
    let (nu, nv) = (72, 26);
    let point = |i: usize, j: usize| {
        let (a, t) = ((i % nu) as f32 / nu as f32 * TAU, j as f32 / nv as f32);
        let d = polar(1.0, a);
        let root = (a * 7.0 + s.x + 2.2 * noise(d * 2.0 + s) + t * 1.4).sin() * 0.5 + 0.5;
        let r = 10.5 * (1.0 - t).powf(1.7) + 1.5 * (1.0 - t) + 0.35;
        let r = r * (0.78 + 0.34 * noise(d * 1.6 + s) + 0.30 * root * (1.0 - 0.5 * t))
            + 0.6 * noise(d * 7.0 + Vec3::Y * t * 9.0 + s);
        let lean = vec3(
            noise(s + Vec3::Y * t * 2.0) - 0.5,
            0.0,
            noise(s + Vec3::X * t * 2.0) - 0.5,
        ) * 3.0
            * t;
        d * r + lean + Vec3::Y * (t.powf(0.85) * high - 0.8)
    };
    let normal = |i: usize, j: usize| {
        (point(i, (j + 1).min(nv)) - point(i, j.max(1) - 1))
            .cross(point(i + nu - 1, j) - point(i + 1, j))
            .normalize_or(Vec3::Y)
            * -1.0
    };
    for j in 0..nv {
        for i in 0..nu {
            let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let c = m.pick(&[0x2a2428, 0x342c30, 0x241f24]);
            m.paint(Stone, c);
            m.quad(q.map(|(i, j)| point(i, j)), q.map(|(i, j)| normal(i, j)));
        }
    }
    // Long thorns around the top that bend inwards, and shorter ones down the sides that point away.
    let crown = 5 + (m.variant % 3) as usize;
    for (i, a) in ring(crown) {
        black(m);
        let out = polar(1.0, a + m.r(-0.25, 0.25));
        let long = high * m.r(0.95, 1.55) * if i % 2 == 0 { 1.0 } else { 0.7 };
        let foot = vec3(out.x * 1.6, high * m.r(0.62, 0.78), out.z * 1.6);
        thorn(
            m,
            foot,
            Vec3::Y * long + out * long * 0.42,
            -out * long * 0.55,
            long * 0.062,
        );
    }
    for i in 0..16 {
        black(m);
        let t = m.r(0.08, 0.62);
        let u = (m.r(0.0, 1.0) * nu as f32) as usize;
        let foot = point(u, (t * nv as f32) as usize);
        let out = vec3(foot.x, 0.0, foot.z).normalize_or(Vec3::X);
        let long = m.r(2.0, 5.4) * (1.0 - 0.3 * t);
        let rise = m.r(0.35, 0.9);
        thorn(
            m,
            foot - out * 0.4,
            out * long * 0.8 + Vec3::Y * long * rise,
            Vec3::Y * long * if i % 3 == 0 { -0.15 } else { 0.30 },
            long * 0.075,
        );
    }
    // Heat in the cracks.
    for i in 0..9 {
        let u = i * nu / 9 + 2;
        let from = 3 + (m.r(0.0, 1.0) * 8.0) as usize;
        m.paint(Glowing, 0x9c1a0c);
        let path: Vec<(Vec3, f32)> = (0..6)
            .map(|k| {
                let j = (from + k * 2).min(nv - 1);
                let p = point(u + (k * 7 + i) % 3, j);
                let n = normal(u, j);
                (
                    p + n * 0.02,
                    0.09 * smooth(0.0, 1.0, k as f32) * smooth(5.0, 3.5, k as f32) + 0.012,
                )
            })
            .collect();
        m.tube(&path, 5);
    }
}

fn shards(m: &mut Maker) {
    let count = 3 + (m.variant - 1) % 3 * 2;
    for i in 0..count {
        black(m);
        m.vary(0.08);
        let a = i as f32 * 2.4 + m.r(-0.4, 0.4);
        let foot = polar(0.55 * (i as f32).sqrt(), a);
        let (high, wide, thick) = (
            m.r(1.3, 3.0) * (1.0 - 0.09 * i as f32),
            m.r(0.45, 0.95),
            m.r(0.12, 0.26),
        );
        let lean = Quat::from_euler(
            glam::EulerRot::YXZ,
            m.r(0.0, TAU),
            m.r(0.15, 0.55),
            m.r(-0.2, 0.2),
        );
        // A slab that has split along slanting lines.
        let (l, r, cut) = (m.r(-0.45, -0.1), m.r(0.25, 0.75), m.r(0.45, 0.75));
        let outline = [
            vec2(-wide * 0.5, -0.5),
            vec2(wide * 0.5, -0.5),
            vec2(wide * 0.52, high * cut),
            vec2(wide * 0.5 * r, high * 0.86),
            vec2(wide * 0.5 * l, high),
            vec2(-wide * 0.56, high * cut * 0.8),
        ];
        m.turned(foot, lean, |m| m.plate(&outline, Vec3::ZERO, thick));
    }
    for i in 0..7 {
        black(m);
        let (r, size) = (m.r(0.8, 1.5), m.r(0.06, 0.22));
        m.lump(
            polar(r, i as f32 * 1.7) + Vec3::Y * size * 0.3,
            Vec3::splat(size),
            1,
            0.35,
            true,
        );
    }
}

fn vent(m: &mut Maker) {
    // Heat that shows between the stones, below them.
    m.paint(Glowing, 0x7c1006);
    m.lump(Vec3::Y * 0.02, vec3(0.52, 0.16, 0.52), 2, 0.25, false);
    for i in 0..15 {
        black(m);
        let ring = i / 6;
        let a = i as f32 * 2.4 + m.r(-0.25, 0.25);
        let r = [0.20, 0.46, 0.76][ring.min(2)] * m.r(0.9, 1.1);
        let size = m.r(0.13, 0.24) * if ring == 2 { 0.75 } else { 1.0 };
        let y = [0.17, 0.12, 0.03][ring.min(2)];
        let turn = Quat::from_euler(glam::EulerRot::YXZ, a, m.r(-0.5, 0.5), m.r(-0.4, 0.4));
        m.turned(polar(r, a) + Vec3::Y * y, turn, |m| {
            m.lump(
                Vec3::ZERO,
                vec3(size, size * 0.72, size * 0.9),
                1,
                0.30,
                true,
            )
        });
    }
    for i in 0..3 {
        black(m);
        let out = polar(1.0, i as f32 * 2.1 + m.r(-0.4, 0.4));
        let long = m.r(0.5, 1.0);
        thorn(
            m,
            out * 0.35,
            Vec3::Y * long + out * long * 0.5,
            -out * long * 0.12,
            long * 0.10,
        );
    }
    m.lamp(Vec3::Y * 0.5, 0xff3c18, 6.0, 5.5);
}

fn stalks(m: &mut Maker) {
    let (stem, glow) = m.choose(&[
        (0x5a2a22, 0x640a08),
        (0x5a3a22, 0x7c2c04),
        (0x5a4a44, 0x8c6a5c),
    ]);
    for i in 0..11 {
        let p = polar(
            1.0 * ((i as f32 + 0.4) / 11.0).sqrt(),
            i as f32 * 2.4 + m.r(-0.5, 0.5),
        );
        let high = m.r(0.55, 0.92);
        let lean = vec3(m.r(-0.14, 0.14), 0.0, m.r(-0.14, 0.14));
        let top = p + lean + Vec3::Y * high;
        m.leaf_paint(stem);
        m.tube(
            &[
                (p - Vec3::Y * 0.05, 0.0055),
                (p + lean * 0.35 + Vec3::Y * high * 0.55, 0.0042),
                (top, 0.0030),
            ],
            4,
        );
        // Side twigs with the smallest heads.
        for _ in 0..2 {
            let from = p + lean * 0.4 + Vec3::Y * high * m.r(0.55, 0.8);
            let end = from + polar(m.r(0.05, 0.10), m.r(0.0, TAU)) + Vec3::Y * m.r(0.06, 0.13);
            m.leaf_paint(stem);
            m.tube(&[(from, 0.0030), (end, 0.0018)], 3);
            m.paint(Glowing, glow);
            m.lump(end, vec3(0.011, 0.006, 0.011), 1, 0.1, false);
        }
        m.paint(Glowing, glow);
        let wide = m.r(0.020, 0.036);
        m.at(top, 0.0, |m| {
            m.lathe(
                &[
                    (0.0, -0.004),
                    (wide * 0.55, 0.002),
                    (wide, 0.010),
                    (wide * 0.7, 0.015),
                    (0.0, 0.017),
                ],
                8,
            )
        });
    }
}

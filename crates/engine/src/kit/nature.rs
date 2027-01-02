//! Trees, plants, rocks and hills.

use super::plants::bark;
use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "oak-tree",
        theme: "nature",
        about: "Broad leafy tree with single leaves on many boughs, 7 to 8 m. Variants 1 to 5 are green, autumn gold, light green, autumn red and blossom",
        make: broad_oak,
    },
    Block {
        name: "simple-tree",
        theme: "nature",
        about: "Round, simple tree for low-poly and cartoon games, 6 to 8 m. Variants 1 to 5 are green, gold, light green, red and blossom",
        make: oak,
    },
    Block {
        name: "simple-mountain",
        theme: "nature",
        about: "Far mountain of plain faces for low-poly games, 70 m wide",
        make: mountain,
    },
    Block {
        name: "pine-tree",
        theme: "nature",
        about: "Tall pine with hanging boughs of needles, 8 to 12 m. Variants are deep green, blue green and with snow",
        make: pine,
    },
    Block {
        name: "birch-tree",
        theme: "nature",
        about: "Slim white birch with small leaves, 8 m. Variants are light green, golden and deep green",
        make: slim_birch,
    },
    Block {
        name: "palm-tree",
        theme: "nature",
        about: "Bent palm with coconuts, 6 m",
        make: palm,
    },
    Block {
        name: "dead-tree",
        theme: "nature",
        about: "Bare twisted tree, for swamps, horror and winter",
        make: dead_tree,
    },
    Block {
        name: "bush",
        theme: "nature",
        about: "Leafy bush with single leaves on thin twigs, 1.4 m. Variants are green, golden, light green, autumn red and blossom",
        make: bush,
    },
    Block {
        name: "hedge",
        theme: "nature",
        about: "Trimmed hedge, 3 m long. Put them end to end",
        make: hedge,
    },
    Block {
        name: "grass",
        theme: "nature",
        about: "Patch of tall grass, 1.6 m wide. Scatter many",
        make: grass,
    },
    Block {
        name: "flowers",
        theme: "nature",
        about: "Patch of wild flowers and grass",
        make: flowers,
    },
    Block {
        name: "reeds",
        theme: "nature",
        about: "Reeds for the edge of water",
        make: reeds,
    },
    Block {
        name: "fern",
        theme: "nature",
        about: "Fern for the floor of a forest",
        make: fern,
    },
    Block {
        name: "mushrooms",
        theme: "nature",
        about: "Group of mushrooms. Even variants glow",
        make: mushrooms,
    },
    Block {
        name: "hill",
        theme: "nature",
        about: "Rounded grassy hill, 40 m wide, for the background",
        make: hill,
    },
    Block {
        name: "log",
        theme: "nature",
        about: "Fallen mossy trunk",
        make: log,
    },
    Block {
        name: "stump",
        theme: "nature",
        about: "Tree stump with rings and roots",
        make: stump,
    },
    Block {
        name: "campfire",
        theme: "nature",
        about: "Burning campfire with stones and light",
        make: campfire,
    },
    Block {
        name: "crystals",
        theme: "nature",
        about: "Group of glowing crystals with light, for caves and magic places",
        make: crystals,
    },
    Block {
        name: "cactus",
        theme: "nature",
        about: "Tall cactus with arms, for deserts",
        make: cactus,
    },
];

const GREENS: [&[u32]; 5] = [
    &[0x22401a, 0x35601f, 0x4c7d2a, 0x6a9a36, 0x8ab648],
    &[0x6a3c12, 0x9a5a18, 0xc27c22, 0xdc9c34, 0xeec052],
    &[0x3a5a1c, 0x587f2a, 0x7ba23a, 0x9cc04c, 0xbcd86a],
    &[0x5a1c14, 0x8a2c1a, 0xb04424, 0xcc6030, 0xe08446],
    &[0x8a4a64, 0xc07898, 0xe09cb8, 0xf2bcd0, 0xfcdce6],
];

/// A trunk that splits. Returns where the branches end.
fn trunk(m: &mut Maker, height: f32, radius: f32, arms: usize, spread: f32) -> Vec<Vec3> {
    let lean = vec3(m.r(-0.3, 0.3), 0.0, m.r(-0.3, 0.3));
    let at = |t: f32| lean * t * t + Vec3::Y * height * t;
    m.tube(
        &[
            (vec3(0.0, -0.2, 0.0), radius * 1.9),
            (at(0.04), radius * 1.45),
            (at(0.15), radius * 1.05),
            (at(0.5), radius * 0.85),
            (at(1.0), radius * 0.6),
        ],
        10,
    );
    for (_, a) in ring(5) {
        let a = a + m.r(-0.3, 0.3);
        m.tube(
            &[
                (vec3(0.0, 0.3, 0.0), radius * 0.6),
                (polar(radius * 1.8, a) + Vec3::Y * 0.08, radius * 0.4),
                (polar(radius * 3.2, a) - Vec3::Y * 0.12, radius * 0.15),
            ],
            6,
        );
    }
    let mut tips = vec![at(1.0) + Vec3::Y * spread * 0.55];
    for (_, a) in ring(arms) {
        let a = a + m.r(-0.35, 0.35);
        let from = at(m.r(0.68, 1.0));
        let end = from + polar(spread * m.r(0.75, 1.05), a) + Vec3::Y * spread * m.r(0.25, 0.75);
        let mid = (from + end) * 0.5 + Vec3::Y * spread * 0.12;
        m.tube(
            &[
                (from, radius * 0.55),
                (mid, radius * 0.36),
                (end, radius * 0.16),
            ],
            7,
        );
        tips.push(end);
    }
    m.tube(&[(at(1.0), radius * 0.6), (tips[0], radius * 0.2)], 7);
    tips
}

const LEAVES: [&[u32]; 5] = [
    &[0x24401c, 0x3a6426, 0x5a8c34, 0x86b248, 0xb8d470],
    &[0x6a4a1c, 0xa07424, 0xcc9a30, 0xe8bc4c, 0xf8de8c],
    &[0x3c5c20, 0x5c8a30, 0x86b440, 0xaed25c, 0xd6ec90],
    &[0x48141a, 0x7c2420, 0xb03c2c, 0xd86a3c, 0xf0a060],
    &[0x9a5a78, 0xc8809c, 0xe6a6be, 0xf6c8d8, 0xffe6ee],
];

fn broad_oak(m: &mut Maker) {
    let leaves = m.choose(&LEAVES);
    let high = m.r(2.0, 2.7);
    ruins::broadleaf(m, leaves, bark(0x84705e, 0.35), high, 1.0, 11);
}

fn slim_birch(m: &mut Maker) {
    let leaves = m.choose(&[LEAVES[2], LEAVES[1], LEAVES[0]]);
    let high = m.r(3.6, 4.3);
    ruins::broadleaf(m, leaves, white_bark(), high, 0.62, 7);
}

fn bush(m: &mut Maker) {
    let sheet = m.sheet(ruins::twigs(m.choose(&LEAVES)));
    let trunk = m.sheet(bark(0x6e5c4c, 0.2));
    let heart = Vec3::Y * 0.35;
    for (i, a) in ring(11) {
        let far = if i % 2 == 0 {
            m.r(0.50, 0.68)
        } else {
            m.r(0.15, 0.40)
        };
        let end = polar(far, a + m.r(-0.3, 0.3))
            + Vec3::Y
                * if i % 2 == 0 {
                    m.r(0.30, 0.60)
                } else {
                    m.r(0.65, 0.95)
                };
        m.bough(
            trunk,
            &[
                (polar(0.05, a), 0.022),
                (end * 0.55 + Vec3::Y * 0.06, 0.014),
                (end, 0.006),
            ],
            4,
        );
        for t in [0.45, 0.75, 1.0] {
            ruins::spray(
                m,
                sheet,
                end * t,
                (end - heart).normalize_or(Vec3::Y),
                heart,
                6,
                0.40,
            );
        }
    }
}

/// Four boughs of a pine as seen from above, the last two for the shade.
fn needles(kind: usize) -> crate::surface::Surface {
    use super::brush::{Canvas, hex, luck, smooth};
    let c: [Vec3; 3] = [
        [0x16301f, 0x2c5a34, 0x6c9a4e],
        [0x18343a, 0x2e5c58, 0x7aa690],
        [0x16301f, 0x2c5a34, 0x6c9a4e],
    ][kind]
        .map(hex);
    super::plants::once(format!("needles {kind}"), || {
        let mut a = Canvas::new(1024, c[0]);
        a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
        for q in 0..4 {
            let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
            let tone = [1.0, 0.88, 0.60, 0.40][q as usize];
            let foot = low + vec2(0.25, 0.490);
            // The bough itself, and side twigs that get shorter towards its end.
            let mut twigs = vec![(foot, vec2(0.0, -1.0), 0.46)];
            for t in 0..13 {
                let r = |k: i32| luck(t * 67 + k * 419 + q * 2609);
                let s = 0.10 + 0.80 * t as f32 / 13.0;
                let side = if t % 2 == 0 { 1.0 } else { -1.0 };
                let way = vec2(side * (0.80 + 0.2 * r(1)), -0.62 - 0.25 * r(2)).normalize();
                twigs.push((
                    foot + vec2(0.0, -0.46 * s),
                    way,
                    0.23 * (1.08 - s) * (0.8 + 0.4 * r(3)) + 0.02,
                ));
            }
            for (t, (from, way, long)) in twigs.into_iter().enumerate() {
                let count = (long * 520.0) as i32;
                for k in 0..count {
                    let r = |n: i32| luck(k * 29 + t as i32 * 1013 + n * 337 + q * 6007);
                    let s = (k as f32 + r(1)) / count as f32;
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let out = (way + way.perp() * side * (0.55 + 0.45 * r(2)) + vec2(0.0, 0.16))
                        .normalize();
                    let place = from + way * long * s;
                    let l = 0.030 * (1.0 - 0.45 * s) * (0.7 + 0.5 * r(3));
                    let end = place + out * l;
                    if end.x < low.x + 0.015 || end.x > low.x + 0.485 || end.y < low.y + 0.012 {
                        continue;
                    }
                    let light = tone * (0.35 + 0.65 * r(4));
                    let mut color = if light < 0.5 {
                        c[0].lerp(c[1], light * 2.0)
                    } else {
                        c[1].lerp(c[2], light * 2.0 - 1.0)
                    };
                    if kind == 2 && r(5) < 0.62 * tone {
                        color = vec3(0.90, 0.93, 0.98) * (0.75 + 0.25 * r(6));
                    }
                    a.stamp(place.min(end) - 0.003, place.max(end) + 0.003, |p| {
                        let u = ((p - place).dot(out) / l).clamp(0.0, 1.0);
                        let d = (p - place - out * l * u).length();
                        (
                            color,
                            smooth(0.0024 * (1.0 - 0.6 * u), 0.0010 * (1.0 - 0.6 * u), d),
                        )
                    });
                }
                a.stamp(
                    (from).min(from + way * long) - 0.004,
                    from.max(from + way * long) + 0.004,
                    |p| {
                        let u = ((p - from).dot(way) / long).clamp(0.0, 1.0);
                        (
                            hex(0x4a3828),
                            smooth(
                                0.0030 * (1.0 - 0.7 * u),
                                0.0014 * (1.0 - 0.7 * u),
                                (p - from - way * long * u).length(),
                            ) * 0.9,
                        )
                    },
                );
            }
        }
        super::plants::leaf_surface("Needles", a, [0.40, 0.50, 0.58], 0.10)
    })
}

fn pine(m: &mut Maker) {
    let h = m.r(8.0, 12.0);
    let kind = m.choose(&[0, 1, 2]);
    let sheet = m.sheet(needles(kind));
    let trunk = m.sheet(bark(0x6e5644, 0.25));
    let lean = vec3(m.r(-0.2, 0.2), 0.0, m.r(-0.2, 0.2));
    m.bough(
        trunk,
        &[
            (vec3(0.0, -0.3, 0.0), 0.36),
            (vec3(0.0, 0.4, 0.0), 0.24),
            (lean + Vec3::Y * h * 0.6, 0.13),
            (lean * 1.4 + Vec3::Y * h, 0.02),
        ],
        9,
    );
    let rows = (h * 2.3) as usize;
    for j in 0..rows {
        let t = j as f32 / rows as f32;
        let y = h * 0.13 + t * h * 0.87;
        // Not an even cone: some rows reach further than others.
        let reach = ((1.0 - t).powf(0.80) * h * 0.25 + 0.25) * m.r(0.78, 1.12);
        let n = (reach * 3.2) as usize + 4;
        for (_, a) in ring(n) {
            let a = a + m.r(-0.35, 0.35) + j as f32 * 1.1;
            let (d, r) = (polar(1.0, a), reach * m.r(0.75, 1.12));
            let foot = lean * t + Vec3::Y * (y + m.r(-0.12, 0.12)) + d * 0.05;
            // It rises at first and then hangs under its own weight.
            let tip = foot + d * r + Vec3::Y * r * (m.r(-0.50, -0.22) + 0.35 * t);
            let along = tip - foot;
            let side = along.cross(Vec3::Y).normalize_or(Vec3::X) * r * m.r(0.42, 0.55);
            let roll = Vec3::Y * r * m.r(-0.10, 0.10);
            let under = m.r(0.0, 1.0) > 0.45 + 0.4 * t;
            let q = if under {
                2 + m.chance(0.4) as u32
            } else {
                m.chance(0.5) as u32
            };
            let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
            let p = [
                foot - side - roll,
                foot + side + roll,
                tip + side + roll,
                tip - side - roll,
            ];
            let n = p.map(|p| {
                ((p - lean * t - Vec3::Y * (y - reach * 0.6)).normalize_or(Vec3::Y)
                    + Vec3::Y * 0.35)
                    .normalize()
            });
            m.card(sheet, p, n, low, low + 0.5);
        }
    }
}

/// Smooth pale bark with short dark lines across it.
fn white_bark() -> crate::surface::Surface {
    use super::brush::{Canvas, cloud, luck, smooth};
    super::plants::once("birch bark".into(), || {
        let mut c = Canvas::new(1024, vec3(0.86, 0.84, 0.80));
        c.all(|p| {
            let base = vec3(0.88, 0.86, 0.82) * (0.86 + 0.16 * cloud(p * vec2(6.0, 40.0), 3));
            let mut dark = 0.0f32;
            for k in 0..46 {
                let r = |n: i32| luck(k * 71 + n * 389);
                let q = vec2(
                    (p.x - r(1) + 0.5).rem_euclid(1.0) - 0.5,
                    (p.y - r(2) + 0.5).rem_euclid(1.0) - 0.5,
                );
                let (long, thin) = (0.03 + 0.12 * r(3) * r(3), 0.0035 + 0.007 * r(4));
                dark = dark.max(smooth(1.0, 0.55, (q / vec2(long, thin)).length()));
            }
            let knot = smooth(0.80, 0.88, cloud(p * vec2(5.0, 7.0), 9));
            (
                base.lerp(vec3(0.10, 0.09, 0.09), (dark.max(knot) * 0.9).min(1.0)),
                1.0,
            )
        });
        let mut f = Canvas::new(64, vec3(0.5, 0.5, 0.78));
        f.change(Vec2::ZERO, Vec2::ONE, |_, o| o[3] = 1.0);
        let info = crate::surface::Info {
            about: "Birch bark".into(),
            tile: 1.0,
            normal_strength: 0.0,
            ..Default::default()
        };
        crate::surface::Surface {
            info,
            color: Some(c.picture()),
            fine: Some(f.picture()),
            extra: None,
            living: None,
        }
    })
}

fn oak(m: &mut Maker) {
    let colors = m.choose(&GREENS);
    let height = m.r(2.3, 3.1);
    m.paint(Stone, 0x6b5442);
    let tips = trunk(m, height, m.variant as f32 % 3.0 * 0.03 + 0.24, 6, 1.75);
    for (i, p) in tips.into_iter().enumerate() {
        let r = if i == 0 {
            m.r(1.5, 1.75)
        } else {
            m.r(1.05, 1.4)
        };
        m.crown(
            p,
            vec3(r, r * 0.8, r),
            if i == 0 { 480 } else { 330 },
            0.42,
            colors,
        );
    }
}

fn palm(m: &mut Maker) {
    let (bend, h) = (m.r(0.8, 1.8), m.r(5.0, 6.4));
    let at = |t: f32| vec3(bend * t * t, h * t, 0.0);
    for i in 0..22 {
        let t = i as f32 / 22.0;
        m.paint(Walnut, 0x9a7c58);
        m.vary(0.12);
        let r = 0.2 - t * 0.09 + if i == 0 { 0.06 } else { 0.0 };
        m.tube(
            &[
                (at(t) - Vec3::Y * 0.05, r * 0.88),
                (at(t + 1.0 / 22.0), r * 1.08),
            ],
            9,
        );
    }
    let top = at(1.0);
    for (_, a) in ring(4) {
        m.paint(Walnut, 0x5a3c22);
        m.lump(
            top + polar(0.2, a) - Vec3::Y * 0.15,
            Vec3::splat(0.13),
            1,
            0.05,
            false,
        );
    }
    for (i, a) in ring(13) {
        let a = a + m.r(-0.2, 0.2);
        let (d, len, up) = (
            polar(1.0, a),
            m.r(2.0, 2.7),
            if i % 2 == 0 { 0.75 } else { 0.25 },
        );
        let p = |t: f32| top + d * len * t + Vec3::Y * (up * t * 1.6 - t * t * 1.9);
        let side = d.cross(Vec3::Y);
        for k in 0..15 {
            let t = 0.08 + k as f32 / 15.0 * 0.92;
            for s in [-1.0, 1.0] {
                let c = m.pick(&[0x3f7a2e, 0x4f8f36, 0x66a644]);
                m.leaf_paint(c);
                let l = 0.62 * (1.0 - (t - 0.35).abs()).max(0.2);
                let along = (side * s + d * 0.55 - Vec3::Y * 0.45).normalize();
                m.leaf(
                    p(t) + along * l * 0.5,
                    along,
                    Vec3::Y,
                    l,
                    0.1,
                    (Vec3::Y + d * 0.4).normalize(),
                );
            }
        }
        m.leaf_paint(0x7a8a3a);
        m.tube(
            &[
                (p(0.0), 0.035),
                (p(0.35), 0.028),
                (p(0.7), 0.02),
                (p(1.0), 0.006),
            ],
            5,
        );
    }
}

fn dead_tree(m: &mut Maker) {
    fn grow(m: &mut Maker, from: Vec3, dir: Vec3, len: f32, r: f32, depth: usize) {
        let kink = vec3(m.r(-0.5, 0.5), m.r(-0.1, 0.3), m.r(-0.5, 0.5));
        let mid = from + dir * len * 0.5;
        let d2 = (dir + kink).normalize();
        let end = mid + d2 * len * 0.5;
        m.tube(
            &[
                (from, r),
                (mid, r * 0.78),
                (end, r * if depth == 0 { 0.12 } else { 0.55 }),
            ],
            if depth > 1 { 8 } else { 5 },
        );
        if depth > 0 {
            for i in 0..3 {
                let side = vec3(m.r(-1.0, 1.0), m.r(-0.05, 0.7), m.r(-1.0, 1.0));
                let at = if i == 0 {
                    end
                } else {
                    mid + (end - mid) * m.r(0.1, 0.9)
                };
                let l = len * m.r(0.55, 0.78);
                grow(m, at, (d2 * 0.6 + side).normalize(), l, r * 0.5, depth - 1);
            }
        }
    }
    m.paint(Stone, 0x574d44);
    for (_, a) in ring(6) {
        m.tube(
            &[
                (vec3(0.0, 0.45, 0.0), 0.16),
                (polar(0.4, a) + Vec3::Y * 0.08, 0.1),
                (polar(0.85, a + 0.2) - Vec3::Y * 0.1, 0.03),
            ],
            6,
        );
    }
    m.tube(
        &[(vec3(0.0, -0.1, 0.0), 0.36), (vec3(0.0, 0.5, 0.0), 0.25)],
        9,
    );
    let lean = vec3(m.r(-0.25, 0.25), 1.0, m.r(-0.25, 0.25)).normalize();
    grow(m, vec3(0.0, 0.45, 0.0), lean, 2.4, 0.25, 4);
}

fn hedge(m: &mut Maker) {
    m.leaf_paint(0x22401a);
    m.block(vec3(0.0, 0.55, 0.0), vec3(2.95, 1.1, 0.6), 0.08);
    for _ in 0..1500 {
        let c = m.pick(&GREENS[0][1..]);
        m.leaf_paint(c);
        m.vary(0.12);
        let (d, p) = match (m.r(0.0, 1.0) * 5.0) as u32 {
            0 | 1 => {
                let s = m.pick(&[-1.0, 1.0]);
                (
                    Vec3::Z * s,
                    vec3(m.r(-1.48, 1.48), m.r(0.05, 1.1), s * 0.32),
                )
            }
            2 | 3 => (Vec3::Y, vec3(m.r(-1.48, 1.48), 1.12, m.r(-0.3, 0.3))),
            _ => {
                let s = m.pick(&[-1.0, 1.0]);
                (Vec3::X * s, vec3(s * 1.48, m.r(0.05, 1.1), m.r(-0.3, 0.3)))
            }
        };
        let tilt = vec3(m.r(-0.6, 0.6), m.r(-0.4, 0.6), m.r(-0.6, 0.6));
        m.leaf(
            p,
            (d.any_orthonormal_vector() + tilt).normalize(),
            (d + tilt * 0.5).normalize(),
            0.15,
            0.09,
            d,
        );
    }
}

fn blades(m: &mut Maker, count: usize, radius: f32, high: (f32, f32), wide: f32, colors: &[u32]) {
    for i in 0..count {
        let r = radius * ((i as f32 + 0.5) / count as f32).sqrt();
        let p = polar(r, i as f32 * 2.4 + m.r(-0.4, 0.4));
        let h = m.r(high.0, high.1) * (1.15 - r / radius * 0.5);
        let c = m.pick(colors);
        m.leaf_paint(c);
        m.vary(0.12);
        let tip = p + vec3(m.r(-0.45, 0.45) * h, h, m.r(-0.45, 0.45) * h);
        m.blade(p, tip, wide);
    }
}

fn grass(m: &mut Maker) {
    let colors: &[u32] = m.choose::<&[u32]>(&[
        &[0x47702a, 0x5a8632, 0x71a03e, 0x86b04c],
        &[0x8a8a3c, 0xa09c48, 0xb8ac58],
        &[0x3a6430, 0x4c7a3a, 0x629248],
    ]);
    blades(m, 230, 0.8, (0.22, 0.46), 0.035, colors);
}

fn flowers(m: &mut Maker) {
    blades(
        m,
        120,
        0.75,
        (0.15, 0.32),
        0.03,
        &[0x47702a, 0x5a8632, 0x71a03e],
    );
    let kinds: [u32; 5] = m.choose(&[
        [0xf2f2ea, 0xf4d23c, 0xe8506a, 0xf2f2ea, 0xf4d23c],
        [0x7a5ad0, 0x9a7ae0, 0xc8b0f4, 0x5a78e0, 0x7a5ad0],
        [0xe84a34, 0xf07a3c, 0xf4b83c, 0xe84a34, 0xf2ece0],
    ]);
    for i in 0..34 {
        let p = polar(0.75 * ((i as f32 + 0.5) / 34.0).sqrt(), i as f32 * 2.4);
        let h = m.r(0.28, 0.5);
        let top = p + vec3(m.r(-0.06, 0.06), h, m.r(-0.06, 0.06));
        m.leaf_paint(0x4c7a34);
        m.blade(p, top, 0.02);
        let c = m.pick(&kinds);
        let turn = m.r(0.0, TAU);
        for (_, a) in ring(6) {
            m.leaf_paint(c);
            m.vary(0.08);
            let d = polar(1.0, a + turn) + Vec3::Y * 0.35;
            m.leaf(
                top + d * 0.035,
                d.normalize(),
                Vec3::Y,
                0.075,
                0.045,
                Vec3::Y,
            );
        }
        m.leaf_paint(0xf0c030);
        m.lump(
            top + Vec3::Y * 0.012,
            vec3(0.018, 0.012, 0.018),
            0,
            0.0,
            false,
        );
    }
}

fn reeds(m: &mut Maker) {
    blades(
        m,
        110,
        0.7,
        (0.9, 1.6),
        0.03,
        &[0x5a7a34, 0x6e8a3e, 0x8a9a4c],
    );
    for i in 0..14 {
        let p = polar(m.r(0.05, 0.6), i as f32 * 2.4);
        let h = m.r(1.3, 1.8);
        m.leaf_paint(0x7a8a48);
        m.tube(&[(p, 0.01), (p + Vec3::Y * h, 0.007)], 4);
        m.leaf_paint(0x5a3820);
        m.at(p + Vec3::Y * (h - 0.05), 0.0, |m| {
            m.lathe(&[(0.0, 0.0), (0.028, 0.02), (0.028, 0.2), (0.0, 0.23)], 7)
        });
    }
}

fn fern(m: &mut Maker) {
    for (_, a) in ring(11) {
        let a = a + m.r(-0.2, 0.2);
        let (d, len) = (polar(1.0, a), m.r(0.6, 0.9));
        let p = |t: f32| d * len * t + Vec3::Y * (t * 0.85 - t * t * 0.7) * len;
        let side = d.cross(Vec3::Y);
        for k in 0..12 {
            let t = 0.12 + k as f32 / 12.0 * 0.88;
            for s in [-1.0, 1.0] {
                let c = m.pick(&[0x3a6a2a, 0x4c8034, 0x5f9640]);
                m.leaf_paint(c);
                let l = 0.26 * (1.05 - t);
                let along = (side * s + d * 0.5).normalize();
                m.leaf(p(t) + along * l * 0.5, along, Vec3::Y, l, 0.055, Vec3::Y);
            }
        }
    }
}

fn mushrooms(m: &mut Maker) {
    let glows = m.variant % 2 == 0;
    let cap = m.choose(&[0xc8321e, 0x3ce0c8, 0xa8703c, 0x8a5cff]);
    for i in 0..7 {
        let k = if i == 0 { 1.0 } else { m.r(0.35, 0.7) };
        let p = if i == 0 {
            Vec3::ZERO
        } else {
            polar(m.r(0.2, 0.42), i as f32 * 1.1)
        };
        let lean = Quat::from_euler(glam::EulerRot::XYZ, m.r(-0.2, 0.2), 0.0, m.r(-0.2, 0.2));
        m.turned(p, lean, |m| {
            m.paint(Plaster, 0xe8dcc4);
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.05 * k, 0.0),
                    (0.032 * k, 0.12 * k),
                    (0.03 * k, 0.3 * k),
                    (0.0, 0.3 * k),
                ],
                9,
            );
            m.paint(if glows { Glowing } else { Polymer }, cap);
            m.lathe(
                &[
                    (0.0, 0.27 * k),
                    (0.15 * k, 0.25 * k),
                    (0.17 * k, 0.28 * k),
                    (0.14 * k, 0.36 * k),
                    (0.07 * k, 0.42 * k),
                    (0.0, 0.43 * k),
                ],
                14,
            );
            m.paint(Plain, 0xf4ecdc);
            for (j, a) in ring(6) {
                let r = if j % 2 == 0 { 0.09 } else { 0.125 } * k;
                m.lump(
                    polar(r, a) + Vec3::Y * (0.415 - r / k * 0.55 + 0.002) * k,
                    vec3(0.016, 0.009, 0.016) * k,
                    0,
                    0.0,
                    false,
                );
            }
        });
    }
    if glows {
        m.lamp(vec3(0.0, 0.6, 0.0), cap, 2.5, 5.0);
    }
}

/// Ground pushed up from below, as a grid of triangles. `height` gives metres for a place from -1 to 1.
fn ground(
    m: &mut Maker,
    half: f32,
    cells: usize,
    height: impl Fn(Vec2) -> f32,
    color: impl Fn(&mut Maker, f32, f32),
) {
    let at = |i: usize, j: usize| {
        let p = vec2(i as f32, j as f32) / cells as f32 * 2.0 - 1.0;
        vec3(p.x * half, height(p), p.y * half)
    };
    let slope = |i: usize, j: usize| {
        let p = vec2(i as f32, j as f32) / cells as f32 * 2.0 - 1.0;
        let e = 1.0 / cells as f32;
        vec3(
            height(p - Vec2::X * e) - height(p + Vec2::X * e),
            2.0 * e * half,
            height(p - Vec2::Y * e) - height(p + Vec2::Y * e),
        )
        .normalize()
    };
    for i in 0..cells {
        for j in 0..cells {
            for t in [
                [(i, j), (i, j + 1), (i + 1, j + 1)],
                [(i, j), (i + 1, j + 1), (i + 1, j)],
            ] {
                let p = t.map(|(i, j)| at(i, j));
                if p.iter().all(|p| p.y < -0.3) {
                    continue;
                }
                let n = t.map(|(i, j)| slope(i, j));
                color(
                    m,
                    (p[0].y + p[1].y + p[2].y) / 3.0,
                    (n[0].y + n[1].y + n[2].y) / 3.0,
                );
                m.tri(p, n);
            }
        }
    }
}

fn mountain(m: &mut Maker) {
    let s = vec3(m.r(0.0, 90.0), 0.0, m.r(0.0, 90.0));
    let top = m.r(26.0, 36.0);
    let rough = |p: Vec2| {
        let q = vec3(p.x, 0.0, p.y);
        let ridge = |k: f32| 1.0 - (noise(q * k + s) * 2.0 - 1.0).abs();
        ridge(2.2) * 0.5 + ridge(4.7) * 0.28 + ridge(10.0) * 0.14 + ridge(21.0) * 0.08
    };
    ground(
        m,
        35.0,
        80,
        |p| {
            let d = (1.0 - p.length() * 1.02).max(-0.05);
            d.max(0.0).powf(1.15) * top * (0.35 + rough(p) * 0.95)
                - if d <= 0.0 { 1.0 } else { 0.0 }
        },
        |m, y, up| {
            let k = m.r(-0.04, 0.04);
            let t = y / top + k;
            if t > 0.52 && up > 0.5 {
                m.paint(Plain, 0xe8eef4)
            } else if t < 0.22 && up > 0.62 {
                m.paint(Grass, 0x4c6a3a)
            } else {
                m.paint(Stone, 0x6e6a68)
            }
            m.vary(0.07);
        },
    );
}

fn hill(m: &mut Maker) {
    let s = vec3(m.r(0.0, 90.0), 0.0, m.r(0.0, 90.0));
    let top = m.r(5.0, 9.0);
    ground(
        m,
        20.0,
        40,
        |p| {
            let d = (1.0 - p.length_squared()).max(0.0);
            d * d * top * (0.7 + 0.6 * noise(vec3(p.x, 0.0, p.y) * 2.5 + s))
                - if d <= 0.0 { 1.0 } else { 0.0 }
        },
        |m, _, _| {
            m.paint(Grass, 0x5c8038);
        },
    );
    let leaves = m.sheet(ruins::twigs(LEAVES[0]));
    for i in 0..14 {
        let p = polar(m.r(3.0, 12.0), i as f32 * 2.4);
        let d = 1.0 - (p / 20.0).length_squared();
        let y = d * d * top * 0.95;
        let r = m.r(0.9, 1.6);
        let heart = p + Vec3::Y * (y + r * 0.4);
        for _ in 0..12 {
            let d = vec3(m.r(-1.0, 1.0), m.r(0.0, 1.2), m.r(-1.0, 1.0)).normalize_or(Vec3::Y);
            ruins::spray(m, leaves, heart + d * r * 0.6, d, heart, 3, r * 0.9);
        }
    }
}

fn log(m: &mut Maker) {
    let (len, r) = (m.r(2.4, 3.4), 0.3);
    m.paint(Stone, 0x5e4c3c);
    m.grain(Vec3::X);
    let path: Vec<(Vec3, f32)> = (0..7)
        .map(|i| {
            let t = i as f32 / 6.0;
            (
                vec3((t - 0.5) * len, r * 0.85, (t * 4.0).sin() * 0.05),
                r * (1.0 + m.r(-0.06, 0.08) - t * 0.12),
            )
        })
        .collect();
    m.tube(&path, 14);
    for (x, s) in [(-0.5, -1.0), (0.5, 1.0f32)] {
        m.paint(Walnut, 0xc49a68);
        let rr = if s < 0.0 { path[0].1 } else { path[6].1 };
        m.turned(
            vec3(x * len, r * 0.85, path[if s < 0.0 { 0 } else { 6 }].0.z),
            Quat::from_rotation_z(-s * PI * 0.5),
            |m| m.lathe(&[(rr, -0.01), (rr * 0.9, 0.02), (0.0, 0.03)], 14),
        );
    }
    m.paint(Stone, 0x5e4c3c);
    m.tube(
        &[
            (vec3(0.3, 0.45, 0.1), 0.09),
            (vec3(0.5, 0.75, 0.3), 0.06),
            (vec3(0.55, 0.95, 0.35), 0.04),
        ],
        7,
    );
    for i in 0..5 {
        m.leaf_paint(0x5f8a34);
        m.vary(0.15);
        let (p, s) = (
            vec3(m.r(-0.45, 0.45) * len, r * 1.72, m.r(-0.1, 0.1)),
            vec3(m.r(0.18, 0.35), 0.06, 0.16),
        );
        m.lump(p, s, 1, 0.3, false);
        m.paint(Plaster, 0xc89858);
        let x = (i as f32 / 5.0 - 0.4) * len;
        let y = 0.3 + m.r(-0.06, 0.1);
        m.at(vec3(x, y, r * 0.98), 0.0, |m| {
            m.lathe(&[(0.0, -0.02), (0.08, 0.0), (0.05, 0.02), (0.0, 0.025)], 9)
        });
    }
}

fn stump(m: &mut Maker) {
    m.paint(Stone, 0x5e4c3c);
    m.tube(
        &[
            (vec3(0.0, -0.1, 0.0), 0.48),
            (vec3(0.0, 0.12, 0.0), 0.36),
            (vec3(0.0, 0.52, 0.0), 0.32),
        ],
        14,
    );
    for (_, a) in ring(6) {
        let a = a + m.r(-0.2, 0.2);
        m.tube(
            &[
                (vec3(0.0, 0.3, 0.0) + polar(0.15, a), 0.16),
                (polar(0.5, a) + Vec3::Y * 0.06, 0.09),
                (polar(0.85, a) - Vec3::Y * 0.08, 0.03),
            ],
            6,
        );
    }
    for i in 0..6 {
        m.paint(Walnut, if i % 2 == 0 { 0xc49a68 } else { 0xa87c4c });
        let r = 0.32 - i as f32 * 0.055;
        m.at(vec3(0.0, 0.52 + i as f32 * 0.002, 0.0), 0.0, |m| {
            m.lathe(&[(r, 0.0), (0.0, 0.004)], 14)
        });
    }
}

fn campfire(m: &mut Maker) {
    for (_, a) in ring(10) {
        let r = m.r(0.12, 0.17);
        m.paint(Stone, 0x6e6a64);
        m.vary(0.15);
        m.lump(
            polar(0.55, a) + Vec3::Y * 0.06,
            Vec3::splat(r),
            1,
            0.2,
            true,
        );
    }
    for (_, a) in ring(6) {
        m.paint(Walnut, 0x3e2a1c);
        m.vary(0.2);
        m.bar(
            polar(0.42, a) + Vec3::Y * 0.04,
            polar(0.05, a + 0.5) + Vec3::Y * 0.42,
            0.055,
            7,
        );
    }
    m.paint(Glowing, 0xff5a14);
    m.lump(vec3(0.0, 0.06, 0.0), vec3(0.32, 0.08, 0.32), 1, 0.2, true);
    for (i, a) in ring(9) {
        let (h, c) = if i % 3 == 0 {
            (0.85, 0xffc24a)
        } else {
            (m.r(0.4, 0.65), m.pick(&[0xff7a1c, 0xff9a2c]))
        };
        m.paint(Glowing, c);
        let p = polar(if i % 3 == 0 { 0.06 } else { 0.17 }, a);
        m.at(p + Vec3::Y * 0.1, a * 57.0, |m| {
            m.lathe(&[(0.0, 0.0), (0.085, 0.1), (0.07, h * 0.45), (0.0, h)], 6)
        });
    }
    m.lamp(vec3(0.0, 0.7, 0.0), 0xff8a3c, 16.0, 11.0);
}

fn crystals(m: &mut Maker) {
    let c = m.choose(&[0x5ac8ff, 0xb46cff, 0x5cffa8, 0xff7ac0, 0xffb84a]);
    for i in 0..5 {
        m.paint(Stone, 0x55525a);
        m.vary(0.1);
        let r = m.r(0.18, 0.34);
        let p = polar(m.r(0.2, 0.5), i as f32 * 1.3);
        m.lump(p, vec3(r, r * 0.6, r), 1, 0.25, true);
    }
    for i in 0..9 {
        let k = if i == 0 { 1.0 } else { m.r(0.3, 0.75) };
        let lean = if i == 0 { 0.08 } else { m.r(0.25, 0.75) };
        m.paint(Glowing, c);
        m.vary(0.22);
        m.turned(
            polar(if i == 0 { 0.0 } else { 0.18 }, i as f32 * 0.8),
            Quat::from_rotation_y(i as f32 * 0.8) * Quat::from_rotation_x(lean),
            |m| {
                let (r, h) = (0.17 * k, 1.5 * k);
                for (_, a) in ring(6) {
                    let b = a + TAU / 6.0;
                    let y = Vec3::Y;
                    m.face(&[
                        polar(r * 0.8, a),
                        polar(r * 0.8, b),
                        polar(r, b) + y * h * 0.72,
                        polar(r, a) + y * h * 0.72,
                    ]);
                    m.face(&[
                        polar(r, a) + y * h * 0.72,
                        polar(r, b) + y * h * 0.72,
                        y * h,
                    ]);
                }
            },
        );
    }
    m.lamp(vec3(0.0, 0.9, 0.0), c, 7.0, 8.0);
}

fn cactus(m: &mut Maker) {
    fn arm(m: &mut Maker, path: &[Vec3], r: f32) {
        let n = path.len();
        let mut p: Vec<(Vec3, f32)> = path.iter().map(|p| (*p, r)).collect();
        let d = (path[n - 1] - path[n - 2]).normalize();
        for (k, s) in [(0.45, 0.88), (0.8, 0.58), (0.98, 0.02)] {
            p.push((path[n - 1] + d * r * k, r * s));
        }
        m.tube(&p, 16);
        // Ribs with pale thorns.
        for w in path.windows(2) {
            let len = w[0].distance(w[1]);
            let d = (w[1] - w[0]) / len;
            let (u, v) = (
                d.any_orthonormal_vector(),
                d.cross(d.any_orthonormal_vector()),
            );
            for (_, a) in ring(9) {
                let o = (u * a.cos() + v * a.sin()) * r;
                m.paint(Polymer, 0x6a9850);
                m.bar(w[0] + o, w[1] + o, r * 0.13, 5);
                m.paint(Plain, 0xf0e8c8);
                let k = (len / 0.16) as usize;
                for i in 0..k {
                    let q = w[0] + d * (i as f32 + 0.5) / k as f32 * len + o * 1.1;
                    m.block(q + o * 0.18, Vec3::splat(0.022), 0.0);
                }
            }
        }
        m.paint(Polymer, 0x4c7a40);
    }
    let h = m.r(2.4, 3.4);
    m.paint(Polymer, 0x4c7a40);
    arm(m, &[vec3(0.0, -0.1, 0.0), vec3(0.0, h, 0.0)], 0.24);
    for s in [-1.0, 1.0] {
        let (y, l, up) = (m.r(0.9, 1.5), m.r(0.5, 0.7), m.r(0.6, 1.1));
        arm(
            m,
            &[
                vec3(0.0, y, 0.0),
                vec3(s * l * 0.8, y + 0.05, 0.0),
                vec3(s * l, y + 0.25, 0.0),
                vec3(s * l, y + up, 0.0),
            ],
            0.15,
        );
    }
    m.leaf_paint(0xf06a9a);
    m.lump(
        vec3(0.0, h + 0.26, 0.0),
        vec3(0.09, 0.07, 0.09),
        1,
        0.25,
        true,
    );
}

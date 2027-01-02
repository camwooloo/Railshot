//! Dungeons, rooms, space stations, and the pickups and platforms of jumping games.

use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "dungeon-wall",
        theme: "dungeon",
        about: "Wall of large old blocks, 4 m wide and 4 m high. Put them side by side",
        make: dungeon_wall,
    },
    Block {
        name: "dungeon-floor",
        theme: "dungeon",
        about: "Floor of worn slabs, 4 x 4 m, flush with the ground",
        make: dungeon_floor,
    },
    Block {
        name: "dungeon-arch",
        theme: "dungeon",
        about: "Doorway with an arch, 4 m wide, to walk through. Fits the wall",
        make: dungeon_arch,
    },
    Block {
        name: "portcullis",
        theme: "dungeon",
        about: "Iron gate that fits into the arch. Use the script door",
        make: portcullis,
    },
    Block {
        name: "pillar",
        theme: "dungeon",
        about: "Carved stone pillar, 4 m. Variants 3 and 6 are broken",
        make: pillar,
    },
    Block {
        name: "wall-torch",
        theme: "dungeon",
        about: "Burning torch on an iron arm with light. Its back is on the wall. Place it 2 m up",
        make: torch,
    },
    Block {
        name: "brazier",
        theme: "dungeon",
        about: "Iron bowl of fire on three legs, with light",
        make: brazier,
    },
    Block {
        name: "chest",
        theme: "dungeon",
        about: "Treasure chest with iron bands. Even variants stand open, full of gold",
        make: chest,
    },
    Block {
        name: "candles",
        theme: "dungeon",
        about: "Group of burning candles with a soft light",
        make: candles,
    },
    Block {
        name: "statue",
        theme: "dungeon",
        about: "Calm robed stone figure on a base, 3.4 m",
        make: statue,
    },
    Block {
        name: "stairs",
        theme: "dungeon",
        about: "Stone stairs, 3 m wide, 2 m up over 3.6 m. They climb towards -Z",
        make: stairs,
    },
    Block {
        name: "rubble",
        theme: "dungeon",
        about: "Heap of broken blocks",
        make: rubble,
    },
    Block {
        name: "table",
        theme: "indoors",
        about: "Wooden table with plates, cups and a candle",
        make: table,
    },
    Block {
        name: "chair",
        theme: "indoors",
        about: "Wooden chair",
        make: chair,
    },
    Block {
        name: "bookshelf",
        theme: "indoors",
        about: "Tall shelf full of books",
        make: bookshelf,
    },
    Block {
        name: "bed",
        theme: "indoors",
        about: "Wooden bed with pillow and blanket",
        make: bed,
    },
    Block {
        name: "rug",
        theme: "indoors",
        about: "Patterned rug, 3 x 2 m",
        make: rug,
    },
    Block {
        name: "plant-pot",
        theme: "indoors",
        about: "Large plant in a pot",
        make: plant_pot,
    },
    Block {
        name: "station-wall",
        theme: "space",
        about: "Panelled wall with pipes and light strips, 4 m wide and 4 m high",
        make: station_wall,
    },
    Block {
        name: "station-floor",
        theme: "space",
        about: "Metal floor plates with a light strip, 4 x 4 m",
        make: station_floor,
    },
    Block {
        name: "station-door",
        theme: "space",
        about: "Heavy open doorway with lights, 4 m wide, to walk through",
        make: station_door,
    },
    Block {
        name: "console",
        theme: "space",
        about: "Control desk with glowing screens and buttons",
        make: console,
    },
    Block {
        name: "space-crate",
        theme: "space",
        about: "Armoured cargo box with light strips, 1.2 m",
        make: space_crate,
    },
    Block {
        name: "energy-core",
        theme: "space",
        about: "Glowing column between two metal rings, 4 m, with light",
        make: energy_core,
    },
    Block {
        name: "antenna",
        theme: "space",
        about: "Dish antenna on a mast, 6 m",
        make: antenna,
    },
    Block {
        name: "space-dome",
        theme: "space",
        about: "Domed living pod with windows, 8 m wide, for planets",
        make: dome,
    },
    Block {
        name: "coin",
        theme: "pickups",
        about: "Gold coin with a star, 0.6 m. Use the script coin",
        make: coin,
    },
    Block {
        name: "gem",
        theme: "pickups",
        about: "Cut gem that glows. Use the script coin with data {kind: gem}",
        make: gem,
    },
    Block {
        name: "heart",
        theme: "pickups",
        about: "Heart, for health. Use the script heart",
        make: heart,
    },
    Block {
        name: "key",
        theme: "pickups",
        about: "Large old key. Use the script key",
        make: key,
    },
    Block {
        name: "star",
        theme: "pickups",
        about: "Glowing star, for goals",
        make: star,
    },
    Block {
        name: "potion",
        theme: "pickups",
        about: "Round bottle with a glowing drink",
        make: potion,
    },
    Block {
        name: "platform",
        theme: "platforms",
        about: "Floating piece of ground with grass on top, 3 x 3 m, flat to stand on",
        make: platform,
    },
    Block {
        name: "platform-long",
        theme: "platforms",
        about: "Floating piece of ground, 7 x 3 m",
        make: platform_long,
    },
    Block {
        name: "brick-block",
        theme: "platforms",
        about: "Bevelled brick cube, 1 m",
        make: brick_block,
    },
    Block {
        name: "question-block",
        theme: "platforms",
        about: "Golden glowing surprise cube, 1 m",
        make: surprise_block,
    },
    Block {
        name: "spring",
        theme: "platforms",
        about: "Red spring pad. Use the script spring",
        make: spring,
    },
    Block {
        name: "goal-flag",
        theme: "platforms",
        about: "Tall flag that marks the goal. Use the script goal",
        make: flag,
    },
];

const OLD: [u32; 4] = [0x6a665e, 0x7a756c, 0x5c5852, 0x848076];

fn dungeon_wall(m: &mut Maker) {
    m.paint(Stone, 0x3e3c38);
    m.block(vec3(0.0, 2.0, -0.05), vec3(4.0, 4.0, 0.5), 0.0);
    for s in [0.0, 180.0] {
        m.at(vec3(0.0, 0.0, -0.05), s, |m| {
            m.masonry(vec3(0.0, 0.0, 0.25), vec3(4.0, 3.62, 0.22), 0.6, &OLD)
        });
    }
    m.paint(Stone, 0x8a857a);
    m.cube(vec3(0.0, 0.14, 0.0), vec3(4.0, 0.3, 0.9));
    m.cube(vec3(0.0, 3.8, 0.0), vec3(4.0, 0.38, 0.86));
    for i in 0..8 {
        m.vary(0.1);
        m.cube(
            vec3(-1.75 + i as f32 * 0.5, 3.52, 0.36),
            vec3(0.24, 0.2, 0.2),
        );
    }
    if m.variant % 3 == 0 {
        for _ in 0..70 {
            // Ivy.
            let y = m.r(0.2, 3.5);
            let x = 1.0 + (y * 2.2).sin() * 0.3 + m.r(-0.35, 0.35);
            let c = m.pick(&[0x2a4a20, 0x3a6028, 0x4c7a34]);
            m.leaf_paint(c);
            m.vary(0.12);
            let a = vec3(m.r(-1.0, 1.0), m.r(-1.0, 0.2), 0.3).normalize();
            m.leaf(vec3(x, y, 0.42), a, Vec3::Z, 0.17, 0.14, Vec3::Z);
        }
    }
}

fn dungeon_floor(m: &mut Maker) {
    let n = 4;
    for i in 0..n {
        for j in 0..n {
            let c = m.pick(&OLD);
            m.paint(Stone, c);
            m.vary(0.1);
            let y = m.r(-0.018, 0.0);
            let (x, z) = ((i as f32 + 0.5) - 2.0, (j as f32 + 0.5) - 2.0);
            if m.chance(0.3) {
                for s in [-0.25, 0.25] {
                    m.vary(0.1);
                    m.block(vec3(x + s, y - 0.1, z), vec3(0.485, 0.2, 0.985), 0.02);
                }
            } else {
                m.block(vec3(x, y - 0.1, z), vec3(0.985, 0.2, 0.985), 0.02);
            }
        }
    }
}

fn dungeon_arch(m: &mut Maker) {
    for s in [-1.0, 1.0] {
        m.at(vec3(s * 1.55, 0.0, 0.0), 0.0, |m| {
            m.paint(Stone, 0x3e3c38);
            m.block(vec3(0.0, 1.95, 0.0), vec3(0.8, 3.9, 0.55), 0.0);
            for yaw in [0.0, 180.0] {
                m.at(Vec3::ZERO, yaw, |m| {
                    m.masonry(vec3(0.0, 0.0, 0.25), vec3(0.9, 3.62, 0.24), 0.52, &OLD)
                });
            }
        });
        for z in [-1.0, 1.0] {
            m.paint(Stone, 0x9a9488);
            m.post(vec3(s * 1.05, 0.0, z * 0.32), 0.15, 0.13, 2.1, 12);
            m.cube(vec3(s * 1.05, 0.08, z * 0.32), vec3(0.4, 0.18, 0.4));
            m.cube(vec3(s * 1.05, 2.14, z * 0.32), vec3(0.4, 0.16, 0.4));
        }
    }
    for i in 0..11 {
        let a = (i as f32 + 0.5) / 11.0 * PI;
        m.paint(Stone, 0x9a9488);
        m.vary(0.1);
        let big = if i == 5 { 0.5 } else { 0.38 };
        m.turned(
            vec3(
                a.cos() * (1.1 + big * 0.5),
                2.2 + a.sin() * (1.1 + big * 0.5),
                0.0,
            ),
            Quat::from_rotation_z(a),
            |m| m.block(Vec3::ZERO, vec3(big, 0.36, 0.84), 0.03),
        );
    }
    m.paint(Stone, 0x5c5852);
    m.cube(vec3(0.0, 3.75, 0.0), vec3(4.0, 0.36, 0.8));
}

fn pillar(m: &mut Maker) {
    let broken = m.variant % 3 == 0;
    let h = if broken { m.r(1.4, 2.4) } else { 3.2 };
    m.paint(Stone, 0x9a9488);
    m.cube(vec3(0.0, 0.12, 0.0), vec3(1.1, 0.26, 1.1));
    m.at(vec3(0.0, 0.25, 0.0), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.5, 0.0),
                (0.52, 0.06),
                (0.48, 0.13),
                (0.42, 0.15),
                (0.44, 0.22),
                (0.38, 0.26),
                (0.0, 0.26),
            ],
            24,
        )
    });
    // Grooves all around.
    for (_, a) in ring(14) {
        m.vary(0.05);
        m.turned(polar(0.3, a), Quat::from_rotation_y(a), |m| {
            m.post(
                vec3(0.0, 0.5, 0.0),
                0.075,
                0.066,
                h - 0.05 + if broken { (a * 3.0).sin() * 0.18 } else { 0.0 },
                8,
            )
        });
    }
    m.paint(Stone, 0x7a756c);
    m.post(vec3(0.0, 0.45, 0.0), 0.31, 0.28, h - 0.1, 14);
    if broken {
        for i in 0..5 {
            m.vary(0.12);
            let r = m.r(0.12, 0.3);
            let p = polar(m.r(0.7, 1.2), i as f32 * 1.4);
            m.lump(p + Vec3::Y * r * 0.6, Vec3::splat(r), 1, 0.2, true);
        }
    } else {
        m.paint(Stone, 0x9a9488);
        m.at(vec3(0.0, 3.62, 0.0), 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.36, 0.0),
                    (0.4, 0.06),
                    (0.38, 0.1),
                    (0.52, 0.24),
                    (0.0, 0.24),
                ],
                24,
            )
        });
        m.cube(vec3(0.0, 3.95, 0.0), vec3(1.1, 0.2, 1.1));
    }
}

fn flame(m: &mut Maker, at: Vec3, k: f32) {
    for (i, a) in ring(7) {
        let (h, c) = if i % 3 == 0 {
            (0.42, 0xffd060)
        } else {
            (m.r(0.2, 0.34), m.pick(&[0xff7a1c, 0xff9a2c]))
        };
        m.paint(Glowing, c);
        let p = polar(if i % 3 == 0 { 0.03 } else { 0.08 } * k, a);
        m.at(at + p, a * 57.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.05 * k, 0.06 * k),
                    (0.042 * k, h * 0.45 * k),
                    (0.0, h * k),
                ],
                6,
            )
        });
    }
}

fn torch(m: &mut Maker) {
    // Its middle is at the wall, half a metre above its foot.
    m.paint(Iron, 0x35322f);
    m.cube(vec3(0.0, 0.3, 0.02), vec3(0.14, 0.34, 0.04));
    m.tube(
        &[
            (vec3(0.0, 0.22, 0.03), 0.018),
            (vec3(0.0, 0.18, 0.15), 0.018),
            (vec3(0.0, 0.3, 0.24), 0.018),
        ],
        6,
    );
    m.turned(vec3(0.0, 0.3, 0.22), Quat::from_rotation_x(0.22), |m| {
        m.paint(Walnut, 0x6b4a30);
        m.lathe(&[(0.0, -0.25), (0.025, -0.25), (0.04, 0.2), (0.0, 0.2)], 8);
        m.paint(Iron, 0x35322f);
        m.lathe(
            &[
                (0.045, 0.1),
                (0.085, 0.2),
                (0.095, 0.3),
                (0.075, 0.3),
                (0.0, 0.18),
            ],
            10,
        );
        flame(m, vec3(0.0, 0.24, 0.0), 1.0);
    });
    m.lamp(vec3(0.0, 0.85, 0.42), 0xff9a48, 15.0, 11.0);
}

fn brazier(m: &mut Maker) {
    m.paint(Iron, 0x3a3633);
    for (_, a) in ring(3) {
        m.tube(
            &[
                (polar(0.42, a), 0.03),
                (polar(0.2, a) + Vec3::Y * 0.5, 0.026),
                (polar(0.33, a) + Vec3::Y * 0.95, 0.026),
            ],
            7,
        );
    }
    m.at(vec3(0.0, 0.8, 0.0), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.2, 0.03),
                (0.38, 0.2),
                (0.42, 0.32),
                (0.46, 0.32),
                (0.46, 0.37),
                (0.37, 0.36),
                (0.0, 0.24),
            ],
            18,
        )
    });
    for _ in 0..12 {
        m.paint(Glowing, 0xff4a10);
        m.vary(0.35);
        let p = polar(m.r(0.0, 0.3), m.r(0.0, TAU));
        m.lump(p + Vec3::Y * 1.1, Vec3::splat(0.08), 0, 0.2, true);
    }
    flame(m, vec3(0.0, 1.1, 0.0), 2.1);
    m.lamp(vec3(0.0, 1.9, 0.0), 0xff8f40, 26.0, 14.0);
}

fn chest(m: &mut Maker) {
    let open = m.variant % 2 == 0;
    let (w, h, d) = (1.1, 0.5, 0.66);
    for i in 0..4 {
        m.paint(Walnut, 0x7a4c2a);
        m.vary(0.12);
        let y = 0.04 + (i as f32 + 0.5) * h / 4.0;
        for s in [-1.0, 1.0] {
            m.beam(
                vec3(-w * 0.5, y, s * (d * 0.5 - 0.02)),
                vec3(w * 0.5, y, s * (d * 0.5 - 0.02)),
                h / 4.0 - 0.006,
                0.05,
            );
            m.beam(
                vec3(s * (w * 0.5 - 0.02), y, -d * 0.5 + 0.03),
                vec3(s * (w * 0.5 - 0.02), y, d * 0.5 - 0.03),
                h / 4.0 - 0.006,
                0.05,
            );
        }
    }
    m.cube(vec3(0.0, 0.06, 0.0), vec3(w - 0.05, 0.05, d - 0.05));
    let band = |m: &mut Maker| m.paint(Gold, 0xb08a48);
    band(m);
    for x in [-0.46, 0.0, 0.46] {
        for s in [-1.0, 1.0] {
            m.cube(
                vec3(x, 0.29, s * (d * 0.5 + 0.012)),
                vec3(0.09, 0.54, 0.025),
            );
        }
    }
    m.turned(
        vec3(0.0, 0.55, -d * 0.5),
        Quat::from_rotation_x(if open { -1.75 } else { 0.0 }),
        |m| {
            // A round lid: boards along half a circle.
            let n = 8;
            for i in 0..n {
                let a = (i as f32 + 0.5) / n as f32 * PI;
                m.paint(Walnut, 0x7a4c2a);
                m.vary(0.12);
                m.turned(
                    vec3(0.0, a.sin() * d * 0.42, d * 0.5 + a.cos() * d * 0.5),
                    Quat::from_rotation_x(-a + PI * 0.5),
                    |m| {
                        m.beam(
                            vec3(-w * 0.5, 0.0, 0.0),
                            vec3(w * 0.5, 0.0, 0.0),
                            0.04,
                            0.14,
                        );
                        band(m);
                        for x in [-0.46, 0.0, 0.46] {
                            m.block(vec3(x, 0.024, 0.0), vec3(0.09, 0.018, 0.142), 0.004);
                        }
                    },
                );
            }
            m.paint(Walnut, 0x6b4226);
            for s in [-1.0, 1.0] {
                let half: Vec<Vec2> = (0..=8)
                    .map(|i| {
                        let a = i as f32 / 8.0 * PI;
                        vec2(a.cos() * d * 0.47, a.sin() * d * 0.4)
                    })
                    .collect();
                m.turned(
                    vec3(s * (w * 0.5 - 0.03), 0.0, d * 0.5),
                    Quat::from_rotation_y(PI * 0.5),
                    |m| m.plate(&half, Vec3::ZERO, 0.04),
                );
            }
            m.paint(Gold, 0xe0b860);
            m.cube(vec3(0.0, -0.03, d + 0.03), vec3(0.17, 0.2, 0.05));
            m.paint(Plain, 0x140f0a);
            m.block(vec3(0.0, -0.04, d + 0.058), vec3(0.03, 0.07, 0.005), 0.0);
        },
    );
    if open {
        m.paint(Gold, 0xf0c050);
        m.lump(vec3(0.0, 0.42, 0.0), vec3(0.48, 0.17, 0.26), 2, 0.16, false);
        for _ in 0..60 {
            m.paint(Gold, 0xffd060);
            m.vary(0.1);
            let p = vec3(m.r(-0.44, 0.44), 0.0, m.r(-0.22, 0.22));
            let y = 0.44 + 0.13 * (1.0 - (p.x / 0.5).powi(2) - (p.z / 0.3).powi(2)).max(0.0);
            let q = Quat::from_euler(glam::EulerRot::XYZ, m.r(-0.7, 0.7), 0.0, m.r(-0.7, 0.7));
            m.turned(p + Vec3::Y * y, q, |m| {
                m.lathe(&[(0.0, 0.0), (0.045, 0.0), (0.045, 0.012), (0.0, 0.012)], 9)
            });
        }
        for (x, c) in [(-0.2, 0xff3a4a), (0.1, 0x3ac8ff), (0.28, 0x5aff8a)] {
            m.paint(Glowing, c);
            m.lump(vec3(x, 0.59, 0.06), Vec3::splat(0.05), 0, 0.0, true);
        }
        m.lamp(vec3(0.0, 0.9, 0.2), 0xffc860, 3.0, 4.0);
    }
}

fn candle(m: &mut Maker, at: Vec3, h: f32) {
    m.paint(Plaster, 0xf0e4c4);
    m.at(at, 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.05, 0.0),
                (0.045, 0.02),
                (0.038, 0.04),
                (0.036, h),
                (0.028, h - 0.01),
                (0.0, h - 0.012),
            ],
            9,
        );
        m.paint(Glowing, 0xffc860);
        m.lathe(
            &[
                (0.0, h),
                (0.013, h + 0.02),
                (0.01, h + 0.045),
                (0.0, h + 0.085),
            ],
            6,
        );
    });
}
fn candles(m: &mut Maker) {
    for i in 0..8 {
        let h = m.r(0.08, 0.36);
        let far = if i == 0 { 0.0 } else { m.r(0.1, 0.24) };
        candle(m, polar(far, i as f32 * 0.95), h);
    }
    m.lamp(vec3(0.0, 0.6, 0.0), 0xffb45a, 4.0, 6.0);
}

fn statue(m: &mut Maker) {
    m.paint(Stone, 0x8a857a);
    m.cube(vec3(0.0, 0.15, 0.0), vec3(1.4, 0.3, 1.4));
    m.cube(vec3(0.0, 0.6, 0.0), vec3(1.1, 0.7, 1.1));
    m.cube(vec3(0.0, 0.98, 0.0), vec3(1.25, 0.14, 1.25));
    m.paint(Stone, 0xa8a294);
    m.at(vec3(0.0, 1.04, 0.0), 0.0, |m| {
        // A robe with folds.
        for (_, a) in ring(13) {
            m.vary(0.04);
            m.tube(
                &[
                    (polar(0.36, a), 0.11),
                    (polar(0.3, a) + Vec3::Y * 0.6, 0.09),
                    (polar(0.19, a) + Vec3::Y * 1.2, 0.07),
                    (polar(0.2, a) + Vec3::Y * 1.55, 0.07),
                    (polar(0.08, a) + Vec3::Y * 1.78, 0.05),
                ],
                7,
            );
        }
        m.paint(Stone, 0xa8a294);
        m.lathe(
            &[
                (0.0, 0.0),
                (0.38, 0.0),
                (0.3, 0.6),
                (0.2, 1.2),
                (0.22, 1.55),
                (0.1, 1.8),
                (0.0, 1.8),
            ],
            16,
        );
        for s in [-1.0, 1.0] {
            m.tube(
                &[
                    (vec3(s * 0.24, 1.6, 0.0), 0.1),
                    (vec3(s * 0.33, 1.25, 0.1), 0.095),
                    (vec3(s * 0.05, 1.18, 0.3), 0.075),
                ],
                9,
            );
        }
        m.lump(vec3(0.0, 1.2, 0.33), vec3(0.11, 0.09, 0.07), 1, 0.05, false);
        m.lump(
            vec3(0.0, 1.98, 0.02),
            vec3(0.13, 0.17, 0.15),
            2,
            0.02,
            false,
        );
        // The hood.
        m.turned(vec3(0.0, 1.98, -0.02), Quat::from_rotation_x(0.25), |m| {
            m.lathe(
                &[
                    (0.23, -0.2),
                    (0.2, 0.0),
                    (0.17, 0.14),
                    (0.08, 0.26),
                    (0.0, 0.3),
                ],
                14,
            )
        });
    });
}

fn portcullis(m: &mut Maker) {
    m.paint(Iron, 0x4a4640);
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 0.36;
        m.cube(vec3(x, 1.62, 0.0), vec3(0.075, 3.0, 0.075));
        m.at(vec3(x, 0.0, 0.0), 0.0, |m| {
            m.lathe(&[(0.0, 0.0), (0.05, 0.13), (0.0, 0.14)], 4)
        });
    }
    for j in 0..5 {
        m.cube(
            vec3(0.0, 0.42 + j as f32 * 0.62, 0.0),
            vec3(2.36, 0.09, 0.05),
        );
        m.paint(Iron, 0x6a645a);
        for i in 0..7 {
            m.lump(
                vec3((i as f32 - 3.0) * 0.36, 0.42 + j as f32 * 0.62, 0.045),
                vec3(0.035, 0.035, 0.02),
                1,
                0.0,
                false,
            );
        }
        m.paint(Iron, 0x4a4640);
    }
}

fn stairs(m: &mut Maker) {
    let n = 10;
    for i in 0..n {
        let c = m.pick(&OLD);
        m.paint(Stone, c);
        let (y, z) = ((i + 1) as f32 * 0.2, 1.8 - (i as f32 + 0.5) * 0.36);
        for k in 0..3 {
            m.vary(0.08);
            m.block(
                vec3(k as f32 - 1.0, y - 0.1, z),
                vec3(0.985, 0.2, 0.38),
                0.022,
            );
        }
        m.paint(Stone, 0x5c5852);
        m.block(
            vec3(0.0, (y - 0.2) * 0.5, z),
            vec3(2.96, (y - 0.2).max(0.01), 0.36),
            0.0,
        );
    }
    for s in [-1.0, 1.0] {
        for i in 0..5 {
            m.paint(Stone, 0x8a857a);
            m.vary(0.08);
            let y = (i as f32 + 1.0) * 0.4;
            m.cube(
                vec3(s * 1.62, (y + 0.35) * 0.5, 1.8 - (i as f32 + 0.5) * 0.72),
                vec3(0.28, y + 0.35, 0.71),
            );
        }
    }
}

fn rubble(m: &mut Maker) {
    for i in 0..22 {
        let c = m.pick(&OLD);
        m.paint(Stone, c);
        m.vary(0.12);
        let r = m.r(0.0, 1.0);
        let s = vec3(m.r(0.2, 0.6), m.r(0.15, 0.4), m.r(0.2, 0.5)) * (1.2 - r * 0.6);
        let q = Quat::from_euler(
            glam::EulerRot::XYZ,
            m.r(-0.5, 0.5),
            m.r(0.0, TAU),
            m.r(-0.5, 0.5),
        );
        m.turned(
            polar(r * 1.2, i as f32 * 2.4) + Vec3::Y * (0.55 * (1.0 - r) + 0.1),
            q,
            |m| {
                if i % 3 == 0 {
                    m.lump(Vec3::ZERO, s * 0.5, 1, 0.2, true)
                } else {
                    m.block(Vec3::ZERO, s, 0.035)
                }
            },
        );
    }
}

fn table(m: &mut Maker) {
    for i in 0..5 {
        m.paint(Walnut, 0x8a5c38);
        m.vary(0.12);
        let z = (i as f32 - 2.0) * 0.18;
        m.beam(vec3(-0.95, 0.76, z), vec3(0.95, 0.76, z), 0.05, 0.176);
    }
    m.paint(Walnut, 0x6b4428);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.at(vec3(x * 0.82, 0.0, z * 0.34), 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.035, 0.0),
                    (0.045, 0.1),
                    (0.03, 0.16),
                    (0.05, 0.4),
                    (0.04, 0.6),
                    (0.055, 0.74),
                    (0.0, 0.74),
                ],
                10,
            )
        });
    }
    for z in [-0.34, 0.34] {
        m.beam(vec3(-0.82, 0.68, z), vec3(0.82, 0.68, z), 0.1, 0.03);
    }
    for (x, z) in [(-0.5, 0.2), (0.5, 0.2), (0.45, -0.22)] {
        m.paint(Ceramic, 0xe8e2d4);
        m.at(vec3(x, 0.785, z), 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.07, 0.0),
                    (0.13, 0.018),
                    (0.128, 0.024),
                    (0.07, 0.008),
                    (0.0, 0.006),
                ],
                18,
            )
        });
        let c = m.pick(&[0x4a7a9a, 0xb85a3a, 0x5a8a5a]);
        m.paint(Ceramic, c);
        m.at(vec3(x + 0.2, 0.785, z - 0.05), 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.035, 0.0),
                    (0.045, 0.1),
                    (0.04, 0.1),
                    (0.03, 0.02),
                    (0.0, 0.02),
                ],
                12,
            )
        });
    }
    m.paint(Gold, 0xc09a50);
    m.at(vec3(-0.05, 0.785, -0.05), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.07, 0.0),
                (0.06, 0.02),
                (0.015, 0.03),
                (0.015, 0.12),
                (0.045, 0.14),
                (0.0, 0.14),
            ],
            12,
        )
    });
    candle(m, vec3(-0.05, 0.92, -0.05), 0.2);
    m.lamp(vec3(-0.05, 1.35, 0.0), 0xffb860, 5.0, 6.0);
}

fn chair(m: &mut Maker) {
    m.paint(Walnut, 0x7a5030);
    for (x, z, h) in [
        (-1.0, 1.0, 0.45),
        (1.0, 1.0, 0.45),
        (-1.0, -1.0, 1.0),
        (1.0, -1.0, 1.0f32),
    ] {
        m.vary(0.08);
        m.beam(
            vec3(x * 0.2, 0.0, z * 0.2),
            vec3(x * 0.2, h, z * 0.2 - if h > 0.5 { 0.06 } else { 0.0 }),
            0.045,
            0.045,
        );
    }
    for i in 0..4 {
        m.vary(0.1);
        let z = (i as f32 - 1.5) * 0.115;
        m.beam(vec3(-0.23, 0.46, z), vec3(0.23, 0.46, z), 0.03, 0.11);
    }
    for y in [0.62, 0.76, 0.9] {
        m.vary(0.1);
        m.beam(vec3(-0.2, y, -0.225), vec3(0.2, y, -0.225), 0.075, 0.022);
    }
    for z in [-0.2, 0.2] {
        m.beam(vec3(-0.2, 0.2, z), vec3(0.2, 0.2, z), 0.03, 0.025);
    }
}

fn bookshelf(m: &mut Maker) {
    let (w, h, d) = (1.6, 2.3, 0.4);
    m.paint(Walnut, 0x5e3c24);
    for s in [-1.0, 1.0] {
        m.beam(
            vec3(s * w * 0.5, 0.0, 0.0),
            vec3(s * w * 0.5, h, 0.0),
            0.06,
            d,
        );
    }
    m.block(vec3(0.0, h * 0.5, -d * 0.5 + 0.02), vec3(w, h, 0.03), 0.0);
    m.cube(vec3(0.0, h + 0.03, 0.0), vec3(w + 0.16, 0.08, d + 0.08));
    for j in 0..6 {
        let y = 0.1 + j as f32 * 0.4;
        m.paint(Walnut, 0x5e3c24);
        m.beam(
            vec3(-w * 0.5, y, 0.0),
            vec3(w * 0.5, y, 0.0),
            0.04,
            d - 0.02,
        );
        if j == 5 {
            break;
        }
        let mut x = -w * 0.5 + 0.05;
        while x < w * 0.5 - 0.09 {
            let (t, bh) = (m.r(0.028, 0.07), m.r(0.2, 0.32));
            let c = m.pick(&[
                0x7a2a24, 0x2a4a6a, 0x3a5a3a, 0x8a6a34, 0x4a3a5a, 0xc8b890, 0x2a2a2e,
            ]);
            if m.chance(0.07) {
                x += 0.1;
                continue;
            }
            m.paint(Plaster, c);
            m.vary(0.15);
            let lean = if m.chance(0.12) { 0.14 } else { 0.0 };
            m.turned(
                vec3(x + t * 0.5, y + 0.02, 0.02),
                Quat::from_rotation_z(lean),
                |m| {
                    m.block(vec3(0.0, bh * 0.5, 0.0), vec3(t - 0.004, bh, 0.24), 0.006);
                    m.paint(Gold, 0xd0a850);
                    m.block(
                        vec3(0.0, bh * 0.8, 0.121),
                        vec3(t - 0.012, 0.012, 0.003),
                        0.0,
                    );
                    m.block(
                        vec3(0.0, bh * 0.2, 0.121),
                        vec3(t - 0.012, 0.012, 0.003),
                        0.0,
                    );
                },
            );
            x += t + lean * 0.3;
        }
    }
}

fn bed(m: &mut Maker) {
    let c = m.choose(&[0x8a2f2c, 0x2f5a7a, 0x4a6a3a, 0x7a5a8a]);
    m.paint(Walnut, 0x6b4428);
    for (z, h) in [(-1.05, 1.15), (1.05, 0.65)] {
        for s in [-1.0, 1.0] {
            m.beam(vec3(s * 0.68, 0.0, z), vec3(s * 0.68, h, z), 0.1, 0.1);
            m.lump(
                vec3(s * 0.68, h + 0.05, z),
                Vec3::splat(0.07),
                1,
                0.0,
                false,
            );
        }
        for i in 0..((h - 0.3) / 0.15) as usize {
            m.vary(0.1);
            let y = 0.35 + i as f32 * 0.15;
            m.beam(vec3(-0.66, y, z), vec3(0.66, y, z), 0.145, 0.04);
        }
    }
    for s in [-1.0, 1.0] {
        m.beam(
            vec3(s * 0.68, 0.34, -1.0),
            vec3(s * 0.68, 0.34, 1.0),
            0.05,
            0.2,
        );
    }
    m.paint(Plaster, 0xe8e0d0);
    m.block(vec3(0.0, 0.46, 0.0), vec3(1.28, 0.24, 2.0), 0.07);
    m.lump(
        vec3(0.0, 0.64, -0.72),
        vec3(0.46, 0.1, 0.22),
        2,
        0.08,
        false,
    );
    m.paint(Plaster, c);
    m.block(vec3(0.0, 0.52, 0.28), vec3(1.38, 0.24, 1.42), 0.08);
    m.paint(Plaster, 0xe8e0d0);
    m.block(vec3(0.0, 0.6, -0.42), vec3(1.36, 0.1, 0.24), 0.045);
}

fn rug(m: &mut Maker) {
    let (a, b) = m.choose(&[
        (0x8a2a26, 0xd0a850),
        (0x26466a, 0xd8d0b8),
        (0x3a5a3a, 0xd0a850),
    ]);
    for (i, (w, d)) in [(3.0, 2.0), (2.8, 1.8), (2.66, 1.66), (2.2, 1.2), (2.1, 1.1)]
        .into_iter()
        .enumerate()
    {
        m.paint(Plaster, if i % 2 == 0 { a } else { b });
        m.block(
            vec3(0.0, 0.006 + i as f32 * 0.002, 0.0),
            vec3(w, 0.012, d),
            0.0,
        );
    }
    m.paint(Plaster, b);
    for i in 0..5 {
        let (x, k) = ((i as f32 - 2.0) * 0.42, if i == 2 { 0.36 } else { 0.18 });
        m.at(vec3(x, 0.0165, 0.0), 45.0, |m| {
            m.block(Vec3::ZERO, vec3(k, 0.006, k), 0.0)
        });
    }
    for i in 0..40 {
        for s in [-1.0, 1.0] {
            m.paint(Plaster, 0xe0d4b4);
            m.block(
                vec3(s * 1.54, 0.005, (i as f32 / 39.0 - 0.5) * 1.95),
                vec3(0.09, 0.008, 0.02),
                0.0,
            );
        }
    }
}

fn plant_pot(m: &mut Maker) {
    let c = m.choose(&[0xb8623c, 0xe8e4dc, 0x3a6a7a]);
    m.paint(Plaster, c);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.2, 0.0),
            (0.27, 0.42),
            (0.31, 0.42),
            (0.31, 0.5),
            (0.25, 0.5),
            (0.24, 0.44),
            (0.0, 0.44),
        ],
        18,
    );
    for (i, a) in ring(16) {
        let (len, up) = (m.r(0.5, 0.85), if i % 2 == 0 { 1.15 } else { 0.7 });
        let d = polar(1.0, a);
        let col = m.pick(&[0x2f6a2c, 0x3f8038, 0x549a48]);
        m.leaf_paint(col);
        let p =
            |t: f32| Vec3::Y * 0.44 + d * len * t * 0.8 + Vec3::Y * (up * t - 0.45 * t * t) * 1.1;
        m.tube(&[(p(0.0), 0.012), (p(0.5), 0.009), (p(0.75), 0.006)], 4);
        m.leaf(
            p(0.82),
            (p(1.0) - p(0.6)).normalize(),
            Vec3::Y,
            0.44,
            0.24,
            (Vec3::Y + d * 0.4).normalize(),
        );
    }
}

const HULL: u32 = 0x9aa2aa;

fn station_wall(m: &mut Maker) {
    let c = m.choose(&[0x38c8ff, 0xffa03a, 0x6affa0, 0xff4a6a]);
    m.paint(Steel, 0x2a2e34);
    m.block(vec3(0.0, 2.0, -0.12), vec3(4.0, 4.0, 0.3), 0.0);
    for i in 0..2 {
        let x = i as f32 * 2.0 - 1.0;
        for (y, h) in [(0.62, 1.0), (1.95, 1.45), (3.3, 1.05)] {
            m.paint(Polymer, 0xb8bec4);
            m.vary(0.07);
            let (w, b) = (1.78, 0.13);
            m.plate(
                &[
                    vec2(-w * 0.5 + b, -h * 0.5),
                    vec2(w * 0.5 - b, -h * 0.5),
                    vec2(w * 0.5, -h * 0.5 + b),
                    vec2(w * 0.5, h * 0.5 - b),
                    vec2(w * 0.5 - b, h * 0.5),
                    vec2(-w * 0.5 + b, h * 0.5),
                    vec2(-w * 0.5, h * 0.5 - b),
                    vec2(-w * 0.5, -h * 0.5 + b),
                ],
                vec3(x, y, 0.08),
                0.12,
            );
            m.paint(Steel, 0x50565e);
            for (a, e) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                m.turned(
                    vec3(x + a * 0.76, y + e * (h * 0.5 - 0.15), 0.14),
                    Quat::from_rotation_x(PI * 0.5),
                    |m| m.lathe(&[(0.03, 0.0), (0.026, 0.012), (0.0, 0.014)], 6),
                );
            }
        }
        match (i + m.variant as usize) % 3 {
            0 => {
                m.paint(Steel, 0x24282e);
                m.cube(vec3(x, 1.95, 0.16), vec3(1.1, 0.8, 0.06));
                for k in 0..7 {
                    m.paint(Steel, 0x6a7078);
                    m.turned(
                        vec3(x, 1.65 + k as f32 * 0.1, 0.2),
                        Quat::from_rotation_x(0.6),
                        |m| m.block(Vec3::ZERO, vec3(1.0, 0.07, 0.015), 0.0),
                    );
                }
            }
            1 => {
                m.paint(Polymer, 0x16191e);
                m.cube(vec3(x, 2.0, 0.17), vec3(0.95, 0.62, 0.07));
                m.paint(Glowing, 0x0e3a4c);
                m.block(vec3(x, 2.0, 0.207), vec3(0.86, 0.53, 0.004), 0.0);
                m.paint(Glowing, c);
                for k in 0..9 {
                    let h = m.r(0.05, 0.34);
                    m.block(
                        vec3(x - 0.36 + k as f32 * 0.09, 1.78 + h * 0.5, 0.211),
                        vec3(0.055, h, 0.004),
                        0.0,
                    );
                }
            }
            _ => {
                for k in 0..3 {
                    m.paint(Steel, [0xb8603a, HULL, 0x6a7078][k]);
                    let z = 0.24;
                    let xx = x - 0.4 + k as f32 * 0.22;
                    m.bar(vec3(xx, 0.0, z), vec3(xx, 4.0, z), 0.07, 10);
                    m.paint(Steel, 0x3a4048);
                    for y in [0.6, 1.9, 3.2] {
                        m.bar(vec3(xx, y, z), vec3(xx, y + 0.12, z), 0.095, 10);
                    }
                }
            }
        }
    }
    for x in [-2.0, 0.0, 2.0f32] {
        m.paint(Steel, 0x4a5058);
        let w = if x == 0.0 { 0.2 } else { 0.1 };
        m.cube(
            vec3(
                x - x.signum() * if x == 0.0 { 0.0 } else { 0.05 },
                2.0,
                0.12,
            ),
            vec3(w, 4.0, 0.3),
        );
    }
    m.paint(Steel, 0x3a4048);
    m.cube(vec3(0.0, 0.06, 0.12), vec3(4.0, 0.14, 0.34));
    m.cube(vec3(0.0, 3.92, 0.12), vec3(4.0, 0.16, 0.4));
    m.paint(Glowing, c);
    m.block(vec3(0.0, 0.135, 0.25), vec3(4.0, 0.025, 0.04), 0.0);
    m.block(vec3(0.0, 3.83, 0.25), vec3(4.0, 0.025, 0.06), 0.0);
    m.lamp(vec3(0.0, 3.5, 0.8), c, 6.0, 7.0);
}

fn station_floor(m: &mut Maker) {
    for i in 0..4 {
        for j in 0..4 {
            m.paint(Steel, 0x6a7078);
            m.vary(0.1);
            let p = vec3(i as f32 - 1.5, -0.06, j as f32 - 1.5);
            m.block(p, vec3(0.97, 0.12, 0.97), 0.015);
            if (i + j + m.variant as usize) % 5 == 0 {
                m.paint(Steel, 0x2a2e34);
                m.block(p + Vec3::Y * 0.061, vec3(0.75, 0.004, 0.75), 0.0);
                for k in 0..8 {
                    m.paint(Steel, 0x8a9098);
                    m.block(
                        p + vec3(-0.33 + k as f32 * 0.094, 0.065, 0.0),
                        vec3(0.035, 0.01, 0.74),
                        0.0,
                    );
                }
            }
        }
    }
    m.paint(Steel, 0x24282e);
    m.block(vec3(0.0, -0.1, 0.0), vec3(4.0, 0.1, 4.0), 0.0);
    let c = m.choose(&[0x38c8ff, 0xffa03a, 0x6affa0, 0xff4a6a]);
    m.paint(Glowing, c);
    m.block(vec3(0.0, -0.02, 0.0), vec3(0.022, 0.03, 4.0), 0.0);
}

fn station_door(m: &mut Maker) {
    let c = m.choose(&[0x38c8ff, 0xffa03a, 0x6affa0, 0xff4a6a]);
    for s in [-1.0, 1.0] {
        m.paint(Polymer, 0xb0b6bc);
        m.block(vec3(s * 1.62, 2.0, 0.0), vec3(0.76, 4.0, 0.5), 0.05);
        m.paint(Steel, 0x3a4048);
        m.cube(vec3(s * 1.2, 1.5, 0.0), vec3(0.16, 3.0, 0.8));
        m.turned(
            vec3(s * 0.98, 2.86, 0.0),
            Quat::from_rotation_z(s * 0.8),
            |m| m.cube(Vec3::ZERO, vec3(0.16, 0.75, 0.8)),
        );
        m.paint(Steel, 0x7a828a);
        m.block(vec3(s * 1.05, 1.35, 0.0), vec3(0.18, 2.7, 0.2), 0.03);
        for z in [-1.0, 1.0] {
            m.paint(Glowing, c);
            m.block(vec3(s * 1.2, 1.5, z * 0.405), vec3(0.05, 2.7, 0.02), 0.0);
            for k in 0..6 {
                m.paint(Plain, if k % 2 == 0 { 0xe0a020 } else { 0x1c1e22 });
                m.block(
                    vec3(s * 1.62, 0.12 + k as f32 * 0.1, z * 0.253),
                    vec3(0.6, 0.098, 0.01),
                    0.0,
                );
            }
            m.paint(Polymer, 0x16191e);
            m.cube(vec3(s * 1.62, 1.5, z * 0.27), vec3(0.3, 0.42, 0.06));
            m.paint(Glowing, if s > 0.0 { 0x5aff8a } else { c });
            m.block(vec3(s * 1.62, 1.56, z * 0.302), vec3(0.2, 0.2, 0.006), 0.0);
        }
    }
    m.paint(Polymer, 0xb0b6bc);
    m.block(vec3(0.0, 3.55, 0.0), vec3(2.6, 0.9, 0.5), 0.05);
    m.paint(Steel, 0x3a4048);
    m.cube(vec3(0.0, 3.12, 0.0), vec3(1.7, 0.16, 0.8));
    m.paint(Glowing, c);
    for z in [-1.0, 1.0] {
        m.block(vec3(0.0, 3.55, z * 0.255), vec3(1.5, 0.12, 0.012), 0.0);
    }
    m.block(vec3(0.0, 3.03, 0.0), vec3(1.4, 0.02, 0.1), 0.0);
    m.lamp(vec3(0.0, 2.7, 0.0), c, 8.0, 8.0);
}

fn console(m: &mut Maker) {
    let c = m.choose(&[0x38c8ff, 0x6affa0, 0xffa03a]);
    m.paint(Steel, 0x3a4048);
    m.turned(Vec3::ZERO, Quat::from_rotation_y(PI * 0.5), |m| {
        m.plate(
            &[
                vec2(-0.3, 0.0),
                vec2(0.35, 0.0),
                vec2(0.35, 0.95),
                vec2(-0.15, 0.8),
                vec2(-0.42, 0.72),
                vec2(-0.42, 0.6),
                vec2(-0.3, 0.5),
            ],
            Vec3::ZERO,
            1.9,
        )
    });
    m.turned(vec3(0.0, 0.8, 0.27), Quat::from_rotation_x(0.29), |m| {
        for i in 0..34 {
            let k = m.pick(&[c, 0xff4a3a, 0xffd23a, 0xe8f0f4]);
            m.paint(
                if m.variant as usize + i & 1 == 0 {
                    Glowing
                } else {
                    Polymer
                },
                k,
            );
            m.cube(
                vec3(
                    -0.8 + (i % 17) as f32 * 0.1,
                    0.02,
                    (i / 17) as f32 * 0.1 - 0.02,
                ),
                vec3(0.06, 0.03, 0.055),
            );
        }
    });
    for (x, yaw, w) in [(-0.7, 22.0, 0.62), (0.0, 0.0, 0.78), (0.7, -22.0, 0.62f32)] {
        m.at(vec3(x, 1.35, -0.22 + x.abs() * 0.12), yaw, |m| {
            m.turned(Vec3::ZERO, Quat::from_rotation_x(-0.12), |m| {
                m.paint(Polymer, 0x16191e);
                m.cube(Vec3::ZERO, vec3(w, 0.5, 0.05));
                m.paint(Glowing, 0x0c3442);
                m.block(vec3(0.0, 0.0, 0.026), vec3(w - 0.06, 0.44, 0.004), 0.0);
                m.paint(Glowing, c);
                for k in 0..6 {
                    let l = m.r(0.15, w - 0.2);
                    m.block(
                        vec3(-w * 0.5 + 0.08 + l * 0.5, 0.15 - k as f32 * 0.06, 0.03),
                        vec3(l, 0.022, 0.003),
                        0.0,
                    );
                }
            });
        });
        m.paint(Steel, 0x50565e);
        m.bar(vec3(x, 0.85, -0.28), vec3(x, 1.3, -0.27), 0.03, 7);
    }
    m.lamp(vec3(0.0, 1.4, 0.5), c, 4.0, 5.0);
}

fn space_crate(m: &mut Maker) {
    let c = m.choose(&[0x38c8ff, 0xffa03a, 0x6affa0]);
    m.paint(Steel, 0x3a4048);
    m.block(vec3(0.0, 0.5, 0.0), vec3(1.08, 0.9, 1.08), 0.0);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.paint(Polymer, 0xc0c6cc);
        m.vary(0.05);
        m.block(vec3(x * 0.5, 0.5, z * 0.5), vec3(0.22, 1.0, 0.22), 0.045);
    }
    for yaw in [0.0, 90.0, 180.0, 270.0] {
        m.at(Vec3::ZERO, yaw, |m| {
            m.paint(Polymer, 0xc0c6cc);
            for y in [0.1, 0.9] {
                m.block(vec3(0.0, y, 0.52), vec3(0.8, 0.18, 0.16), 0.03);
            }
            m.paint(Glowing, c);
            m.block(vec3(0.0, 0.5, 0.545), vec3(0.62, 0.035, 0.02), 0.0);
            m.paint(Steel, 0x7a828a);
            m.cube(vec3(0.0, 0.66, 0.56), vec3(0.26, 0.09, 0.06));
        });
    }
    m.paint(Polymer, 0xc0c6cc);
    m.block(vec3(0.0, 0.97, 0.0), vec3(0.82, 0.08, 0.82), 0.02);
}

fn energy_core(m: &mut Maker) {
    let c = m.choose(&[0x38c8ff, 0xb45cff, 0x6affa0, 0xff8a3a]);
    for (y, f) in [(0.0, 1.0), (4.0, -1.0f32)] {
        m.at(Vec3::ZERO, 0.0, |m| {
            let mut o: Vec<(f32, f32)> = vec![
                (0.0, 0.0),
                (1.05, 0.0),
                (1.05, 0.25),
                (0.85, 0.35),
                (0.85, 0.6),
                (0.55, 0.75),
                (0.0, 0.75),
            ];
            if f < 0.0 {
                o.reverse();
            }
            let o: Vec<(f32, f32)> = o.into_iter().map(|(r, h)| (r, y + h * f)).collect();
            m.paint(Steel, 0x5a626a);
            m.lathe(&o, 28);
        });
        m.paint(Glowing, c);
        m.at(vec3(0.0, y + f * 0.46, 0.0), 0.0, |m| {
            m.lathe(
                &[(0.84, -0.04), (0.87, -0.04), (0.87, 0.04), (0.84, 0.04)],
                28,
            )
        });
    }
    for (_, a) in ring(4) {
        m.paint(Steel, 0x8a929a);
        m.bar(
            polar(0.78, a) + Vec3::Y * 0.4,
            polar(0.78, a) + Vec3::Y * 3.6,
            0.05,
            8,
        );
    }
    m.paint(Glowing, c);
    let o: Vec<(f32, f32)> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            (
                0.26 + (t * PI * 6.0).sin() * 0.05 + (t * PI).sin() * 0.08,
                0.7 + t * 2.6,
            )
        })
        .collect();
    m.lathe(&o, 18);
    for i in 0..3 {
        m.paint(Steel, 0xc0c8d0);
        m.at(vec3(0.0, 1.3 + i as f32 * 0.7, 0.0), 0.0, |m| {
            m.lathe(
                &[
                    (0.52, -0.05),
                    (0.6, -0.05),
                    (0.6, 0.05),
                    (0.52, 0.05),
                    (0.52, -0.05),
                ],
                24,
            )
        });
    }
    m.lamp(vec3(0.0, 2.0, 1.3), c, 22.0, 13.0);
}

fn antenna(m: &mut Maker) {
    m.paint(Steel, 0x8a929a);
    for (_, a) in ring(3) {
        m.bar(polar(0.9, a), polar(0.14, a) + Vec3::Y * 4.2, 0.04, 6);
        for i in 0..5 {
            let (t, u) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
            let p = |a: f32, t: f32| polar(0.9 + (0.14 - 0.9) * t, a) + Vec3::Y * 4.2 * t;
            m.bar(p(a, t), p(a + TAU / 3.0, u), 0.018, 4);
            m.bar(p(a, u), p(a + TAU / 3.0, u), 0.018, 4);
        }
    }
    m.turned(
        vec3(0.0, 4.5, 0.0),
        Quat::from_rotation_y(0.4) * Quat::from_rotation_x(0.95),
        |m| {
            m.paint(Polymer, 0xd8dce0);
            m.lathe(
                &[
                    (0.0, -0.05),
                    (0.6, 0.05),
                    (1.15, 0.3),
                    (1.55, 0.68),
                    (1.6, 0.68),
                    (1.58, 0.72),
                    (1.12, 0.35),
                    (0.58, 0.1),
                    (0.0, 0.0),
                ],
                28,
            );
            m.paint(Steel, 0x5a626a);
            for (_, a) in ring(3) {
                m.bar(polar(1.3, a) + Vec3::Y * 0.5, Vec3::Y * 1.35, 0.018, 5);
            }
            m.paint(Glowing, 0xff5a3a);
            m.lump(Vec3::Y * 1.4, Vec3::splat(0.09), 1, 0.0, false);
        },
    );
}

fn dome(m: &mut Maker) {
    let r = 4.0;
    m.paint(Steel, 0x6a7078);
    m.lathe(&[(0.0, 0.0), (r + 0.3, 0.0), (r + 0.3, 0.5), (r, 0.6)], 32);
    let (sides, rows) = (16, 5);
    let p = |i: usize, j: usize, k: f32| {
        let (a, b) = (
            i as f32 / sides as f32 * TAU,
            j as f32 / rows as f32 * PI * 0.47,
        );
        polar(r * k * b.cos(), a) + Vec3::Y * (0.6 + r * 0.8 * k * b.sin())
    };
    for i in 0..sides {
        for j in 0..rows {
            let q = [
                p(i, j, 1.0),
                p(i + 1, j, 1.0),
                p(i + 1, j + 1, 1.0),
                p(i, j + 1, 1.0),
            ];
            let mid = (q[0] + q[1] + q[2] + q[3]) / 4.0;
            let lit = j == 1 && i % 2 == 0;
            m.paint(Steel, 0x4a5058);
            m.face(&q);
            m.paint(
                if lit { Glowing } else { Polymer },
                if lit { 0xffd8a0 } else { 0xd8dcdc },
            );
            if !lit {
                m.vary(0.05);
            }
            let out = (mid - Vec3::Y * 0.6).normalize() * 0.06;
            let f = q.map(|p| mid + (p - mid) * 0.94 + out);
            m.face(&f);
            for k in 0..4 {
                m.face(&[q[k], q[(k + 1) % 4], f[(k + 1) % 4], f[k]]);
            }
        }
    }
    m.at(vec3(0.0, 0.0, r + 0.2), 0.0, |m| {
        m.paint(Polymer, 0xc0c6cc);
        m.block(vec3(0.0, 1.35, 0.0), vec3(2.2, 2.7, 1.4), 0.12);
        m.paint(Steel, 0x3a4048);
        m.block(vec3(0.0, 1.2, 0.71), vec3(1.4, 2.3, 0.05), 0.02);
        m.paint(Glowing, 0x38c8ff);
        m.block(vec3(0.0, 2.45, 0.72), vec3(1.2, 0.07, 0.06), 0.0);
        m.lamp(vec3(0.0, 2.3, 1.4), 0x9ae0ff, 9.0, 8.0);
    });
    m.paint(Steel, 0x8a929a);
    m.bar(vec3(0.8, 3.6, 0.0), vec3(0.8, 5.4, 0.0), 0.03, 5);
}

fn five_star(r: f32, inner: f32, z: f32, m: &mut Maker) {
    // Two raised faces that meet at the edge.
    let p = |i: usize| {
        let a = i as f32 / 10.0 * TAU;
        let k = if i % 2 == 0 { r } else { inner };
        vec3(a.sin() * k, a.cos() * k, 0.0)
    };
    // As solids it is a disc with five points, and only the disc where it is small.
    let small = r < 0.2;
    let wide = if small { r * 1.2 } else { inner * 1.9 };
    m.note(
        super::solids::Form::Cylinder,
        Vec3::ZERO,
        Quat::from_rotation_x(PI * 0.5),
        vec3(wide, z * 1.7, wide),
    );
    for i in (0..10).step_by(2).filter(|_| !small) {
        m.note_flat(&[p(i + 9), p(i), p(i + 1)], z * 1.2, 0.5);
    }
    m.one(|m| {
        for i in 0..10 {
            m.face(&[p(i + 1), p(i), vec3(0.0, 0.0, z)]);
            m.face(&[p(i), p(i + 1), vec3(0.0, 0.0, -z)]);
        }
    });
}

fn coin(m: &mut Maker) {
    m.turned(vec3(0.0, 0.3, 0.0), Quat::from_rotation_x(PI * 0.5), |m| {
        m.paint(Gold, 0xffc83a);
        m.lathe(
            &[
                (0.0, -0.03),
                (0.23, -0.03),
                (0.24, -0.045),
                (0.29, -0.045),
                (0.3, -0.03),
                (0.3, 0.03),
                (0.29, 0.045),
                (0.24, 0.045),
                (0.23, 0.03),
                (0.0, 0.03),
            ],
            28,
        );
    });
    m.paint(Gold, 0xffe48a);
    m.at(vec3(0.0, 0.3, 0.0), 0.0, |m| {
        five_star(0.17, 0.075, 0.06, m)
    });
}

fn gem(m: &mut Maker) {
    let c = m.choose(&[0x2ad8ff, 0xff3a6a, 0x4aff7a, 0xffc02a, 0xb45cff]);
    m.paint(Glowing, c);
    let tip = Quat::from_rotation_arc(Vec3::ONE.normalize(), Vec3::Y);
    for turn in [0.0, PI / 3.0] {
        m.note(
            super::solids::Form::Box,
            Vec3::Y * 0.25,
            Quat::from_rotation_y(turn) * tip,
            Vec3::splat(0.29),
        );
    }
    m.one(|m| gem_faces(m, c));
}
fn gem_faces(m: &mut Maker, c: u32) {
    let k = |r: f32, a: f32, y: f32| polar(r, a) + Vec3::Y * y;
    let half = TAU / 16.0;
    for (_, a) in ring(8) {
        let b = a + TAU / 8.0;
        m.paint(Glowing, c);
        m.vary(0.3);
        m.face(&[Vec3::ZERO, k(0.26, b, 0.32), k(0.26, a, 0.32)]);
        m.vary(0.3);
        m.face(&[k(0.26, a, 0.32), k(0.26, b, 0.32), k(0.16, a + half, 0.46)]);
        m.vary(0.3);
        m.face(&[
            k(0.26, b, 0.32),
            k(0.16, b + half, 0.46),
            k(0.16, a + half, 0.46),
        ]);
        m.face(&[
            k(0.16, a + half, 0.46),
            k(0.16, b + half, 0.46),
            Vec3::Y * 0.46,
        ]);
    }
}

fn heart(m: &mut Maker) {
    m.paint(Ceramic, 0xf02a4a);
    for x in [-0.115, 0.115] {
        m.note(
            super::solids::Form::Ball,
            vec3(x, 0.365, 0.0),
            Quat::IDENTITY,
            vec3(0.27, 0.27, 0.22),
        );
    }
    m.note(
        super::solids::Form::Box,
        vec3(0.0, 0.27, 0.0),
        Quat::from_rotation_z(PI * 0.25),
        vec3(0.3, 0.3, 0.19),
    );
    m.one(heart_faces);
}
fn heart_faces(m: &mut Maker) {
    // Rows of rings around a heart outline.
    let (n, rows) = (28, 7);
    let p = |i: usize, j: usize| {
        let t = i as f32 / n as f32 * TAU;
        let b = (j as f32 / rows as f32 - 0.5) * PI;
        let (x, y) = (
            16.0 * t.sin().powi(3),
            13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos(),
        );
        vec3(
            x * b.cos() * 0.016,
            0.27 + (y + 2.0) * b.cos() * 0.016,
            b.sin() * 0.13,
        )
    };
    for i in 0..n {
        for j in 0..rows {
            m.face(&[p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)]);
        }
    }
}

fn key(m: &mut Maker) {
    m.paint(Gold, 0xffc83a);
    let ringy: Vec<(Vec3, f32)> = (0..=20)
        .map(|i| {
            let a = i as f32 / 20.0 * TAU;
            (vec3(a.sin() * 0.13, 0.62 + a.cos() * 0.13, 0.0), 0.032)
        })
        .collect();
    m.tube(&ringy, 8);
    m.at(vec3(0.0, 0.02, 0.0), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.035, 0.0),
                (0.032, 0.36),
                (0.055, 0.38),
                (0.055, 0.42),
                (0.032, 0.44),
                (0.032, 0.47),
                (0.0, 0.47),
            ],
            10,
        )
    });
    for (y, w) in [(0.07, 0.15), (0.15, 0.11), (0.21, 0.15)] {
        m.cube(vec3(w * 0.5 + 0.01, y, 0.0), vec3(w, 0.05, 0.04));
    }
    let c = m.choose(&[0xff3a4a, 0x2ad8ff, 0x4aff7a]);
    m.paint(Glowing, c);
    m.lump(vec3(0.0, 0.62, 0.0), Vec3::splat(0.055), 0, 0.0, true);
}

fn star(m: &mut Maker) {
    let c = m.choose(&[0xffcf3a, 0x5ad8ff, 0xff7ac0]);
    m.paint(Glowing, c);
    m.at(vec3(0.0, 0.42, 0.0), 0.0, |m| {
        five_star(0.42, 0.19, 0.13, m)
    });
    m.lamp(vec3(0.0, 0.5, 0.6), c, 4.0, 5.0);
}

fn potion(m: &mut Maker) {
    let c = m.choose(&[0xff3a4a, 0x3a9aff, 0x4aff7a, 0xc05cff]);
    m.paint(Glowing, c);
    m.lathe(
        &[
            (0.0, 0.01),
            (0.12, 0.02),
            (0.165, 0.1),
            (0.165, 0.17),
            (0.13, 0.25),
            (0.05, 0.3),
        ],
        16,
    );
    m.paint(Ceramic, 0xc8dce4);
    m.lathe(
        &[
            (0.05, 0.3),
            (0.045, 0.4),
            (0.065, 0.41),
            (0.065, 0.44),
            (0.0, 0.44),
        ],
        14,
    );
    m.paint(Walnut, 0xb08050);
    m.post(vec3(0.0, 0.42, 0.0), 0.04, 0.045, 0.08, 10);
    m.paint(Gold, 0xd0a850);
    m.at(vec3(0.0, 0.29, 0.0), 0.0, |m| {
        m.lathe(
            &[(0.05, 0.0), (0.066, 0.0), (0.066, 0.03), (0.05, 0.03)],
            12,
        )
    });
}

fn island(m: &mut Maker, w: f32, d: f32) {
    m.paint(Grass, 0x5f9a3a);
    m.block(vec3(0.0, -0.12, 0.0), vec3(w, 0.24, d), 0.1);
    // A ragged edge of grass that hangs over.
    let (nx, nz) = ((w / 0.32) as usize, (d / 0.32) as usize);
    let edge = |m: &mut Maker, p: Vec3, yaw: f32| {
        let (l, k) = (m.r(0.14, 0.4), m.r(0.18, 0.24));
        m.paint(Grass, 0x6fae44);
        m.vary(0.12);
        m.at(p, yaw, |m| {
            m.plate(
                &[
                    vec2(-k, 0.0),
                    vec2(-k * 0.75, -l * 0.7),
                    vec2(0.0, -l),
                    vec2(k * 0.75, -l * 0.7),
                    vec2(k, 0.0),
                ],
                vec3(0.0, -0.1, 0.0),
                0.09,
            )
        });
    };
    for i in 0..nx {
        let x = ((i as f32 + 0.5) / nx as f32 - 0.5) * (w - 0.1);
        edge(m, vec3(x, 0.0, d * 0.5), 0.0);
        edge(m, vec3(x, 0.0, -d * 0.5), 180.0);
    }
    for i in 0..nz {
        let z = ((i as f32 + 0.5) / nz as f32 - 0.5) * (d - 0.1);
        edge(m, vec3(w * 0.5, 0.0, z), 90.0);
        edge(m, vec3(-w * 0.5, 0.0, z), -90.0);
    }
    m.paint(Stone, 0x8a5f3e);
    m.block(vec3(0.0, -0.55, 0.0), vec3(w * 0.94, 0.7, d * 0.94), 0.12);
    let n = (w * d * 1.3) as usize;
    for _ in 0..n {
        let c = m.pick(&[0x8a5f3e, 0x7a5236, 0x9a6e48, 0x8a8078]);
        m.paint(Stone, c);
        m.vary(0.1);
        let p = vec3(m.r(-0.42, 0.42) * w, 0.0, m.r(-0.42, 0.42) * d);
        let deep = 1.0 - (p.x / w * 2.0).abs().max((p.z / d * 2.0).abs());
        let s = m.r(0.3, 0.55);
        m.lump(
            p - Vec3::Y * (0.8 + deep * 0.6),
            vec3(s, s * 1.1, s),
            1,
            0.25,
            true,
        );
    }
    for _ in 0..(w * d * 9.0) as usize {
        let c = m.pick(&[0x5f9a3a, 0x74b44a, 0x88c65a]);
        m.leaf_paint(c);
        let p = vec3(m.r(-0.48, 0.48) * w, 0.0, m.r(-0.48, 0.48) * d);
        let h = m.r(0.06, 0.17);
        let tip = p + vec3(m.r(-0.06, 0.06), h, m.r(-0.06, 0.06));
        m.blade(p, tip, 0.035);
    }
    for _ in 0..(w * d * 0.5) as usize {
        let c = m.pick(&[0xffffff, 0xffd23a, 0xff7aa8]);
        let p = vec3(m.r(-0.44, 0.44) * w, 0.13, m.r(-0.44, 0.44) * d);
        for (_, a) in ring(5) {
            m.leaf_paint(c);
            let k = polar(1.0, a);
            m.leaf(
                p + k * 0.04,
                (k + Vec3::Y * 0.3).normalize(),
                Vec3::Y,
                0.075,
                0.05,
                Vec3::Y,
            );
        }
    }
}
fn platform(m: &mut Maker) {
    m.at(Vec3::ZERO, 0.0, |m| island(m, 3.0, 3.0));
}
fn platform_long(m: &mut Maker) {
    m.at(Vec3::ZERO, 0.0, |m| island(m, 7.0, 3.0));
}

fn brick_block(m: &mut Maker) {
    m.paint(Stone, 0x5a3428);
    m.block(vec3(0.0, 0.5, 0.0), Vec3::splat(0.96), 0.0);
    for yaw in [0.0, 90.0, 180.0, 270.0] {
        m.at(Vec3::ZERO, yaw, |m| {
            for j in 0..4 {
                for i in 0..if j % 2 == 0 { 2 } else { 3 } {
                    let (x, w) = if j % 2 == 0 {
                        (i as f32 * 0.5 - 0.25, 0.48)
                    } else {
                        ([-0.375, 0.0, 0.375][i], [0.23, 0.48, 0.23][i])
                    };
                    m.paint(Plaster, 0xc8643c);
                    m.vary(0.12);
                    m.block(
                        vec3(x, 0.125 + j as f32 * 0.25, 0.46),
                        vec3(w, 0.23, 0.08),
                        0.025,
                    );
                }
            }
        });
    }
    m.paint(Plaster, 0xd87a4c);
    m.block(vec3(0.0, 0.97, 0.0), vec3(0.98, 0.06, 0.98), 0.025);
}

fn surprise_block(m: &mut Maker) {
    m.paint(Gold, 0xffb52a);
    m.block(vec3(0.0, 0.5, 0.0), Vec3::splat(0.94), 0.05);
    for f in 0..6 {
        let q = match f {
            0..4 => Quat::from_rotation_y(f as f32 * PI * 0.5),
            4 => Quat::from_rotation_x(PI * 0.5),
            _ => Quat::from_rotation_x(-PI * 0.5),
        };
        m.turned(vec3(0.0, 0.5, 0.0), q, |m| {
            m.paint(Gold, 0xffd06a);
            for s in [-1.0, 1.0] {
                m.block(vec3(s * 0.45, 0.0, 0.47), vec3(0.1, 1.0, 0.06), 0.02);
                m.block(vec3(0.0, s * 0.45, 0.47), vec3(0.8, 0.1, 0.06), 0.02);
            }
            m.paint(Glowing, 0xfff4d0);
            for (x, y, w, h) in [
                (-0.13, 0.17, 0.09, 0.1),
                (0.0, 0.25, 0.26, 0.09),
                (0.14, 0.14, 0.09, 0.2),
                (0.05, 0.02, 0.16, 0.09),
                (0.0, -0.07, 0.09, 0.12),
                (0.0, -0.24, 0.1, 0.1),
            ] {
                m.block(vec3(x, y, 0.475), vec3(w, h, 0.03), 0.0);
            }
        });
    }
}

fn spring(m: &mut Maker) {
    m.paint(Steel, 0x5a626a);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.5, 0.0),
            (0.5, 0.08),
            (0.44, 0.12),
            (0.0, 0.12),
        ],
        24,
    );
    m.paint(Steel, 0xc8d0d8);
    let coil: Vec<(Vec3, f32)> = (0..=72)
        .map(|i| {
            let t = i as f32 / 72.0;
            (
                polar(0.28, t * TAU * 4.0) + Vec3::Y * (0.12 + t * 0.32),
                0.03,
            )
        })
        .collect();
    m.tube(&coil, 6);
    m.paint(Polymer, 0xe8322a);
    m.at(vec3(0.0, 0.44, 0.0), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.46, 0.0),
                (0.5, 0.04),
                (0.5, 0.09),
                (0.45, 0.13),
                (0.0, 0.14),
            ],
            24,
        )
    });
    m.paint(Polymer, 0xf8f0e0);
    m.at(vec3(0.0, 0.575, 0.0), 0.0, |m| {
        m.lathe(&[(0.3, 0.0), (0.2, 0.012), (0.12, 0.0)], 24)
    });
}

fn flag(m: &mut Maker) {
    let c = m.choose(&[0xe8322a, 0x2a8aff, 0x3ac85a, 0xffb52a]);
    m.paint(Stone, 0xb0a998);
    m.cube(vec3(0.0, 0.15, 0.0), vec3(0.9, 0.3, 0.9));
    m.cube(vec3(0.0, 0.38, 0.0), vec3(0.6, 0.18, 0.6));
    m.paint(Steel, 0xd8dce0);
    m.post(vec3(0.0, 0.4, 0.0), 0.06, 0.05, 4.4, 10);
    m.paint(Gold, 0xffc83a);
    m.lump(vec3(0.0, 4.9, 0.0), Vec3::splat(0.15), 2, 0.0, false);
    let n = 10;
    let p = |i: usize, top: bool| {
        let t = i as f32 / n as f32;
        vec3(
            0.05 + t * 1.7,
            if top { 4.65 } else { 3.55 } - t * 0.08,
            (t * 7.0).sin() * 0.13 * t,
        )
    };
    for i in 0..n {
        m.paint(Plaster, c);
        let q = [p(i, false), p(i + 1, false), p(i + 1, true), p(i, true)];
        m.face(&q);
        m.face(&[q[3], q[2], q[1], q[0]]);
    }
    m.paint(Plaster, 0xfff8e8);
    m.at(vec3(0.85, 4.08, 0.0), 0.0, |m| {
        five_star(0.32, 0.14, 0.16, m)
    });
}

//! Houses, stalls and street furniture of an old town.

use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "timber-house",
        theme: "village",
        about: "Two-storey house with a timber frame, tiled roof, shutters and flower boxes. About 7 x 8 x 6 m",
        make: timber_house,
    },
    Block {
        name: "stone-cottage",
        theme: "village",
        about: "Low house of rough stone with a steep thatched or slate roof. About 6 x 5 x 5 m",
        make: stone_cottage,
    },
    Block {
        name: "stone-tower",
        theme: "village",
        about: "Round tower with battlements or a pointed roof, lit windows. 13 m high",
        make: stone_tower,
    },
    Block {
        name: "gatehouse",
        theme: "village",
        about: "Stone gate with a passage 3 m wide to walk through and battlements on top",
        make: gatehouse,
    },
    Block {
        name: "town-wall",
        theme: "village",
        about: "Piece of thick stone wall with battlements, 6 m long and 4 m high. Put them end to end",
        make: town_wall,
    },
    Block {
        name: "market-stall",
        theme: "village",
        about: "Stall with a striped cloth roof and goods on display",
        make: market_stall,
    },
    Block {
        name: "well",
        theme: "village",
        about: "Stone well with a small roof, rope and bucket",
        make: well,
    },
    Block {
        name: "fountain",
        theme: "village",
        about: "Round stone fountain with two bowls and water, 5 m wide",
        make: fountain,
    },
    Block {
        name: "fence",
        theme: "village",
        about: "Wooden fence, 3 m long. Put them end to end",
        make: fence,
    },
    Block {
        name: "garden-wall",
        theme: "village",
        about: "Low wall of loose stones, 3 m long",
        make: garden_wall,
    },
    Block {
        name: "street-lamp",
        theme: "village",
        about: "Iron street lamp with a warm light, 3.6 m high",
        make: street_lamp,
    },
    Block {
        name: "bench",
        theme: "village",
        about: "Wooden bench with iron legs",
        make: bench,
    },
    Block {
        name: "barrel",
        theme: "village",
        about: "Wooden barrel with iron hoops",
        make: barrel,
    },
    Block {
        name: "crate",
        theme: "village",
        about: "Wooden crate with boards and braces, 0.9 m",
        make: crate_box,
    },
    Block {
        name: "goods",
        theme: "village",
        about: "Pile of crates, barrels and sacks",
        make: goods,
    },
    Block {
        name: "cart",
        theme: "village",
        about: "Two-wheeled wooden cart with hay",
        make: cart,
    },
    Block {
        name: "signpost",
        theme: "village",
        about: "Wooden post with direction boards",
        make: signpost,
    },
    Block {
        name: "bridge",
        theme: "village",
        about: "Arched stone bridge to walk over, 10 m long and 3 m wide",
        make: bridge,
    },
    Block {
        name: "windmill",
        theme: "village",
        about: "Windmill with four sails, 14 m high",
        make: windmill,
    },
];

const STONES: [u32; 4] = [0x8f887c, 0xa39a8b, 0x7c766c, 0xb0a794];
const DARK_WOOD: u32 = 0x4a3222;

fn window(
    m: &mut Maker,
    w: f32,
    h: f32,
    lit: bool,
    frame: u32,
    shutters: Option<u32>,
    flowers: bool,
) {
    // In the wall's own place: X along the wall, Z outwards, middle of the window at 0.
    m.paint(
        if lit { Glowing } else { Ceramic },
        if lit { 0xc08a4a } else { 0x27333d },
    );
    m.block(vec3(0.0, 0.0, -0.02), vec3(w, h, 0.05), 0.0);
    m.paint(Walnut, frame);
    let t = 0.09;
    for s in [-1.0, 1.0] {
        m.beam(
            vec3(s * (w + t) * 0.5, -h * 0.5 - t, 0.03),
            vec3(s * (w + t) * 0.5, h * 0.5 + t, 0.03),
            t,
            0.13,
        );
        m.beam(
            vec3(-w * 0.5, s * (h + t) * 0.5, 0.03),
            vec3(w * 0.5, s * (h + t) * 0.5, 0.03),
            t,
            0.13,
        );
    }
    m.beam(
        vec3(0.0, -h * 0.5, 0.02),
        vec3(0.0, h * 0.5, 0.02),
        0.045,
        0.06,
    );
    m.beam(
        vec3(-w * 0.5, h * 0.12, 0.02),
        vec3(w * 0.5, h * 0.12, 0.02),
        0.045,
        0.06,
    );
    m.beam(
        vec3(-w * 0.5 - 0.17, -h * 0.5 - 0.12, 0.08),
        vec3(w * 0.5 + 0.17, -h * 0.5 - 0.12, 0.08),
        0.06,
        0.24,
    );
    if let Some(c) = shutters {
        for s in [-1.0f32, 1.0] {
            let x = s * (w * 0.75 + 0.13);
            m.paint(Walnut, c);
            for i in 0..3 {
                m.vary(0.1);
                let x = x + (i as f32 - 1.0) * w * 0.16;
                m.beam(
                    vec3(x, -h * 0.5, 0.05),
                    vec3(x, h * 0.5, 0.05),
                    w * 0.155,
                    0.045,
                );
            }
            m.vary(0.05);
            for y in [-0.3, 0.3] {
                m.beam(
                    vec3(x - w * 0.23, y * h, 0.085),
                    vec3(x + w * 0.23, y * h, 0.085),
                    0.08,
                    0.03,
                );
            }
        }
    }
    if flowers {
        m.paint(Walnut, 0x6b4630);
        m.cube(vec3(0.0, -h * 0.5 - 0.02, 0.24), vec3(w * 1.05, 0.2, 0.22));
        let bloom = m.pick(&[0xe0405a, 0xf2a0c0, 0xf4d050, 0xd65ad0, 0xff7040]);
        for i in 0..26 {
            let p = vec3(
                m.r(-0.5, 0.5) * w,
                -h * 0.5 + m.r(0.08, 0.26),
                0.24 + m.r(-0.12, 0.16),
            );
            m.leaf_paint(if i % 3 == 0 { bloom } else { 0x4d7a30 });
            m.vary(0.15);
            let a = vec3(m.r(-1.0, 1.0), m.r(-0.2, 0.8), m.r(-0.3, 1.0)).normalize();
            m.leaf(p, a, Vec3::Y, 0.15, 0.11, vec3(0.0, 0.8, 0.6));
        }
    }
}

fn door(m: &mut Maker, w: f32, h: f32, color: u32) {
    // Its foot is at 0.
    let planks = 5;
    for i in 0..planks {
        m.paint(Walnut, color);
        m.vary(0.12);
        let x = (i as f32 + 0.5) / planks as f32 * w - w * 0.5;
        m.beam(
            vec3(x, 0.0, 0.0),
            vec3(x, h, 0.0),
            w / planks as f32 - 0.012,
            0.07,
        );
    }
    m.paint(Iron, 0x35322f);
    for y in [0.22, 0.78] {
        m.cube(vec3(-w * 0.08, y * h, 0.045), vec3(w * 0.8, 0.055, 0.025));
    }
    m.paint(Gold, 0xc09a50);
    m.lump(
        vec3(w * 0.36, h * 0.48, 0.08),
        Vec3::splat(0.045),
        1,
        0.0,
        false,
    );
    m.paint(Walnut, DARK_WOOD);
    for s in [-1.0, 1.0] {
        m.beam(
            vec3(s * (w * 0.5 + 0.08), 0.0, 0.04),
            vec3(s * (w * 0.5 + 0.08), h + 0.16, 0.04),
            0.16,
            0.2,
        );
    }
    m.beam(
        vec3(-w * 0.5 - 0.22, h + 0.09, 0.05),
        vec3(w * 0.5 + 0.22, h + 0.09, 0.05),
        0.18,
        0.24,
    );
    m.paint(Stone, 0x9a9184);
    m.cube(vec3(0.0, -0.06, 0.32), vec3(w + 0.5, 0.2, 0.6));
}

fn lantern(m: &mut Maker, at: Vec3, color: u32, strength: f32) {
    m.at(at, 0.0, |m| {
        m.paint(Glowing, color);
        m.lathe(&[(0.0, -0.13), (0.07, -0.12), (0.085, 0.08), (0.0, 0.1)], 6);
        m.paint(Iron, 0x2b2927);
        m.lathe(
            &[(0.0, -0.17), (0.09, -0.16), (0.10, -0.12), (0.0, -0.12)],
            6,
        );
        m.lathe(
            &[
                (0.0, 0.08),
                (0.14, 0.08),
                (0.10, 0.15),
                (0.03, 0.22),
                (0.0, 0.25),
            ],
            6,
        );
        for (_, a) in ring(6) {
            let p = polar(0.097, a);
            m.bar(p - Vec3::Y * 0.13, p + Vec3::Y * 0.09, 0.009, 4);
        }
        m.lamp(Vec3::ZERO, color, strength, 9.0);
    });
}

/// A roof with its ridge along X, made of rows of single tiles. The walls end at y = 0.
fn roof(m: &mut Maker, long: f32, deep: f32, rise: f32, over: f32, colors: &[u32], tile: Vec2) {
    let half = deep * 0.5;
    let slope = (rise / half).atan();
    let full = (half + over) / slope.cos();
    let rows = (full / tile.y).ceil() as usize;
    for side in [0.0, 180.0] {
        m.at(Vec3::ZERO, side, |m| {
            m.turned(vec3(0.0, rise, 0.0), Quat::from_rotation_x(slope), |m| {
                // Z now runs down the slope.
                m.paint(Walnut, 0x5a3f2b);
                m.block(
                    vec3(0.0, -0.07, full * 0.5),
                    vec3(long + over * 1.6, 0.1, full),
                    0.0,
                );
                for j in 0..rows {
                    let z = full - (j as f32 + 0.5) * tile.y;
                    let mut x = -long * 0.5 - over + if j % 2 == 0 { 0.0 } else { tile.x * 0.5 };
                    let end = long * 0.5 + over;
                    let mut first = true;
                    while x < end - 0.02 {
                        let mut w = tile.x;
                        if first && j % 2 == 1 {
                            x = -long * 0.5 - over;
                            w = tile.x * 0.5;
                        }
                        first = false;
                        w = w.min(end - x);
                        let c = m.pick(colors);
                        m.paint(RoofTiles, c);
                        m.vary(0.13);
                        m.base.0 = Plaster;
                        m.vary(0.13);
                        let lift = m.r(0.0, 0.012);
                        let (cx, hw, len) = (x + w * 0.5, w * 0.5 - 0.006, tile.y * 1.25);
                        // Only what can be seen: top, lower edge and sides, tilted over the row below.
                        let (z0, z1) = (z - tile.y * 0.62, z - tile.y * 0.62 + len);
                        let (y0, y1) = (0.0 + lift, 0.055 + lift);
                        let bow = 0.018;
                        let top = [
                            vec3(cx - hw, y1, z1),
                            vec3(cx, y1 + bow, z1),
                            vec3(cx + hw, y1, z1),
                        ];
                        let back = [
                            vec3(cx - hw, y0 + 0.012, z0),
                            vec3(cx, y0 + 0.012 + bow, z0),
                            vec3(cx + hw, y0 + 0.012, z0),
                        ];
                        m.face(&[top[0], top[1], back[1], back[0]]);
                        m.face(&[top[1], top[2], back[2], back[1]]);
                        let low = Vec3::Y * 0.05;
                        m.face(&[top[0] - low, top[2] - low, top[2], top[1], top[0]]);
                        m.face(&[top[0] - low, top[0], back[0]]);
                        m.face(&[top[2], top[2] - low, back[2]]);
                        x += w;
                    }
                }
                // Boards along the edge of the gable.
                m.paint(Walnut, DARK_WOOD);
                for s in [-1.0, 1.0] {
                    let x = s * (long * 0.5 + over * 0.92);
                    m.beam(vec3(x, -0.06, 0.0), vec3(x, -0.06, full), 0.07, 0.2);
                }
            });
        });
    }
    let c = colors[0];
    let n = ((long + over * 2.0) / 0.36) as usize;
    for i in 0..n {
        m.paint(Plaster, c);
        m.vary(0.12);
        let x = ((i as f32 + 0.5) / n as f32 - 0.5) * (long + over * 2.0);
        m.turned(
            vec3(x - 0.2, rise + 0.03, 0.0),
            Quat::from_rotation_z(-PI / 2.0 + 0.04),
            |m| m.lathe(&[(0.0, 0.0), (0.12, 0.0), (0.105, 0.42), (0.0, 0.42)], 8),
        );
    }
}

fn gable(m: &mut Maker, long: f32, deep: f32, rise: f32, wall: (Material, u32), timber: bool) {
    for s in [90.0, -90.0] {
        m.at(Vec3::ZERO, s, |m| {
            let z = long * 0.5;
            m.paint(wall.0, wall.1);
            m.face(&[
                vec3(-deep * 0.5, 0.0, z),
                vec3(deep * 0.5, 0.0, z),
                vec3(0.0, rise, z),
            ]);
            if timber {
                m.paint(Walnut, DARK_WOOD);
                for k in [-0.5, 0.0, 0.5f32] {
                    m.vary(0.1);
                    m.beam(
                        vec3(k * deep * 0.5, 0.0, z),
                        vec3(k * deep * 0.5, rise * (1.0 - k.abs()) - 0.1, z),
                        0.15,
                        0.1,
                    );
                }
                m.beam(
                    vec3(-deep * 0.26, rise * 0.45, z),
                    vec3(deep * 0.26, rise * 0.45, z),
                    0.15,
                    0.12,
                );
            }
        });
    }
}

fn chimney(m: &mut Maker, at: Vec3, high: f32) {
    m.at(at, 0.0, |m| {
        m.paint(Bricks, 0x9a5b45);
        m.cube(vec3(0.0, high * 0.5, 0.0), vec3(0.62, high, 0.62));
        m.paint(Stone, 0x8f887c);
        m.cube(vec3(0.0, high, 0.0), vec3(0.78, 0.12, 0.78));
        m.paint(Plaster, 0xa8593c);
        for x in [-0.15, 0.15] {
            m.post(vec3(x, high + 0.05, 0.0), 0.10, 0.08, 0.34, 8);
        }
    });
}

fn timber_house(m: &mut Maker) {
    let (long, deep) = (m.r(5.6, 7.4), m.r(4.8, 5.8));
    let (h0, h1, out) = (2.8, 2.6, 0.32);
    let wall = m.choose(&[0xe8d9b8, 0xd9a86a, 0xdfe2da, 0xc9826a, 0xe9c98a, 0xb9c6b0]);
    let tiles: &[u32] = m.choose::<&[u32]>(&[
        &[0xa8482c, 0xb85a38, 0x964026, 0xc06a44],
        &[0x4c5a68, 0x56667a, 0x424e5c, 0x64748a],
        &[0x8a5a3a, 0x9c6a44, 0x7a4c30],
        &[0x5c6e48, 0x6e7e54, 0x50623e],
    ]);
    let shutter = m.choose(&[0x3f6b52, 0x7a2f2a, 0x35557a, 0x86602e, 0x4d6b7a]);
    let stone = m.variant % 3 != 2;
    // Ground floor.
    m.masonry(
        vec3(0.0, -0.3, deep * 0.5 - 0.16),
        vec3(long + 0.12, 0.75, 0.42),
        0.36,
        &STONES,
    );
    for yaw in [90.0, 180.0, 270.0f32] {
        let (w, d) = if yaw == 180.0 {
            (long, deep)
        } else {
            (deep, long)
        };
        m.at(Vec3::ZERO, yaw, |m| {
            m.masonry(
                vec3(0.0, -0.3, d * 0.5 - 0.16),
                vec3(w + 0.12, 0.75, 0.42),
                0.36,
                &STONES,
            )
        });
    }
    if stone {
        m.paint(Stone, 0xb5ac9a);
    } else {
        m.paint(Plaster, wall);
    }
    m.block(vec3(0.0, h0 * 0.5, 0.0), vec3(long, h0, deep), 0.0);
    if stone {
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            for j in 0..6 {
                let c = m.pick(&STONES);
                m.paint(Stone, c);
                m.vary(0.1);
                let (a, b) = if j % 2 == 0 {
                    (0.62, 0.36)
                } else {
                    (0.36, 0.62)
                };
                m.block(
                    vec3(
                        x * (long * 0.5 + 0.04 - a * 0.5),
                        0.62 + j as f32 * 0.36,
                        z * (deep * 0.5 + 0.04 - b * 0.5),
                    ),
                    vec3(a, 0.345, b),
                    0.03,
                );
            }
        }
    }
    // Upper floor, which sticks out.
    let (l1, d1) = (long + out * 2.0, deep + out * 2.0);
    m.paint(Plaster, wall);
    m.block(vec3(0.0, h0 + h1 * 0.5, 0.0), vec3(l1, h1, d1), 0.0);
    let door_x = m.r(-0.22, 0.22) * long;
    for yaw in [0.0, 90.0, 180.0, 270.0f32] {
        let front = yaw == 0.0;
        let (w, d, w1, dd1) = if yaw % 180.0 == 0.0 {
            (long, deep, l1, d1)
        } else {
            (deep, long, d1, l1)
        };
        m.at(Vec3::ZERO, yaw, |m| {
            let z = dd1 * 0.5;
            m.paint(Walnut, DARK_WOOD);
            // Ends of the floor beams under the part that sticks out.
            let n = (w1 / 0.75) as usize;
            for i in 0..n {
                m.vary(0.12);
                let x = ((i as f32 + 0.5) / n as f32 - 0.5) * w1;
                m.cube(
                    vec3(x, h0 - 0.1, z - out * 0.5 + 0.03),
                    vec3(0.17, 0.19, out + 0.12),
                );
            }
            let (low, high) = (h0 + 0.08, h0 + h1 - 0.08);
            m.vary(0.08);
            m.beam(
                vec3(-w1 * 0.5 - 0.04, low, z),
                vec3(w1 * 0.5 + 0.04, low, z),
                0.2,
                0.14,
            );
            m.beam(
                vec3(-w1 * 0.5 - 0.04, high, z),
                vec3(w1 * 0.5 + 0.04, high, z),
                0.2,
                0.14,
            );
            let bays = (w1 / 1.35).round() as usize;
            let bay = w1 / bays as f32;
            for i in 0..=bays {
                m.vary(0.12);
                let edge = i == 0 || i == bays;
                let x = -w1 * 0.5 + i as f32 * bay
                    - if i == 0 {
                        -0.08
                    } else if edge {
                        0.08
                    } else {
                        0.0
                    };
                m.beam(
                    vec3(x, low, z),
                    vec3(x, high, z),
                    if edge { 0.2 } else { 0.15 },
                    0.13,
                );
            }
            for i in 0..bays {
                let x = -w1 * 0.5 + (i as f32 + 0.5) * bay;
                let opening = i % 2 == bays % 2 || bays < 4 && i == bays / 2;
                m.paint(Walnut, DARK_WOOD);
                if opening {
                    m.beam(
                        vec3(x - bay * 0.5, low + 0.62, z),
                        vec3(x + bay * 0.5, low + 0.62, z),
                        0.12,
                        0.1,
                    );
                    let (lit, flowers) =
                        (m.chance(0.45), m.chance(if front { 0.75 } else { 0.25 }));
                    m.at(vec3(x, low + 1.32, z + 0.02), 0.0, |m| {
                        window(m, bay * 0.52, 1.05, lit, 0x5e4632, None, flowers)
                    });
                } else if m.chance(0.7) {
                    let s = if i * 2 < bays { 1.0 } else { -1.0 };
                    m.beam(
                        vec3(x - s * bay * 0.42, low + 0.1, z - 0.01),
                        vec3(x + s * bay * 0.42, high - 0.1, z - 0.01),
                        0.14,
                        0.1,
                    );
                } else {
                    m.beam(
                        vec3(x - bay * 0.42, low + 0.1, z - 0.01),
                        vec3(x + bay * 0.42, high - 0.1, z - 0.01),
                        0.12,
                        0.09,
                    );
                    m.beam(
                        vec3(x + bay * 0.42, low + 0.1, z - 0.015),
                        vec3(x - bay * 0.42, high - 0.1, z - 0.015),
                        0.12,
                        0.09,
                    );
                }
            }
            // Ground floor openings.
            let z0 = d * 0.5;
            if front {
                m.at(vec3(door_x, 0.06, z0 + 0.03), 0.0, |m| {
                    door(m, 1.05, 2.1, shutter)
                });
                m.paint(Iron, 0x2b2927);
                let x = door_x + 0.95;
                m.bar(vec3(x, 2.1, z0), vec3(x, 2.1, z0 + 0.3), 0.018, 5);
                lantern(m, vec3(x, 1.88, z0 + 0.3), 0xffb45e, 5.0);
            }
            for s in [-1.0, 1.0] {
                let x = s * w * 0.31;
                if front && (x - door_x).abs() < 1.6 {
                    continue;
                }
                let (lit, flowers) = (m.chance(0.5), m.chance(if front { 0.7 } else { 0.2 }));
                m.at(vec3(x, 1.5, z0 + 0.02), 0.0, |m| {
                    window(m, 0.85, 1.05, lit, 0x5e4632, Some(shutter), flowers)
                });
            }
        });
    }
    let rise = d1 * m.r(0.42, 0.56);
    m.at(vec3(0.0, h0 + h1, 0.0), 0.0, |m| {
        gable(m, l1, d1, rise, (Plaster, wall), true);
        roof(m, l1, d1, rise, 0.45, tiles, vec2(0.34, 0.36));
        let s = if m.chance(0.5) { 1.0 } else { -1.0 };
        chimney(m, vec3(s * l1 * 0.28, rise * 0.45, -d1 * 0.16), rise * 0.95);
    });
}

fn stone_cottage(m: &mut Maker) {
    let (long, deep, h) = (m.r(5.0, 6.6), m.r(4.2, 5.0), 2.4);
    let slate: &[u32] = m.choose::<&[u32]>(&[
        &[0xb59a62, 0xa88c54, 0xc2a870],
        &[0x515a62, 0x5d6770, 0x474f57],
        &[0x8c4a34, 0x9c563c, 0x7c402c],
    ]);
    let paint = m.choose(&[0x35557a, 0x7a2f2a, 0x3f6b52, 0x8a6a2c]);
    m.paint(Stone, 0x7e776b);
    m.block(
        vec3(0.0, h * 0.5, 0.0),
        vec3(long - 0.1, h, deep - 0.1),
        0.0,
    );
    for yaw in [0.0, 90.0, 180.0, 270.0f32] {
        let (w, d) = if yaw % 180.0 == 0.0 {
            (long, deep)
        } else {
            (deep, long)
        };
        m.at(Vec3::ZERO, yaw, |m| {
            m.masonry(
                vec3(0.0, -0.2, d * 0.5 - 0.1),
                vec3(w, h + 0.2, 0.2),
                0.3,
                &STONES,
            );
            let z = d * 0.5 + 0.03;
            if yaw == 0.0 {
                m.at(vec3(0.0, 0.05, z), 0.0, |m| door(m, 1.0, 1.95, paint));
                m.paint(Iron, 0x2b2927);
                m.bar(
                    vec3(0.95, 2.0, z - 0.05),
                    vec3(0.95, 2.0, z + 0.25),
                    0.018,
                    5,
                );
                lantern(m, vec3(0.95, 1.78, z + 0.25), 0xffb45e, 5.0);
                for s in [-1.0, 1.0] {
                    m.at(vec3(s * w * 0.33, 1.35, z), 0.0, |m| {
                        window(m, 0.8, 0.9, true, 0xd8d0c0, Some(paint), true)
                    });
                }
            } else {
                let lit = m.chance(0.5);
                m.at(vec3(0.0, 1.4, z), 0.0, |m| {
                    window(m, 0.75, 0.85, lit, 0xd8d0c0, None, false)
                });
            }
        });
    }
    let rise = deep * 0.62;
    m.at(vec3(0.0, h, 0.0), 0.0, |m| {
        gable(m, long - 0.1, deep, rise, (Stone, 0xa39a8b), false);
        roof(m, long, deep, rise, 0.35, slate, vec2(0.3, 0.3));
        chimney(m, vec3(long * 0.36, rise * 0.35, 0.0), rise * 1.05);
    });
}

fn round_masonry(m: &mut Maker, radius: f32, from: f32, to: f32, row: f32) {
    let rows = ((to - from) / row).round() as usize;
    let h = (to - from) / rows as f32;
    for j in 0..rows {
        let n = (TAU * radius / (row * 1.7)).round() as usize;
        let turn = if j % 2 == 0 { 0.0 } else { PI / n as f32 };
        for (_, a) in ring(n) {
            let c = m.pick(&STONES);
            m.paint(Stone, c);
            m.vary(0.12);
            let out = m.r(-0.01, 0.04);
            let y = from + (j as f32 + 0.5) * h;
            m.turned(
                polar(radius, a + turn) + Vec3::Y * y,
                Quat::from_rotation_y(a + turn),
                |m| {
                    m.block(
                        vec3(0.0, 0.0, out - 0.12),
                        vec3(TAU * radius / n as f32 - 0.012, h - 0.014, 0.28),
                        0.03,
                    )
                },
            );
        }
    }
}

fn stone_tower(m: &mut Maker) {
    let (r, h) = (m.r(2.2, 2.8), m.r(9.0, 11.0));
    m.paint(Stone, 0x6e685e);
    m.lathe(&[(0.0, 0.0), (r - 0.08, 0.0), (r - 0.08, h), (0.0, h)], 24);
    round_masonry(m, r + 0.18, -0.2, 0.8, 0.45);
    round_masonry(m, r, 0.8, h, 0.42);
    m.at(vec3(0.0, 0.05, r + 0.14), 0.0, |m| {
        door(m, 1.1, 2.1, 0x6b4630)
    });
    for (i, a) in ring(5) {
        let y = 3.2 + i as f32 * (h - 4.6) / 4.0;
        m.turned(
            polar(r + 0.05, a * 2.0 + 0.6) + Vec3::Y * y,
            Quat::from_rotation_y(a * 2.0 + 0.6),
            |m| window(m, 0.45, 1.0, true, 0x4a3a2c, None, false),
        );
    }
    m.at(vec3(0.95, 2.0, r + 0.25), 0.0, |m| {
        m.paint(Iron, 0x2b2927);
        m.bar(vec3(0.0, 0.2, -0.3), vec3(0.0, 0.2, 0.08), 0.018, 5);
        lantern(m, vec3(0.0, 0.0, 0.08), 0xffb45e, 6.0);
    });
    // The top sticks out on small stone arms.
    for (_, a) in ring(18) {
        m.paint(Stone, 0x8f887c);
        m.vary(0.1);
        m.turned(
            polar(r + 0.18, a) + Vec3::Y * (h - 0.25),
            Quat::from_rotation_y(a),
            |m| m.cube(Vec3::ZERO, vec3(0.26, 0.45, 0.55)),
        );
    }
    m.paint(Stone, 0x9a9184);
    m.at(vec3(0.0, h, 0.0), 0.0, |m| {
        m.lathe(
            &[(0.0, 0.0), (r + 0.45, 0.0), (r + 0.45, 0.22), (0.0, 0.22)],
            24,
        )
    });
    round_masonry(m, r + 0.36, h + 0.2, h + 0.95, 0.37);
    if m.variant % 2 == 1 {
        for (_, a) in ring(11) {
            m.paint(Stone, 0xa39a8b);
            m.vary(0.1);
            m.turned(
                polar(r + 0.24, a) + Vec3::Y * (h + 1.25),
                Quat::from_rotation_y(a),
                |m| m.cube(Vec3::ZERO, vec3(0.78, 0.66, 0.36)),
            );
        }
    } else {
        let (rows, top) = (13, 4.4);
        for j in 0..rows {
            let t = j as f32 / rows as f32;
            let rr = (r + 0.95) * (1.0 - t) + 0.05;
            let n = ((TAU * rr / 0.42) as usize).max(6);
            for (_, a) in ring(n) {
                let c = m.pick(&[0x4c5a68, 0x56667a, 0x424e5c]);
                m.paint(Plaster, c);
                m.vary(0.12);
                let turn = a + (j % 2) as f32 * PI / n as f32;
                let tilt = (top / (r + 0.95)).atan();
                m.turned(
                    polar(rr - 0.12, turn) + Vec3::Y * (h + 0.95 + t * top),
                    Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt),
                    |m| {
                        m.block(
                            Vec3::ZERO,
                            vec3(TAU * rr / n as f32 * 1.04, 0.05, 0.56),
                            0.012,
                        )
                    },
                );
            }
        }
        m.paint(Gold, 0xd8b060);
        m.post(vec3(0.0, h + top + 0.85, 0.0), 0.05, 0.02, 1.0, 6);
        m.lump(
            vec3(0.0, h + top + 1.2, 0.0),
            Vec3::splat(0.13),
            1,
            0.0,
            false,
        );
    }
}

fn battlements(m: &mut Maker, w: f32, y: f32, z: f32) {
    let n = (w / 1.2).round() as usize;
    for i in 0..n {
        m.paint(Stone, 0xa39a8b);
        m.vary(0.1);
        m.cube(
            vec3(((i as f32 + 0.5) / n as f32 - 0.5) * w, y + 0.35, z),
            vec3(w / n as f32 * 0.58, 0.7, 0.36),
        );
        m.cube(
            vec3(((i as f32 + 0.5) / n as f32 - 0.5) * w, y + 0.73, z),
            vec3(w / n as f32 * 0.66, 0.1, 0.46),
        );
    }
}

fn arch(m: &mut Maker, w: f32, spring: f32, deep: f32, stones: usize) {
    // A half circle of wedge stones over an opening.
    let r = w * 0.5;
    for i in 0..stones {
        let c = m.pick(&STONES);
        m.paint(Stone, c);
        m.vary(0.08);
        let a = (i as f32 + 0.5) / stones as f32 * PI;
        let size = if i == stones / 2 { 0.62 } else { 0.48 };
        m.turned(
            vec3(
                a.cos() * (r + size * 0.5),
                spring + a.sin() * (r + size * 0.5),
                0.0,
            ),
            Quat::from_rotation_z(a),
            |m| {
                m.block(
                    Vec3::ZERO,
                    vec3(size, PI * (r + size * 0.6) / stones as f32 * 0.99, deep),
                    0.03,
                )
            },
        );
    }
}

fn gatehouse(m: &mut Maker) {
    let (gap, deep, h) = (3.0, 3.0, 5.6);
    for s in [-1.0, 1.0] {
        m.paint(Stone, 0x7e776b);
        m.block(
            vec3(s * (gap * 0.5 + 1.1), h * 0.5, 0.0),
            vec3(2.1, h, deep - 0.1),
            0.0,
        );
        for yaw in [0.0, 180.0] {
            m.at(vec3(s * (gap * 0.5 + 1.1), 0.0, 0.0), yaw, |m| {
                m.masonry(
                    vec3(0.0, -0.2, deep * 0.5 - 0.08),
                    vec3(2.2, h + 0.2, 0.24),
                    0.4,
                    &STONES,
                )
            });
        }
        m.at(vec3(s * (gap * 0.5 + 1.1), 0.0, 0.0), 90.0, |m| {
            m.masonry(vec3(0.0, -0.2, 1.0), vec3(deep, h + 0.2, 0.2), 0.4, &STONES);
            m.masonry(
                vec3(0.0, -0.2, -1.0),
                vec3(deep, h + 0.2, 0.2),
                0.4,
                &STONES,
            );
        });
        for z in [-1.0, 1.0] {
            m.paint(Iron, 0x2b2927);
            m.bar(
                vec3(s * 2.2, 2.75, z * deep * 0.5),
                vec3(s * 2.2, 2.75, z * (deep * 0.5 + 0.35)),
                0.02,
                5,
            );
            lantern(
                m,
                vec3(s * 2.2, 2.52, z * (deep * 0.5 + 0.35)),
                0xffb45e,
                6.0,
            );
        }
    }
    let spring = 2.5;
    arch(m, gap, spring, deep + 0.1, 13);
    m.paint(Stone, 0x8f887c);
    m.block(
        vec3(0.0, (h + 4.45) * 0.5, 0.0),
        vec3(gap + 0.2, h - 4.45, deep - 0.05),
        0.0,
    );
    for z in [-1.0, 1.0] {
        for s in [-1.0, 1.0] {
            // Fill between the arch and the towers.
            for k in 0..6 {
                let a0 = PI * 0.5 * k as f32 / 6.0;
                let a1 = PI * 0.5 * (k + 1) as f32 / 6.0;
                let p = |a: f32| {
                    vec3(
                        s * a.cos() * 1.95,
                        spring + a.sin() * 1.95,
                        z * (deep * 0.5 - 0.05),
                    )
                };
                let top = |a: f32| vec3(s * a.cos() * 1.95, 4.5, z * (deep * 0.5 - 0.05));
                m.paint(Stone, 0x8f887c);
                let f = [p(a0), p(a1), top(a1), top(a0)];
                if s * z < 0.0 {
                    m.face(&f)
                } else {
                    m.face(&[f[3], f[2], f[1], f[0]])
                }
            }
        }
    }
    let w = gap + 4.4;
    m.paint(Stone, 0x9a9184);
    m.cube(vec3(0.0, h + 0.1, 0.0), vec3(w + 0.3, 0.24, deep + 0.4));
    for z in [-1.0, 1.0] {
        battlements(m, w, h + 0.2, z * (deep * 0.5));
    }
}

fn town_wall(m: &mut Maker) {
    m.paint(Stone, 0x7e776b);
    m.block(vec3(0.0, 1.95, 0.0), vec3(6.0, 3.9, 0.9), 0.0);
    for yaw in [0.0, 180.0] {
        m.at(Vec3::ZERO, yaw, |m| {
            m.masonry(vec3(0.0, -0.2, 0.42), vec3(6.0, 4.2, 0.2), 0.42, &STONES)
        });
    }
    m.paint(Stone, 0x9a9184);
    m.cube(vec3(0.0, 4.08, 0.0), vec3(6.0, 0.18, 1.3));
    battlements(m, 6.0, 4.15, 0.45);
}

fn market_stall(m: &mut Maker) {
    let cloth = m.choose(&[
        (0xb8322c, 0xf0e6d2),
        (0x2f5d8a, 0xf0e6d2),
        (0x3f7a4a, 0xf2e2b0),
        (0xd08a2c, 0xf4ecd8),
    ]);
    let (w, d) = (2.6, 1.5);
    m.paint(Walnut, 0x7a5638);
    for (x, z, h) in [
        (-1.0, 1.0, 2.15),
        (1.0, 1.0, 2.15),
        (-1.0, -1.0, 2.75),
        (1.0, -1.0, 2.75f32),
    ] {
        m.vary(0.1);
        m.beam(
            vec3(x * w * 0.5, 0.0, z * d * 0.5),
            vec3(x * w * 0.5, h, z * d * 0.5),
            0.1,
            0.1,
        );
    }
    for i in 0..7 {
        m.vary(0.14);
        let y = 0.12 + i as f32 * 0.115;
        m.beam(
            vec3(-w * 0.5, y, d * 0.5 - 0.02),
            vec3(w * 0.5, y, d * 0.5 - 0.02),
            0.108,
            0.03,
        );
    }
    m.cube(vec3(0.0, 0.92, 0.1), vec3(w + 0.2, 0.06, d * 0.95));
    // Striped cloth that sags a little, with a fringe of tongues.
    let n = 10;
    for i in 0..n {
        m.paint(Plaster, if i % 2 == 0 { cloth.0 } else { cloth.1 });
        let (x0, x1) = (
            (i as f32 / n as f32 - 0.5) * (w + 0.5),
            ((i + 1) as f32 / n as f32 - 0.5) * (w + 0.5),
        );
        let p = |x: f32, t: f32| {
            vec3(
                x,
                2.85 - t * 0.68 - (t * PI).sin() * 0.10,
                -d * 0.5 - 0.15 + t * (d + 0.6),
            )
        };
        for k in 0..5 {
            let (a, b) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
            m.face(&[p(x0, b), p(x1, b), p(x1, a), p(x0, a)]);
            m.face(&[p(x0, a), p(x1, a), p(x1, b), p(x0, b)]);
        }
        let (a, b, c) = (p(x0, 1.0), p(x1, 1.0), Vec3::Y * 0.2);
        let mid = (a + b) * 0.5 - Vec3::Y * 0.3;
        m.face(&[a - c, mid, b - c, b, a]);
        m.face(&[a, b, b - c, mid, a - c]);
    }
    // Boxes with fruit.
    for i in 0..4 {
        let x = (i as f32 - 1.5) * w / 4.0;
        m.paint(Walnut, 0x9a7448);
        m.vary(0.1);
        m.turned(vec3(x, 1.05, 0.28), Quat::from_rotation_x(0.22), |m| {
            m.cube(Vec3::ZERO, vec3(0.56, 0.05, 0.7));
            for s in [-1.0, 1.0] {
                m.cube(vec3(s * 0.28, 0.08, 0.0), vec3(0.03, 0.2, 0.7));
                m.cube(vec3(0.0, 0.08, s * 0.35), vec3(0.58, 0.2, 0.03));
            }
            let c = m.pick(&[0xc8321e, 0xe88a1c, 0xe8c832, 0x7ca832, 0x7a3a78, 0xd8b878]);
            for k in 0..20 {
                m.paint(Polymer, c);
                m.vary(0.18);
                let p = vec3(
                    (k % 4) as f32 * 0.125 - 0.19 + m.r(-0.015, 0.015),
                    0.1 + m.r(0.0, 0.05),
                    (k / 4) as f32 * 0.13 - 0.26,
                );
                m.lump(p, Vec3::splat(0.066), 0, 0.03, false);
            }
        });
    }
    lantern(m, vec3(0.9, 1.95, 0.45), 0xffbe6a, 4.0);
    barrel_at(m, vec3(w * 0.5 + 0.5, 0.0, 0.3), 0.85);
}

fn well(m: &mut Maker) {
    round_masonry(m, 0.85, -0.1, 0.85, 0.24);
    m.paint(Stone, 0xa39a8b);
    m.at(vec3(0.0, 0.85, 0.0), 0.0, |m| {
        m.lathe(
            &[
                (0.62, 0.0),
                (0.98, 0.0),
                (0.98, 0.1),
                (0.62, 0.1),
                (0.62, -0.5),
            ],
            20,
        )
    });
    m.paint(Ceramic, 0x16303a);
    m.at(vec3(0.0, 0.45, 0.0), 0.0, |m| {
        m.lathe(&[(0.68, 0.0), (0.0, 0.001)], 20)
    });
    m.paint(Walnut, 0x6b4a30);
    for s in [-1.0, 1.0] {
        m.beam(
            vec3(s * 0.88, 0.0, 0.0),
            vec3(s * 0.88, 2.3, 0.0),
            0.13,
            0.13,
        );
        m.beam(
            vec3(s * 0.88, 1.75, 0.0),
            vec3(s * 0.55, 2.25, 0.0),
            0.08,
            0.08,
        );
    }
    m.bar(vec3(-1.05, 1.7, 0.0), vec3(1.15, 1.7, 0.0), 0.075, 10);
    m.paint(Plaster, 0xc8ac78);
    for i in 0..9 {
        let x = -0.16 + i as f32 * 0.04;
        m.bar(vec3(x, 1.7, 0.0), vec3(x + 0.036, 1.7, 0.0), 0.095, 10);
    }
    m.bar(vec3(0.0, 1.25, 0.09), vec3(0.0, 1.7, 0.09), 0.014, 5);
    m.paint(Walnut, 0x7a5638);
    m.at(vec3(0.0, 0.98, 0.09), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.12, 0.0),
                (0.15, 0.27),
                (0.13, 0.27),
                (0.1, 0.05),
                (0.0, 0.05),
            ],
            12,
        )
    });
    m.at(vec3(0.0, 2.25, 0.0), 0.0, |m| {
        roof(
            m,
            1.9,
            1.5,
            0.75,
            0.15,
            &[0xa8482c, 0xb85a38, 0x964026],
            vec2(0.24, 0.26),
        )
    });
}

fn fountain(m: &mut Maker) {
    m.paint(Flagstone, 0xa39a8b);
    m.lathe(
        &[
            (0.0, 0.0),
            (2.95, 0.0),
            (2.95, 0.14),
            (2.55, 0.14),
            (2.55, 0.28),
            (0.0, 0.28),
        ],
        32,
    );
    let n = 16;
    for (_, a) in ring(n) {
        m.paint(Stone, 0xb0a794);
        m.vary(0.1);
        m.turned(
            polar(2.15, a) + Vec3::Y * 0.55,
            Quat::from_rotation_y(a),
            |m| {
                m.block(Vec3::ZERO, vec3(0.85, 0.62, 0.24), 0.03);
                m.cube(vec3(0.0, 0.36, 0.0), vec3(0.9, 0.12, 0.42));
            },
        );
        if (a * n as f32 / TAU).round() as usize % 4 == 0 {
            m.turned(
                polar(2.32, a) + Vec3::Y * 0.6,
                Quat::from_rotation_y(a),
                |m| m.cube(Vec3::ZERO, vec3(0.3, 0.85, 0.3)),
            );
        }
    }
    m.paint(Ceramic, 0x2f7f92);
    m.at(vec3(0.0, 0.72, 0.0), 0.0, |m| {
        m.lathe(&[(2.12, 0.0), (0.0, 0.002)], 32)
    });
    m.paint(Stone, 0xb8af9c);
    m.lathe(
        &[
            (0.0, 0.3),
            (0.55, 0.3),
            (0.55, 0.75),
            (0.4, 0.85),
            (0.24, 1.0),
            (0.2, 1.4),
            (0.3, 1.55),
            (1.15, 1.78),
            (1.2, 1.9),
            (1.08, 1.9),
            (0.9, 1.8),
            (0.2, 1.75),
            (0.15, 2.2),
            (0.2, 2.35),
            (0.6, 2.5),
            (0.64, 2.58),
            (0.55, 2.58),
            (0.12, 2.5),
            (0.1, 2.75),
            (0.0, 2.95),
        ],
        24,
    );
    m.paint(Ceramic, 0x4fa3b4);
    m.at(vec3(0.0, 1.87, 0.0), 0.0, |m| {
        m.lathe(&[(1.08, 0.0), (0.15, 0.002)], 24)
    });
    // Thin sheets of falling water.
    m.paint(Ceramic, 0xbfe4ea);
    for (_, a) in ring(8) {
        let (o, d) = (polar(1.0, a), polar(1.0, a));
        let path: Vec<(Vec3, f32)> = (0..7)
            .map(|i| {
                let t = i as f32 / 6.0;
                (
                    o * 1.18 + d * t * 0.35 + Vec3::Y * (1.9 - t * t * 1.18),
                    0.022 + t * 0.012,
                )
            })
            .collect();
        m.tube(&path, 5);
        let path: Vec<(Vec3, f32)> = (0..6)
            .map(|i| {
                let t = i as f32 / 5.0;
                (o * (0.63 + t * 0.2) + Vec3::Y * (2.58 - t * t * 0.7), 0.013)
            })
            .collect();
        m.tube(&path, 4);
    }
}

fn fence(m: &mut Maker) {
    let c = m.choose(&[0x8a6a48, 0xd8d2c4, 0x6b4a30]);
    for i in 0..3 {
        m.paint(Walnut, c);
        m.vary(0.1);
        let x = i as f32 * 1.42 - 1.42;
        m.beam(vec3(x, -0.15, 0.0), vec3(x, 1.12, 0.0), 0.12, 0.12);
        m.cube(vec3(x, 1.15, 0.0), vec3(0.16, 0.06, 0.16));
    }
    for y in [0.35, 0.82] {
        m.vary(0.1);
        m.beam(vec3(-1.5, y, -0.04), vec3(1.5, y, -0.04), 0.09, 0.05);
    }
    for i in 0..13 {
        m.vary(0.16);
        let x = i as f32 * 0.232 - 1.39;
        let h = 0.98 + m.r(-0.05, 0.05);
        m.grain(Vec3::Y);
        m.plate(
            &[
                vec2(-0.05, 0.08),
                vec2(0.05, 0.08),
                vec2(0.05, h - 0.08),
                vec2(0.0, h),
                vec2(-0.05, h - 0.08),
            ],
            vec3(x, 0.0, 0.0),
            0.03,
        );
    }
}

fn garden_wall(m: &mut Maker) {
    m.masonry(vec3(0.0, -0.1, 0.0), vec3(3.0, 0.8, 0.42), 0.2, &STONES);
    let mut x = -1.5;
    while x < 1.45 {
        let w = m.r(0.3, 0.6).min(1.5 - x);
        m.paint(Stone, 0x9a9184);
        m.vary(0.12);
        m.block(
            vec3(x + w * 0.5, 0.76, 0.0),
            vec3(w - 0.015, 0.11, 0.54),
            0.03,
        );
        x += w;
    }
}

fn street_lamp(m: &mut Maker) {
    m.paint(Iron, 0x2e2c2b);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.24, 0.0),
            (0.24, 0.1),
            (0.18, 0.16),
            (0.16, 0.5),
            (0.10, 0.6),
            (0.075, 0.7),
            (0.06, 1.6),
            (0.085, 1.63),
            (0.085, 1.7),
            (0.055, 1.73),
            (0.045, 2.8),
            (0.10, 2.86),
            (0.12, 2.92),
            (0.0, 2.92),
        ],
        12,
    );
    for s in [-1.0, 1.0] {
        let path: Vec<(Vec3, f32)> = (0..9)
            .map(|i| {
                let a = i as f32 / 8.0 * PI * 1.3;
                (
                    vec3(s * (0.05 + a.sin() * 0.13), 2.55 + a * 0.08, 0.0),
                    0.012,
                )
            })
            .collect();
        m.tube(&path, 5);
    }
    m.at(vec3(0.0, 2.95, 0.0), 0.0, |m| {
        m.paint(Glowing, 0xffc070);
        m.lathe(&[(0.0, 0.0), (0.12, 0.02), (0.165, 0.38), (0.0, 0.4)], 6);
        m.paint(Iron, 0x2e2c2b);
        m.lathe(&[(0.0, -0.04), (0.16, -0.04), (0.16, 0.0), (0.0, 0.0)], 6);
        m.lathe(
            &[
                (0.0, 0.38),
                (0.25, 0.38),
                (0.22, 0.43),
                (0.1, 0.55),
                (0.04, 0.6),
                (0.05, 0.65),
                (0.0, 0.74),
            ],
            6,
        );
        for (_, a) in ring(6) {
            m.bar(polar(0.135, a), polar(0.185, a) + Vec3::Y * 0.4, 0.012, 4);
        }
        m.lamp(vec3(0.0, 0.2, 0.0), 0xffbe72, 16.0, 13.0);
    });
}

fn bench(m: &mut Maker) {
    let wood = m.choose(&[0x8a5c38, 0x55704a, 0xa87a4a]);
    m.paint(Iron, 0x2e2c2b);
    for s in [-1.0, 1.0] {
        let x = s * 0.72;
        m.tube(
            &[
                (vec3(x, 0.0, 0.26), 0.022),
                (vec3(x, 0.4, 0.22), 0.022),
                (vec3(x, 0.42, -0.2), 0.022),
                (vec3(x, 0.0, -0.28), 0.022),
            ],
            6,
        );
        m.tube(
            &[(vec3(x, 0.4, -0.18), 0.022), (vec3(x, 0.95, -0.34), 0.02)],
            6,
        );
        m.tube(
            &[
                (vec3(x, 0.4, 0.22), 0.018),
                (vec3(x, 0.62, 0.26), 0.018),
                (vec3(x, 0.66, 0.0), 0.018),
                (vec3(x, 0.66, -0.26), 0.018),
            ],
            6,
        );
    }
    for i in 0..5 {
        m.paint(Walnut, wood);
        m.vary(0.12);
        let z = 0.22 - i as f32 * 0.1;
        m.beam(vec3(-0.9, 0.45, z), vec3(0.9, 0.45, z), 0.035, 0.085);
    }
    for i in 0..3 {
        m.vary(0.12);
        let t = i as f32 * 0.15;
        m.beam(
            vec3(-0.9, 0.6 + t, -0.22 - t * 0.29),
            vec3(0.9, 0.6 + t, -0.22 - t * 0.29),
            0.115,
            0.03,
        );
    }
}

fn barrel_at(m: &mut Maker, at: Vec3, k: f32) {
    m.at(at, 0.0, |m| {
        let n = 14;
        let r = |t: f32| (0.31 + (t * PI).sin() * 0.075) * k;
        for (i, a) in ring(n) {
            m.paint(Walnut, 0x8a6038);
            m.vary(0.16);
            m.grain(Vec3::Y);
            let b = a + TAU / n as f32 * 0.96;
            let _ = i;
            for j in 0..6 {
                let (t0, t1) = (j as f32 / 6.0, (j + 1) as f32 / 6.0);
                let p = |a: f32, t: f32| polar(r(t), a) + Vec3::Y * t * 0.95 * k;
                m.quad(
                    [p(a, t0), p(b, t0), p(b, t1), p(a, t1)],
                    [polar(1.0, a), polar(1.0, b), polar(1.0, b), polar(1.0, a)],
                );
            }
        }
        m.paint(Walnut, 0x6b4828);
        m.at(vec3(0.0, 0.9 * k, 0.0), 0.0, |m| {
            m.lathe(
                &[
                    (r(1.0), 0.05 * k),
                    (r(1.0) - 0.03 * k, 0.05 * k),
                    (r(1.0) - 0.03 * k, 0.0),
                    (0.0, 0.0),
                ],
                n,
            )
        });
        m.paint(Iron, 0x4a4643);
        for t in [0.07, 0.3, 0.7, 0.93f32] {
            let e = 0.03;
            let y = 0.95 * k;
            m.lathe(
                &[
                    (r(t - e) + 0.004, (t - e) * y),
                    (r(t - e) + 0.012, (t - e) * y),
                    (r(t + e) + 0.012, (t + e) * y),
                    (r(t + e) + 0.004, (t + e) * y),
                ],
                n,
            );
        }
    });
}
fn barrel(m: &mut Maker) {
    barrel_at(m, Vec3::ZERO, 1.0);
}

fn crate_at(m: &mut Maker, at: Vec3, yaw: f32, s: f32) {
    let c = m.pick(&[0x9a7448, 0x8a6438, 0xa8865a]);
    m.at(at + Vec3::Y * s * 0.5, yaw, |m| {
        m.paint(Walnut, 0x3a2a1c);
        m.block(Vec3::ZERO, Vec3::splat(s * 0.94), 0.0);
        for f in 0..6 {
            let q = match f {
                0..4 => Quat::from_rotation_y(f as f32 * PI * 0.5),
                4 => Quat::from_rotation_x(PI * 0.5),
                _ => Quat::from_rotation_x(-PI * 0.5),
            };
            m.turned(Vec3::ZERO, q, |m| {
                let z = s * 0.48;
                for i in 0..5 {
                    m.paint(Walnut, c);
                    m.vary(0.16);
                    let y = ((i as f32 + 0.5) / 5.0 - 0.5) * s * 0.96;
                    m.beam(
                        vec3(-s * 0.47, y, z - 0.01),
                        vec3(s * 0.47, y, z - 0.01),
                        s * 0.18,
                        0.02,
                    );
                }
                m.vary(0.08);
                let w = s * 0.11;
                for k in [-1.0, 1.0] {
                    m.beam(
                        vec3(k * (s * 0.5 - w * 0.5), -s * 0.5, z + 0.008),
                        vec3(k * (s * 0.5 - w * 0.5), s * 0.5, z + 0.008),
                        w,
                        0.03,
                    );
                    m.beam(
                        vec3(-s * 0.5 + w, k * (s * 0.5 - w * 0.5), z + 0.007),
                        vec3(s * 0.5 - w, k * (s * 0.5 - w * 0.5), z + 0.007),
                        w,
                        0.03,
                    );
                }
                m.beam(
                    vec3(-s * 0.38, -s * 0.38, z + 0.005),
                    vec3(s * 0.38, s * 0.38, z + 0.005),
                    w * 0.9,
                    0.022,
                );
            });
        }
    });
}
fn crate_box(m: &mut Maker) {
    crate_at(m, Vec3::ZERO, 0.0, 0.9);
}

fn sack(m: &mut Maker, at: Vec3) {
    m.paint(Plaster, 0xb89a6a);
    m.vary(0.1);
    m.lump(at + Vec3::Y * 0.27, vec3(0.27, 0.33, 0.24), 2, 0.1, false);
    m.lump(at + Vec3::Y * 0.62, vec3(0.1, 0.09, 0.09), 1, 0.2, false);
    m.paint(Plaster, 0x7a5a38);
    m.at(at + Vec3::Y * 0.56, 0.0, |m| {
        m.lathe(
            &[(0.05, -0.02), (0.095, -0.015), (0.095, 0.015), (0.05, 0.02)],
            10,
        )
    });
}

fn goods(m: &mut Maker) {
    let y = m.r(-8.0, 8.0);
    crate_at(m, vec3(-0.5, 0.0, -0.1), y, 0.9);
    let y = m.r(-25.0, 25.0);
    crate_at(m, vec3(-0.45, 0.9, -0.1), y, 0.62);
    let y = m.r(10.0, 30.0);
    crate_at(m, vec3(0.45, 0.0, 0.35), y, 0.62);
    barrel_at(m, vec3(0.55, 0.0, -0.45), 1.0);
    sack(m, vec3(-0.35, 0.0, 0.7));
    sack(m, vec3(0.12, 0.0, 0.92));
}

fn wheel(m: &mut Maker, r: f32) {
    // In its own place: the axle runs along X.
    m.turned(Vec3::ZERO, Quat::from_rotation_z(-PI * 0.5), |m| {
        m.paint(Walnut, 0x6b4a30);
        m.lathe(
            &[
                (r - 0.09, -0.04),
                (r, -0.04),
                (r, 0.04),
                (r - 0.09, 0.04),
                (r - 0.09, -0.04),
            ],
            20,
        );
        m.paint(Iron, 0x3a3735);
        m.lathe(
            &[
                (r, -0.045),
                (r + 0.015, -0.045),
                (r + 0.015, 0.045),
                (r, 0.045),
            ],
            20,
        );
        m.lathe(
            &[(0.0, -0.12), (0.08, -0.12), (0.08, 0.12), (0.0, 0.12)],
            10,
        );
        m.paint(Walnut, 0x7a5638);
        for (_, a) in ring(8) {
            m.beam(polar(0.06, a), polar(r - 0.07, a), 0.05, 0.05);
        }
    });
}

fn cart(m: &mut Maker) {
    for s in [-1.0, 1.0] {
        m.at(vec3(s * 0.78, 0.55, 0.0), 0.0, |m| wheel(m, 0.55));
        m.paint(Walnut, 0x6b4a30);
        m.beam(
            vec3(s * 0.45, 0.72, -0.9),
            vec3(s * 0.4, 0.62, 2.1),
            0.08,
            0.08,
        );
        for i in 0..3 {
            m.vary(0.14);
            let y = 0.9 + i as f32 * 0.17;
            m.beam(
                vec3(s * 0.62, y, -0.95),
                vec3(s * 0.62, y, 0.95),
                0.03,
                0.15,
            );
        }
        for z in [-0.9, 0.9] {
            m.beam(vec3(s * 0.58, 0.75, z), vec3(s * 0.66, 1.42, z), 0.07, 0.07);
        }
    }
    m.paint(Iron, 0x3a3735);
    m.bar(vec3(-0.85, 0.55, 0.0), vec3(0.85, 0.55, 0.0), 0.035, 8);
    for i in 0..7 {
        m.paint(Walnut, 0x86603c);
        m.vary(0.14);
        let x = (i as f32 - 3.0) * 0.175;
        m.beam(vec3(x, 0.79, -1.0), vec3(x, 0.79, 1.0), 0.17, 0.04);
    }
    m.leaf_paint(0xb8953a);
    m.lump(vec3(0.0, 0.95, 0.0), vec3(0.56, 0.5, 0.88), 2, 0.2, false);
    for _ in 0..300 {
        let c = m.pick(&[0xd8b85a, 0xc4a044, 0xe4ca78, 0xa88834]);
        m.leaf_paint(c);
        let (a, t) = (m.r(0.0, TAU), m.r(0.1, 1.0));
        let d = vec3(
            a.cos() * (1.0 - t * t * 0.8).sqrt() * 0.56,
            t * 0.5,
            a.sin() * (1.0 - t * t * 0.8).sqrt() * 0.86,
        );
        let along = vec3(m.r(-1.0, 1.0), m.r(-0.4, 0.5), m.r(-1.0, 1.0)).normalize();
        m.leaf(
            vec3(0.0, 0.95, 0.0) + d,
            along,
            Vec3::Y,
            0.34,
            0.025,
            d.normalize(),
        );
    }
}

fn signpost(m: &mut Maker) {
    m.paint(Walnut, 0x6b4a30);
    m.beam(vec3(0.0, -0.1, 0.0), vec3(0.0, 2.5, 0.0), 0.13, 0.13);
    m.plate(
        &[vec2(-0.1, 2.5), vec2(0.1, 2.5), vec2(0.0, 2.64)],
        Vec3::ZERO,
        0.2,
    );
    for i in 0..3 {
        let yaw = m.r(-50.0, 50.0) + if i % 2 == 0 { 0.0 } else { 180.0 };
        m.paint(Walnut, 0xa07a4e);
        m.vary(0.12);
        m.grain(Vec3::X);
        m.at(vec3(0.0, 2.2 - i as f32 * 0.34, 0.0), yaw, |m| {
            m.plate(
                &[
                    vec2(-0.25, -0.12),
                    vec2(0.72, -0.12),
                    vec2(0.9, 0.0),
                    vec2(0.72, 0.12),
                    vec2(-0.25, 0.12),
                ],
                vec3(0.0, 0.0, 0.09),
                0.04,
            );
            m.paint(Plain, 0x3a2a1c);
            for (k, w) in [0.12, 0.2, 0.09, 0.15].into_iter().enumerate() {
                m.block(
                    vec3(-0.02 + k as f32 * 0.19, 0.0, 0.113),
                    vec3(w, 0.035, 0.006),
                    0.0,
                );
            }
        });
    }
    for (_, a) in ring(5) {
        let s = m.r(0.12, 0.2);
        m.paint(Stone, 0x8f887c);
        m.vary(0.12);
        m.lump(polar(0.2, a) + Vec3::Y * 0.04, Vec3::splat(s), 1, 0.2, true);
    }
}

fn bridge(m: &mut Maker) {
    let (long, wide, rise) = (10.0, 3.0, 1.3);
    let y = |t: f32| (1.0 - (2.0 * t - 1.0).powi(2)) * rise;
    let n = 26;
    let at = |t: f32| (t - 0.5) * long;
    for i in 0..n {
        let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let (a, b) = (vec3(0.0, y(t0), at(t0)), vec3(0.0, y(t1), at(t1)));
        // The way across.
        let tilt = -((b.y - a.y) / (b.z - a.z)).atan();
        let len = a.distance(b);
        for k in 0..5 {
            m.paint(Stone, 0x9a9184);
            m.vary(0.14);
            m.turned(
                (a + b) * 0.5 + vec3((k as f32 - 2.0) * wide * 0.19, 0.0, 0.0),
                Quat::from_rotation_x(tilt),
                |m| {
                    m.block(
                        vec3(0.0, -0.1, 0.0),
                        vec3(wide * 0.185, 0.2, len * 0.97),
                        0.025,
                    )
                },
            );
        }
        // Low walls at the sides.
        for s in [-1.0, 1.0] {
            for j in 0..2 {
                let c = m.pick(&STONES);
                m.paint(Stone, c);
                m.vary(0.1);
                m.turned(
                    (a + b) * 0.5 + vec3(s * wide * 0.5, 0.05 + j as f32 * 0.32, 0.0),
                    Quat::from_rotation_x(tilt),
                    |m| m.block(vec3(0.0, 0.1, 0.0), vec3(0.34, 0.31, len * 0.98), 0.03),
                );
            }
            m.paint(Stone, 0xb0a794);
            m.vary(0.08);
            m.turned(
                (a + b) * 0.5 + vec3(s * wide * 0.5, 0.78, 0.0),
                Quat::from_rotation_x(tilt),
                |m| m.block(Vec3::ZERO, vec3(0.46, 0.12, len * 1.0), 0.025),
            );
        }
    }
    // The arch below.
    for i in 0..15 {
        let a = (i as f32 + 0.5) / 15.0 * PI;
        m.paint(Stone, 0x8f887c);
        m.vary(0.1);
        m.turned(
            vec3(0.0, -1.0 + a.sin() * 1.85, a.cos() * 3.2),
            Quat::from_rotation_x(a.cos().atan2(a.sin() * 1.2) * 0.9),
            |m| m.block(Vec3::ZERO, vec3(wide + 0.2, 0.34, 0.7), 0.03),
        );
    }
}

fn windmill(m: &mut Maker) {
    let h = 8.5;
    let r = |y: f32| 2.6 - y / h * 0.95;
    m.paint(Plaster, 0xe6dcc6);
    m.lathe(&[(0.0, 0.0), (r(0.0), 0.0), (r(h), h), (0.0, h)], 24);
    round_masonry(m, r(0.0) + 0.1, -0.2, 1.0, 0.4);
    m.at(vec3(0.0, 0.05, r(1.0) + 0.17), 0.0, |m| {
        door(m, 1.1, 2.0, 0x3f6b52)
    });
    for (i, y) in [(0, 3.6), (1, 5.8), (2, 4.2), (3, 6.4)] {
        let a = [0.0, 0.0, 2.2, -2.2][i];
        m.turned(
            polar(r(y) + 0.02, a) + Vec3::Y * y,
            Quat::from_rotation_y(a),
            |m| window(m, 0.7, 0.9, i != 1, 0x5e4632, None, false),
        );
    }
    m.paint(Walnut, DARK_WOOD);
    for y in [2.7, 5.0, 7.4] {
        m.lathe(
            &[
                (r(y) - 0.05, y),
                (r(y) + 0.07, y),
                (r(y) + 0.07, y + 0.18),
                (r(y) - 0.05, y + 0.18),
            ],
            24,
        );
    }
    for j in 0..8 {
        let t = j as f32 / 8.0;
        let rr = 2.05 * (1.0 - t).sqrt() + 0.02;
        for (_, a) in ring(((TAU * rr / 0.4) as usize).max(6)) {
            m.paint(Plaster, 0x7a4c30);
            m.vary(0.15);
            let turn = a + (j % 2) as f32 * 0.15;
            m.turned(
                polar(rr - 0.1, turn) + Vec3::Y * (h + 0.1 + t * 2.0),
                Quat::from_rotation_y(turn) * Quat::from_rotation_x(0.45 + (1.0 - t) * 0.6),
                |m| m.block(Vec3::ZERO, vec3(0.41, 0.05, 0.6), 0.012),
            );
        }
    }
    let hub = vec3(0.0, h - 0.1, 2.75);
    m.paint(Walnut, 0x5a3f2b);
    m.bar(vec3(0.0, h - 0.1, 1.2), hub + Vec3::Z * 0.2, 0.16, 10);
    let turn = m.r(0.2, 0.9);
    for (_, a) in ring(4) {
        m.turned(hub, Quat::from_rotation_z(a + turn), |m| {
            m.paint(Walnut, 0x5a3f2b);
            m.beam(Vec3::ZERO, vec3(0.0, 5.4, 0.0), 0.16, 0.12);
            for i in 0..9 {
                let y = 1.1 + i as f32 * 0.52;
                m.beam(vec3(-0.1, y, 0.02), vec3(1.15, y, 0.02), 0.05, 0.04);
            }
            for x in [0.6, 1.12] {
                m.beam(vec3(x, 1.05, 0.03), vec3(x, 5.32, 0.03), 0.05, 0.04);
            }
            m.paint(Plaster, 0xeee4cc);
            m.block(vec3(0.6, 3.2, -0.01), vec3(1.02, 4.1, 0.015), 0.0);
        });
    }
}

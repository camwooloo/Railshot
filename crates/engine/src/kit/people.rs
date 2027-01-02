//! People: standing ones for scenes, and the parts of the walking player.

use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "person",
        theme: "people",
        about: "Friendly standing person, 1.8 m. Eight outfits as variants: the same as the player's `outfit`",
        make: person,
    },
    Block {
        name: "slime",
        theme: "people",
        about: "Small round creature with big eyes, 0.6 m, in five colours. Use the script foe",
        make: slime,
    },
    Block {
        name: "part-head",
        theme: "",
        about: "A part of the walking player",
        make: head,
    },
    Block {
        name: "part-body",
        theme: "",
        about: "A part of the walking player",
        make: body,
    },
    Block {
        name: "part-arm",
        theme: "",
        about: "A part of the walking player",
        make: arm,
    },
    Block {
        name: "part-hand",
        theme: "",
        about: "A part of the walking player",
        make: hand,
    },
    Block {
        name: "part-leg",
        theme: "",
        about: "A part of the walking player",
        make: leg,
    },
    Block {
        name: "part-foot",
        theme: "",
        about: "A part of the walking player",
        make: foot,
    },
];
pub const PARTS: [&str; 6] = [
    "part-head",
    "part-body",
    "part-arm",
    "part-hand",
    "part-leg",
    "part-foot",
];
pub const OUTFITS: u32 = 8;

/// Where the joints are on somebody of 1.8 m, measured from the ground, or from the joint before.
pub const HIP: Vec3 = vec3(0.095, 0.9, 0.0);
pub const SHOULDER: Vec3 = vec3(0.2, 1.392, 0.0);
pub const NECK: Vec3 = vec3(0.0, 1.47, 0.0);
pub const THIGH: f32 = 0.42;
pub const SHIN: f32 = 0.48;
pub const UPPER_ARM: f32 = 0.27;

struct Outfit {
    skin: u32,
    hair: u32,
    style: u8,
    coat: u32,
    shirt: u32,
    trousers: u32,
    boots: u32,
    accent: u32,
    pack: bool,
}

const LOOKS: [Outfit; OUTFITS as usize] = [
    Outfit {
        skin: 0xd99a72,
        hair: 0x3a2418,
        style: 0,
        coat: 0x1f6f78,
        shirt: 0xeadfc8,
        trousers: 0x2f3542,
        boots: 0x5a3a24,
        accent: 0xe8892b,
        pack: true,
    },
    Outfit {
        skin: 0x8a5636,
        hair: 0x17110f,
        style: 1,
        coat: 0xc8502f,
        shirt: 0xf1e6cf,
        trousers: 0x34404a,
        boots: 0x3a2a20,
        accent: 0xf0c040,
        pack: false,
    },
    Outfit {
        skin: 0xeab893,
        hair: 0xb5652a,
        style: 2,
        coat: 0x55703a,
        shirt: 0xe9dcc0,
        trousers: 0x5a4632,
        boots: 0x3f2c1e,
        accent: 0xc0392b,
        pack: true,
    },
    Outfit {
        skin: 0x6b4129,
        hair: 0x0f0d0d,
        style: 3,
        coat: 0x6a4a9c,
        shirt: 0xd9d3ea,
        trousers: 0x2b2b36,
        boots: 0x20202a,
        accent: 0x4fd0c0,
        pack: false,
    },
    Outfit {
        skin: 0xf0c6a4,
        hair: 0xe0bd6a,
        style: 1,
        coat: 0x2f5fa8,
        shirt: 0xf5f0e6,
        trousers: 0x6f6250,
        boots: 0x4a3222,
        accent: 0xe84f6a,
        pack: true,
    },
    Outfit {
        skin: 0xc68a5e,
        hair: 0x4a4a50,
        style: 4,
        coat: 0x7a4a2a,
        shirt: 0xd8c39a,
        trousers: 0x3e4a3a,
        boots: 0x33241a,
        accent: 0x3f8f5f,
        pack: false,
    },
    Outfit {
        skin: 0xa86c46,
        hair: 0x2a1712,
        style: 2,
        coat: 0xe0b23c,
        shirt: 0x3a4a5a,
        trousers: 0x27323d,
        boots: 0xefe8da,
        accent: 0x2f8fd0,
        pack: false,
    },
    Outfit {
        skin: 0xdfa883,
        hair: 0x7a2f1c,
        style: 5,
        coat: 0x343a46,
        shirt: 0x9aa4b2,
        trousers: 0x23262e,
        boots: 0x15171c,
        accent: 0x35d6ff,
        pack: true,
    },
];

fn look(m: &Maker) -> &'static Outfit {
    &LOOKS[(m.variant as usize - 1) % LOOKS.len()]
}

fn smile(m: &mut Maker, at: Vec3) {
    m.paint(Plain, 0x8f463d);
    let p = |x: f32, y: f32, r: f32| (at + vec3(x, y, -x * x * 7.0), r);
    m.tube(
        &[
            p(-0.03, 0.008, 0.001),
            p(-0.024, 0.003, 0.0035),
            p(-0.012, -0.003, 0.004),
            p(0.0, -0.005, 0.004),
            p(0.012, -0.003, 0.004),
            p(0.024, 0.003, 0.0035),
            p(0.03, 0.008, 0.001),
        ],
        7,
    );
}

/// The neck is the origin.
fn head(m: &mut Maker) {
    let o = look(m);
    m.paint(Plain, o.skin);
    m.post(vec3(0.0, -0.05, -0.005), 0.058, 0.054, 0.12, 14);
    let c = vec3(0.0, 0.19, 0.01);
    m.lump(c, vec3(0.122, 0.142, 0.13), 3, 0.0, false);
    m.lump(
        c + vec3(0.0, -0.075, 0.022),
        vec3(0.092, 0.07, 0.097),
        2,
        0.0,
        false,
    );
    m.lump(
        c + vec3(0.0, -0.022, 0.132),
        vec3(0.017, 0.02, 0.02),
        1,
        0.0,
        false,
    );
    for s in [-1.0, 1.0] {
        m.paint(Plain, o.skin);
        m.lump(
            c + vec3(s * 0.122, -0.015, -0.005),
            vec3(0.016, 0.032, 0.023),
            1,
            0.0,
            false,
        );
        m.paint(Ceramic, 0xf6f2ea);
        m.lump(
            c + vec3(s * 0.046, 0.006, 0.112),
            vec3(0.021, 0.024, 0.014),
            2,
            0.0,
            false,
        );
        m.paint(Ceramic, 0x1d1613);
        m.lump(
            c + vec3(s * 0.044, 0.005, 0.1205),
            vec3(0.0125, 0.0165, 0.0085),
            2,
            0.0,
            false,
        );
        m.paint(Plain, o.hair);
        m.turned(
            c + vec3(s * 0.047, 0.045, 0.121),
            Quat::from_rotation_z(s * -0.12),
            |m| m.block(Vec3::ZERO, vec3(0.042, 0.009, 0.012), 0.004),
        );
    }
    if o.style != 4 {
        smile(m, c + vec3(0.0, -0.068, 0.1165));
    }
    // Hair, or what is worn on it.
    m.paint(Plain, o.hair);
    let cap = |m: &mut Maker, low: f32| {
        m.scaled(c + vec3(0.0, 0.0, -0.014), vec3(1.0, 1.0, 1.04), |m| {
            m.lathe(
                &[
                    (0.128, low),
                    (0.136, low + 0.03),
                    (0.137, 0.03),
                    (0.127, 0.08),
                    (0.103, 0.122),
                    (0.066, 0.148),
                    (0.026, 0.159),
                    (0.0, 0.16),
                ],
                22,
            );
        });
    };
    match o.style {
        // Short and swept to the side.
        0 => {
            m.lump(
                c + vec3(0.0, 0.05, -0.028),
                vec3(0.134, 0.118, 0.128),
                3,
                0.08,
                false,
            );
            for i in 0..6 {
                let x = -0.085 + i as f32 * 0.034;
                m.tube(
                    &[
                        (c + vec3(x, 0.135, 0.03), 0.034),
                        (c + vec3(x + 0.018, 0.118, 0.095), 0.028),
                        (c + vec3(x + 0.034, 0.075, 0.121), 0.006),
                    ],
                    8,
                );
            }
        }
        // Tied up.
        1 => {
            m.lump(
                c + vec3(0.0, 0.042, -0.026),
                vec3(0.133, 0.118, 0.13),
                3,
                0.03,
                false,
            );
            m.lump(
                c + vec3(0.0, 0.17, -0.06),
                vec3(0.06, 0.055, 0.06),
                2,
                0.08,
                false,
            );
            m.lump(
                c + vec3(0.0, 0.09, 0.072),
                vec3(0.108, 0.042, 0.056),
                2,
                0.05,
                false,
            );
            m.paint(Plain, o.accent);
            m.at(c + vec3(0.0, 0.128, -0.047), 0.0, |m| {
                m.post(Vec3::ZERO, 0.043, 0.043, 0.018, 14)
            });
        }
        // Down to the shoulders.
        2 => {
            m.lump(
                c + vec3(0.0, 0.04, -0.028),
                vec3(0.137, 0.123, 0.13),
                3,
                0.03,
                false,
            );
            m.lump(
                c + vec3(0.0, 0.092, 0.07),
                vec3(0.11, 0.04, 0.06),
                2,
                0.05,
                false,
            );
            for i in 0..9 {
                let a = PI * 0.62 + i as f32 / 8.0 * PI * 0.76;
                m.tube(
                    &[
                        (c + polar(0.108, a) + Vec3::Y * 0.05, 0.036),
                        (c + polar(0.125, a) - Vec3::Y * 0.07, 0.036),
                        (c + polar(0.128, a) - Vec3::Y * 0.17, 0.026),
                        (c + polar(0.11, a) - Vec3::Y * 0.215, 0.006),
                    ],
                    8,
                );
            }
        }
        // Tight curls.
        3 => {
            for i in 0..64 {
                let y = 1.0 - i as f32 / 63.0 * 1.15;
                let (r, a) = ((1.0 - y * y).max(0.0).sqrt(), i as f32 * 2.4);
                let d = vec3(a.sin() * r, y, a.cos() * r);
                if d.z > 0.45 && y < 0.55 {
                    continue;
                }
                m.lump(
                    c + vec3(0.0, 0.035, -0.022) + d * vec3(0.126, 0.118, 0.125),
                    Vec3::splat(0.034),
                    1,
                    0.1,
                    false,
                );
            }
        }
        // A knitted hat, with a beard.
        4 => {
            m.lump(
                c + vec3(0.0, -0.088, 0.034),
                vec3(0.099, 0.075, 0.098),
                2,
                0.05,
                false,
            );
            m.paint(Plain, o.skin);
            m.lump(
                c + vec3(0.0, -0.05, 0.085),
                vec3(0.05, 0.03, 0.045),
                2,
                0.0,
                false,
            );
            smile(m, c + vec3(0.0, -0.062, 0.128));
            m.paint(Plain, o.accent);
            cap(m, 0.03);
            m.scaled(c + vec3(0.0, 0.035, -0.012), vec3(1.0, 1.0, 1.05), |m| {
                m.lathe(
                    &[
                        (0.128, 0.0),
                        (0.146, 0.004),
                        (0.149, 0.024),
                        (0.144, 0.045),
                        (0.128, 0.047),
                    ],
                    22,
                );
            });
            m.lump(
                c + vec3(0.0, 0.178, -0.014),
                Vec3::splat(0.032),
                1,
                0.15,
                false,
            );
        }
        // Short, with glowing goggles.
        _ => {
            m.lump(
                c + vec3(0.0, 0.05, -0.028),
                vec3(0.132, 0.112, 0.127),
                3,
                0.05,
                false,
            );
            m.paint(Polymer, 0x20242c);
            m.scaled(c + vec3(0.0, 0.003, 0.0), vec3(1.0, 1.0, 1.05), |m| {
                m.lathe(
                    &[(0.12, 0.0), (0.134, 0.004), (0.134, 0.028), (0.12, 0.032)],
                    22,
                )
            });
            m.paint(Glowing, o.accent);
            m.block(c + vec3(0.0, 0.018, 0.128), vec3(0.15, 0.034, 0.035), 0.012);
        }
    }
}

/// The hips are at 0.9 m, and the origin is on the ground between the feet.
fn body(m: &mut Maker) {
    let o = look(m);
    let sides = 24;
    m.paint(Plain, o.trousers);
    m.scaled(Vec3::ZERO, vec3(1.0, 1.0, 0.72), |m| {
        m.lathe(
            &[
                (0.0, 0.8),
                (0.1, 0.81),
                (0.163, 0.87),
                (0.168, 0.97),
                (0.0, 0.97),
            ],
            sides,
        )
    });
    m.paint(Plain, o.coat);
    m.scaled(Vec3::ZERO, vec3(1.0, 1.0, 0.7), |m| {
        m.lathe(
            &[
                (0.165, 0.9),
                (0.19, 0.9),
                (0.184, 0.94),
                (0.163, 1.04),
                (0.172, 1.14),
                (0.203, 1.28),
                (0.214, 1.36),
                (0.2, 1.42),
                (0.15, 1.462),
                (0.07, 1.482),
                (0.0, 1.482),
            ],
            sides,
        );
    });
    for s in [-1.0, 1.0] {
        m.lump(
            vec3(s * 0.182, 1.388, 0.0),
            vec3(0.068, 0.066, 0.074),
            2,
            0.0,
            false,
        );
        // Pockets.
        m.turned(
            vec3(s * 0.088, 1.02, 0.112),
            Quat::from_rotation_y(s * 0.42),
            |m| {
                m.block(Vec3::ZERO, vec3(0.078, 0.07, 0.018), 0.006);
                m.block(vec3(0.0, 0.03, 0.006), vec3(0.086, 0.022, 0.018), 0.006);
            },
        );
    }
    // The shirt shows at the front, between the edges of the coat.
    m.paint(Plain, o.shirt);
    m.scaled(vec3(0.0, 0.0, 0.008), vec3(1.0, 1.0, 0.7), |m| {
        let front = [(0.0, 1.28), (0.028, 1.35), (0.052, 1.42), (0.06, 1.47)];
        for w in front.windows(2) {
            let r = |y: f32| {
                if y < 1.36 {
                    0.203 + (y - 1.28) * 0.14
                } else if y < 1.42 {
                    0.214 - (y - 1.36) * 0.23
                } else {
                    0.2 - (y - 1.42) * 1.4
                }
            };
            let p =
                |(x, y): (f32, f32), s: f32| vec3(x * s, y, (r(y) * r(y) - x * x).max(0.0).sqrt());
            m.quad(
                [p(w[0], -1.0), p(w[0], 1.0), p(w[1], 1.0), p(w[1], -1.0)],
                [Vec3::Z; 4],
            );
        }
    });
    m.scaled(vec3(0.0, 1.455, 0.0), vec3(1.0, 1.0, 0.9), |m| {
        m.lathe(
            &[(0.062, 0.0), (0.082, 0.0), (0.078, 0.045), (0.062, 0.05)],
            sides,
        )
    });
    m.paint(Steel, 0xb8bcc4);
    m.block(vec3(0.0, 1.12, 0.121), vec3(0.008, 0.3, 0.012), 0.003);
    // Belt and buckle.
    m.paint(Walnut, 0x4a2f1d);
    m.scaled(Vec3::ZERO, vec3(1.0, 1.0, 0.71), |m| {
        m.lathe(
            &[(0.16, 0.935), (0.193, 0.937), (0.189, 0.975), (0.16, 0.977)],
            sides,
        )
    });
    m.paint(Gold, 0xd8b050);
    m.block(vec3(0.0, 0.956, 0.137), vec3(0.05, 0.044, 0.014), 0.005);
    // A scarf.
    m.paint(Plain, o.accent);
    m.scaled(vec3(0.0, 1.468, 0.004), vec3(1.0, 1.0, 0.92), |m| {
        m.lathe(
            &[
                (0.06, -0.01),
                (0.1, -0.018),
                (0.119, 0.004),
                (0.114, 0.03),
                (0.09, 0.046),
                (0.06, 0.044),
            ],
            sides,
        );
    });
    m.turned(
        vec3(0.06, 1.41, 0.135),
        Quat::from_rotation_z(0.1) * Quat::from_rotation_x(-0.08),
        |m| m.block(vec3(0.0, -0.05, 0.0), vec3(0.062, 0.17, 0.02), 0.008),
    );
    if o.pack {
        m.paint(Walnut, 0x7a5636);
        m.block(vec3(0.0, 1.22, -0.205), vec3(0.27, 0.34, 0.14), 0.04);
        m.block(vec3(0.0, 1.13, -0.285), vec3(0.18, 0.14, 0.05), 0.02);
        m.paint(Walnut, 0x553822);
        m.block(vec3(0.0, 1.37, -0.21), vec3(0.29, 0.07, 0.165), 0.03);
        for s in [-1.0, 1.0] {
            m.tube(
                &[
                    (vec3(s * 0.115, 1.37, -0.14), 0.016),
                    (vec3(s * 0.12, 1.462, -0.05), 0.016),
                    (vec3(s * 0.12, 1.435, 0.09), 0.016),
                    (vec3(s * 0.125, 1.25, 0.142), 0.016),
                    (vec3(s * 0.15, 1.08, 0.08), 0.016),
                    (vec3(s * 0.13, 1.08, -0.14), 0.016),
                ],
                7,
            );
        }
        m.paint(Plain, o.accent);
        m.turned(
            vec3(-0.16, 1.435, -0.215),
            Quat::from_rotation_z(-PI / 2.0),
            |m| m.post(Vec3::ZERO, 0.052, 0.052, 0.32, 14),
        );
    }
}

/// Hangs down from the shoulder.
fn arm(m: &mut Maker) {
    m.paint(Plain, look(m).coat);
    m.tube(
        &[
            (vec3(0.0, 0.03, 0.0), 0.03),
            (vec3(0.0, 0.015, 0.0), 0.058),
            (vec3(0.0, -0.05, 0.0), 0.064),
            (vec3(0.0, -0.17, 0.0), 0.055),
            (vec3(0.0, -UPPER_ARM, 0.0), 0.05),
        ],
        14,
    );
    m.lump(vec3(0.0, -UPPER_ARM, 0.0), Vec3::splat(0.05), 2, 0.0, false);
}

/// Hangs down from the elbow.
fn hand(m: &mut Maker) {
    let o = look(m);
    m.paint(Plain, o.coat);
    m.tube(
        &[
            (vec3(0.0, 0.0, 0.0), 0.05),
            (vec3(0.0, -0.1, 0.0), 0.047),
            (vec3(0.0, -0.185, 0.0), 0.042),
        ],
        14,
    );
    m.paint(Plain, o.accent);
    m.at(vec3(0.0, -0.215, 0.0), 0.0, |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.045, 0.0),
                (0.05, 0.006),
                (0.05, 0.034),
                (0.04, 0.042),
            ],
            14,
        )
    });
    m.paint(Plain, o.skin);
    m.lump(
        vec3(0.0, -0.262, 0.004),
        vec3(0.03, 0.052, 0.042),
        2,
        0.0,
        false,
    );
    // Fingers a little bent, and a thumb.
    for i in 0..4 {
        let z = -0.027 + i as f32 * 0.02;
        m.tube(
            &[
                (vec3(0.0, -0.285, z), 0.0125),
                (vec3(0.002, -0.322, z + 0.002), 0.0115),
                (vec3(-0.012, -0.345, z + 0.003), 0.004),
            ],
            7,
        );
    }
    m.tube(
        &[
            (vec3(0.0, -0.25, 0.034), 0.0145),
            (vec3(-0.006, -0.28, 0.056), 0.012),
            (vec3(-0.01, -0.3, 0.06), 0.004),
        ],
        7,
    );
}

/// Hangs down from the hip.
fn leg(m: &mut Maker) {
    m.paint(Plain, look(m).trousers);
    m.tube(
        &[
            (vec3(0.0, 0.05, 0.0), 0.05),
            (vec3(0.0, 0.0, 0.0), 0.087),
            (vec3(0.0, -0.12, 0.004), 0.085),
            (vec3(0.0, -0.3, 0.004), 0.069),
            (vec3(0.0, -THIGH, 0.0), 0.063),
        ],
        16,
    );
    m.lump(vec3(0.0, -THIGH, 0.0), Vec3::splat(0.063), 2, 0.0, false);
}

/// Hangs down from the knee, and stands on the ground.
fn foot(m: &mut Maker) {
    let o = look(m);
    m.paint(Plain, o.trousers);
    m.tube(
        &[
            (vec3(0.0, 0.0, 0.0), 0.062),
            (vec3(0.0, -0.13, -0.006), 0.064),
            (vec3(0.0, -0.27, 0.0), 0.058),
        ],
        16,
    );
    m.paint(Walnut, o.boots);
    m.tube(
        &[
            (vec3(0.0, -0.25, 0.0), 0.05),
            (vec3(0.0, -0.25, 0.0), 0.069),
            (vec3(0.0, -0.275, 0.0), 0.069),
            (vec3(0.0, -0.3, 0.0), 0.06),
            (vec3(0.0, -0.42, 0.0), 0.054),
        ],
        16,
    );
    m.lump(
        vec3(0.0, -0.425, 0.035),
        vec3(0.054, 0.052, 0.105),
        2,
        0.0,
        false,
    );
    m.block(vec3(0.0, -0.437, 0.03), vec3(0.094, 0.046, 0.205), 0.02);
    m.paint(Polymer, 0x241d1a);
    m.block(
        vec3(0.0, -SHIN + 0.0125, 0.034),
        vec3(0.1, 0.025, 0.222),
        0.01,
    );
    m.paint(Plain, o.accent);
    for i in 0..3 {
        m.block(
            vec3(0.0, -0.375 + i as f32 * 0.032, 0.055 - i as f32 * 0.003),
            vec3(0.06, 0.008, 0.012),
            0.003,
        );
    }
}

/// A round, wobbly creature with big eyes.
fn slime(m: &mut Maker) {
    let c = m.choose(&[0x5fd64a, 0x3aa8f0, 0xf0608a, 0xf0a030, 0x9a6af0]);
    m.paint(Polymer, c);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.36, 0.0),
            (0.45, 0.04),
            (0.47, 0.12),
            (0.44, 0.27),
            (0.37, 0.41),
            (0.26, 0.52),
            (0.13, 0.585),
            (0.0, 0.6),
        ],
        32,
    );
    for (i, a) in [0.5f32, 1.7, 2.6, 3.9, 5.2].into_iter().enumerate() {
        m.lump(
            vec3(a.sin() * 0.42, 0.035, a.cos() * 0.42),
            vec3(0.1, 0.04, 0.1) * (1.0 - i as f32 * 0.08),
            2,
            0.0,
            false,
        );
    }
    for s in [-1.0f32, 1.0] {
        m.paint(Ceramic, 0xffffff);
        m.lump(
            vec3(s * 0.145, 0.33, 0.37),
            vec3(0.088, 0.105, 0.05),
            3,
            0.0,
            false,
        );
        m.paint(Ceramic, 0x14161c);
        m.lump(
            vec3(s * 0.135, 0.325, 0.408),
            vec3(0.045, 0.06, 0.022),
            2,
            0.0,
            false,
        );
        m.paint(Glowing, 0xffffff);
        m.lump(
            vec3(s * 0.135 + 0.015, 0.35, 0.427),
            vec3(0.013, 0.016, 0.006),
            1,
            0.0,
            false,
        );
        m.paint(Polymer, 0xf08a90);
        m.lump(
            vec3(s * 0.26, 0.225, 0.372),
            vec3(0.04, 0.022, 0.015),
            1,
            0.0,
            false,
        );
    }
    m.at(vec3(0.0, 0.215, 0.32), 0.0, |m| {
        m.scaled(Vec3::ZERO, vec3(1.7, 1.5, 1.0), |m| {
            smile(m, vec3(0.0, 0.0, 0.113))
        })
    });
}

fn person(m: &mut Maker) {
    body(m);
    let turn = [-9.0, 14.0, -18.0, 6.0][(m.variant as usize / 2) % 4];
    m.at(NECK, turn, head);
    for s in [-1.0f32, 1.0] {
        let bend = if s > 0.0 { 0.32 } else { 0.2 };
        m.turned(
            SHOULDER * vec3(s, 1.0, 1.0),
            Quat::from_rotation_z(s * 0.13) * Quat::from_rotation_x(0.04),
            |m| {
                arm(m);
                m.turned(
                    vec3(0.0, -UPPER_ARM, 0.0),
                    Quat::from_rotation_x(-bend) * Quat::from_rotation_z(s * -0.08),
                    hand,
                );
            },
        );
        m.turned(
            HIP * vec3(s, 1.0, 1.0),
            Quat::from_rotation_y(s * 0.16) * Quat::from_rotation_z(s * 0.03),
            |m| {
                leg(m);
                m.turned(
                    vec3(0.0, -THIGH, 0.0),
                    Quat::from_rotation_z(s * -0.03),
                    foot,
                );
            },
        );
    }
}

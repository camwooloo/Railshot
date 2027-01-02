//! Streets of a modern or future city.

use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "city-building",
        theme: "city",
        about: "Building with a lit shop, neon sign, balconies, air conditioners and pipes. 9 m wide, 4 to 7 floors",
        make: building,
    },
    Block {
        name: "skyscraper",
        theme: "city",
        about: "Glass tower with lit windows and roof machinery, 45 to 65 m, for the background",
        make: skyscraper,
    },
    Block {
        name: "road",
        theme: "city",
        about: "Street, 8 m long and 8 m wide, with pavements and markings. Runs along Z. Put them end to end",
        make: road,
    },
    Block {
        name: "crossing",
        theme: "city",
        about: "Street crossing, 12 x 12 m with corners, that fits the road",
        make: crossing,
    },
    Block {
        name: "car",
        theme: "city",
        about: "Parked everyday car with lights",
        make: car,
    },
    Block {
        name: "street-light",
        theme: "city",
        about: "Tall modern street light, 6 m",
        make: street_light,
    },
    Block {
        name: "traffic-light",
        theme: "city",
        about: "Traffic light on a pole",
        make: traffic_light,
    },
    Block {
        name: "neon-sign",
        theme: "city",
        about: "Standing neon sign with a glowing frame and light. Variants change colour and symbol",
        make: neon_sign,
    },
    Block {
        name: "vending-machine",
        theme: "city",
        about: "Lit vending machine with drinks",
        make: vending,
    },
    Block {
        name: "bin",
        theme: "city",
        about: "Street bin with bags beside it",
        make: bin,
    },
    Block {
        name: "hydrant",
        theme: "city",
        about: "Fire hydrant",
        make: hydrant,
    },
    Block {
        name: "bus-stop",
        theme: "city",
        about: "Glass bus shelter with a bench and a lit poster",
        make: bus_stop,
    },
    Block {
        name: "food-stand",
        theme: "city",
        about: "Small street kitchen with lanterns, stools and steam pipes",
        make: food_stand,
    },
    Block {
        name: "container",
        theme: "city",
        about: "Shipping container, 6 m",
        make: container,
    },
    Block {
        name: "barrier",
        theme: "city",
        about: "Concrete road barrier with warning stripes, 2 m",
        make: barrier,
    },
];

const NEON: [u32; 6] = [0xff2f8e, 0x22d8ff, 0xffb02a, 0x8a4dff, 0x3cff9a, 0xff4a3a];

fn sign(m: &mut Maker, w: f32, h: f32, c: u32) {
    // A box with a glowing frame and made-up letters. X along, Z outwards.
    m.paint(Steel, 0x1e2028);
    m.cube(Vec3::ZERO, vec3(w, h, 0.16));
    m.paint(Glowing, c);
    let t = 0.045;
    for s in [-1.0, 1.0] {
        m.block(
            vec3(0.0, s * (h * 0.5 - 0.08), 0.1),
            vec3(w - 0.12, t, t),
            0.0,
        );
        m.block(
            vec3(s * (w * 0.5 - 0.08), 0.0, 0.1),
            vec3(t, h - 0.12, t),
            0.0,
        );
    }
    let c2 = m.pick(&NEON);
    let tall = h > w;
    let (long, cell) = if tall {
        (h - 0.4, w - 0.36)
    } else {
        (w - 0.4, h - 0.36)
    };
    let n = (long / (cell * 1.15)).max(1.0) as usize;
    for i in 0..n {
        let o = ((i as f32 + 0.5) / n as f32 - 0.5) * long;
        let p = if tall {
            vec3(0.0, o, 0.1)
        } else {
            vec3(o, 0.0, 0.1)
        };
        m.paint(Glowing, if i % 3 == 1 { c2 } else { 0xfff2e8 });
        let mut any = 0;
        for (x, y, w, h) in [
            (0.0, 0.42, 0.8, 0.0),
            (0.0, 0.0, 0.8, 0.0),
            (0.0, -0.42, 0.8, 0.0),
            (-0.38, 0.0, 0.0, 0.84),
            (0.38, 0.0, 0.0, 0.84),
            (0.0, 0.2, 0.0, 0.42),
            (0.0, -0.22, 0.0, 0.42),
        ] {
            if m.chance(0.55) || any < 2 {
                any += 1;
                m.block(
                    p + vec3(x, y, 0.0) * cell,
                    vec3(w * cell + t, h * cell + t, t),
                    0.0,
                );
            }
        }
    }
}

fn pane(m: &mut Maker, at: Vec3, w: f32, h: f32, lit: f32) {
    let c = if m.chance(lit) {
        Some(m.pick(&[0x866038, 0x867250, 0x547488, 0x86542a]))
    } else {
        None
    };
    m.paint(
        if c.is_some() { Glowing } else { Ceramic },
        c.unwrap_or(0x1c2832),
    );
    if c.is_some() {
        m.vary(0.25);
    }
    m.block(at, vec3(w, h, 0.05), 0.0);
}

fn building(m: &mut Maker) {
    let floors = 4 + (m.variant as usize * 7) % 4;
    let (w, d, g, f) = (9.0, 8.0, 3.8, 3.1);
    let (wall, mat) = m.choose(&[
        (0x8a5646, Bricks),
        (0x7c8086, Plaster),
        (0x5c4a5a, Bricks),
        (0xa89a84, Plaster),
        (0x46505c, Plaster),
    ]);
    let c = m.choose(&NEON);
    let h = g + floors as f32 * f;
    m.paint(mat, wall);
    m.block(vec3(0.0, (h + g) * 0.5, 0.0), vec3(w, h - g, d), 0.0);
    // The shop.
    m.paint(Stone, 0x3a3c42);
    m.block(vec3(0.0, g * 0.5, -0.5), vec3(w, g, d - 1.0), 0.0);
    for s in [-1.0, 1.0] {
        m.cube(
            vec3(s * (w * 0.5 - 0.3), g * 0.5, d * 0.5 - 0.5),
            vec3(0.6, g, 1.0),
        );
    }
    m.cube(vec3(0.0, 0.2, d * 0.5 - 0.35), vec3(w - 1.0, 0.45, 0.35));
    let z = d * 0.5 - 0.42;
    m.paint(Glowing, 0x5e4629);
    m.block(vec3(-0.9, 1.7, z), vec3(w - 3.6, 2.5, 0.04), 0.0);
    for i in 0..16 {
        // Shelves with goods, as dark and coloured shapes before the light.
        let x = -3.4 + (i % 8) as f32 * 0.68;
        m.paint(Polymer, NEON[i % 6]);
        m.vary(0.3);
        let k = m.r(0.2, 0.55);
        m.cube(
            vec3(x, 0.6 + (i / 8) as f32 * 0.95 + k * 0.5, z + 0.1),
            vec3(0.42, k, 0.12),
        );
    }
    m.paint(Steel, 0x24262c);
    for i in 0..6 {
        m.cube(
            vec3(-3.6 + i as f32 * 1.08, 1.7, z + 0.2),
            vec3(0.07, 2.6, 0.07),
        );
    }
    for y in [0.45, 1.42, 2.95] {
        m.cube(vec3(-0.9, y, z + 0.2), vec3(w - 3.5, 0.07, 0.07));
    }
    m.cube(vec3(3.0, 1.35, z + 0.1), vec3(1.3, 2.7, 0.1));
    pane(m, vec3(3.0, 1.6, z + 0.16), 0.95, 1.9, 1.0);
    m.paint(Steel, 0xb0b4ba);
    m.bar(vec3(2.6, 0.9, z + 0.26), vec3(2.6, 1.8, z + 0.26), 0.022, 6);
    // Awning and the sign above it.
    let stripe = m.pick(&[0x2a2e3a, 0xd8d2c8]);
    for i in 0..16 {
        m.paint(Plaster, if i % 2 == 0 { c } else { stripe });
        let x = (i as f32 - 7.5) * w / 16.5;
        m.turned(
            vec3(x, g - 0.65, d * 0.5 + 0.45),
            Quat::from_rotation_x(0.5),
            |m| m.block(Vec3::ZERO, vec3(w / 16.5, 0.04, 1.3), 0.0),
        );
    }
    m.at(vec3(-0.6, g + 0.1, d * 0.5 + 0.12), 0.0, |m| {
        sign(m, 5.4, 1.0, c)
    });
    m.lamp(vec3(-0.6, g - 0.3, d * 0.5 + 1.4), c, 9.0, 10.0);
    m.lamp(vec3(0.0, 1.8, d * 0.5 + 0.9), 0xffd8a8, 5.0, 7.0);
    let side = if m.variant % 2 == 0 { 1.0 } else { -1.0 };
    let c2 = m.pick(&NEON);
    m.at(
        vec3(side * (w * 0.5 - 0.4), g + 3.4, d * 0.5 + 0.75),
        -90.0 * side,
        |m| {
            sign(m, 1.1, 4.2, c2);
            m.at(Vec3::ZERO, 180.0, |m| sign(m, 1.1, 4.2, c2));
        },
    );
    m.lamp(
        vec3(side * (w * 0.5 - 0.4), g + 3.2, d * 0.5 + 1.6),
        c2,
        7.0,
        11.0,
    );
    // Floors above, on all four sides.
    for yaw in [0.0, 90.0, 180.0, 270.0f32] {
        let (ww, dd) = if yaw % 180.0 == 0.0 { (w, d) } else { (d, w) };
        let n = if yaw % 180.0 == 0.0 { 4 } else { 3 };
        m.at(Vec3::ZERO, yaw, |m| {
            for j in 0..floors {
                let y = g + (j as f32 + 0.5) * f;
                m.paint(Stone, 0x84807a);
                m.vary(0.08);
                m.cube(
                    vec3(0.0, y - f * 0.5 + 0.06, dd * 0.5 + 0.02),
                    vec3(ww + 0.16, 0.2, 0.22),
                );
                let balcony = yaw == 0.0 && (j + m.variant as usize) % 3 == 1;
                for i in 0..n {
                    let x = ((i as f32 + 0.5) / n as f32 - 0.5) * (ww - 0.6);
                    pane(m, vec3(x, y + 0.1, dd * 0.5), 1.25, 1.65, 0.42);
                    m.paint(Steel, 0x2c2e34);
                    for (a, b, sx, sy) in [
                        (-0.66, 0.0, 0.09, 1.8),
                        (0.66, 0.0, 0.09, 1.8),
                        (0.0, 0.86, 1.4, 0.09),
                        (0.0, -0.86, 1.4, 0.09),
                        (0.0, 0.0, 0.05, 1.7),
                        (0.0, 0.32, 1.25, 0.05),
                    ] {
                        m.cube(vec3(x + a, y + 0.1 + b, dd * 0.5 + 0.04), vec3(sx, sy, 0.1));
                    }
                    m.paint(Stone, 0x9a968e);
                    m.cube(vec3(x, y - 0.83, dd * 0.5 + 0.1), vec3(1.6, 0.1, 0.28));
                    if !balcony && m.chance(0.3) {
                        m.paint(Polymer, 0xc4c6c4);
                        m.vary(0.12);
                        m.cube(
                            vec3(x + 0.1, y - 0.55, dd * 0.5 + 0.32),
                            vec3(0.8, 0.55, 0.42),
                        );
                        m.paint(Iron, 0x2a2c30);
                        m.turned(
                            vec3(x, y - 0.55, dd * 0.5 + 0.53),
                            Quat::from_rotation_x(PI * 0.5),
                            |m| m.lathe(&[(0.0, 0.0), (0.21, 0.0), (0.21, 0.015), (0.0, 0.02)], 14),
                        );
                    }
                }
                if balcony {
                    m.paint(Stone, 0x7a766e);
                    m.cube(vec3(-0.4, y - 1.2, dd * 0.5 + 0.6), vec3(5.4, 0.16, 1.2));
                    m.paint(Steel, 0x2c2e34);
                    for k in 0..28 {
                        let x = -3.05 + k as f32 * 0.196;
                        m.block(
                            vec3(x, y - 0.65, dd * 0.5 + 1.15),
                            vec3(0.025, 0.95, 0.025),
                            0.0,
                        );
                    }
                    m.cube(vec3(-0.4, y - 0.15, dd * 0.5 + 1.15), vec3(5.4, 0.06, 0.07));
                    for s in [-1.0, 1.0] {
                        m.cube(
                            vec3(-0.4 + s * 2.68, y - 0.65, dd * 0.5 + 0.6),
                            vec3(0.04, 0.95, 1.1),
                        );
                    }
                    for _ in 0..3 {
                        let p = vec3(m.r(-2.6, 1.8), y - 0.8, dd * 0.5 + 0.75);
                        m.crown(
                            p,
                            vec3(0.28, 0.3, 0.28),
                            50,
                            0.16,
                            &[0x22401a, 0x35601f, 0x4c7d2a],
                        );
                    }
                }
            }
            if yaw == 0.0 {
                m.paint(Steel, 0x6a6e74);
                for s in [-0.24, 0.0] {
                    m.bar(
                        vec3(
                            -side * (ww * 0.5 - 0.2) + s * -side,
                            g * 0.9,
                            dd * 0.5 + 0.1,
                        ),
                        vec3(-side * (ww * 0.5 - 0.2) + s * -side, h, dd * 0.5 + 0.1),
                        0.055,
                        7,
                    );
                }
            }
        });
    }
    // The roof.
    for (x, z, sx, sz) in [
        (0.0, 1.0, w + 0.3, 0.3),
        (0.0, -1.0, w + 0.3, 0.3),
        (1.0, 0.0, 0.3, d + 0.3),
        (-1.0, 0.0, 0.3, d + 0.3f32),
    ] {
        m.paint(Stone, 0x8a867e);
        m.cube(vec3(x * w * 0.5, h + 0.3, z * d * 0.5), vec3(sx, 0.7, sz));
    }
    m.paint(Steel, 0x8a8e94);
    m.cube(vec3(-2.0, h + 0.7, -1.0), vec3(2.2, 1.4, 1.6));
    m.cube(vec3(1.4, h + 0.5, 0.6), vec3(1.4, 1.0, 1.2));
    m.paint(Walnut, 0x6b4a30);
    m.at(vec3(2.4, h, -2.0), 0.0, |m| {
        for (_, a) in ring(4) {
            m.beam(polar(0.8, a), polar(0.8, a) + Vec3::Y * 1.4, 0.12, 0.12);
        }
        m.lathe(
            &[(0.0, 1.4), (1.0, 1.4), (1.0, 3.2), (1.1, 3.2), (0.0, 3.9)],
            16,
        );
    });
    m.paint(Steel, 0x50545a);
    m.bar(vec3(-3.4, h, 2.6), vec3(-3.4, h + 4.0, 2.6), 0.035, 5);
    for i in 0..4 {
        m.bar(
            vec3(-3.9 + i as f32 * 0.1, h + 2.4 + i as f32 * 0.4, 2.6),
            vec3(-2.9 - i as f32 * 0.1, h + 2.4 + i as f32 * 0.4, 2.6),
            0.018,
            4,
        );
    }
}

fn skyscraper(m: &mut Maker) {
    let (mut w, mut d) = (m.r(13.0, 17.0), m.r(13.0, 17.0));
    let glass = m.choose(&[0x1c2a3a, 0x2a2432, 0x1e3230]);
    let mut y = 0.0;
    let steps = 2 + m.variant as usize % 2;
    for k in 0..steps {
        let floors = if k == 0 { 9 } else { 5 };
        let h = floors as f32 * 3.6;
        m.paint(Ceramic, glass);
        m.block(vec3(0.0, y + h * 0.5, 0.0), vec3(w, h, d), 0.0);
        for yaw in [0.0, 90.0, 180.0, 270.0f32] {
            let (ww, dd) = if yaw % 180.0 == 0.0 { (w, d) } else { (d, w) };
            m.at(vec3(0.0, y, 0.0), yaw, |m| {
                let n = (ww / 1.7) as usize;
                for j in 0..floors {
                    let run = m.chance(0.3);
                    for i in 0..n {
                        if m.chance(if run { 0.85 } else { 0.22 }) {
                            let c = m.pick(&[0xa07c4a, 0xa08c68, 0x6a8ea0]);
                            m.paint(Glowing, c);
                            m.vary(0.35);
                            m.block(
                                vec3(
                                    ((i as f32 + 0.5) / n as f32 - 0.5) * ww,
                                    (j as f32 + 0.5) * 3.6,
                                    dd * 0.5,
                                ),
                                vec3(ww / n as f32 - 0.2, 2.5, 0.06),
                                0.0,
                            );
                        }
                    }
                    m.paint(Steel, 0x5a6068);
                    m.block(
                        vec3(0.0, j as f32 * 3.6 + 0.12, dd * 0.5 + 0.05),
                        vec3(ww + 0.1, 0.4, 0.2),
                        0.0,
                    );
                }
                m.paint(Steel, 0x6a7078);
                for i in 0..=n {
                    m.block(
                        vec3((i as f32 / n as f32 - 0.5) * ww, h * 0.5, dd * 0.5 + 0.08),
                        vec3(0.16, h, 0.24),
                        0.0,
                    );
                }
            });
        }
        y += h;
        m.paint(Stone, 0x5c6066);
        m.cube(vec3(0.0, y + 0.3, 0.0), vec3(w + 0.4, 0.8, d + 0.4));
        w *= 0.74;
        d *= 0.74;
    }
    let c = m.choose(&NEON);
    m.paint(Steel, 0x5a6068);
    m.cube(vec3(1.0, y + 1.6, 0.0), vec3(w * 0.5, 2.8, d * 0.5));
    m.bar(vec3(-1.5, y, 0.0), vec3(-1.5, y + 9.0, 0.0), 0.12, 6);
    m.paint(Glowing, 0xff3a2a);
    m.lump(vec3(-1.5, y + 9.1, 0.0), Vec3::splat(0.25), 1, 0.0, false);
    m.paint(Glowing, c);
    let r = (w / 0.74 * 0.5 + 0.35, d / 0.74 * 0.5 + 0.35);
    for s in [-1.0, 1.0] {
        m.block(
            vec3(0.0, y + 0.3, s * r.1),
            vec3(r.0 * 2.0, 0.16, 0.16),
            0.0,
        );
        m.block(
            vec3(s * r.0, y + 0.3, 0.0),
            vec3(0.16, 0.16, r.1 * 2.0),
            0.0,
        );
    }
}

fn pavement(m: &mut Maker, x0: f32, x1: f32, z0: f32, z1: f32) {
    let (nx, nz) = (
        ((x1 - x0) / 0.9).round() as usize,
        ((z1 - z0) / 1.0).round() as usize,
    );
    let (sx, sz) = ((x1 - x0) / nx as f32, (z1 - z0) / nz as f32);
    for i in 0..nx {
        for j in 0..nz {
            m.paint(Flagstone, 0x8a8a8c);
            m.vary(0.08);
            let sink = m.r(0.0, 0.008);
            m.block(
                vec3(
                    x0 + (i as f32 + 0.5) * sx,
                    0.075 - sink,
                    z0 + (j as f32 + 0.5) * sz,
                ),
                vec3(sx - 0.012, 0.15, sz - 0.012),
                0.012,
            );
        }
    }
}

fn road(m: &mut Maker) {
    m.paint(Stone, 0x34363a);
    m.block(vec3(0.0, 0.0, 0.0), vec3(5.2, 0.06, 8.0), 0.0);
    for s in [-1.0, 1.0f32] {
        let (a, b) = if s > 0.0 { (2.75, 4.0) } else { (-4.0, -2.75) };
        pavement(m, a, b, -4.0, 4.0);
        for i in 0..8 {
            m.paint(Stone, 0xa4a29c);
            m.vary(0.08);
            m.block(
                vec3(s * 2.67, 0.075, i as f32 - 3.5),
                vec3(0.15, 0.17, 0.985),
                0.02,
            );
        }
        m.paint(Plain, 0xc8c6bc);
        m.block(vec3(s * 2.42, 0.031, 0.0), vec3(0.09, 0.004, 8.0), 0.0);
    }
    for i in 0..2 {
        m.paint(Plain, 0xd8b04a);
        m.block(
            vec3(0.0, 0.031, i as f32 * 4.0 - 2.0),
            vec3(0.12, 0.004, 2.2),
            0.0,
        );
    }
    if m.variant % 2 == 0 {
        m.paint(Iron, 0x4a4a4c);
        m.at(vec3(1.2, 0.03, 0.6), 0.0, |m| {
            m.lathe(
                &[
                    (0.38, 0.0),
                    (0.38, 0.008),
                    (0.33, 0.008),
                    (0.32, 0.004),
                    (0.0, 0.004),
                ],
                20,
            )
        });
        for i in 0..5 {
            m.block(
                vec3(1.2, 0.038, 0.4 + i as f32 * 0.1),
                vec3(0.42, 0.006, 0.04),
                0.0,
            );
        }
    }
    m.paint(Iron, 0x2a2a2c);
    m.block(vec3(2.4, 0.032, -2.6), vec3(0.34, 0.008, 0.6), 0.0);
}

fn crossing(m: &mut Maker) {
    m.paint(Stone, 0x34363a);
    m.block(Vec3::ZERO, vec3(12.0, 0.06, 12.0), 0.0);
    for (x, z) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0f32)] {
        let span = |s: f32| if s > 0.0 { (2.6, 6.0) } else { (-6.0, -2.6) };
        let ((x0, x1), (z0, z1)) = (span(x), span(z));
        pavement(m, x0, x1, z0, z1);
    }
    for yaw in [0.0, 90.0, 180.0, 270.0] {
        m.at(Vec3::ZERO, yaw, |m| {
            m.paint(Plain, 0xd4d2c8);
            for i in 0..6 {
                m.block(
                    vec3((i as f32 - 2.5) * 0.84, 0.031, 4.3),
                    vec3(0.44, 0.004, 2.0),
                    0.0,
                );
            }
        });
    }
}

fn car(m: &mut Maker) {
    let c = m.choose(&[0xb8241e, 0x2a5a9a, 0xe0e0dc, 0x2a2c30, 0xd8a020, 0x3a7a5a]);
    // The outline from the side, front towards +Z.
    let side = [
        (-2.12, 0.42),
        (-2.15, 0.82),
        (-2.02, 0.98),
        (-1.45, 1.04),
        (-0.95, 1.46),
        (0.25, 1.48),
        (0.98, 1.0),
        (1.85, 0.86),
        (2.1, 0.7),
        (2.12, 0.42f32),
    ];
    let half = |y: f32| {
        if y > 1.02 {
            0.86 - (y - 1.02) * 0.42
        } else {
            0.88 - (0.75 - y).abs() * 0.08
        }
    };
    m.paint(Ceramic, c);
    for s in [-1.0, 1.0] {
        let p = |i: usize| vec3(s * half(side[i].1), side[i].1, side[i].0);
        // Lower body and cabin, each a fan.
        for f in [vec![0, 1, 2, 3, 6, 7, 8, 9], vec![3, 4, 5, 6]] {
            let mut q: Vec<Vec3> = f.into_iter().map(p).collect();
            if s > 0.0 {
                q.reverse();
            }
            m.paint(Ceramic, c);
            q.reverse();
            m.face(&q);
        }
    }
    for i in 0..side.len() - 1 {
        let (a, b) = (side[i], side[i + 1]);
        let glass = matches!(i, 3 | 5);
        m.paint(Ceramic, c);
        let (ha, hb) = (half(a.1), half(b.1));
        let f = [
            vec3(-ha, a.1, a.0),
            vec3(-hb, b.1, b.0),
            vec3(hb, b.1, b.0),
            vec3(ha, a.1, a.0),
        ];
        m.face(&f);
        if glass {
            m.paint(Ceramic, 0x141c24);
            let mid = (f[0] + f[1] + f[2] + f[3]) / 4.0;
            let n = (f[1] - f[0]).cross(f[2] - f[0]).normalize();
            let g = f.map(|p| mid + (p - mid) * 0.88 + n * 0.012);
            m.face(&g);
        }
    }
    m.paint(Polymer, 0x17181a);
    m.block(vec3(0.0, 0.36, 0.0), vec3(1.6, 0.16, 4.1), 0.02);
    for s in [-1.0, 1.0] {
        // Side windows, trims, mirrors and handles.
        m.paint(Ceramic, 0x141c24);
        let w = |z: f32, y: f32| vec3(s * (half(y) + 0.012), y, z);
        for q in [
            [w(-1.18, 1.1), w(-0.32, 1.1), w(-0.32, 1.4), w(-0.88, 1.4)],
            [w(-0.22, 1.1), w(0.74, 1.1), w(0.22, 1.4), w(-0.22, 1.4)],
        ] {
            if s < 0.0 {
                m.face(&q)
            } else {
                m.face(&[q[3], q[2], q[1], q[0]])
            }
        }
        m.paint(Ceramic, c);
        m.cube(vec3(s * 0.98, 1.08, 0.66), vec3(0.2, 0.13, 0.1));
        m.paint(Polymer, 0x17181a);
        for z in [-0.27, 0.72] {
            m.block(vec3(s * 0.875, 0.72, z), vec3(0.012, 0.6, 0.014), 0.0);
        }
        m.cube(vec3(s * 0.87, 0.46, -0.05), vec3(0.05, 0.1, 2.3));
        m.paint(Steel, 0xc0c4c8);
        for z in [-0.42, 0.5] {
            m.cube(vec3(s * 0.885, 0.9, z), vec3(0.03, 0.03, 0.16));
        }
        for z in [-1.32, 1.32] {
            m.turned(
                vec3(s * 0.76, 0.33, z),
                Quat::from_rotation_z(-PI * 0.5 * s),
                |m| {
                    m.paint(Polymer, 0x141414);
                    m.lathe(
                        &[
                            (0.0, -0.1),
                            (0.31, -0.1),
                            (0.34, -0.06),
                            (0.34, 0.09),
                            (0.31, 0.13),
                            (0.22, 0.13),
                            (0.21, 0.09),
                            (0.0, 0.09),
                        ],
                        22,
                    );
                    m.paint(Steel, 0xb4b8bc);
                    m.lathe(
                        &[(0.21, 0.09), (0.21, 0.125), (0.19, 0.125), (0.18, 0.09)],
                        22,
                    );
                    m.lathe(&[(0.0, 0.09), (0.06, 0.09), (0.05, 0.13), (0.0, 0.13)], 10);
                    for (_, a) in ring(7) {
                        m.beam(
                            polar(0.04, a) + Vec3::Y * 0.11,
                            polar(0.2, a) + Vec3::Y * 0.11,
                            0.045,
                            0.025,
                        );
                    }
                },
            );
        }
        m.paint(Glowing, 0xfff0d0);
        m.cube(vec3(s * 0.62, 0.72, 2.07), vec3(0.36, 0.12, 0.08));
        m.paint(Glowing, 0xff1e14);
        m.cube(vec3(s * 0.64, 0.82, -2.13), vec3(0.32, 0.12, 0.05));
    }
    m.paint(Polymer, 0x17181a);
    m.cube(vec3(0.0, 0.56, 2.1), vec3(0.9, 0.18, 0.06));
    for z in [-2.14, 2.13] {
        m.paint(Polymer, 0x202226);
        m.cube(vec3(0.0, 0.42, z), vec3(1.68, 0.14, 0.12));
        m.paint(Plain, 0xe8e6dc);
        m.cube(
            vec3(
                0.0,
                if z > 0.0 { 0.42 } else { 0.68 },
                z + 0.07 * z.signum(),
            ),
            vec3(0.46, 0.11, 0.02),
        );
    }
}

fn street_light(m: &mut Maker) {
    m.paint(Steel, 0x4a4e54);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.2, 0.0),
            (0.2, 0.05),
            (0.11, 0.08),
            (0.10, 0.9),
            (0.075, 0.95),
            (0.05, 5.6),
            (0.0, 5.6),
        ],
        10,
    );
    let path: Vec<(Vec3, f32)> = (0..8)
        .map(|i| {
            let a = i as f32 / 7.0 * PI * 0.5;
            (vec3(0.0, 5.5 + a.sin() * 0.5, (1.0 - a.cos()) * 1.5), 0.045)
        })
        .collect();
    m.tube(&path, 8);
    m.cube(vec3(0.0, 6.0, 1.75), vec3(0.3, 0.1, 0.75));
    m.paint(Glowing, 0xffe2b8);
    m.block(vec3(0.0, 5.94, 1.78), vec3(0.22, 0.03, 0.6), 0.0);
    m.lamp(vec3(0.0, 5.7, 1.78), 0xffdcae, 26.0, 16.0);
}

fn traffic_light(m: &mut Maker) {
    m.paint(Steel, 0x3a3e44);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.16, 0.0),
            (0.16, 0.06),
            (0.07, 0.1),
            (0.06, 3.1),
            (0.0, 3.12),
        ],
        10,
    );
    m.paint(Polymer, 0x16181a);
    m.cube(vec3(0.0, 2.75, 0.17), vec3(0.34, 0.95, 0.24));
    for i in 0..3 {
        let on = i == m.variant as usize % 3;
        let c = [0xff2a1a, 0xffb020, 0x2aff7a][i];
        let y = 3.04 - i as f32 * 0.29;
        m.paint(
            if on { Glowing } else { Ceramic },
            if on {
                c
            } else {
                [0x3a1210, 0x3a2c10, 0x103a20][i]
            },
        );
        m.turned(vec3(0.0, y, 0.285), Quat::from_rotation_x(PI * 0.5), |m| {
            m.lathe(&[(0.0, 0.0), (0.105, 0.0), (0.08, 0.03), (0.0, 0.04)], 14)
        });
        m.paint(Polymer, 0x16181a);
        for k in 0..7 {
            let a = (k as f32 / 6.0 - 0.5) * PI * 1.05;
            m.turned(
                vec3(a.sin() * 0.12, y + a.cos() * 0.12, 0.36),
                Quat::from_rotation_z(-a),
                |m| m.block(Vec3::ZERO, vec3(0.068, 0.012, 0.16), 0.0),
            );
        }
        if on {
            m.lamp(vec3(0.0, y, 0.6), c, 2.5, 6.0);
        }
    }
}

fn neon_sign(m: &mut Maker) {
    let c = m.choose(&NEON);
    m.paint(Steel, 0x3a3e44);
    for s in [-1.0, 1.0] {
        m.post(vec3(s * 0.8, 0.0, 0.0), 0.06, 0.05, 2.4, 8);
    }
    m.at(vec3(0.0, 2.9, 0.0), 0.0, |m| {
        sign(m, 2.4, 1.2, c);
        m.at(Vec3::ZERO, 180.0, |m| sign(m, 2.4, 1.2, c));
    });
    m.lamp(vec3(0.0, 2.4, 0.9), c, 10.0, 9.0);
}

fn vending(m: &mut Maker) {
    let c = m.choose(&[0xc81e2a, 0x1e5ac8, 0xe8e8e4, 0x1ea078]);
    m.paint(Steel, c);
    m.cube(vec3(0.0, 0.95, 0.0), vec3(1.0, 1.85, 0.75));
    m.paint(Polymer, 0x1a1c20);
    m.cube(vec3(0.0, 0.03, 0.0), vec3(0.95, 0.08, 0.7));
    m.paint(Glowing, 0x8090a0);
    m.block(vec3(-0.1, 1.22, 0.37), vec3(0.72, 1.1, 0.03), 0.0);
    for i in 0..4 {
        for j in 0..5 {
            m.paint(Polymer, NEON[(i * 3 + j * 2) % 6]);
            m.vary(0.2);
            m.post(
                vec3(-0.38 + j as f32 * 0.14, 0.76 + i as f32 * 0.26, 0.41),
                0.042,
                0.042,
                0.17,
                8,
            );
        }
        m.paint(Steel, 0x9a9ea4);
        m.block(
            vec3(-0.1, 0.745 + i as f32 * 0.26, 0.41),
            vec3(0.72, 0.02, 0.08),
            0.0,
        );
    }
    m.paint(Polymer, 0x1a1c20);
    m.cube(vec3(0.38, 1.2, 0.38), vec3(0.17, 0.5, 0.03));
    m.cube(vec3(-0.1, 0.34, 0.38), vec3(0.6, 0.2, 0.03));
    m.paint(Glowing, 0x3cff9a);
    m.block(vec3(0.38, 1.36, 0.4), vec3(0.11, 0.07, 0.01), 0.0);
    m.lamp(vec3(0.0, 1.3, 0.9), 0xd8ecff, 5.0, 6.0);
}

fn bin(m: &mut Maker) {
    m.paint(Steel, 0x4c5a50);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.26, 0.0),
            (0.29, 0.75),
            (0.31, 0.75),
            (0.31, 0.82),
            (0.27, 0.82),
            (0.24, 0.6),
            (0.0, 0.6),
        ],
        16,
    );
    for (_, a) in ring(16) {
        m.bar(
            polar(0.275, a) + Vec3::Y * 0.05,
            polar(0.3, a) + Vec3::Y * 0.74,
            0.013,
            4,
        );
    }
    for i in 0..3 {
        m.paint(Polymer, 0x24262a);
        m.vary(0.2);
        let r = m.r(0.22, 0.32);
        let p = polar(m.r(0.55, 0.75), i as f32 * 0.9 + 0.8);
        m.lump(p + Vec3::Y * r * 0.8, vec3(r, r * 0.9, r), 2, 0.22, false);
        m.lump(
            p + Vec3::Y * r * 1.75,
            vec3(0.05, 0.08, 0.05),
            0,
            0.2,
            false,
        );
    }
}

fn hydrant(m: &mut Maker) {
    let c = m.choose(&[0xc82a1e, 0xe0b020]);
    m.paint(Polymer, c);
    m.lathe(
        &[
            (0.0, 0.0),
            (0.17, 0.0),
            (0.17, 0.06),
            (0.12, 0.08),
            (0.115, 0.5),
            (0.15, 0.52),
            (0.15, 0.57),
            (0.12, 0.6),
            (0.09, 0.68),
            (0.035, 0.72),
            (0.035, 0.78),
            (0.0, 0.78),
        ],
        14,
    );
    for (r, l, a) in [(0.055, 0.2, 90.0), (0.055, 0.2, -90.0), (0.075, 0.2, 0.0)] {
        m.at(vec3(0.0, 0.42, 0.0), a, |m| {
            m.bar(Vec3::ZERO, Vec3::Z * l, r, 10);
            m.paint(Steel, 0xb4b8bc);
            m.bar(Vec3::Z * l, Vec3::Z * (l + 0.035), r * 1.25, 6);
            m.paint(Polymer, c);
        });
    }
}

fn bus_stop(m: &mut Maker) {
    m.paint(Steel, 0x3a3e44);
    for (x, z) in [(-1.8, -0.6), (1.8, -0.6), (-1.8, 0.6), (1.8, 0.6)] {
        m.cube(vec3(x, 1.2, z), vec3(0.08, 2.4, 0.08));
    }
    m.cube(vec3(0.0, 2.45, 0.05), vec3(3.9, 0.12, 1.6));
    m.paint(Glowing, 0xfff0d8);
    m.block(vec3(0.0, 2.38, 0.0), vec3(3.0, 0.02, 0.1), 0.0);
    m.paint(Ceramic, 0x5c7a86);
    m.block(vec3(0.0, 1.25, -0.6), vec3(3.5, 1.9, 0.025), 0.0);
    m.block(vec3(-1.8, 1.25, 0.0), vec3(0.025, 1.9, 1.05), 0.0);
    m.paint(Steel, 0x3a3e44);
    m.cube(vec3(1.8, 1.2, 0.0), vec3(0.14, 1.95, 1.15));
    let c = m.choose(&NEON);
    for s in [-1.0, 1.0] {
        m.paint(Glowing, 0x9a968c);
        m.block(vec3(1.8 + s * 0.072, 1.2, 0.0), vec3(0.01, 1.8, 1.0), 0.0);
        m.paint(Glowing, c);
        m.block(vec3(1.8 + s * 0.08, 1.45, 0.0), vec3(0.008, 0.9, 0.8), 0.0);
        m.paint(Plain, 0x202226);
        for i in 0..3 {
            m.block(
                vec3(1.8 + s * 0.08, 0.78 - i as f32 * 0.13, 0.0),
                vec3(0.008, 0.06, 0.7 - i as f32 * 0.16),
                0.0,
            );
        }
    }
    m.paint(Walnut, 0x9a6c42);
    for i in 0..4 {
        m.vary(0.1);
        m.beam(
            vec3(-1.4, 0.48, -0.42 + i as f32 * 0.1),
            vec3(1.0, 0.48, -0.42 + i as f32 * 0.1),
            0.035,
            0.085,
        );
    }
    m.paint(Steel, 0x3a3e44);
    for x in [-1.1, 0.7] {
        m.cube(vec3(x, 0.23, -0.27), vec3(0.06, 0.46, 0.34));
    }
    m.lamp(vec3(0.0, 2.1, 0.2), 0xfff0d8, 9.0, 8.0);
}

fn food_stand(m: &mut Maker) {
    let c = m.choose(&[0xc8322a, 0x2a6ac8, 0x2a9a6a]);
    m.paint(Walnut, 0x7a4c30);
    for i in 0..9 {
        m.vary(0.12);
        m.beam(
            vec3(-1.5 + i as f32 * 0.375, 0.05, 0.6),
            vec3(-1.5 + i as f32 * 0.375, 0.98, 0.6),
            0.36,
            0.05,
        );
    }
    m.cube(vec3(0.0, 1.03, 0.68), vec3(3.4, 0.07, 0.6));
    m.cube(vec3(0.0, 0.88, -0.6), vec3(3.2, 0.07, 0.6));
    for (x, z) in [(-1.6, 0.6), (1.6, 0.6), (-1.6, -0.9), (1.6, -0.9)] {
        m.beam(vec3(x, 0.0, z), vec3(x, 2.5, z), 0.11, 0.11);
    }
    m.paint(Glowing, 0xffc888);
    m.block(vec3(0.0, 1.75, -0.92), vec3(3.1, 1.4, 0.03), 0.0);
    m.paint(Walnut, 0x4a3222);
    for i in 0..6 {
        m.cube(
            vec3(-1.5 + i as f32 * 0.6, 1.75, -0.88),
            vec3(0.05, 1.4, 0.05),
        );
    }
    m.cube(vec3(0.0, 1.6, -0.8), vec3(3.1, 0.04, 0.25));
    for i in 0..14 {
        let k = m.pick(&NEON);
        m.paint(Ceramic, k);
        let h = m.r(0.14, 0.3);
        m.post(vec3(-1.4 + i as f32 * 0.215, 1.62, -0.8), 0.045, 0.03, h, 8);
    }
    m.paint(Steel, 0x9a9ea4);
    for x in [-0.8, 0.0] {
        m.at(vec3(x, 0.92, -0.55), 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.2, 0.0),
                    (0.21, 0.3),
                    (0.19, 0.3),
                    (0.18, 0.05),
                    (0.0, 0.05),
                ],
                16,
            )
        });
    }
    m.tube(
        &[
            (vec3(0.9, 1.0, -0.6), 0.1),
            (vec3(0.9, 2.9, -0.6), 0.1),
            (vec3(0.9, 3.1, -0.4), 0.1),
        ],
        10,
    );
    m.paint(RoofTiles, 0x34383e);
    m.turned(vec3(0.0, 2.72, 0.0), Quat::from_rotation_x(0.16), |m| {
        m.cube(Vec3::ZERO, vec3(3.8, 0.1, 2.4))
    });
    for i in 0..7 {
        m.paint(Plaster, c);
        m.vary(0.1);
        m.block(
            vec3(-1.45 + i as f32 * 0.483, 2.18, 0.98),
            vec3(0.46, 0.5, 0.02),
            0.0,
        );
        m.paint(Plain, 0xf4ecdc);
        m.block(
            vec3(-1.45 + i as f32 * 0.483, 2.2, 0.995),
            vec3(0.05, 0.28, 0.01),
            0.0,
        );
        m.block(
            vec3(-1.45 + i as f32 * 0.483, 2.26, 0.995),
            vec3(0.24, 0.045, 0.01),
            0.0,
        );
    }
    for s in [-1.0, 1.0] {
        m.at(vec3(s * 1.75, 1.95, 1.1), 0.0, |m| {
            m.paint(Glowing, 0xff4a2a);
            m.lathe(
                &[
                    (0.09, -0.25),
                    (0.17, -0.18),
                    (0.2, 0.0),
                    (0.17, 0.18),
                    (0.09, 0.25),
                ],
                14,
            );
            m.paint(Iron, 0x1a1a1c);
            m.lathe(&[(0.0, 0.24), (0.1, 0.24), (0.1, 0.29), (0.0, 0.29)], 10);
            m.lathe(
                &[(0.0, -0.29), (0.1, -0.29), (0.1, -0.24), (0.0, -0.24)],
                10,
            );
            m.bar(Vec3::Y * 0.29, Vec3::Y * 0.7, 0.01, 4);
            m.lamp(Vec3::Z * 0.3, 0xff6a3a, 5.0, 6.0);
        });
    }
    for x in [-1.0, 0.0, 1.0] {
        m.paint(Polymer, c);
        m.at(vec3(x, 0.0, 1.45), 0.0, |m| {
            m.lathe(
                &[
                    (0.0, 0.6),
                    (0.17, 0.6),
                    (0.18, 0.66),
                    (0.16, 0.7),
                    (0.0, 0.7),
                ],
                14,
            );
            m.paint(Steel, 0x9a9ea4);
            m.lathe(
                &[
                    (0.0, 0.0),
                    (0.17, 0.0),
                    (0.16, 0.03),
                    (0.03, 0.05),
                    (0.03, 0.6),
                    (0.0, 0.6),
                ],
                12,
            );
        });
    }
    m.lamp(vec3(0.0, 2.1, 0.2), 0xffc888, 9.0, 8.0);
}

fn container(m: &mut Maker) {
    let c = m.choose(&[0xb84a28, 0x2a5a8a, 0x3a7a4a, 0xc89a2a, 0x7a7e84]);
    let (w, h, d) = (2.44, 2.6, 6.06);
    m.paint(Polymer, c);
    m.block(
        vec3(0.0, h * 0.5, 0.0),
        vec3(w - 0.12, h - 0.12, d - 0.12),
        0.0,
    );
    m.vary(0.06);
    for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0f32)] {
        m.cube(
            vec3(x * (w * 0.5 - 0.07), y * (h - 0.14) + 0.07, 0.0),
            vec3(0.14, 0.14, d),
        );
        m.cube(
            vec3(
                x * (w * 0.5 - 0.07),
                h * 0.5,
                (y * 2.0 - 1.0) * (d * 0.5 - 0.07),
            ),
            vec3(0.14, h, 0.14),
        );
    }
    for z in [-1.0, 1.0] {
        for y in [0.07, h - 0.07] {
            m.cube(vec3(0.0, y, z * (d * 0.5 - 0.07)), vec3(w, 0.14, 0.14));
        }
    }
    for i in 0..28 {
        m.vary(0.05);
        let z = -d * 0.5 + 0.24 + i as f32 * 0.207;
        for s in [-1.0, 1.0] {
            m.block(
                vec3(s * (w * 0.5 - 0.05), h * 0.5, z),
                vec3(0.06, h - 0.28, 0.1),
                0.015,
            );
        }
    }
    m.paint(Steel, 0xa0a4a8);
    for x in [-0.8, -0.3, 0.3, 0.8] {
        m.bar(
            vec3(x, 0.15, d * 0.5 + 0.0),
            vec3(x, h - 0.15, d * 0.5 + 0.0),
            0.022,
            6,
        );
        m.cube(vec3(x + 0.1, 1.05, d * 0.5 + 0.02), vec3(0.28, 0.04, 0.03));
    }
    m.paint(Plain, 0xe8e4d8);
    for i in 0..4 {
        m.block(
            vec3(0.72, 2.2 - i as f32 * 0.12, d * 0.5 - 0.055),
            vec3(0.4 - (i % 2) as f32 * 0.12, 0.06, 0.004),
            0.0,
        );
    }
}

fn barrier(m: &mut Maker) {
    m.paint(Stone, 0xa09e98);
    m.grain(Vec3::X);
    m.turned(Vec3::ZERO, Quat::from_rotation_y(PI * 0.5), |m| {
        m.plate(
            &[
                vec2(-0.3, 0.0),
                vec2(0.3, 0.0),
                vec2(0.3, 0.08),
                vec2(0.14, 0.32),
                vec2(0.09, 0.85),
                vec2(-0.09, 0.85),
                vec2(-0.14, 0.32),
                vec2(-0.3, 0.08),
            ],
            Vec3::ZERO,
            2.0,
        )
    });
    for s in [-1.0, 1.0] {
        for i in 0..7 {
            m.paint(Plain, if i % 2 == 0 { 0xe8a820 } else { 0x202226 });
            let x = -0.86 + i as f32 * 0.285;
            m.turned(
                vec3(x, 0.62, s * 0.118),
                Quat::from_rotation_x(-s * 0.094),
                |m| m.block(Vec3::ZERO, vec3(0.284, 0.22, 0.006), 0.0),
            );
        }
    }
}

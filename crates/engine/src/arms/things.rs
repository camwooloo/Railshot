//! What is thrown, planted or held without a trigger.

use super::forge::At;
use super::{Bench, Part, corners};
use crate::scene::Material::{Ceramic, Glowing, Polymer, Steel};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// A blade along x, ground on both sides: thick along its back, with an edge as thin as paper. `split` is how far down the bright part begins.
struct Blade<'a> {
    from: f32,
    long: f32,
    thick: f32,
    split: f32,
    dark: u32,
    bright: u32,
    back: &'a [(f32, f32)],
    edge: &'a [(f32, f32)],
}
impl Blade<'_> {
    fn make(&self, b: &mut Bench) {
        let n = 40;
        let (h, k) = (self.thick * 0.5, self.split);
        let row = |t: f32, parts: &[(f32, f32)]| -> Vec<Vec3> {
            let (back, edge) = (
                crate::kit::brush::curve(self.back, t),
                crate::kit::brush::curve(self.edge, t),
            );
            let thin = 1.0 - 0.75 * t.powi(3);
            parts
                .iter()
                .map(|(k, z)| {
                    vec3(
                        self.from + self.long * t,
                        back + (edge - back) * k,
                        z * thin,
                    )
                })
                .collect()
        };
        b.on(|m| {
            m.paint(Polymer, self.dark);
            let flat: Vec<Vec<Vec3>> = (0..=n)
                .map(|i| {
                    row(
                        i as f32 / n as f32,
                        &[
                            (0.0, -h * 0.65),
                            (0.0, h * 0.65),
                            (0.06, h),
                            (k, h),
                            (k, -h),
                            (0.06, -h),
                        ],
                    )
                })
                .collect();
            m.skin(&flat, 30.0, true);
            m.paint(Steel, self.bright);
            let bright: Vec<Vec<Vec3>> = (0..=n)
                .map(|i| {
                    row(
                        i as f32 / n as f32,
                        &[
                            (k, h),
                            (0.9, h * 0.35),
                            (1.0, 0.0),
                            (0.9, -h * 0.35),
                            (k, -h),
                        ],
                    )
                })
                .collect();
            m.skin(&bright, 20.0, true);
        });
    }
}
/// The hand around the handle of a blade.
fn fist(b: &mut Bench, half: f32) {
    b.hand(
        vec3(0.0, 0.0, 0.0),
        Quat::from_rotation_z(-FRAC_PI_2 * 0.92),
        half,
        2.3,
        false,
        vec3(-1.0, -0.5, 0.3),
    );
}

pub fn knife(b: &mut Bench) {
    let f = b.f;
    Blade {
        from: 5.2,
        long: 16.6,
        thick: 0.4,
        split: 0.52,
        dark: 0x3b4048,
        bright: 0xd4dce4,
        back: &[
            (0.0, 1.75),
            (0.28, 1.75),
            (0.33, 1.35),
            (0.62, 2.0),
            (1.0, 3.55),
        ],
        edge: &[
            (0.0, -1.2),
            (0.1, -1.35),
            (0.35, -1.6),
            (0.62, -0.7),
            (0.85, 1.35),
            (1.0, 3.5),
        ],
    }
    .make(b);
    b.on(|m| {
        // Teeth on the back, near the hand.
        m.paint(Steel, 0x9aa2ab);
        for i in 0..7 {
            m.turned(
                vec3(5.9 + i as f32 * 0.55, 1.72, 0.0),
                Quat::from_rotation_z(0.5),
                |m| m.block(Vec3::ZERO, vec3(0.34, 0.26, 0.3), 0.04),
            );
        }
    });
    b.plates(
        Polymer,
        f.main,
        0.2,
        0.1,
        0.03,
        &[
            (6.2, 0.35, 0.2),
            (12.4, 0.2, 0.3),
            (16.2, 1.1, 0.3),
            (15.0, 1.5, 0.3),
            (11.0, 0.9, 0.3),
            (6.2, 1.1, 0.2),
        ],
        &[
            &[
                (7.2, 0.6, 0.12),
                (8.6, 0.55, 0.12),
                (8.6, 0.8, 0.12),
                (7.2, 0.85, 0.12),
            ],
            &[
                (9.2, 0.52, 0.12),
                (10.6, 0.48, 0.12),
                (10.6, 0.72, 0.12),
                (9.2, 0.77, 0.12),
            ],
        ],
    );
    b.shine(0.26, 0.04, 0.1, (11.4, 0.55), (14.2, 1.05));
    // The guard, the handle that swells in the palm with two rough scales, and the ring.
    b.plate(
        Steel,
        f.metal,
        0.0,
        2.0,
        0.24,
        &[
            (4.5, -2.7, 0.5),
            (5.6, -2.2, 0.4),
            (5.5, 1.9, 0.4),
            (6.1, 2.6, 0.3),
            (5.3, 3.0, 0.3),
            (4.6, 2.1, 0.4),
        ],
        &[],
    );
    b.body(
        Polymer,
        f.dark,
        &[
            At(-5.6, -1.0, 1.1, 0.7, 0.5, 0.5),
            At(-5.0, -1.2, 1.3, 0.95, 0.6, 0.6),
            At(-2.8, -1.25, 1.45, 1.0, 0.7, 0.7),
            At(0.0, -1.55, 1.7, 1.15, 0.8, 0.8),
            At(2.6, -1.3, 1.55, 1.0, 0.7, 0.7),
            At(4.0, -1.35, 1.55, 1.0, 0.7, 0.7),
            At(4.7, -1.2, 1.4, 0.9, 0.6, 0.6),
        ],
    );
    let holes = super::parts::slots(-3.6, 1.15, 6, 0.55, -0.55, 0.8, 0.4);
    b.plates(
        Polymer,
        f.second,
        1.06,
        0.5,
        0.16,
        &[
            (-4.7, -0.8, 0.5),
            (-2.9, -1.3, 0.7),
            (-1.4, -0.95, 0.7),
            (0.1, -1.5, 0.8),
            (1.6, -1.0, 0.7),
            (3.0, -1.4, 0.7),
            (4.3, -1.0, 0.4),
            (4.3, 1.1, 0.4),
            (0.0, 1.4, 3.0),
            (-4.7, 1.0, 0.5),
        ],
        &super::parts::all(&holes),
    );
    b.on(|m| {
        m.paint(Steel, f.metal);
        let ring: Vec<(Vec3, f32)> = (0..=32)
            .map(|i| {
                let a = i as f32 / 32.0 * TAU;
                (
                    vec3(-7.4 + a.cos() * 1.9, a.sin() * 1.9 - 0.1, 0.0),
                    0.42 + 0.1 * (a.cos()).max(0.0),
                )
            })
            .collect();
        m.tube(&ring, 14);
    });
    b.bolt(3.75, 0.1, 1.3, 0.36);
    b.bolt(-4.2, 0.1, 1.3, 0.3);
    b.pin(f.accent, 5.05, 0.0, 0.34, 2.16);
    b.point("grip", 0.0, 0.0, 0.0);
    b.point("tip", 21.8, 3.5, 0.0);
    b.point("ring", -7.4, -0.1, 0.0);
    fist(b, 1.0);
}

/// Bent like the claw of a large cat, with its edge on the inside and a wide ring for a finger.
pub fn claw_knife(b: &mut Bench) {
    let f = b.f;
    let n = 44;
    // Along a bow that turns down: the place on its middle, and the way across it.
    let bow = |t: f32| {
        let a = 1.75 * t.powf(1.1);
        (
            vec3(4.6 + 8.6 * a.sin(), 0.35 - 8.6 * (1.0 - a.cos()), 0.0),
            vec3(a.sin(), a.cos(), 0.0),
        )
    };
    let wide = |t: f32| (1.0 - t.powf(1.7)).max(0.0);
    let row = |t: f32, parts: &[(f32, f32)]| -> Vec<Vec3> {
        let (mid, out) = bow(t);
        let w = wide(t);
        parts
            .iter()
            .map(|(k, z)| {
                mid + out * (1.75 - 3.1 * k - (1.0 - w) * (1.75 - 3.1 * k))
                    + Vec3::Z * z * (1.0 - 0.8 * t.powi(3))
            })
            .collect()
    };
    b.on(|m| {
        m.paint(Polymer, 0x343943);
        let flat: Vec<Vec<Vec3>> = (0..=n)
            .map(|i| {
                row(
                    i as f32 / n as f32,
                    &[
                        (0.0, -0.14),
                        (0.0, 0.14),
                        (0.07, 0.22),
                        (0.55, 0.22),
                        (0.55, -0.22),
                        (0.07, -0.22),
                    ],
                )
            })
            .collect();
        m.skin(&flat, 30.0, true);
        m.paint(Steel, 0xd4dce4);
        let bright: Vec<Vec<Vec3>> = (0..=n)
            .map(|i| {
                row(
                    i as f32 / n as f32,
                    &[
                        (0.55, 0.22),
                        (0.9, 0.08),
                        (1.0, 0.0),
                        (0.9, -0.08),
                        (0.55, -0.22),
                    ],
                )
            })
            .collect();
        m.skin(&bright, 20.0, true);
        // A groove in the second colour that follows the bow, and notches for the thumb.
        m.paint(Polymer, f.main);
        for s in [-1.0, 1.0] {
            let line: Vec<(Vec3, f32)> = (3..30)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    (row(t, &[(0.3, s * 0.21)])[0], 0.14 * (1.0 - t * 0.9))
                })
                .collect();
            m.tube(&line, 8);
        }
        m.paint(Steel, 0x9aa2ab);
        for i in 0..5 {
            let (mid, out) = bow(0.05 + i as f32 * 0.04);
            m.turned(
                mid + out * 1.72,
                Quat::from_rotation_z(0.4 - i as f32 * 0.07),
                |m| m.block(Vec3::ZERO, vec3(0.3, 0.24, 0.32), 0.04),
            );
        }
    });
    b.body(
        Steel,
        f.metal,
        &[
            At(4.2, -1.7, 1.9, 0.75, 0.3, 0.3),
            At(4.8, -1.9, 2.15, 0.85, 0.35, 0.35),
            At(5.5, -1.5, 1.9, 0.6, 0.3, 0.3),
        ],
    );
    // The handle has a hollow for each finger.
    let low = |x: f32| -1.55 + 0.34 * ((x + 4.6) * TAU / 2.3).cos();
    let rows: Vec<At> = (0..=24)
        .map(|i| {
            let x = -4.9 + 9.3 * i as f32 / 24.0;
            let t = (x / 5.0).abs();
            At(
                x,
                low(x) + 0.08 * x * 0.3,
                1.3 - 0.1 * t * t - 0.03 * (x - 1.0).powi(2),
                1.02 - 0.2 * t * t,
                0.7,
                0.7,
            )
        })
        .collect();
    b.body(Polymer, f.dark, &rows);
    b.plates(
        Polymer,
        f.second,
        0.98,
        0.34,
        0.12,
        &[
            (-3.9, -0.5, 0.4),
            (-1.0, -0.75, 0.8),
            (3.9, -0.6, 0.4),
            (3.8, 0.85, 0.4),
            (0.4, 1.0, 1.0),
            (-3.9, 0.35, 0.4),
        ],
        &super::parts::all(&super::parts::slots(-2.8, 1.3, 5, 0.5, -0.3, 0.55, 0.3)),
    );
    b.on(|m| {
        m.paint(Steel, f.metal);
        let ring: Vec<(Vec3, f32)> = (0..=36)
            .map(|i| {
                let a = i as f32 / 36.0 * TAU;
                (
                    vec3(-7.1 + a.cos() * 2.15, a.sin() * 2.15 + 0.05, 0.0),
                    0.5 + 0.14 * (a * 3.0).cos().max(0.0),
                )
            })
            .collect();
        m.tube(&ring, 14);
    });
    b.bolt(3.4, 0.1, 1.15, 0.32);
    b.bolt(-3.3, -0.05, 1.05, 0.28);
    b.pin(f.accent, 4.85, 0.1, 0.32, 1.86);
    b.point("grip", 0.0, 0.0, 0.0);
    b.point("tip", 13.0, -9.5, 0.0);
    b.point("ring", -7.1, 0.05, 0.0);
    fist(b, 1.0);
}

/// Its handle is in two halves that turn around the foot of the blade. The loose one is a part of its own, which swings round.
pub fn fold_knife(b: &mut Bench) {
    let f = b.f;
    Blade {
        from: 5.0,
        long: 15.2,
        thick: 0.38,
        split: 0.46,
        dark: 0x3b4048,
        bright: 0xd8e0e8,
        back: &[
            (0.0, 1.15),
            (0.06, 1.25),
            (0.55, 1.35),
            (0.75, 1.05),
            (1.0, -0.15),
        ],
        edge: &[
            (0.0, -1.15),
            (0.06, -1.3),
            (0.5, -1.45),
            (0.8, -1.0),
            (1.0, -0.2),
        ],
    }
    .make(b);
    b.plates(
        Polymer,
        f.main,
        0.19,
        0.08,
        0.03,
        &[
            (6.9, 0.1, 0.25),
            (16.0, 0.35, 0.3),
            (16.8, 0.6, 0.2),
            (14.6, 0.95, 0.3),
            (6.9, 0.9, 0.25),
        ],
        &[],
    );
    b.shine(0.24, 0.04, 0.1, (9.0, 0.5), (14.4, 0.62));
    b.body(
        Steel,
        f.metal,
        &[
            At(3.9, -1.2, 1.2, 0.26, 0.2, 0.2),
            At(5.2, -1.3, 1.3, 0.3, 0.2, 0.2),
            At(5.9, -1.1, 1.1, 0.26, 0.2, 0.2),
        ],
    );
    let half = |b: &mut Bench, s: f32, color: u32| {
        let (low, high) = if s > 0.0 {
            (0.14, 1.72)
        } else {
            (-1.72, -0.14)
        };
        let (near, far) = if s > 0.0 { (high, low) } else { (low, high) };
        let holes: Vec<Vec<(f32, f32, f32)>> = (0..5)
            .map(|i| {
                let (x, y, r) = (-4.5 + i as f32 * 1.75, s * 0.95, 0.47 - 0.03 * i as f32);
                vec![
                    (x - r, y - r, r * 0.98),
                    (x + r, y - r, r * 0.98),
                    (x + r, y + r, r * 0.98),
                    (x - r, y + r, r * 0.98),
                ]
            })
            .collect();
        let holes: Vec<&[(f32, f32, f32)]> = holes.iter().map(|h| &h[..]).collect();
        let mut outline = vec![
            (-6.3, far, 0.2),
            (4.0, far, 0.3),
            (5.4, s * 0.4, 0.3),
            (5.4, near, 0.5),
            (4.2, near + s * 0.12, 0.5),
            (0.0, near - s * 0.1, 3.0),
            (-5.0, near + s * 0.1, 1.0),
            (-6.5, near - s * 0.1, 0.5),
        ];
        if s < 0.0 {
            outline.reverse();
        }
        b.plates(Steel, color, 0.62, 0.5, 0.14, &outline, &holes);
        b.plate(
            Polymer,
            0x15171b,
            0.0,
            0.8,
            0.05,
            &[
                (
                    -6.0,
                    s.min(0.0) * 0.55 + 0.02 * s + if s > 0.0 { 1.15 } else { -1.1 },
                    0.1,
                ),
                (3.2, if s > 0.0 { 1.17 } else { -1.65 }, 0.1),
                (3.2, if s > 0.0 { 1.62 } else { -1.17 }, 0.1),
                (-6.0, if s > 0.0 { 1.62 } else { -1.17 }, 0.1),
            ],
            &[],
        );
        b.pin(f.accent, 4.75, s * 0.85, 0.42, 1.94);
        b.pin(f.metal, -5.75, s * 0.9, 0.28, 1.86);
    };
    half(b, -1.0, f.second);
    b.part(Part::Action, |b| {
        half(b, 1.0, f.main);
        b.on(|m| {
            // The catch that holds both halves together.
            m.paint(Steel, f.metal);
            m.block(vec3(-6.9, 0.35, 0.0), vec3(0.5, 2.3, 0.5), 0.16);
            m.block(vec3(-6.65, -0.75, 0.0), vec3(0.95, 0.4, 0.5), 0.14);
        });
    });
    b.point("grip", 0.0, 0.0, 0.0);
    b.point("tip", 20.2, -0.1, 0.0);
    b.point("ring", 4.75, -0.85, 0.0);
    b.point("hinge", 4.75, 0.85, 0.0);
    fist(b, 0.95);
}

/// A long straight blade that rises a little, a round guard and a handle wrapped in bands.
pub fn short_sword(b: &mut Bench) {
    let f = b.f;
    Blade {
        from: 6.4,
        long: 38.0,
        thick: 0.62,
        split: 0.62,
        dark: 0x8b949e,
        bright: 0xe4eaf0,
        back: &[
            (0.0, 1.35),
            (0.5, 1.75),
            (0.9, 2.95),
            (0.94, 3.0),
            (1.0, 3.35),
        ],
        edge: &[
            (0.0, -1.45),
            (0.5, -0.95),
            (0.88, 0.45),
            (0.95, 1.5),
            (1.0, 3.25),
        ],
    }
    .make(b);
    // A dark groove along the blade, with a line of light in it.
    b.plates(
        Polymer,
        0x2a2e36,
        0.3,
        0.06,
        0.02,
        &[
            (8.2, 0.55, 0.2),
            (22.0, 0.85, 4.0),
            (36.0, 1.75, 0.3),
            (36.6, 2.05, 0.1),
            (22.0, 1.3, 4.0),
            (8.2, 1.0, 0.2),
        ],
        &[],
    );
    b.shine(0.34, 0.03, 0.07, (10.0, 0.82), (20.0, 1.02));
    b.body(
        Steel,
        f.accent,
        &[
            At(5.6, -1.6, 1.5, 0.5, 0.25, 0.25),
            At(7.9, -1.5, 1.45, 0.46, 0.25, 0.25),
            At(8.2, -1.35, 1.3, 0.4, 0.2, 0.2),
        ],
    );
    b.on(|m| {
        // The guard: a disc with eight openings in its rim, and a collar on each side.
        m.turned(
            vec3(5.0, 0.0, 0.0),
            Quat::from_rotation_z(-FRAC_PI_2),
            |m| {
                m.paint(Steel, f.metal);
                m.lathe(
                    &[
                        (0.0, -0.22),
                        (3.1, -0.22),
                        (3.5, -0.12),
                        (3.6, 0.0),
                        (3.5, 0.12),
                        (3.1, 0.22),
                        (0.0, 0.22),
                    ],
                    48,
                );
                m.paint(Steel, f.accent);
                m.lathe(
                    &[
                        (0.0, -0.5),
                        (1.5, -0.5),
                        (1.75, -0.35),
                        (1.8, -0.2),
                        (1.8, 0.2),
                        (1.75, 0.35),
                        (1.5, 0.5),
                        (0.0, 0.5),
                    ],
                    40,
                );
                for i in 0..8 {
                    let a = i as f32 * TAU / 8.0;
                    m.paint(Polymer, 0x101216);
                    m.turned(
                        vec3(a.cos() * 2.55, 0.0, a.sin() * 2.55),
                        Quat::from_rotation_y(-a),
                        |m| m.block(Vec3::ZERO, vec3(0.62, 0.5, 1.0), 0.18),
                    );
                }
            },
        );
    });
    let long = 9.4;
    b.body(
        Polymer,
        f.second,
        &(0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                let w = 1.0 - 0.13 * (t * std::f32::consts::PI).sin();
                At(
                    4.6 - (long + 1.0) * t,
                    -1.35 * w,
                    1.35 * w,
                    0.98 * w,
                    0.9,
                    0.9,
                )
            })
            .collect::<Vec<_>>(),
    );
    b.on(|m| {
        // Bands cross over each other on both sides and leave diamonds free between them.
        m.paint(Polymer, f.dark);
        for way in [-1.0f32, 1.0] {
            let turns = 4.5;
            let band: Vec<(Vec3, f32)> = (0..=150)
                .map(|i| {
                    let t = i as f32 / 150.0;
                    let a = t * turns * TAU * way + FRAC_PI_2;
                    let w = 1.0 - 0.13 * (t * std::f32::consts::PI).sin();
                    let lift = 1.03 + 0.05 * (a * 2.0 * way).sin() * way;
                    (
                        vec3(
                            4.2 - long * t,
                            a.sin() * 1.36 * w * lift,
                            a.cos() * 1.0 * w * lift,
                        ),
                        0.27,
                    )
                })
                .collect();
            m.tube(&band, 8);
        }
        m.paint(Steel, f.accent);
        for (x, s) in [(1.2, 1.0), (-2.2, -1.0)] {
            m.turned(vec3(x, 0.0, s * 1.02), Quat::from_rotation_y(0.0), |m| {
                m.block(Vec3::ZERO, vec3(1.5, 0.55, 0.34), 0.16)
            });
        }
    });
    b.body(
        Steel,
        f.metal,
        &[
            At(-6.9, -0.9, 0.9, 0.6, 0.5, 0.5),
            At(-6.6, -1.35, 1.35, 0.98, 0.7, 0.7),
            At(-5.4, -1.5, 1.5, 1.14, 0.8, 0.8),
            At(-5.1, -1.38, 1.38, 1.0, 0.7, 0.7),
        ],
    );
    b.pin(f.accent, -6.0, 0.0, 0.3, 2.4);
    b.point("grip", 0.0, 0.0, 0.0);
    b.point("tip", 44.4, 3.3, 0.0);
    b.point("ring", 5.0, 0.0, 0.0);
    fist(b, 1.0);
}

/// A light axe: the head is one piece of steel with openings, a broad edge below and a point above.
pub fn hatchet(b: &mut Bench) {
    let f = b.f;
    // The head hangs down from the front of the handle and widens to its edge.
    let side = |t: f32| {
        (
            15.2 - 1.2 * t - 3.4 * t.powf(2.2),
            20.0 + 0.3 * t + 2.3 * t.powi(3),
        )
    };
    let row = |t: f32, half: f32| -> Vec<Vec3> {
        let (x0, x1) = side(t);
        // The edge itself is round.
        let low = |x: f32| {
            -0.9 - 8.6 * t + 1.5 * t.powi(4) * ((x - (x0 + x1) * 0.5) / ((x1 - x0) * 0.5)).powi(2)
        };
        let (mut front, mut back) = (vec![], vec![]);
        for i in 0..=12 {
            let x = x0 + (x1 - x0) * i as f32 / 12.0;
            front.push(vec3(x, low(x), half));
            back.push(vec3(x, low(x), -half));
        }
        back.reverse();
        front.extend(back);
        front
    };
    b.on(|m| {
        m.paint(Polymer, 0x3b4048);
        let thick: Vec<Vec<Vec3>> = (0..=14)
            .map(|i| {
                let t = i as f32 / 14.0 * 0.72;
                row(t, 0.95 - 0.72 * t.sqrt())
            })
            .collect();
        m.skin(&thick, 30.0, true);
        m.paint(Steel, 0xd8e0e8);
        let bright: Vec<Vec<Vec3>> = (0..=6)
            .map(|i| {
                let t = 0.72 + 0.28 * i as f32 / 6.0;
                row(t, 0.34 * (1.0 - t) / 0.28 + 0.01)
            })
            .collect();
        m.skin(&bright, 20.0, true);
    });
    // The point on the other side, and the eye that the handle goes through.
    b.plate(
        Steel,
        0x9aa2ab,
        0.0,
        0.66,
        0.2,
        &[
            (15.6, 1.0, 0.2),
            (16.4, 3.0, 1.0),
            (15.0, 6.6, 0.15),
            (18.6, 3.4, 1.2),
            (19.6, 1.0, 0.2),
        ],
        &[],
    );
    b.body(
        Steel,
        f.metal,
        &[
            At(14.4, -1.4, 1.5, 1.0, 0.5, 0.5),
            At(14.9, -1.7, 1.8, 1.25, 0.6, 0.6),
            At(20.1, -1.6, 1.7, 1.2, 0.6, 0.6),
            At(20.6, -1.2, 1.3, 0.9, 0.5, 0.5),
        ],
    );
    b.plates(
        Polymer,
        f.main,
        0.42,
        0.16,
        0.06,
        &[
            (15.6, -2.2, 0.3),
            (19.6, -2.2, 0.3),
            (19.9, -5.0, 0.5),
            (14.2, -5.4, 0.5),
        ],
        &[
            &[
                (16.2, -2.8, 0.25),
                (17.3, -2.8, 0.25),
                (17.0, -4.5, 0.3),
                (15.5, -4.6, 0.3),
            ],
            &[
                (18.0, -2.8, 0.25),
                (19.0, -2.8, 0.25),
                (19.2, -4.4, 0.3),
                (17.7, -4.5, 0.3),
            ],
        ],
    );
    b.bolt(16.3, 0.05, 1.24, 0.36);
    b.bolt(18.9, 0.05, 1.24, 0.36);
    b.shine(1.28, 0.05, 0.12, (17.1, 0.05), (18.1, 0.05));
    // The handle bends, is thin in the middle and wide at its foot.
    let wave = |x: f32| -0.35 + 0.75 * ((x + 8.0) / 23.0 * std::f32::consts::PI).sin();
    b.body(
        Polymer,
        f.second,
        &(0..=20)
            .map(|i| {
                let x = 5.0 + 9.8 * i as f32 / 20.0;
                let y = wave(x);
                At(x, y - 1.0, y + 1.0, 0.68, 0.6, 0.6)
            })
            .collect::<Vec<_>>(),
    );
    b.body(
        Polymer,
        f.dark,
        &(0..=24)
            .map(|i| {
                let t = i as f32 / 24.0;
                let x = -8.8 + 14.2 * t;
                let y = wave(x);
                let w = 1.0 + 0.5 * (1.0 - t * 4.5).max(0.0).powi(2) + 0.06 * (x * 2.6).sin();
                At(
                    x,
                    y - 1.3 * w - 0.4 * (1.0 - t * 5.0).max(0.0),
                    y + 1.2 * w.min(1.1),
                    0.94,
                    0.8,
                    0.8,
                )
            })
            .collect::<Vec<_>>(),
    );
    b.on(|m| {
        m.paint(Polymer, f.accent);
        for x in [5.3, 13.6] {
            let y = wave(x);
            m.turned(vec3(x, y, 0.0), Quat::from_rotation_z(-FRAC_PI_2), |m| {
                m.lathe(
                    &[
                        (0.0, -0.25),
                        (1.12, -0.25),
                        (1.2, -0.12),
                        (1.2, 0.12),
                        (1.12, 0.25),
                        (0.0, 0.25),
                    ],
                    28,
                )
            });
        }
        m.paint(Steel, f.metal);
        let ring: Vec<(Vec3, f32)> = (0..=20)
            .map(|i| {
                let a = i as f32 / 20.0 * TAU;
                (
                    vec3(
                        -9.3 + a.cos() * 0.75,
                        wave(-8.8) - 0.6 + a.sin() * 0.75,
                        0.0,
                    ),
                    0.2,
                )
            })
            .collect();
        m.tube(&ring, 10);
    });
    b.seam(0.97, &[(-6.5, 0.2), (-2.0, 0.55), (3.0, 0.7)]);
    b.point("grip", 0.0, 0.0, 0.0);
    b.point("tip", 21.0, -5.0, 0.0);
    b.point("ring", 8.0, 0.4, 0.0);
    fist(b, 1.0);
}

pub fn smoke(b: &mut Bench) {
    let f = b.f;
    b.on(|m| {
        // The can with its rolled rims, and a dark band inside which the openings lie.
        m.paint(Polymer, f.main);
        m.lathe(
            &[
                (0.0, -5.8),
                (2.2, -5.8),
                (2.4, -6.1),
                (2.8, -6.1),
                (3.05, -5.9),
                (3.1, -5.5),
                (2.95, -5.2),
                (2.95, 1.0),
                (3.1, 1.3),
                (3.1, 1.7),
                (2.75, 1.9),
            ],
            36,
        );
        m.paint(Polymer, f.dark);
        m.lathe(&[(2.75, 1.9), (2.6, 2.0), (2.6, 4.0), (2.75, 4.1)], 36);
        m.paint(Polymer, f.main);
        m.lathe(
            &[
                (2.75, 4.1),
                (3.1, 4.3),
                (3.1, 4.7),
                (2.9, 5.0),
                (2.2, 5.3),
                (1.5, 5.45),
                (1.4, 5.8),
            ],
            36,
        );
        for i in 0..8 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y(i as f32 * TAU / 8.0),
                |m| {
                    // Bars between the openings, and a round nozzle in each of them.
                    m.paint(Polymer, f.main);
                    m.block(vec3(0.0, 3.0, 2.84), vec3(0.66, 2.3, 0.4), 0.1);
                    m.turned(Vec3::ZERO, Quat::from_rotation_y(TAU / 16.0), |m| {
                        m.turned(
                            vec3(0.0, 3.0, 2.55),
                            Quat::from_rotation_x(FRAC_PI_2),
                            |m| {
                                m.paint(Steel, 0xaab0b8);
                                m.lathe(&[(0.5, 0.0), (0.5, 0.22), (0.3, 0.26), (0.26, 0.1)], 14);
                                m.paint(
                                    if i % 2 == 0 { Glowing } else { Polymer },
                                    if i % 2 == 0 { f.glow } else { 0x0a0b0d },
                                );
                                m.lathe(&[(0.27, 0.1), (0.0, 0.1)], 12);
                            },
                        );
                    });
                },
            );
        }
        // A sleeve with long ribs for the hand, open in front for a label.
        m.paint(Polymer, f.second);
        m.lathe(
            &[
                (2.95, -4.5),
                (3.2, -4.4),
                (3.25, -4.2),
                (3.25, 0.2),
                (3.2, 0.4),
                (2.95, 0.5),
            ],
            36,
        );
        m.paint(Polymer, f.dark);
        for i in 0..18 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y((i as f32 + 2.5) * TAU / 23.0),
                |m| m.block(vec3(0.0, -2.0, 3.26), vec3(0.34, 3.8, 0.3), 0.1),
            );
        }
        m.paint(Polymer, 0xd8dce0);
        for i in 0..5 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y(-0.24 + i as f32 * 0.12),
                |m| {
                    m.block(
                        vec3(0.0, -1.1, 3.25),
                        vec3(0.24, [0.9, 0.5, 0.9, 0.7, 0.9][i], 0.06),
                        0.0,
                    )
                },
            );
        }
        m.paint(Polymer, f.accent);
        for s in [-1.0, 1.0] {
            m.turned(vec3(0.0, -3.0, 3.24), Quat::from_rotation_z(s * 0.7), |m| {
                m.block(vec3(s * -0.28, 0.0, 0.0), vec3(0.95, 0.24, 0.1), 0.0)
            });
        }
        // Rings below, the head with six flats, and the fuse.
        m.paint(Steel, 0x8a919b);
        for y in [-5.0, 0.62] {
            m.lathe(
                &[
                    (2.95, y),
                    (3.12, y + 0.06),
                    (3.12, y + 0.26),
                    (2.95, y + 0.32),
                ],
                36,
            );
        }
        m.lathe_at(
            vec3(0.0, 5.7, 0.0),
            &[(1.4, 0.0), (1.55, 0.1), (1.55, 0.7), (1.4, 0.8)],
            6,
        );
        m.lathe_at(
            vec3(0.0, 6.4, 0.0),
            &[(1.15, 0.0), (1.15, 1.4), (0.95, 1.7), (0.0, 1.7)],
            24,
        );
        for i in 0..4 {
            m.lathe_at(
                vec3(0.0, 6.55 + i as f32 * 0.25, 0.0),
                &[(1.15, 0.0), (1.22, 0.05), (1.22, 0.12), (1.15, 0.17)],
                24,
            );
        }
        m.bar(vec3(0.5, 7.75, -0.95), vec3(0.5, 7.75, 0.95), 0.22, 10);
    });
    // The lever: pressed metal that follows the can down to its middle, with a fold along it.
    b.plate(
        Polymer,
        f.accent,
        0.0,
        1.5,
        0.12,
        &[
            (-0.9, 7.7, 0.2),
            (0.0, 8.35, 0.3),
            (2.4, 8.2, 0.9),
            (4.5, 5.2, 1.4),
            (4.3, -2.4, 0.2),
            (3.9, -2.4, 0.15),
            (4.05, 5.0, 1.2),
            (2.2, 7.7, 0.7),
            (0.2, 7.9, 0.2),
            (-0.5, 7.4, 0.1),
        ],
        &[],
    );
    b.plate(
        Polymer,
        f.accent,
        0.0,
        0.5,
        0.1,
        &[
            (4.1, 4.6, 0.1),
            (4.66, 4.2, 0.2),
            (4.5, -1.6, 0.2),
            (4.1, -1.6, 0.1),
        ],
        &[],
    );
    b.on(|m| {
        m.paint(Steel, 0xc8d0d8);
        let ring: Vec<(Vec3, f32)> = (0..=28)
            .map(|i| {
                let a = i as f32 / 28.0 * TAU;
                (
                    vec3(-2.7 + a.cos() * 1.35, 7.1 + a.sin() * 1.35, 0.1 * a.sin()),
                    0.15,
                )
            })
            .collect();
        m.tube(&ring, 10);
        m.bar(vec3(-1.5, 7.3, 0.0), vec3(1.4, 7.3, 0.0), 0.13, 10);
    });
    b.point("grip", 0.0, 0.0, 0.0);
}

pub fn flash(b: &mut Bench) {
    let f = b.f;
    b.on(|m| {
        m.paint(Glowing, 0xfff4d0);
        m.lump(Vec3::ZERO, Vec3::splat(2.9), 2, 0.0, false);
        // Eight shells around the core, with gaps that let it shine through.
        for i in 0..8 {
            let s = vec3(
                if i & 1 > 0 { 1.0 } else { -1.0 },
                if i & 2 > 0 { 1.0 } else { -1.0 },
                if i & 4 > 0 { 1.0 } else { -1.0 },
            );
            m.paint(
                Polymer,
                if (i & 1) ^ (i >> 1 & 1) ^ (i >> 2 & 1) > 0 {
                    f.main
                } else {
                    f.second
                },
            );
            shell(m, s, 3.5, 0.17);
            // A bolt in the middle of each, in a raised ring.
            m.turned(
                s.normalize() * 3.5,
                Quat::from_rotation_arc(Vec3::Y, s.normalize()),
                |m| {
                    m.paint(Steel, 0x8a919b);
                    m.lathe(
                        &[
                            (0.62, 0.0),
                            (0.62, 0.16),
                            (0.5, 0.22),
                            (0.42, 0.1),
                            (0.3, 0.1),
                            (0.3, 0.2),
                            (0.0, 0.2),
                        ],
                        18,
                    );
                },
            );
            for k in 0..3 {
                let way = [Vec3::X, Vec3::Y, Vec3::Z][k];
                let d = (s + way * s * 1.5).normalize();
                m.turned(d * 3.47, Quat::from_rotation_arc(Vec3::Y, d), |m| {
                    m.paint(Polymer, f.dark);
                    m.lathe(&[(0.2, 0.0), (0.2, 0.06), (0.0, 0.06)], 10);
                });
            }
        }
        m.paint(Polymer, f.dark);
        for rot in [
            Quat::IDENTITY,
            Quat::from_rotation_x(FRAC_PI_2),
            Quat::from_rotation_z(FRAC_PI_2),
        ] {
            for end in [0.0, std::f32::consts::PI] {
                m.turned(Vec3::ZERO, rot * Quat::from_rotation_x(end), |m| {
                    m.paint(Polymer, f.metal);
                    m.lathe(
                        &[
                            (1.15, 3.1),
                            (1.15, 3.7),
                            (1.05, 3.85),
                            (0.85, 3.9),
                            (0.72, 3.8),
                            (0.62, 3.8),
                            (0.56, 3.6),
                        ],
                        28,
                    );
                    m.paint(Polymer, f.dark);
                    for i in 0..8 {
                        m.turned(
                            Vec3::ZERO,
                            Quat::from_rotation_y(i as f32 / 8.0 * TAU),
                            |m| m.block(vec3(1.14, 3.5, 0.0), vec3(0.16, 0.36, 0.3), 0.05),
                        );
                    }
                    m.paint(Glowing, f.glow);
                    m.lathe(&[(0.56, 3.62), (0.0, 3.66)], 12);
                });
            }
        }
    });
    b.point("grip", 0.0, 0.0, 0.0);
}

/// An eighth of a hollow ball, whose rims are `gap` away from the planes between it and the others.
fn shell(m: &mut crate::kit::Maker, s: Vec3, r: f32, gap: f32) {
    let n = 10;
    let at = |i: usize, j: usize, r: f32| {
        let (a, b) = (i as f32 / n as f32, j as f32 / n as f32);
        let d = vec3(a, b * (1.0 - a), (1.0 - a) * (1.0 - b))
            .max(Vec3::splat(gap * 0.45))
            .normalize();
        d * s * r
    };
    let flip = s.x * s.y * s.z < 0.0;
    let mut quad = |mut p: [Vec3; 4], mut k: [Vec3; 4]| {
        if flip {
            p.reverse();
            k.reverse();
        }
        m.quad(p, k);
    };
    for i in 0..n {
        for j in 0..n {
            let p = [
                at(i, j, r),
                at(i + 1, j, r),
                at(i + 1, j + 1, r),
                at(i, j + 1, r),
            ];
            quad(p, p.map(|p| p.normalize()));
        }
        // The rims go down to the core.
        for (a, b) in [
            ((i, 0), (i + 1, 0)),
            ((i + 1, n), (i, n)),
            ((0, i + 1), (0, i)),
        ] {
            let (a, b) = ((a.0, a.1), (b.0, b.1));
            quad(
                [
                    at(a.0, a.1, r * 0.8),
                    at(b.0, b.1, r * 0.8),
                    at(b.0, b.1, r),
                    at(a.0, a.1, r),
                ],
                [Vec3::ZERO; 4],
            );
        }
    }
}

pub fn charge(b: &mut Bench) {
    let f = b.f;
    // Three feet, a body with a core that shines through its windows, and a screen that looks at whoever kneels before it.
    b.on(|m| {
        for i in 0..3 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y(i as f32 * TAU / 3.0 + 0.5),
                |m| {
                    m.paint(Polymer, f.main);
                    m.carved(
                        &corners(&[
                            (8.0, 5.0, 0.5),
                            (17.0, 2.2, 1.5),
                            (23.0, 0.0, 0.2),
                            (26.0, 0.0, 0.6),
                            (26.2, 2.0, 1.2),
                            (18.0, 7.4, 2.5),
                            (13.4, 20.0, 3.0),
                            (9.0, 22.0, 0.8),
                        ]),
                        &[corners(&[
                            (10.6, 9.4, 0.8),
                            (14.2, 7.4, 0.8),
                            (12.2, 15.6, 1.2),
                            (10.6, 16.6, 0.8),
                        ])],
                        Vec3::ZERO,
                        5.4,
                        0.7,
                        3,
                    );
                    m.paint(Steel, 0x8a919b);
                    for (x, y) in [(11.0, 18.9), (17.2, 5.2), (10.2, 7.0)] {
                        for s in [-1.0, 1.0] {
                            m.turned(
                                vec3(x, y, s * 2.66),
                                Quat::from_rotation_x(FRAC_PI_2 * s),
                                |m| {
                                    m.lathe(
                                        &[
                                            (0.62, 0.0),
                                            (0.62, 0.3),
                                            (0.5, 0.42),
                                            (0.32, 0.42),
                                            (0.28, 0.2),
                                            (0.0, 0.2),
                                        ],
                                        12,
                                    )
                                },
                            );
                        }
                    }
                    // A piston with its bright rod, from the foot up to the body.
                    for z in [-1.5, 1.5] {
                        m.paint(Steel, 0xc8d0d8);
                        m.bar(vec3(21.5, 3.6, z), vec3(13.4, 21.0, z), 0.42, 12);
                        m.paint(Polymer, f.dark);
                        m.bar(vec3(17.0, 13.2, z), vec3(13.4, 21.0, z), 0.8, 14);
                    }
                    m.paint(Polymer, f.accent);
                    m.carved(
                        &corners(&[
                            (18.6, 3.2, 0.3),
                            (24.4, 1.2, 0.2),
                            (24.6, 2.0, 0.3),
                            (19.0, 5.6, 0.5),
                        ]),
                        &[],
                        Vec3::ZERO,
                        5.9,
                        0.2,
                        2,
                    );
                    m.paint(Polymer, f.dark);
                    m.block(vec3(24.0, 0.45, 0.0), vec3(6.4, 0.9, 7.4), 0.35);
                    for k in 0..5 {
                        m.block(
                            vec3(21.7 + k as f32 * 1.15, 0.9, 0.0),
                            vec3(0.5, 0.4, 6.6),
                            0.1,
                        );
                    }
                    m.paint(Polymer, f.metal);
                    m.bar(vec3(13.0, 12.0, -3.4), vec3(13.0, 12.0, 3.4), 1.3, 14);
                },
            );
        }
        m.paint(Polymer, f.metal);
        m.lathe(
            &[
                (0.0, 3.4),
                (8.0, 3.4),
                (10.4, 5.4),
                (10.4, 9.0),
                (9.2, 10.4),
                (9.2, 12.0),
            ],
            32,
        );
        m.paint(Polymer, f.dark);
        m.lathe(&[(9.2, 12.0), (6.4, 12.6), (6.4, 39.0), (9.0, 39.6)], 32);
        m.paint(Glowing, f.glow);
        m.lathe(&[(6.5, 15.0), (7.2, 16.0), (7.2, 36.0), (6.5, 37.0)], 24);
        // Six ribs with rings, like a cage around the light.
        for i in 0..6 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y(i as f32 * TAU / 6.0),
                |m| {
                    m.paint(Polymer, f.main);
                    m.carved(
                        &corners(&[
                            (6.8, 11.0, 0.2),
                            (10.2, 11.0, 0.6),
                            (11.0, 25.0, 4.0),
                            (10.2, 41.0, 0.6),
                            (6.8, 41.0, 0.2),
                        ]),
                        &[
                            corners(&[
                                (8.0, 13.0, 0.5),
                                (9.4, 13.0, 0.5),
                                (9.5, 16.6, 0.5),
                                (8.0, 16.6, 0.5),
                            ]),
                            corners(&[
                                (8.0, 34.6, 0.5),
                                (9.5, 34.6, 0.5),
                                (9.4, 38.6, 0.5),
                                (8.0, 38.6, 0.5),
                            ]),
                        ],
                        Vec3::ZERO,
                        2.6,
                        0.45,
                        3,
                    );
                    m.paint(Steel, 0x8a919b);
                    for y in [12.0, 39.8] {
                        m.turned(vec3(10.1, y, 0.0), Quat::from_rotation_z(-FRAC_PI_2), |m| {
                            m.lathe(&[(0.5, 0.0), (0.5, 0.3), (0.36, 0.4), (0.0, 0.4)], 6)
                        });
                    }
                    // Cables that run down between the ribs.
                    m.turned(Vec3::ZERO, Quat::from_rotation_y(TAU / 12.0), |m| {
                        m.paint(Polymer, 0x15181c);
                        let line: Vec<(Vec3, f32)> = (0..=14)
                            .map(|k| {
                                let t = k as f32 / 14.0;
                                (
                                    vec3(
                                        8.9 + (t * 9.0).sin() * 0.25,
                                        10.0 + t * 31.0,
                                        (t * 7.0).sin() * 0.5,
                                    ),
                                    0.34,
                                )
                            })
                            .collect();
                        m.tube(&line, 8);
                    });
                    m.paint(Polymer, f.dark);
                    m.block(vec3(10.85, 25.5, 0.0), vec3(0.7, 9.0, 1.2), 0.15);
                },
            );
        }
        for y in [18.6, 32.6] {
            m.paint(Polymer, f.metal);
            m.lathe(
                &[
                    (7.2, y - 0.9),
                    (9.6, y - 0.9),
                    (9.9, y - 0.6),
                    (9.9, y + 0.6),
                    (9.6, y + 0.9),
                    (7.2, y + 0.9),
                ],
                32,
            );
        }
        m.paint(Polymer, f.main);
        m.lathe(
            &[
                (9.0, 40.0),
                (11.4, 40.4),
                (12.0, 41.2),
                (12.0, 45.4),
                (11.0, 47.0),
                (7.0, 48.4),
                (6.6, 49.4),
            ],
            32,
        );
        m.paint(Polymer, f.accent);
        m.lathe(
            &[(12.0, 42.6), (12.25, 42.8), (12.25, 43.9), (12.0, 44.1)],
            32,
        );
        m.paint(Polymer, f.dark);
        for i in 0..18 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y(i as f32 / 18.0 * TAU),
                |m| {
                    m.turned(vec3(9.4, 47.5, 0.0), Quat::from_rotation_z(-0.34), |m| {
                        m.block(Vec3::ZERO, vec3(3.0, 0.3, 0.7), 0.1)
                    })
                },
            );
        }
        m.paint(Steel, 0x8a919b);
        for i in 0..9 {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y((i as f32 + 0.5) / 9.0 * TAU),
                |m| {
                    m.turned(
                        vec3(11.95, 41.9, 0.0),
                        Quat::from_rotation_z(-FRAC_PI_2),
                        |m| m.lathe(&[(0.34, 0.0), (0.34, 0.2), (0.24, 0.3), (0.0, 0.3)], 8),
                    )
                },
            );
        }
        m.paint(Ceramic, 0x242a33);
        m.lathe(
            &[
                (6.6, 49.2),
                (5.8, 49.4),
                (5.6, 52.6),
                (4.4, 54.4),
                (0.0, 54.8),
            ],
            24,
        );
        m.paint(Polymer, f.metal);
        m.post(vec3(2.4, 54.0, -1.6), 0.4, 0.3, 6.0, 10);
        m.paint(Glowing, f.glow);
        m.lump(vec3(2.4, 60.2, -1.6), Vec3::splat(0.55), 1, 0.0, false);
        // The screen, leaning back.
        m.turned(vec3(12.6, 37.6, 0.0), Quat::from_rotation_z(0.42), |m| {
            m.paint(Polymer, f.dark);
            m.slab(
                &corners(&[
                    (-1.6, -6.4, 0.4),
                    (1.4, -6.4, 0.6),
                    (1.4, 6.4, 0.6),
                    (-1.6, 6.4, 0.4),
                ]),
                Vec3::ZERO,
                13.6,
                0.4,
            );
            m.paint(Ceramic, 0x10222a);
            m.block(vec3(1.5, 1.2, 0.0), vec3(0.3, 7.4, 10.8), 0.0);
            m.paint(Glowing, f.glow);
            for (i, w) in [7.6f32, 4.8, 8.6, 3.0].into_iter().enumerate() {
                m.block(
                    vec3(1.68, 3.7 - i as f32 * 1.6, (w - 8.8) * 0.5),
                    vec3(0.06, 0.55, w),
                    0.0,
                );
            }
            for i in 0..4 {
                m.paint(Polymer, if i == 3 { f.accent } else { f.metal });
                m.block(
                    vec3(1.7, -4.4, -4.2 + i as f32 * 2.8),
                    vec3(0.7, 1.5, 2.0),
                    0.2,
                );
            }
        });
    });
    b.part(Part::Body, |b| b.point("grip", 0.0, 44.0, 0.0));
    b.point("screen", 13.6, 38.0, 0.0);
    b.point("light", 0.0, 26.0, 0.0);
}

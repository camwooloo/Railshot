//! Pieces that several weapons share, each in its own size: closed tops with openings, sights, scopes, fore-ends and stocks.

use super::forge::{At, Corners};
use super::{Bench, Part};
use crate::scene::Material::*;
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const GREY: u32 = 0x666d77;
const BRIGHT: u32 = 0xb9bec6;

/// Openings in a row that lean forward.
pub fn slots(
    x0: f32,
    step: f32,
    count: usize,
    wide: f32,
    y0: f32,
    y1: f32,
    lean: f32,
) -> Vec<Vec<(f32, f32, f32)>> {
    let r = (wide * 0.4).min((y1 - y0) * 0.4);
    (0..count)
        .map(|i| {
            let x = x0 + i as f32 * step;
            vec![
                (x, y0, r),
                (x + wide, y0, r),
                (x + wide + lean, y1, r),
                (x + lean, y1, r),
            ]
        })
        .collect()
}
pub fn all<'a>(holes: &'a [Vec<(f32, f32, f32)>]) -> Vec<Corners<'a>> {
    holes.iter().map(|h| &h[..]).collect()
}

impl Bench {
    /// The opening where cases come out, in a side plate `out` from the middle: a bright bolt with grooves, and a door that hangs open.
    pub fn port(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, out: f32) {
        let metal = self.f.metal;
        let (l, h, y) = (x1 - x0, y1 - y0, (y0 + y1) * 0.5);
        self.part(Part::Action, |b| {
            b.on(|m| {
                m.paint(Steel, BRIGHT);
                m.block(
                    vec3((x0 + x1) * 0.5, y, out - 0.55),
                    vec3(l - 0.1, h - 0.2, 0.3),
                    0.08,
                );
                m.paint(Steel, 0x6b7078);
                for i in 0..4 {
                    m.block(
                        vec3(x0 + l * (0.14 + i as f32 * 0.085), y, out - 0.38),
                        vec3(l * 0.03, h - 0.5, 0.1),
                        0.03,
                    );
                }
            })
        });
        self.on(|m| {
            m.paint(Steel, metal);
            m.turned(
                vec3((x0 + x1) * 0.5, y0 - 0.12, out + 0.08),
                Quat::from_rotation_x(0.35),
                |m| {
                    m.carved(
                        &crate::kit::slab::rounded(&[
                            (-l * 0.48, -h * 0.72, 0.25),
                            (l * 0.48, -h * 0.72, 0.25),
                            (l * 0.48, 0.0, 0.1),
                            (-l * 0.48, 0.0, 0.1),
                        ]),
                        &[],
                        Vec3::ZERO,
                        0.14,
                        0.05,
                        2,
                    );
                    m.bar(
                        vec3(-l * 0.46, 0.05, 0.0),
                        vec3(l * 0.46, 0.05, 0.0),
                        0.11,
                        8,
                    );
                },
            );
        });
        self.point("eject", (x0 + x1) * 0.5, y, out);
    }
    /// The knob that is pulled to load, on one side (1 right, -1 left), at `out` from the middle.
    pub fn pull(&mut self, x: f32, y: f32, out: f32, side: f32) {
        let accent = self.f.accent;
        self.part(Part::Action, |b| {
            b.on(|m| {
                m.paint(Steel, accent);
                m.turned(
                    vec3(x, y, side * out),
                    Quat::from_rotation_x(FRAC_PI_2 * side),
                    |m| {
                        m.lathe(
                            &[
                                (0.34, 0.0),
                                (0.3, 0.6),
                                (0.44, 0.9),
                                (0.46, 1.5),
                                (0.36, 1.66),
                                (0.0, 1.66),
                            ],
                            16,
                        )
                    },
                );
            })
        });
    }
    /// A lever, its pin and a button above the trigger, as on every large weapon of this set.
    pub fn levers(&mut self, out: f32) {
        let (metal, accent, dark) = (self.f.metal, self.f.accent, self.f.dark);
        self.plates(
            Steel,
            metal,
            out,
            0.34,
            0.1,
            &[
                (-1.1, 4.95, 0.3),
                (1.4, 5.1, 0.4),
                (1.5, 5.75, 0.3),
                (-1.2, 5.45, 0.2),
            ],
            &[],
        );
        self.pin(accent, 1.0, 5.45, 0.28, out * 2.0 + 0.44);
        self.plates(
            Steel,
            metal,
            out,
            0.3,
            0.1,
            &[
                (6.6, 4.7, 0.3),
                (7.8, 4.7, 0.3),
                (8.0, 5.9, 0.3),
                (6.7, 5.9, 0.3),
            ],
            &[],
        );
        for i in 0..3 {
            let y = 5.0 + i as f32 * 0.3;
            self.strips(dark, out + 0.18, 0.06, 0.14, (6.9, y), (7.7, y));
        }
    }
    /// The well of a magazine, wider at its mouth, with ribs.
    pub fn well(&mut self, x0: f32, x1: f32, low: f32, high: f32, half: f32) {
        let (second, metal) = (self.f.second, self.f.metal);
        self.body(
            Polymer,
            second,
            &[
                At(x0 - 0.5, low + 0.4, high - 0.4, half - 0.3, 0.3, 0.3),
                At(x0, low, high, half, 0.3, 0.3),
                At(x1, low - 0.3, high, half, 0.3, 0.3),
                At(x1 + 0.6, low + 0.1, high - 0.4, half - 0.3, 0.3, 0.3),
            ],
        );
        let n = ((x1 - x0) / 1.1) as usize;
        for i in 0..n {
            let x = x0 + 0.7 + i as f32 * 1.05;
            self.strips(
                metal,
                half + 0.02,
                0.16,
                0.34,
                (x, low + 0.8),
                (x + 0.3, high - 1.0),
            );
        }
    }
    /// A handguard: a steel tube with rings inside, two sides with openings over it, a closed top and a ribbed belly in the second colour.
    pub fn cage(
        &mut self,
        x0: f32,
        x1: f32,
        y: f32,
        (low, high): (f32, f32),
        half: f32,
        holes: &[Corners],
        ribs: bool,
    ) {
        let (main, second, dark) = (self.f.main, self.f.second, self.f.dark);
        let l = x1 - x0;
        self.round_of(
            Steel,
            GREY,
            y,
            0.0,
            &[(1.3, x0 - 0.3), (1.3, x1 - 0.6), (1.05, x1), (0.9, x1)],
            24,
        );
        let n = (l / 1.4) as usize;
        for i in 0..n {
            let x = x0 + 0.8 + i as f32 * 1.35;
            self.round_of(
                Steel,
                0x2a2e34,
                y,
                0.0,
                &[(1.3, x), (1.45, x + 0.1), (1.45, x + 0.5), (1.3, x + 0.6)],
                18,
            );
        }
        self.plates(
            Polymer,
            main,
            half - 0.24,
            0.5,
            0.2,
            &[
                (x0, low + 0.8, 0.3),
                (x1 - 4.6, low + 0.8, 1.2),
                (x1 - 0.9, low + 2.2, 0.8),
                (x1, high - 0.5, 0.5),
                (x1 - 0.9, high - 0.1, 0.3),
                (x0, high - 0.1, 0.3),
            ],
            holes,
        );
        self.body(
            Polymer,
            main,
            &[
                At(x0, high - 1.0, high + 0.1, half - 0.35, 0.5, 0.1),
                At(x1 - 0.8, high - 1.0, high + 0.1, half - 0.35, 0.5, 0.1),
                At(x1 - 0.1, high - 0.8, high - 0.2, half - 0.65, 0.3, 0.1),
            ],
        );
        self.body(
            Polymer,
            second,
            &[
                At(x0 + 0.2, low + 0.5, low + 1.7, half - 0.65, 0.1, 0.5),
                At(x0 + 0.9, low, low + 1.8, half, 0.1, 0.9),
                At(x1 - 6.4, low, low + 1.8, half, 0.1, 0.9),
                At(x1 - 3.6, low + 0.7, low + 1.9, half - 0.05, 0.1, 0.7),
                At(x1 - 1.6, low + 1.6, low + 2.2, half - 0.35, 0.1, 0.3),
            ],
        );
        if ribs {
            let h = half + 0.03;
            for i in 0..((l * 0.55 / 1.2) as usize) {
                let x = x0 + 2.6 + i as f32 * 1.2;
                let ring = |g: f32| {
                    [
                        (-h + g, low + 1.2, 0.1),
                        (-h + g, low + 0.8, 0.5),
                        (-h + 0.68, low - 0.1 + g, 0.5),
                        (h - 0.68, low - 0.1 + g, 0.5),
                        (h - g, low + 0.8, 0.5),
                        (h - g, low + 1.2, 0.1),
                    ]
                };
                self.frame(Polymer, dark, x, 0.42, 0.06, &ring(0.0), &[&ring(0.2)]);
            }
        }
        self.seam(
            half + 0.02,
            &[(x0 + 0.3, low + 1.85), (x1 - 4.4, low + 1.85)],
        );
        for (x, y) in [
            (x0 + 0.6, high - 0.75),
            (x1 - 2.0, high - 0.85),
            (x1 - 3.0, low + 2.75),
        ] {
            self.bolt(x, y, half + 0.02, 0.32);
        }
    }
    /// A ribbed pad at the end of a stock, between two heights.
    pub fn pad(&mut self, x: f32, low: f32, high: f32, half: f32) {
        let dark = self.f.dark;
        self.body(
            Polymer,
            dark,
            &[
                At(x, low + 0.1, high - 0.1, half - 0.25, 0.7, 0.7),
                At(x - 0.5, low - 0.1, high + 0.1, half, 1.0, 1.0),
                At(x - 1.7, low + 0.1, high - 0.1, half - 0.05, 1.1, 1.1),
                At(x - 2.3, low + 0.7, high - 0.6, half - 0.5, 0.9, 0.9),
            ],
        );
        let n = ((high - low - 2.0) / 0.95) as usize;
        for i in 0..n {
            self.on(|m| {
                m.paint(Polymer, 0x0f1114);
                m.block(
                    vec3(x - 2.2, low + 1.5 + i as f32 * 0.95, 0.0),
                    vec3(0.3, 0.42, half * 1.15),
                    0.1,
                );
            });
        }
    }
    /// A soft piece for the cheek on top of a stock, rounded at both ends.
    pub fn cheek(&mut self, x0: f32, x1: f32, y: f32, h: f32, half: f32) {
        let second = self.f.second;
        self.body(
            Polymer,
            second,
            &[
                At(x0, y + 0.1, y + h * 0.55, half * 0.5, 0.4, 0.2),
                At(x0 + 0.6, y, y + h * 0.88, half * 0.93, 0.9, 0.2),
                At(x0 + (x1 - x0) * 0.7, y, y + h, half, 1.1, 0.2),
                At(x1 - 0.8, y, y + h * 0.95, half, 1.0, 0.2),
                At(x1, y + 0.1, y + h * 0.5, half * 0.6, 0.5, 0.2),
            ],
        );
        self.seam(half + 0.01, &[(x0 + 1.0, y + 0.3), (x1 - 0.8, y + 0.3)]);
    }
    /// A short round post that stands upright.
    pub fn round_post(&mut self, x: f32, low: f32, high: f32, r: f32) {
        self.on(|m| {
            m.paint(Steel, GREY);
            m.lathe_at(
                vec3(x, low, 0.0),
                &[(0.0, 0.0), (r, 0.0), (r, high - low), (0.0, high - low)],
                18,
            );
            for i in 0..3 {
                m.lathe_at(
                    vec3(x, low + 0.3 + i as f32 * 0.4, 0.0),
                    &[(r, 0.0), (r + 0.05, 0.05), (r + 0.05, 0.15), (r, 0.2)],
                    18,
                );
            }
        });
    }
    /// A loop for a strap.
    pub fn strap_loop(&mut self, x: f32, y: f32) {
        let metal = self.f.metal;
        self.on(|m| {
            m.paint(Steel, metal);
            let ring: Vec<(Vec3, f32)> = (0..=20)
                .map(|i| {
                    let a = i as f32 / 20.0 * TAU;
                    (vec3(x + a.cos() * 0.5, y + a.sin() * 0.75 - 0.5, 0.0), 0.16)
                })
                .collect();
            m.tube(&ring, 8);
        });
    }
    /// A tube for a stock with rings, from behind to the front.
    pub fn stock_tube(&mut self, x0: f32, x1: f32, y: f32, r: f32) {
        self.round_of(
            Steel,
            GREY,
            y,
            0.0,
            &[
                (0.0, x0),
                (r, x0),
                (r, x1 - 2.8),
                (r + 0.35, x1 - 2.6),
                (r + 0.35, x1 - 1.4),
                (r + 0.1, x1 - 1.2),
                (r + 0.1, x1),
            ],
            24,
        );
        for i in 0..5 {
            let x = x1 - 2.5 + i as f32 * 0.22;
            self.round_of(
                Steel,
                0x15171b,
                y,
                0.0,
                &[(r + 0.36, x), (r + 0.39, x + 0.04), (r + 0.36, x + 0.08)],
                24,
            );
        }
    }

    /// A notch behind and a blade in front, seen along the line y. Tall ones get a guard around the blade.
    pub fn iron_sights(&mut self, back: f32, front: f32, foot: f32, y: f32) {
        let (metal, glow) = (self.f.metal, self.f.glow);
        let tall = y - foot > 1.2;
        let w = if tall { 1.0 } else { 0.95 };
        self.body(
            Steel,
            metal,
            &[
                At(back - 1.0, foot - 0.2, foot + 0.3, w - 0.1, 0.1, 0.1),
                At(back + 1.3, foot - 0.2, foot + 0.3, w - 0.1, 0.1, 0.1),
            ],
        );
        if tall {
            // A ring to look through.
            let h = (y - foot).min(1.15);
            self.frame(
                Steel,
                metal,
                back,
                0.6,
                0.08,
                &[
                    (-w, foot + 0.1, 0.1),
                    (w, foot + 0.1, 0.1),
                    (w, y + 0.5, 0.5),
                    (0.5, y + h * 0.85, 0.3),
                    (-0.5, y + h * 0.85, 0.3),
                    (-w, y + 0.5, 0.5),
                ],
                &[&[
                    (-0.55, y - 0.55, 0.5),
                    (0.55, y - 0.55, 0.5),
                    (0.55, y + 0.55, 0.5),
                    (-0.55, y + 0.55, 0.5),
                ]],
            );
            self.bolt(back + 0.7, foot + 0.05, w - 0.08, 0.2);
        } else {
            self.frame(
                Steel,
                metal,
                back,
                1.3,
                0.09,
                &[
                    (-w, foot, 0.0),
                    (w, foot, 0.0),
                    (w - 0.06, y + 0.25, 0.15),
                    (0.27, y + 0.25, 0.04),
                    (0.27, y - 0.4, 0.1),
                    (-0.27, y - 0.4, 0.1),
                    (-0.27, y + 0.25, 0.04),
                    (-w + 0.06, y + 0.25, 0.15),
                ],
                &[],
            );
            for s in [-1.0, 1.0] {
                self.on(|m| {
                    m.paint(Glowing, glow);
                    m.turned(
                        vec3(back - 0.64, y - 0.08, s * 0.58),
                        Quat::from_rotation_z(FRAC_PI_2),
                        |m| m.lathe(&[(0.1, 0.0), (0.1, 0.05), (0.0, 0.05)], 10),
                    );
                });
            }
        }
        self.body(
            Steel,
            metal,
            &[
                At(front - 1.3, foot - 0.2, foot + 0.25, 0.75, 0.1, 0.1),
                At(front + 0.9, foot - 0.2, foot + 0.25, 0.75, 0.1, 0.1),
            ],
        );
        self.plate(
            Steel,
            metal,
            0.0,
            0.34,
            0.06,
            &[
                (front - 1.1, foot, 0.0),
                (front + 0.6, foot, 0.0),
                (front + 0.3, y + 0.08, 0.08),
                (front - 0.3, y + 0.08, 0.08),
            ],
            &[],
        );
        if tall {
            let out = |g: f32| {
                vec![
                    (-0.95 + g, foot + g * 0.6, 0.1),
                    (0.95 - g, foot + g * 0.6, 0.1),
                    (1.0 - g, y + 0.45, 0.4),
                    (0.55 - g * 0.5, y + 0.85 - g, 0.2),
                    (-0.55 + g * 0.5, y + 0.85 - g, 0.2),
                    (-1.0 + g, y + 0.45, 0.4),
                ]
            };
            self.frame(Steel, metal, front, 0.7, 0.08, &out(0.0), &[&out(0.32)]);
        }
        self.on(|m| {
            m.paint(Glowing, glow);
            m.turned(
                vec3(front - 0.36, y - 0.07, 0.0),
                Quat::from_rotation_z(FRAC_PI_2),
                |m| m.lathe(&[(0.09, 0.0), (0.09, 0.1), (0.0, 0.1)], 10),
            );
        });
        self.point("sight", front, y, 0.0);
        self.point("eye", back - 16.0, y, 0.0);
    }

    /// A scope from x0 to x1 in two clamps: a bell in front with a lens that lies deep, two turrets with clicks, and a ring to change its zoom.
    pub fn scope(&mut self, x0: f32, x1: f32, foot: f32, y: f32, r: f32) {
        let (main, dark, metal, accent) = (self.f.main, self.f.dark, self.f.metal, self.f.accent);
        let l = x1 - x0;
        let t = r * 0.62;
        let at = |k: f32| x0 + l * k;
        // The eyepiece, hollow behind.
        self.round_of(
            Polymer,
            dark,
            y,
            0.0,
            &[
                (r * 0.66, x0 + 0.9),
                (r * 0.7, x0 + 0.1),
                (r * 0.8, x0),
                (r * 0.9, x0 + 0.15),
                (r * 0.94, x0 + 0.5),
                (r * 0.94, at(0.05)),
                (r * 0.9, at(0.055)),
                (r * 0.9, at(0.15)),
                (r * 0.84, at(0.17)),
                (t, at(0.24)),
                (t, at(0.64)),
                (t * 1.08, at(0.66)),
                (r * 0.96, at(0.78)),
                (r, at(0.8)),
                (r, x1 - 0.5),
                (r * 0.97, x1 - 0.1),
                (r * 0.9, x1),
                (r * 0.84, x1 - 0.15),
                (r * 0.8, x1 - 2.2),
            ],
            36,
        );
        // A rubber ring behind, with soft ribs.
        for i in 0..3 {
            let x = x0 + 0.5 + i as f32 * 0.4;
            self.round_of(
                Polymer,
                0x0f1114,
                y,
                0.0,
                &[
                    (r * 0.93, x),
                    (r * 0.98, x + 0.1),
                    (r * 0.98, x + 0.2),
                    (r * 0.93, x + 0.3),
                ],
                32,
            );
        }
        // The zoom ring with its teeth and a lever.
        self.round_of(
            Steel,
            metal,
            y,
            0.0,
            &[
                (r * 0.86, at(0.165)),
                (r * 0.96, at(0.17)),
                (r * 0.96, at(0.215)),
                (r * 0.8, at(0.22)),
            ],
            32,
        );
        for i in 0..26 {
            let a = i as f32 / 26.0 * TAU;
            self.on(|m| {
                m.paint(Steel, metal);
                m.turned(vec3(0.0, y, 0.0), Quat::from_rotation_x(a), |m| {
                    m.block(
                        vec3(at(0.192), r * 0.97, 0.0),
                        vec3(l * 0.036, 0.14, 0.16),
                        0.04,
                    )
                });
            });
        }
        self.on(|m| {
            m.paint(Steel, accent);
            m.turned(vec3(at(0.192), y, 0.0), Quat::from_rotation_x(-0.9), |m| {
                m.block(vec3(0.0, r * 1.14, 0.0), vec3(0.4, r * 0.4, 0.45), 0.12)
            });
        });
        // Rings on the bell, one in colour.
        for (k, c, g) in [(0.83, metal, 0.08), (0.935, accent, 0.07)] {
            self.round_of(
                Steel,
                c,
                y,
                0.0,
                &[
                    (r, at(k)),
                    (r + g, at(k) + 0.08),
                    (r + g, at(k) + 0.42),
                    (r, at(k) + 0.5),
                ],
                36,
            );
        }
        self.round_of(
            Ceramic,
            0x3a78b8,
            y,
            0.0,
            &[
                (r * 0.82, x1 - 2.0),
                (r * 0.6, x1 - 1.6),
                (r * 0.3, x1 - 1.38),
                (0.0, x1 - 1.3),
            ],
            32,
        );
        self.round_of(
            Ceramic,
            0x1d3448,
            y,
            0.0,
            &[(0.0, x0 + 0.75), (r * 0.4, x0 + 0.8), (r * 0.68, x0 + 0.95)],
            28,
        );
        // The house of the turrets, and the turrets with their clicks: one on top, two at the sides.
        let mid = at(0.44);
        self.round_of(
            Polymer,
            dark,
            y,
            0.0,
            &[
                (t, mid - t * 1.5),
                (t * 1.22, mid - t * 1.2),
                (t * 1.22, mid + t * 1.2),
                (t, mid + t * 1.5),
            ],
            28,
        );
        for (rot, h, c) in [
            (0.0, 1.0, dark),
            (FRAC_PI_2, 0.8, dark),
            (-FRAC_PI_2, 0.62, dark),
        ] {
            self.on(|m| {
                m.turned(vec3(mid, y, 0.0), Quat::from_rotation_x(rot), |m| {
                    let (a, b) = (t * 1.5, t * (1.5 + h));
                    m.paint(Steel, metal);
                    m.lathe(
                        &[
                            (t * 0.9, t * 0.9),
                            (t * 0.9, t * 1.34),
                            (t * 0.84, t * 1.42),
                            (t * 0.7, t * 1.42),
                            (t * 0.7, a),
                        ],
                        24,
                    );
                    m.paint(Polymer, c);
                    m.lathe(
                        &[
                            (t * 0.7, a),
                            (t * 0.82, a),
                            (t * 0.85, a + 0.08),
                            (t * 0.85, b - 0.14),
                            (t * 0.74, b),
                            (t * 0.3, b),
                            (t * 0.26, b - 0.08),
                            (0.0, b - 0.08),
                        ],
                        28,
                    );
                    for i in 0..20 {
                        let a2 = i as f32 / 20.0 * TAU;
                        m.turned(Vec3::ZERO, Quat::from_rotation_y(a2), |m| {
                            m.block(
                                vec3(t * 0.86, a + (b - a) * 0.6, 0.0),
                                vec3(0.1, (b - a) * 0.5, 0.11),
                                0.03,
                            )
                        });
                    }
                    m.paint(Polymer, 0xd8dce0);
                    for i in 0..10 {
                        m.turned(
                            Vec3::ZERO,
                            Quat::from_rotation_y(i as f32 / 10.0 * TAU),
                            |m| {
                                m.block(
                                    vec3(t * 0.9, t * 1.3, 0.0),
                                    vec3(0.04, if i % 5 == 0 { 0.16 } else { 0.09 }, 0.035),
                                    0.0,
                                )
                            },
                        );
                    }
                })
            });
        }
        // Two clamps, each a ring in two halves with its foot and four bolts.
        for x in [at(0.315), at(0.575)] {
            let o = t + 0.38;
            let ring = |r: f32| -> Vec<(f32, f32, f32)> {
                (0..24)
                    .map(|i| {
                        let a = i as f32 / 24.0 * TAU;
                        (a.cos() * r, y + a.sin() * r, 0.0)
                    })
                    .collect()
            };
            self.frame(Steel, main, x, 1.9, 0.1, &ring(o), &[&ring(t * 0.99)]);
            self.frame(
                Steel,
                main,
                x,
                1.9,
                0.12,
                &[
                    (-1.15, foot - 0.45, 0.2),
                    (1.15, foot - 0.45, 0.2),
                    (1.15, foot + 0.35, 0.2),
                    (0.75, foot + 0.8, 0.3),
                    (0.85, y - t * 0.7, 0.0),
                    (-0.85, y - t * 0.7, 0.0),
                    (-0.75, foot + 0.8, 0.3),
                    (-1.15, foot + 0.35, 0.2),
                ],
                &[],
            );
            for s in [-1.0, 1.0] {
                self.on(|m| {
                    m.paint(Steel, main);
                    m.block(vec3(x, y, s * (o + 0.18)), vec3(1.7, 0.66, 0.62), 0.1);
                    m.paint(Steel, metal);
                    for dx in [-0.45, 0.45] {
                        m.lathe_at(
                            vec3(x + dx, y + 0.3, s * (o + 0.2)),
                            &[(0.2, 0.0), (0.2, 0.14), (0.14, 0.2), (0.0, 0.2)],
                            6,
                        );
                    }
                });
            }
            self.on(|m| {
                m.paint(Steel, metal);
                m.turned(
                    vec3(x, foot - 0.05, 1.1),
                    Quat::from_rotation_x(FRAC_PI_2),
                    |m| m.lathe(&[(0.46, 0.0), (0.46, 0.4), (0.38, 0.5), (0.0, 0.5)], 6),
                );
            });
        }
        self.point("sight", x1, y, 0.0);
        self.point("lens", x0, y, 0.0);
        self.point("eye", x0 - 7.0, y, 0.0);
    }
}

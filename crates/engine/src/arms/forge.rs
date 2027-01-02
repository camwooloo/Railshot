//! Finer ways to shape a weapon: bodies that swell and taper, plates with real openings, handles that fit a hand, and sleeves with folds.

use super::{Bench, Part};
use crate::kit::slab::{band, rounded};
use crate::scene::Material::{self, *};
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// One place along a body: where it is, its lower and upper edge, half its width, and how round it is at the top and below.
#[derive(Clone, Copy)]
pub struct At(pub f32, pub f32, pub f32, pub f32, pub f32, pub f32);

const ROUND: usize = 4;

/// A box with round corners as (up, side), starting at the top and going to the right side.
fn section(low: f32, high: f32, half: f32, top: f32, bottom: f32) -> Vec<Vec2> {
    let most = (high - low).min(half * 2.0) * 0.499;
    let mut all = vec![];
    for (q, r) in [(0, top), (1, bottom), (2, bottom), (3, top)] {
        let r = r.clamp(0.02, most);
        let (y, z) = (if q == 0 || q == 3 { high - r } else { low + r }, if q < 2 { half - r } else { r - half });
        for k in 0..=ROUND {
            let a = (q as f32 + k as f32 / ROUND as f32) * FRAC_PI_2;
            all.push(vec2(y + a.cos() * r, z + a.sin() * r));
        }
    }
    all
}

pub type Corners<'a> = &'a [(f32, f32, f32)];

impl Bench {
    /// A body along x that changes its shape on the way.
    pub fn body(&mut self, material: Material, color: u32, stations: &[At]) {
        self.body_at(material, color, 0.0, stations);
    }
    pub fn body_at(&mut self, material: Material, color: u32, z: f32, stations: &[At]) {
        let rows: Vec<Vec<Vec3>> = stations.iter().map(|s| section(s.1, s.2, s.3, s.4, s.5).iter().map(|p| vec3(s.0, p.x, p.y + z)).collect()).collect();
        self.on(|m| {
            m.paint(material, color);
            m.skin(&rows, 34.0, true);
        });
    }
    /// A plate across z with openings and a round edge.
    pub fn plate(&mut self, material: Material, color: u32, z: f32, wide: f32, edge: f32, outline: Corners, holes: &[Corners]) {
        let holes: Vec<Vec<Vec2>> = holes.iter().map(|h| rounded(h)).collect();
        self.on(|m| {
            m.paint(material, color);
            m.carved(&rounded(outline), &holes, Vec3::Z * z, wide, edge, 2);
        });
    }
    /// The same plate on both sides, `out` from the middle.
    pub fn plates(&mut self, material: Material, color: u32, out: f32, wide: f32, edge: f32, outline: Corners, holes: &[Corners]) {
        for s in [-1.0, 1.0] {
            self.plate(material, color, s * out, wide, edge, outline, holes);
        }
    }
    /// A frame that one looks through along x: corners and openings as (side, up, rounding).
    pub fn frame(&mut self, material: Material, color: u32, x: f32, deep: f32, edge: f32, outline: Corners, holes: &[Corners]) {
        let holes: Vec<Vec<Vec2>> = holes.iter().map(|h| rounded(h)).collect();
        self.on(|m| {
            m.paint(material, color);
            m.turned(Vec3::X * x, Quat::from_rotation_y(FRAC_PI_2), |m| m.carved(&rounded(outline), &holes, Vec3::ZERO, deep, edge, 2));
        });
    }
    /// A fine dark seam along a line on both sides.
    pub fn seam(&mut self, out: f32, line: &[(f32, f32)]) {
        let dark = 0x0d0f12;
        let line: Vec<Vec2> = line.iter().map(|p| vec2(p.0, p.1)).collect();
        for s in [-1.0, 1.0] {
            self.on(|m| {
                m.paint(Polymer, dark);
                m.slab(&band(&line, 0.09), Vec3::Z * s * out, 0.03, 0.0);
            });
        }
    }
    /// A bolt with a six-sided hollow in its head, on one side (1 or -1).
    pub fn bolt(&mut self, x: f32, y: f32, out: f32, r: f32) {
        let metal = self.f.metal;
        self.on(|m| {
            for s in [-1.0, 1.0] {
                m.turned(vec3(x, y, s * (out - 0.05)), Quat::from_rotation_x(FRAC_PI_2 * s), |m| {
                    m.paint(Steel, metal);
                    m.lathe(&[(r, 0.0), (r, 0.12), (r * 0.86, 0.2), (r * 0.56, 0.2), (r * 0.5, 0.2)], 18);
                    m.paint(Steel, 0x15171b);
                    m.lathe(&[(r * 0.5, 0.2), (r * 0.5, 0.08), (0.0, 0.08)], 6);
                });
            }
        });
    }
    /// Small marks in rows, as makers put on their things.
    pub fn marks(&mut self, x: f32, y: f32, out: f32, size: f32, color: u32) {
        for s in [-1.0, 1.0] {
            self.on(|m| {
                m.paint(Polymer, color);
                for row in 0..2 {
                    let mut at = 0.0;
                    for i in 0..(9 - row * 4) {
                        let w = size * [0.5, 0.3, 0.62, 0.2, 0.5, 0.42][(i * 5 + row * 2) % 6];
                        if i % 4 != 3 {
                            m.slab(&[vec2(at, 0.0), vec2(at + w, 0.0), vec2(at + w, size * 0.62), vec2(at, size * 0.62)].map(|p| p + vec2(x, y - row as f32 * size * 1.1)), Vec3::Z * s * out, 0.02, 0.0);
                        }
                        at += w + size * 0.2;
                    }
                }
            });
        }
    }
    /// A tube with a bore, its ends open: outer outline (radius, x), and how wide the bore is.
    pub fn barrel(&mut self, color: u32, y: f32, outline: &[(f32, f32)], bore: f32, sides: usize) {
        let end = outline[outline.len() - 1].1;
        let mut line = outline.to_vec();
        line.extend([(bore * 1.25, end), (bore, end - 0.12)]);
        self.round_of(Steel, color, y, 0.0, &line, sides);
        self.round_of(Steel, 0x0a0b0d, y, 0.0, &[(bore, end - 0.12), (bore, end - 2.0), (0.0, end - 2.0)], sides);
    }
    /// The end of a barrel with real slots between rings.
    pub fn muzzle_brake(&mut self, x0: f32, x1: f32, y: f32, r: f32, bore: f32) {
        let (metal, accent) = (0x8a919b, self.f.accent);
        let l = x1 - x0;
        let (a, b) = (x0 + l * 0.36, x1 - l * 0.12);
        self.round_of(Steel, metal, y, 0.0, &[(r * 0.7, x0), (r * 0.94, x0 + 0.1), (r, x0 + 0.3), (r, a - 0.1), (r * 0.94, a), (bore, a)], 28);
        for i in 0..14 {
            // Flats for a wrench, as fine ribs around.
            let t = i as f32 / 14.0 * TAU;
            self.on(|m| {
                m.paint(Steel, metal);
                m.turned(vec3(0.0, y, 0.0), Quat::from_rotation_x(t), |m| m.block(vec3(x0 + 0.9, r, 0.0), vec3(1.0, 0.14, 0.2), 0.05));
            });
        }
        self.round_of(Steel, accent, y, 0.0, &[(r, a - 0.75), (r + 0.05, a - 0.7), (r + 0.05, a - 0.5), (r, a - 0.45)], 28);
        let n = 3;
        for i in 0..n {
            let (c, w) = (a + (b - a) * (i as f32 + 0.62) / n as f32, l * 0.055);
            self.round_of(Steel, metal, y, 0.0, &[(bore, c - w), (r * 0.92, c - w), (r, c - w + 0.08), (r, c + w - 0.08), (r * 0.92, c + w), (bore, c + w)], 28);
        }
        self.round_of(Steel, metal, y, 0.0, &[(bore, b), (r * 0.94, b), (r, b + 0.1), (r, x1 - 0.25), (r * 0.86, x1), (bore * 1.5, x1), (bore, x1 - 0.3)], 28);
        self.round_of(Steel, 0x0a0b0d, y, 0.0, &[(bore * 1.02, a - 0.2), (bore * 1.02, x1 - 0.3)], 18);
        self.round_of(Steel, 0x050506, y, 0.0, &[(bore, x1 - 0.3), (bore * 0.9, x1 - 1.2), (0.0, x1 - 1.2)], 18);
        // Two bridges above and below hold the rings.
        for s in [-1.0, 1.0] {
            self.on(|m| {
                m.paint(Steel, metal);
                m.block(vec3((a + b) * 0.5, y + s * r * 0.8, 0.0), vec3(b - a + 0.2, r * 0.36, r * 0.62), 0.05);
            });
        }
        self.point("muzzle", x1, y, 0.0);
    }

    /// A handle shaped for a hand: hollows for the fingers, a swelling for the palm and a rough skin.
    pub fn handle(&mut self, top: f32, long: f32, lean: f32, wide: f32) {
        let (second, dark, metal) = (self.f.second, self.f.dark, self.f.metal);
        let (rows, cols) = (26, 24);
        let w = wide * 0.5;
        // The front, the back and the width at a height between 0 at the top and 1 at the foot.
        let front = |t: f32| 2.15 - 0.5 * (t * 2.2).min(1.0) + 0.26 * ((t - 0.06) * TAU * 3.3).cos() * (t * 6.0).min(1.0) * (1.0 - t).sqrt() + 0.9 * (t - 0.86).max(0.0) * 7.0 * (t - 0.86).max(0.0);
        let back = |t: f32| -2.7 - 0.9 * (1.0 - t * 6.0).max(0.0) + 0.55 * (-((t - 0.16) / 0.12).powi(2)).exp() - 0.25 * (-((t - 0.55) / 0.25).powi(2)).exp();
        let side = |t: f32| w * (0.92 + 0.14 * (-((t - 0.5) / 0.28).powi(2)).exp() - 0.10 * (-((t - 0.15) / 0.1).powi(2)).exp());
        let at = |t: f32, a: f32, out: f32| {
            let y = top - t * (top + long);
            let (f, b) = (front(t), back(t));
            let (mid, half) = ((f + b) * 0.5, (f - b) * 0.5);
            // Flatter than an ellipse at the sides, and rounder behind than in front.
            let (s, c) = a.sin_cos();
            let p = |v: f32, k: f32| v.signum() * v.abs().powf(k);
            vec3(mid + p(c, 0.72) * (half + out) - lean * t, y, p(s, 0.62) * (side(t) + out))
        };
        let skin: Vec<Vec<Vec3>> = (0..=rows).map(|i| (0..cols).map(|k| at(i as f32 / rows as f32, k as f32 / cols as f32 * TAU, 0.0)).collect()).collect();
        self.on(|m| {
            m.paint(Polymer, second);
            m.skin(&skin, 50.0, true);
            // A rough inlay on both sides, in small raised diamonds on a darker ground.
            for s in [-1.0f32, 1.0] {
                let p = |t: f32, k: f32, out: f32| at(t, FRAC_PI_2 * s + k * s, out);
                m.paint(Polymer, dark);
                let (u, v) = (14, 7);
                let edge = |t: f32| 0.82 * (1.0 - ((t - 0.56) / 0.40).abs().powi(4)).max(0.0);
                for i in 0..u {
                    for j in 0..v {
                        let (t0, t1) = (0.17 + 0.76 * i as f32 / u as f32, 0.17 + 0.76 * (i + 1) as f32 / u as f32);
                        let k = |j: usize, t: f32| (j as f32 / v as f32 * 2.0 - 1.0) * edge(t);
                        let q = [p(t0, k(j, t0), 0.05), p(t0, k(j + 1, t0), 0.05), p(t1, k(j + 1, t1), 0.05), p(t1, k(j, t1), 0.05)];
                        let q = if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
                        m.quad(q, [Vec3::ZERO; 4]);
                        let mid = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                        let tip = mid + n * 0.13;
                        for e in 0..4 {
                            let (a, b) = (mid.lerp((q[e] + q[(e + 1) % 4]) * 0.5, 0.84), mid.lerp((q[(e + 1) % 4] + q[(e + 2) % 4]) * 0.5, 0.84));
                            m.tri([a, b, tip], [Vec3::ZERO; 3]);
                        }
                    }
                }
            }
        });
        // The foot with a strap hole, and a screw.
        let y = -long;
        self.body(Polymer, dark, &[At(back(1.0) - lean - 0.15, y - 0.75, y + 0.1, w * 0.5, 0.2, 0.25), At(back(1.0) - lean + 0.5, y - 0.85, y + 0.15, w + 0.12, 0.2, 0.3), At(front(1.0) - lean - 0.5, y - 0.75, y + 0.15, w + 0.12, 0.2, 0.3), At(front(1.0) - lean + 0.25, y - 0.6, y + 0.1, w * 0.5, 0.2, 0.25)]);
        let x = -lean * 0.12 - 1.1;
        let _ = metal;
        self.bolt(x, top - 1.3, side(0.14) * 0.98, 0.42);
        self.point("grip", 0.0, 0.0, 0.0);
        self.point("trigger", 4.1, 1.0, 0.0);
    }
    /// The guard in one bent piece, and a curved trigger with a groove.
    pub fn trigger(&mut self, top: f32) {
        let (metal, accent) = (self.f.metal, self.f.accent);
        self.plate(Steel, metal, 0.0, 1.25, 0.18, &[(1.2, top, 0.0), (1.5, -0.3, 0.5), (2.6, -1.35, 0.9), (6.2, -1.2, 1.3), (8.3, 0.9, 1.0), (8.6, top, 0.0)], &[&[(1.9, top - 0.45, 0.3), (2.2, 0.1, 0.6), (2.9, -0.85, 0.7), (6.0, -0.72, 1.0), (7.7, 1.0, 0.8), (7.9, top - 0.45, 0.4)]]);
        self.plate(Polymer, accent, 0.0, 0.8, 0.14, &[(4.7, top, 0.1), (3.5, top, 0.1), (3.55, 1.9, 1.2), (4.2, 0.35, 0.5), (4.75, -0.35, 0.2), (5.05, -0.2, 0.15), (4.45, 1.3, 1.6), (4.5, 2.4, 0.6)], &[]);
        for i in 0..4 {
            let y = 0.55 + i as f32 * 0.35;
            self.on(|m| {
                m.paint(Polymer, accent);
                m.block(vec3(4.52 - (y - 0.3) * 0.12, y, 0.0), vec3(0.14, 0.14, 0.55), 0.04);
            });
        }
    }
    /// A rail with teeth cut across, each with slanted shoulders.
    pub fn top_rail(&mut self, x0: f32, x1: f32, y: f32) {
        self.body(Polymer, 0x24282f, &[At(x0, y, y + 0.42, 0.78, 0.05, 0.05), At(x1, y, y + 0.42, 0.78, 0.05, 0.05)]);
        let n = ((x1 - x0) / 1.0) as usize;
        for i in 0..n {
            let x = x0 + (x1 - x0) * (i as f32 + 0.5) / n as f32;
            self.frame(Polymer, 0x24282f, x, 0.56, 0.06, &[(-0.78, y + 0.38, 0.0), (0.78, y + 0.38, 0.0), (1.06, y + 0.62, 0.0), (0.84, y + 0.9, 0.0), (-0.84, y + 0.9, 0.0), (-1.06, y + 0.62, 0.0)], &[]);
        }
    }
    /// A sight with a window in a strong hood, a lens frame, knobs and a clamp. The eye looks through it at the height y.
    pub fn red_dot(&mut self, x: f32, foot: f32, y: f32) {
        let (main, dark, metal, accent) = (self.f.main, self.f.dark, self.f.metal, self.f.accent);
        // The clamp on the rail.
        self.body(Steel, metal, &[At(x - 3.3, foot - 0.5, foot + 0.35, 1.25, 0.15, 0.2), At(x + 3.1, foot - 0.5, foot + 0.35, 1.25, 0.15, 0.2)]);
        for dx in [-2.1, 1.9] {
            self.on(|m| {
                m.paint(Steel, metal);
                m.turned(vec3(x + dx, foot - 0.08, 1.2), Quat::from_rotation_x(FRAC_PI_2), |m| m.lathe(&[(0.5, 0.0), (0.5, 0.45), (0.42, 0.55), (0.0, 0.55)], 6));
            });
        }
        // The body, low behind and high in front, where the dot comes from.
        self.body(Polymer, dark, &[At(x - 3.5, foot + 0.3, foot + 0.95, 1.1, 0.3, 0.1), At(x - 3.0, foot + 0.3, foot + 1.25, 1.45, 0.4, 0.1), At(x - 0.6, foot + 0.3, foot + 1.3, 1.5, 0.4, 0.1), At(x + 2.6, foot + 0.3, foot + 1.0, 1.5, 0.3, 0.1), At(x + 3.2, foot + 0.3, foot + 0.9, 1.3, 0.3, 0.1)]);
        let (low, high) = (foot + 0.75, y * 2.0 - foot - 0.95);
        let hood = |g: f32| vec![(-1.75 + g, low + g * 0.6, 0.25), (1.75 - g, low + g * 0.6, 0.25), (1.85 - g, y + 0.3, 0.8), (1.25 - g * 0.5, high - g, 0.5), (-1.25 + g * 0.5, high - g, 0.5), (-1.85 + g, y + 0.3, 0.8)];
        self.frame(Polymer, main, x + 1.3, 2.2, 0.12, &hood(0.0), &[&hood(0.42)]);
        self.frame(Steel, dark, x + 2.45, 0.35, 0.05, &hood(0.12), &[&hood(0.55)]);
        self.frame(Steel, accent, x + 0.16, 0.14, 0.04, &hood(0.16), &[&hood(0.40)]);
        // Ribs on top of the hood.
        for i in 0..3 {
            self.on(|m| {
                m.paint(Polymer, main);
                m.block(vec3(x + 0.7 + i as f32 * 0.6, high, 0.0), vec3(0.26, 0.16, 1.5), 0.05);
            });
        }
        // Knobs on the right and the battery on the left, both ribbed.
        for (s, dx, r) in [(1.0, -1.6, 0.52), (-1.0, -1.5, 0.66)] {
            self.on(|m| {
                m.turned(vec3(x + dx, foot + 0.8, s * 1.35), Quat::from_rotation_x(FRAC_PI_2 * s), |m| {
                    m.paint(Steel, metal);
                    m.lathe(&[(r, 0.0), (r, 0.5), (r * 0.88, 0.6), (r * 0.3, 0.6), (r * 0.3, 0.52), (0.0, 0.52)], 20);
                    for i in 0..12 {
                        let a = i as f32 / 12.0 * TAU;
                        m.block(vec3(a.cos() * r, 0.28, a.sin() * r), vec3(0.1, 0.34, 0.1), 0.03);
                    }
                });
            });
        }
        self.on(|m| {
            m.paint(Glowing, 0xff3b30);
            m.turned(vec3(x + 2.4, y, 0.0), Quat::from_rotation_z(FRAC_PI_2), |m| m.lathe(&[(0.07, 0.0), (0.07, 0.03), (0.0, 0.03)], 10));
            m.paint(Ceramic, 0x6a2020);
            m.block(vec3(x - 1.9, foot + 1.34, 0.0), vec3(0.5, 0.12, 0.5), 0.05);
        });
        self.point("sight", x + 2.4, y, 0.0);
        self.point("eye", x - 14.0, y, 0.0);
    }
    /// A bent magazine of pressed metal: ribs along it, a seam, windows with cartridges behind them, and a padded foot.
    pub fn curved_magazine(&mut self, line: &[(f32, f32)], deep: f32, wide: f32) {
        let (main, dark, accent, metal) = (self.f.main, self.f.dark, self.f.accent, self.f.metal);
        let path: Vec<Vec2> = (0..=16).map(|i| crate::kit::brush::through(&line.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(), i as f32 / 16.0)).collect();
        let n = path.len();
        let way = |i: usize| (path[(i + 1).min(n - 1)] - path[i.max(1) - 1]).normalize();
        let off = |i: usize, k: f32| path[i] + vec2(-way(i).y, way(i).x) * deep * k;
        self.part(Part::Magazine, |b| {
            // The body as a skin from the mouth down, waisted a little between its ribs.
            let rows: Vec<Vec<Vec3>> = (0..n).map(|i| {
                let (d, side) = (way(i), vec2(-way(i).y, way(i).x));
                let _ = d;
                let grow = if i % 4 == 2 { 0.05 } else { 0.0 };
                section(-deep * 0.5 - grow, deep * 0.5 + grow, wide * 0.5 + grow, 0.45, 0.45).iter().map(|p| { let q = path[i] + side * p.x; vec3(q.x, q.y, p.y) }).collect()
            }).collect();
            b.on(|m| {
                m.paint(Polymer, main);
                m.skin(&rows, 40.0, true);
            });
            for s in [-1.0f32, 1.0] {
                // Two long ribs, and between them windows.
                for k in [-0.27, 0.27] {
                    let rib: Vec<Vec2> = (2..n - 1).map(|i| off(i, k)).collect();
                    b.on(|m| {
                        m.paint(Polymer, main);
                        m.carved(&band(&rib, deep * 0.13), &[], Vec3::Z * s * (wide * 0.5 + 0.02), 0.3, 0.1, 2);
                    });
                }
                for i in [5, 8, 11] {
                    let (c, d) = (off(i, 0.0), way(i));
                    let side = vec2(-d.y, d.x);
                    let q = |a: f32, c2: f32| c + d * a + side * c2;
                    b.on(|m| {
                        m.paint(Polymer, 0x0d0f12);
                        m.slab(&band(&[q(-0.75, 0.0), q(0.75, 0.0)], 0.75), Vec3::Z * s * wide * 0.5, 0.06, 0.0);
                        m.paint(Gold, 0xd8a850);
                        for k in 0..3 {
                            let e = q(-0.5 + k as f32 * 0.5, 0.0);
                            m.slab(&band(&[e - side * 0.3, e + side * 0.3], 0.3), Vec3::Z * s * wide * 0.5, 0.1, 0.04);
                        }
                    });
                }
            }
            let (end, d) = (path[n - 1], way(n - 1));
            let side = vec2(-d.y, d.x);
            let foot: Vec<Vec<Vec3>> = [(-0.35, 0.10), (-0.15, 0.3), (0.55, 0.34), (0.95, 0.22), (1.1, 0.0)].iter().map(|(a, g)| {
                let c = end + d * *a;
                section(-deep * 0.5 - g, deep * 0.5 + g, wide * 0.5 + g, 0.5, 0.5).iter().map(|p| { let q = c + side * p.x; vec3(q.x, q.y, p.y) }).collect()
            }).collect();
            b.on(|m| {
                m.paint(Polymer, dark);
                m.skin(&foot, 40.0, true);
                m.paint(Polymer, accent);
                let c = end + d * 0.35;
                for s in [-1.0, 1.0] {
                    m.slab(&band(&[c - side * deep * 0.25, c + side * deep * 0.25], 0.22), Vec3::Z * s * (wide * 0.5 + 0.33), 0.06, 0.0);
                }
            });
            let _ = metal;
        });
        let (a, z) = (line[0], line[line.len() - 1]);
        self.point("magazine", a.0, a.1, 0.0);
        let d = (vec2(line[1].0, line[1].1) - vec2(a.0, a.1)).normalize() * (vec2(z.0, z.1).distance(vec2(a.0, a.1)) + 4.0);
        self.way("magazine_way", d.x, d.y, 0.0);
    }

    /// A sleeve with folds from the wrist to the elbow, over a glove with a strap. In the space of the hand.
    pub(super) fn sleeve(m: &mut crate::kit::Maker, wrist: Vec3, to: Vec3, above: Vec3, colors: [u32; 4]) {
        let [glove, second, accent, cloth] = colors;
        let side = to.any_orthonormal_vector();
        let up = to.cross(side);
        let ring = |t: f32, r: f32, flat: f32, rough: &dyn Fn(f32) -> f32| -> Vec<Vec3> {
            (0..28).map(|k| {
                let a = k as f32 / 28.0 * TAU;
                let r = r + rough(a);
                wrist + to * t + side * a.cos() * r + up * a.sin() * r * flat
            }).collect()
        };
        // The cuff of the glove, in three padded rolls.
        m.paint(Plaster, glove);
        let cuff: Vec<Vec<Vec3>> = (0..=18).map(|i| {
            let t = i as f32 / 18.0;
            ring(-2.4 + t * 8.6, 2.35 + 0.75 * t + 0.16 * (t * PI * 3.0).sin().abs(), 0.94, &|_| 0.0)
        }).collect();
        m.skin(&cuff, 60.0, true);
        // The strap, with its buckle.
        m.paint(Polymer, second);
        let strap: Vec<Vec<Vec3>> = [(0.9, -0.05), (1.0, 0.18), (2.3, 0.2), (2.4, -0.05)].iter().map(|(t, g)| ring(*t, 2.72 + g, 0.94, &|_| 0.0)).collect();
        m.skin(&strap, 40.0, false);
        // The sleeve: folds that run around at a slant, closer together near the wrist.
        m.paint(Plaster, cloth);
        let n = 90;
        let sleeve: Vec<Vec<Vec3>> = (0..=n).map(|i| {
            let t = i as f32 / n as f32;
            let along = 5.4 + t * 46.0;
            let r = 3.35 + 1.0 * (t * 3.0).min(1.0) + 0.9 * t;
            let hem = if i == 0 { -0.35 } else { 0.0 };
            let fold = move |a: f32| {
                // Cloth that is pushed together: uneven ridges that cross at a slant and never run all the way around.
                let cloud = |x: f32, y: f32, seed: i32| crate::kit::brush::cloud(vec2(x, y), seed) - 0.5;
                let (c, s) = (a.cos(), a.sin());
                let bent = along * 0.34 + cloud(c * 1.3 + 5.0, s * 1.3 + along * 0.08, 3) * 3.2;
                let ridge = 1.0 - (cloud(bent + c * 0.9, s * 1.4 + along * 0.05 + 9.0, 7) * 4.4).abs().min(1.0);
                let broad = cloud(along * 0.12 + 3.0, c * 1.1 + s * 0.7 + 4.0, 11);
                hem + (ridge * 0.42 + broad * 1.0) * (1.0 - 0.3 * t)
            };
            ring(along, r, 0.95, &fold)
        }).collect();
        m.skin(&sleeve, 80.0, true);
        // A moulded guard along the outside of the arm, with ribs, held by two straps.
        let shell = |t0: f32, t1: f32, turn: f32, wide: f32, low: f32, high: f32| -> Vec<Vec<Vec3>> {
            (0..=10).map(|i| {
                let k = i as f32 / 10.0;
                let t = t0 + (t1 - t0) * k;
                let end = (1.0 - (k * 2.0 - 1.0).abs().powi(6)).max(0.02);
                let r = 4.55 + 0.03 * (t - 12.0).max(0.0);
                let w = wide * (0.72 + 0.28 * end);
                let p = |a: f32, r: f32| wrist + to * t + (side * a.cos() + up * a.sin() * 0.95) * r;
                let mut row: Vec<Vec3> = (0..=10).map(|j| { let u = j as f32 / 5.0 - 1.0; p(turn + u * w, r + low + (high - low) * end * (1.0 - u.abs().powi(6))) }).collect();
                row.extend((0..=10).rev().map(|j| p(turn + (j as f32 / 5.0 - 1.0) * w, r + low - 0.3)));
                row
            }).collect()
        };
        let turn = above.dot(up).atan2(above.dot(side));
        for (t, k) in [(13.6, 0.5), (23.6, 0.7)] {
            m.paint(Polymer, 0x15181c);
            let strap: Vec<Vec<Vec3>> = [(0.0, -0.3), (0.1, 0.12), (1.5, 0.14), (1.6, -0.3)].iter().map(|(d, g)| ring(t + d, 4.32 + k * 0.3 + g, 0.95, &|_| 0.0)).collect();
            m.skin(&strap, 40.0, false);
        }
        m.paint(Polymer, second);
        m.skin(&shell(11.8, 27.0, turn, 1.0, 0.1, 0.62), 50.0, true);
        m.paint(Polymer, glove);
        for i in 0..4 {
            m.skin(&shell(13.4 + i as f32 * 1.5, 14.3 + i as f32 * 1.5, turn, 0.62, 0.3, 0.86), 50.0, true);
        }
        m.paint(Polymer, accent);
        m.skin(&shell(20.4, 25.4, turn, 0.16, 0.3, 0.8), 50.0, true);
        // A rolled hem, and a band of colour above it.
        for (t, r, g, c) in [(5.3, 3.3, 0.42, cloth), (9.4, 4.05, 0.34, accent), (10.3, 4.1, 0.34, second)] {
            m.paint(Plaster, c);
            let wide = if t < 6.0 { 1.3 } else { 0.55 };
            let band: Vec<Vec<Vec3>> = [(0.0, 0.0), (0.12, 0.8), (0.5, 1.0), (0.88, 0.8), (1.0, 0.0)].iter().map(|(k, h)| ring(t + k * wide, r + h * g, 0.95, &|_| 0.0)).collect();
            m.skin(&band, 60.0, false);
        }
    }
}

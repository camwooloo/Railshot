//! Shells of a skin: curved plates that lie over a weapon and give it another shape. Each is a line over its side with a width that
//! grows and shrinks along it, so that a few numbers make a long fairing, a flame, a feather or a claw. They become part of the
//! weapon's own model, so they cost nothing but their triangles.

use super::Bench;
use crate::assets::Tri;
use crate::kit::{Maker, brush::through};
use crate::living::PAINTS;
use crate::scene::Material;
use glam::{Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Serialize};

pub const MAX_SHELLS: usize = 24;
pub const WHERE: [(&str, &str); 2] = [
    ("side", "on both sides, following the surface"),
    (
        "middle",
        "one in the middle plane, as a crest, a keel or a tail",
    ),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shell {
    pub on: String,
    /// Points of its middle line. First along: -1 at the back end, 0 at the grip, 1 at the muzzle. Then up from the barrel, in centimetres of a rifle.
    pub path: Vec<[f32; 2]>,
    /// Centimetres, spread evenly from its start to its end. 0 is a point.
    pub width: Vec<f32>,
    pub paint: String,
    /// A raised rim in this paint, or nothing.
    pub trim: String,
    pub trim_width: f32,
    /// A thin line along it in this paint, or nothing.
    pub line: String,
    pub line_width: f32,
    /// From -1 at its lower edge to 1 at its upper one.
    pub line_at: f32,
    /// Centimetres above the weapon.
    pub out: f32,
    /// How much higher its middle is than its edges.
    pub bulge: f32,
    /// 0 is round and 1 a sharp ridge.
    pub ridge: f32,
    pub thick: f32,
    pub copies: u32,
    /// From one copy to the next: centimetres ahead and up.
    pub step: [f32; 2],
    pub shrink: f32,
    /// Degrees that each copy is turned more than the one before, around its start.
    pub swing: f32,
}
impl Default for Shell {
    fn default() -> Self {
        Self {
            on: "side".into(),
            path: vec![[0.0, 0.0], [0.5, 0.0]],
            width: vec![0.0, 3.0, 0.0],
            paint: "main".into(),
            trim: String::new(),
            trim_width: 0.3,
            line: String::new(),
            line_width: 0.25,
            line_at: 0.0,
            out: 0.15,
            bulge: 0.5,
            ridge: 0.3,
            thick: 0.35,
            copies: 1,
            step: [2.0, 0.0],
            shrink: 0.0,
            swing: 0.0,
        }
    }
}

impl Shell {
    pub fn check(&self) -> Result<(), String> {
        let known = |v: &str, all: &[(&str, &str)]| all.iter().any(|a| a.0 == v);
        if !known(&self.on, &WHERE) {
            return Err("on is side or middle".into());
        }
        for p in [&self.paint, &self.trim, &self.line] {
            if !known(p, &PAINTS) && (!p.is_empty() || std::ptr::eq(p, &self.paint)) {
                return Err(format!(
                    "there is no paint '{p}'. There are: {}",
                    PAINTS.map(|p| p.0).join(", ")
                ));
            }
        }
        if !(2..=12).contains(&self.path.len())
            || !(1..=16).contains(&self.width.len())
            || !(1..=8).contains(&self.copies)
        {
            return Err(
                "path has 2 to 12 points, width 1 to 16 numbers, and copies goes from 1 to 8"
                    .into(),
            );
        }
        if self
            .path
            .iter()
            .any(|p| !(-1.5..=1.5).contains(&p[0]) || !(-30.0..=30.0).contains(&p[1]))
            || self.width.iter().any(|w| !(0.0..=20.0).contains(w))
        {
            return Err("path goes along from -1.5 to 1.5 and up from -30 to 30 cm, and width from 0 to 20 cm".into());
        }
        let small = [
            self.trim_width,
            self.line_width,
            self.out,
            self.bulge,
            self.thick,
        ];
        if small.iter().any(|v| !(0.0..=10.0).contains(v))
            || ![self.ridge, self.line_at.abs()]
                .iter()
                .all(|v| (0.0..=1.0).contains(v))
            || !(0.0..0.9).contains(&self.shrink)
        {
            return Err("out, bulge, thick and the widths of trim and line go from 0 to 10 cm, ridge from 0 to 1, line_at from -1 to 1, and shrink from 0 to 0.9".into());
        }
        if self.step.iter().any(|v| !(-30.0..=30.0).contains(v))
            || !(-180.0..=180.0).contains(&self.swing)
        {
            return Err("step goes from -30 to 30 cm and swing from -180 to 180 degrees".into());
        }
        Ok(())
    }
}

/// How far a weapon reaches to the side, for every place of its side view. In centimetres on the bench.
struct Relief {
    from: Vec2,
    wide: usize,
    high: usize,
    deep: Vec<f32>,
    /// Where its back end is.
    back: f32,
}
const CELL: f32 = 0.25;

impl Relief {
    fn of(tris: &[Tri]) -> Self {
        // Models look along z, with the right side at -x.
        let at = |p: Vec3| vec3(p.z, p.y, p.x.abs()) * 100.0;
        let (low, top) = tris
            .iter()
            .flat_map(|t| t.pos)
            .map(at)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(l, h), p| {
                (l.min(p), h.max(p))
            });
        let edge = 6.0;
        let from = low.truncate() - edge;
        let size = (top.truncate() - low.truncate() + edge * 2.0) / CELL;
        let (wide, high) = (
            (size.x as usize + 2).min(900),
            (size.y as usize + 2).min(500),
        );
        let mut deep = vec![-1.0f32; wide * high];
        for t in tris {
            let p = t.pos.map(at);
            let [a, b, c] = p.map(|p| (p.truncate() - from) / CELL);
            let area = (b - a).perp_dot(c - a);
            let (l, h) = (
                a.min(b).min(c).floor().max(Vec2::ZERO),
                a.max(b).max(c).ceil(),
            );
            for y in l.y as usize..=(h.y as usize).min(high - 1) {
                for x in l.x as usize..=(h.x as usize).min(wide - 1) {
                    let q = vec2(x as f32, y as f32);
                    let w = if area.abs() < 1e-6 {
                        [0.34, 0.33, 0.33]
                    } else {
                        [
                            (b - q).perp_dot(c - q) / area,
                            (c - q).perp_dot(a - q) / area,
                            (a - q).perp_dot(b - q) / area,
                        ]
                    };
                    if w.iter().all(|w| *w > -0.05) {
                        let z = p[0].z * w[0] + p[1].z * w[1] + p[2].z * w[2];
                        let d = &mut deep[y * wide + x];
                        *d = d.max(z);
                    }
                }
            }
        }
        // Small things are covered, and what lies beside the weapon goes on as its edge does.
        let near = |x: usize, y: usize, r: usize| {
            (y.saturating_sub(r)..=(y + r).min(high - 1)).flat_map(move |y| {
                (x.saturating_sub(r)..=(x + r).min(wide - 1)).map(move |x| y * wide + x)
            })
        };
        let grown: Vec<f32> = (0..wide * high)
            .map(|i| {
                near(i % wide, i / wide, 2)
                    .map(|k| deep[k])
                    .fold(-1.0, f32::max)
            })
            .collect();
        deep = grown;
        for r in [3, 3, 6, 8, 8] {
            deep = (0..wide * high)
                .map(|i| {
                    let old = deep[i];
                    if old >= 0.0 && r > 3 {
                        return old;
                    }
                    let (sum, n) = near(i % wide, i / wide, r)
                        .map(|k| deep[k])
                        .filter(|d| *d >= 0.0)
                        .fold((0.0, 0), |(s, n), d| (s + d, n + 1));
                    if n == 0 {
                        -1.0
                    } else if old >= 0.0 {
                        old.max(sum / n as f32) * 0.5 + sum / n as f32 * 0.5
                    } else {
                        sum / n as f32 * 0.9
                    }
                })
                .collect();
        }
        Self {
            from,
            wide,
            high,
            deep,
            back: low.x,
        }
    }
    fn at(&self, p: Vec2) -> f32 {
        let q = ((p - self.from) / CELL).clamp(
            Vec2::ZERO,
            vec2(self.wide as f32 - 1.01, self.high as f32 - 1.01),
        );
        let (x, y) = (q.x as usize, q.y as usize);
        let f = q - vec2(x as f32, y as f32);
        let d = |x: usize, y: usize| self.deep[y * self.wide + x].max(0.0);
        (d(x, y) * (1.0 - f.x) + d(x + 1, y) * f.x) * (1.0 - f.y)
            + (d(x, y + 1) * (1.0 - f.x) + d(x + 1, y + 1) * f.x) * f.y
    }
}

/// Put the shells over a weapon that stands on the bench. `tip` is its muzzle or point, in centimetres.
pub fn cover(b: &mut Bench, shells: &[Shell], tip: Vec2, blade: bool, fit: f32) {
    if shells.is_empty() || b.m.tris.is_empty() {
        return;
    }
    let relief = Relief::of(&b.m.tris);
    let spot = |p: [f32; 2]| {
        let x = if p[0] < 0.0 {
            -p[0] * relief.back
        } else {
            p[0] * tip.x
        };
        // A blade may be bent, and lies around the line from its handle to its point.
        let y = if blade {
            tip.y * p[0].max(0.0).powi(2)
        } else {
            tip.y
        };
        vec2(x, y + p[1] * fit)
    };
    for s in shells {
        for copy in 0..s.copies {
            let small = fit * (1.0 - s.shrink).powi(copy as i32);
            let move_by = Vec2::from(s.step) * copy as f32 * fit;
            let turn = Vec2::from_angle((s.swing * copy as f32).to_radians());
            let first = spot(s.path[0]);
            let line: Vec<Vec2> = s
                .path
                .iter()
                .map(|p| first + turn.rotate(spot(*p) - first) * (small / fit) + move_by)
                .collect();
            for side in if s.on == "middle" {
                &[1.0][..]
            } else {
                &[1.0, -1.0]
            } {
                b.on(|m| one(m, s, &line, small, &relief, *side));
            }
        }
    }
}

fn one(m: &mut Maker, s: &Shell, line: &[Vec2], small: f32, relief: &Relief, side: f32) {
    const N: usize = 30;
    const K: usize = 8;
    let middle = s.on == "middle";
    struct Row {
        at: Vec2,
        up: Vec2,
        wide: f32,
        floor: f32,
    }
    let wide_at = |t: f32| if s.width.len() == 1 { s.width[0] } else { through(&s.width, t).max(0.0) } * 0.5 * small;
    let mut rows: Vec<Row> = (0..=N)
        .map(|i| {
            // Closer together at both ends, where they are pointed.
            let t = i as f32 / N as f32;
            let t = t * 0.6 + 0.4 * t * t * (3.0 - 2.0 * t);
            let at = through(line, t);
            let ahead = (through(line, (t + 0.01).min(1.0)) - through(line, (t - 0.01).max(0.0)))
                .normalize_or(Vec2::X);
            Row {
                at,
                up: ahead.perp(),
                wide: wide_at(t).max(0.02),
                floor: 0.0,
            }
        })
        .collect();
    if !middle {
        let own: Vec<f32> = rows
            .iter()
            .map(|r| {
                [-0.6, 0.0, 0.6]
                    .map(|k| relief.at(r.at + r.up * k * r.wide))
                    .into_iter()
                    .fold(0.0, f32::max)
            })
            .collect();
        for (i, r) in rows.iter_mut().enumerate() {
            let (a, b) = (i.saturating_sub(4), (i + 4).min(N));
            r.floor = own[a..=b].iter().sum::<f32>() / (b - a + 1) as f32;
        }
    }
    let (out, bulge, thick) = (s.out * small, s.bulge * small, s.thick.max(0.05) * small);
    // The height of the surface at k, from -1 at the lower edge to 1 at the upper one.
    let rise = |r: &Row, k: f32| {
        let k = k.clamp(-1.0, 1.0).abs();
        let full = (r.wide / (1.2 * small)).min(1.0);
        bulge * full * ((1.0 - k * k).max(0.0).sqrt() * (1.0 - s.ridge) + (1.0 - k) * s.ridge)
    };
    let point = |r: &Row, k: f32, up: f32| {
        let p = r.at + r.up * k * r.wide;
        let z = if middle {
            thick * 0.5 + rise(r, k) + up
        } else {
            let local = relief.at(p);
            // Smoothly the larger of both.
            let h = (0.5 + 0.5 * (local - r.floor) / 0.5).clamp(0.0, 1.0);
            r.floor + (local - r.floor) * h * 0.8 + 0.1 * h * (1.0 - h) + out + rise(r, k) + up
        };
        vec3(p.x, p.y, z)
    };
    let mut skin = |paint: &str, rows: Vec<Vec<Vec3>>, crease: f32| {
        let slot = PAINTS.iter().position(|p| p.0 == paint).unwrap_or(0);
        m.paint(
            if paint == "glow" {
                Material::Glowing
            } else {
                Material::Polymer
            },
            super::skin::PLAIN[slot],
        );
        let rows: Vec<Vec<Vec3>> = if side > 0.0 {
            rows
        } else {
            rows.into_iter()
                .map(|r| r.into_iter().rev().map(|p| vec3(p.x, p.y, -p.z)).collect())
                .collect()
        };
        m.skin(&rows, crease, true);
    };
    let ring = |r: &Row| -> Vec<Vec3> {
        let mut all: Vec<Vec3> = (0..=K)
            .map(|i| point(r, 1.0 - 2.0 * i as f32 / K as f32, 0.0))
            .collect();
        if middle {
            all.extend(
                (0..=K)
                    .map(|i| point(r, 2.0 * i as f32 / K as f32 - 1.0, 0.0) * vec3(1.0, 1.0, -1.0)),
            );
        } else {
            all.extend([point(r, -1.0, -thick), point(r, 1.0, -thick)]);
        }
        all
    };
    skin(
        &s.paint,
        rows.iter().map(ring).collect(),
        if s.ridge > 0.5 { 22.0 } else { 38.0 },
    );
    if !s.trim.is_empty() && s.trim_width > 0.0 {
        let wide = s.trim_width * small;
        for end in [1.0, -1.0] {
            let bead = |r: &Row| -> Vec<Vec3> {
                let w = (wide / r.wide).min(0.9);
                let high = 0.14 * small * (r.wide / wide).min(1.0);
                // From the upper to the lower side of this rim.
                let (a, b) = if end > 0.0 {
                    (1.0 + w * 0.25, 1.0 - w)
                } else {
                    (w - 1.0, -1.0 - w * 0.25)
                };
                let k = |f: f32| a + (b - a) * f;
                let mut all = vec![
                    point(r, k(0.0), high * 0.2),
                    point(r, k(0.18), high),
                    point(r, k(0.5), high * 1.25),
                    point(r, k(0.82), high),
                    point(r, k(1.0), high * 0.1),
                ];
                if middle {
                    let back: Vec<Vec3> = all
                        .iter()
                        .rev()
                        .map(|p| *p * vec3(1.0, 1.0, -1.0))
                        .collect();
                    all.extend(back);
                } else {
                    all.extend([
                        point(r, k(1.0), -thick * 0.8),
                        point(r, k(0.0), -thick * 1.05),
                    ]);
                }
                all
            };
            skin(&s.trim, rows.iter().map(bead).collect(), 40.0);
        }
    }
    if !s.line.is_empty() && s.line_width > 0.0 {
        let strip = |r: &Row| -> Vec<Vec3> {
            let w = (s.line_width * 0.5 * small / r.wide).min(0.3);
            let high = 0.05 * small;
            let (a, b) = (s.line_at + w, s.line_at - w);
            vec![
                point(r, a, high),
                point(r, s.line_at, high * 1.3),
                point(r, b, high),
                point(r, b, -high),
                point(r, a, -high),
            ]
        };
        for mirrored in if middle { &[false, true][..] } else { &[false] } {
            let all = rows[2..N - 1].iter().map(strip);
            let all: Vec<Vec<Vec3>> = if *mirrored {
                all.map(|r| {
                    r.into_iter()
                        .rev()
                        .map(|p| p * vec3(1.0, 1.0, -1.0))
                        .collect()
                })
                .collect()
            } else {
                all.collect()
            };
            skin(&s.line, all, 40.0);
        }
    }
}

pub fn guide() -> String {
    format!(
        "  shells       curved plates that lie over the weapon and give it another shape, up to {MAX_SHELLS}. This is what makes a skin more than new colours:
    {{\"path\": [[-0.9, -1], [-0.2, 0.5], [0.4, 0], [0.95, 1.5]], \"width\": [0, 4, 5, 3, 0], \"paint\": \"main\", \"trim\": \"accent\", \"line\": \"glow\", \"bulge\": 0.6}}
    on       side (both sides, following the surface) or middle (one in the middle plane: a crest, a keel, a tail)
    path     its middle line, 2 to 12 points, each [along, up]. along: -1 the back end, 0 the grip, 1 the muzzle. up: centimetres above the barrel, on a rifle. Smaller weapons
             get smaller shells. A rifle's side reaches from about -1 to 2.5 at the receiver
    width    in centimetres, spread evenly along it. 0 at an end makes a point
    out      how far above the weapon. Let shells lie over each other like feathers or armour, each a little further out. bulge: how much higher its middle is. ridge: 0 round, 1 sharp
    trim     the paint of a raised rim, with trim_width. line: the paint of a thin line along it, with line_width and line_at from -1, the lower edge, to 1
    copies   1 to 8, each moved by step [ahead, up] in cm, turned by swing degrees and smaller by shrink
  calm         true leaves out screws, seams, marks and the teeth of the rail, so that the shells stand alone"
    )
}

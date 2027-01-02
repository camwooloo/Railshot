//! A weapon of its own shape for a skin. Parts of the plain weapon are left out, and sculpted forms take their place: outlines seen from
//! the side, with openings, broad slanted edges that meet in crisp ridges, and lines of another paint. Grip, trigger, barrel and the
//! points where things happen stay where they are, so that hands and aim always fit.

use super::carve::{self, Bit, Carver, Drawing, Seam};
use super::shell::Shell;
use super::{Bench, Part};
use crate::kit::slab::rounded;
use crate::living::PAINTS;
use crate::scene::Material;
use glam::{Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_BODIES: usize = 8;
pub const MAX_FORMS: usize = 40;
/// What a body can be drawn for: where its back end, its magazine, its muzzle or point and the middle of its barrel are, in centimetres.
pub const LIKE: [(&str, [f32; 4]); 3] = [
    ("rifle", [-29.2, 12.5, 56.0, 7.9]),
    ("pistol", [-6.2, -0.5, 14.3, 7.3]),
    ("knife", [-8.0, 0.0, 21.8, 3.5]),
];
pub const AREAS: [(&str, &str); 11] = [
    ("stock", "everything behind the receiver"),
    ("receiver", "the middle, with the well of the magazine"),
    ("front", "the fore-end around the barrel, which stays"),
    ("rail", "the rail on top"),
    ("sight", "what one aims with"),
    ("muzzle", "the end of the barrel"),
    ("grip", "the handle, without the trigger"),
    ("trigger", "the trigger and its guard"),
    ("magazine", "the magazine"),
    ("action", "the part that moves with a shot"),
    ("blade", "of a knife, everything in front of the hand"),
];
const PART_NAMES: [(&str, Part); 3] = [
    ("body", Part::Body),
    ("magazine", Part::Magazine),
    ("action", Part::Action),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Body {
    /// Names of weapons.
    #[serde(rename = "for")]
    pub fits: Vec<String>,
    /// What the numbers were drawn for: rifle, pistol or knife.
    pub like: String,
    pub without: Vec<String>,
    pub forms: Vec<Form>,
    /// Instead of the shells of the skin.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shells: Vec<Shell>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Form {
    pub part: String,
    /// Corners as centimetres ahead of the grip and up, and how far each is rounded, all the way around.
    pub outline: Vec<[f32; 3]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<[f32; 3]>>,
    pub paint: String,
    /// The paint of its slanted edge, or nothing for the same.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub edge_paint: String,
    /// From its left to its right side.
    pub wide: f32,
    /// How far the slant goes in. Where a form is narrower than two of them, both sides meet in a ridge.
    pub bevel: f32,
    /// How wide it is at its rim. 0 is sharp as a blade.
    pub rim: f32,
    /// 0 is a flat slant, 1 a round one.
    pub round: f32,
    /// 0 is one in the middle. Otherwise two, this far to both sides.
    pub out: f32,
    /// How wide it is along the weapon: pairs of centimetres ahead and a part of `wide`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taper: Vec<[f32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seams: Vec<Seam>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bits: Vec<Bit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawing: Option<Drawing>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Line {
    pub path: Vec<[f32; 2]>,
    pub paint: String,
    pub wide: f32,
}
impl Default for Line {
    fn default() -> Self {
        Self {
            path: vec![],
            paint: "glow".into(),
            wide: 0.25,
        }
    }
}
impl Default for Form {
    fn default() -> Self {
        Self {
            part: "body".into(),
            outline: vec![],
            holes: vec![],
            paint: "main".into(),
            edge_paint: String::new(),
            wide: 3.0,
            bevel: 0.8,
            rim: 1.2,
            round: 0.0,
            out: 0.0,
            taper: vec![],
            lines: vec![],
            seams: vec![],
            bits: vec![],
            drawing: None,
        }
    }
}

impl Body {
    pub fn check(&self) -> Result<(), String> {
        let names = |all: &mut dyn Iterator<Item = &str>| all.collect::<Vec<_>>().join(", ");
        if !LIKE.iter().any(|l| l.0 == self.like) {
            return Err(format!(
                "like is one of {}",
                names(&mut LIKE.iter().map(|l| l.0))
            ));
        }
        if let Some(n) = self
            .fits
            .iter()
            .find(|n| !super::ALL.iter().any(|a| a.name == **n))
        {
            return Err(format!("there is no weapon called '{n}'"));
        }
        if let Some(n) = self
            .without
            .iter()
            .find(|n| !AREAS.iter().any(|a| a.0 == **n))
        {
            return Err(format!(
                "without: there is no '{n}'. There are: {}",
                names(&mut AREAS.iter().map(|a| a.0))
            ));
        }
        for part in ["magazine", "action"] {
            if self.without.iter().any(|w| w == part) && !self.forms.iter().any(|f| f.part == part)
            {
                return Err(format!(
                    "without the {part} a form with \"part\": \"{part}\" has to take its place"
                ));
            }
        }
        if self.forms.len() > MAX_FORMS {
            return Err(format!("{MAX_FORMS} forms are the most"));
        }
        for (i, f) in self.forms.iter().enumerate() {
            f.check().map_err(|e| format!("form {i}: {e}"))?;
        }
        for (i, s) in self.shells.iter().enumerate() {
            s.check().map_err(|e| format!("shell {i}: {e}"))?;
        }
        Ok(())
    }
}
impl Form {
    fn check(&self) -> Result<(), String> {
        let paints = [&self.paint, &self.edge_paint]
            .into_iter()
            .chain(self.lines.iter().map(|l| &l.paint));
        if let Some(p) = paints
            .filter(|p| !p.is_empty() || std::ptr::eq(*p, &self.paint))
            .find(|p| !PAINTS.iter().any(|a| a.0 == **p))
        {
            return Err(format!(
                "there is no paint '{p}'. There are: {}",
                PAINTS.map(|p| p.0).join(", ")
            ));
        }
        if !PART_NAMES.iter().any(|p| p.0 == self.part) {
            return Err("part is body, magazine or action".into());
        }
        let good = |v: f32, low: f32, high: f32| (low..=high).contains(&v);
        for loop_ in std::iter::once(&self.outline).chain(&self.holes) {
            if !(3..=40).contains(&loop_.len())
                || loop_.iter().any(|p| {
                    !good(p[0], -60.0, 110.0) || !good(p[1], -40.0, 40.0) || !good(p[2], 0.0, 40.0)
                })
            {
                return Err("an outline or hole has 3 to 40 corners [ahead, up, rounding], ahead from -60 to 110 and up from -40 to 40 cm".into());
            }
        }
        if self.holes.len() > 12 || self.lines.len() > 12 || self.taper.len() > 12 {
            return Err("12 holes, lines and places of taper are the most".into());
        }
        if !good(self.wide, 0.05, 12.0)
            || !good(self.bevel, 0.02, 8.0)
            || !good(self.rim, 0.0, self.wide)
            || !good(self.round, 0.0, 1.0)
            || !good(self.out, 0.0, 10.0)
        {
            return Err("wide goes from 0.05 to 12 cm, bevel from 0.02 to 8, rim from 0 to wide, round from 0 to 1, and out from 0 to 10".into());
        }
        if self.taper.windows(2).any(|w| w[0][0] >= w[1][0])
            || self
                .taper
                .iter()
                .any(|t| !t[0].is_finite() || !good(t[1], 0.05, 3.0))
        {
            return Err(
                "taper: pairs of centimetres ahead, going up, and a part of wide from 0.05 to 3"
                    .into(),
            );
        }
        if self.lines.iter().any(|l| {
            !(2..=16).contains(&l.path.len())
                || !good(l.wide, 0.03, 3.0)
                || l.path.iter().flatten().any(|v| !good(*v, -110.0, 110.0))
        }) {
            return Err(
                "lines: a path has 2 to 16 points [ahead, up], and wide goes from 0.03 to 3 cm"
                    .into(),
            );
        }
        if self.seams.len() > 6 || self.bits.len() > carve::MAX_BITS {
            return Err(format!("6 seams and {} bits are the most", carve::MAX_BITS));
        }
        self.seams.iter().try_for_each(Seam::check)?;
        self.bits
            .iter()
            .enumerate()
            .try_for_each(|(i, b)| b.check().map_err(|e| format!("bit {i}: {e}")))?;
        self.drawing.iter().try_for_each(Drawing::check)
    }
}

/// From the weapon that a body was drawn for to another one.
#[derive(Clone, Copy)]
pub struct Fit {
    from: [f32; 4],
    to: [f32; 4],
}
impl Fit {
    /// `to` is where the back end, the magazine, the muzzle and the middle of the barrel are.
    pub fn new(like: &str, to: [f32; 4]) -> Self {
        Self {
            from: LIKE.iter().find(|l| l.0 == like).unwrap_or(&LIKE[0]).1,
            to,
        }
    }
    fn at(&self, p: Vec2) -> Vec2 {
        let ([b, m, f, a], [tb, tm, tf, ta]) = (self.from, self.to);
        // Straight from one of these places to the next, with the grip at 0.
        let mut marks = vec![(b, tb), (0.0, 0.0)];
        if m > 4.0 {
            marks.push((m, tm.max(4.0)));
        }
        marks.push((f, tf));
        let k = marks
            .windows(2)
            .position(|w| p.x < w[1].0)
            .unwrap_or(marks.len() - 2);
        let ((x0, t0), (x1, t1)) = (marks[k], marks[k + 1]);
        // In front of the muzzle and behind the back end nothing is stretched.
        let x = if p.x < b {
            tb + p.x - b
        } else if p.x > f {
            tf + p.x - f
        } else {
            t0 + (p.x - x0) * (t1 - t0) / (x1 - x0)
        };
        vec2(x, p.y + (ta - a) * (p.y / a.max(1.0)).clamp(0.0, 1.0))
    }
}

/// What is left out, and where things are on this weapon.
pub(super) struct Gone {
    pub areas: Vec<String>,
    pub magazine: f32,
    pub muzzle: f32,
    pub axis: f32,
    pub blade: bool,
}
impl Gone {
    /// Does a piece between these two corners, on the bench, belong to what is left out?
    pub fn has(&self, part: Part, low: Vec3, high: Vec3) -> bool {
        let c = (low + high) * 0.5;
        let area = match part {
            Part::Hands | Part::Left => return false,
            Part::Magazine => "magazine",
            Part::Action => "action",
            Part::Body if self.blade => {
                if low.x > 3.5 {
                    "blade"
                } else {
                    "grip"
                }
            }
            Part::Body => {
                let core =
                    (c.y - self.axis).abs() < 0.9 && c.z.abs() < 0.4 && high.z.max(-low.z) < 1.75;
                if high.x < -7.0 {
                    "stock"
                } else if low.y > self.axis + 2.9
                    || low.y > self.axis + 1.2 && high.y > self.axis + 3.6
                {
                    "sight"
                } else if low.y > self.axis + 2.2 {
                    "rail"
                } else if c.x < 5.0 && high.y < 5.0 && c.y < 3.6 {
                    if c.x < 1.6 && low.y < 0.5 || c.x < 1.6 && high.y < 3.0 {
                        "grip"
                    } else {
                        "trigger"
                    }
                } else if low.x > self.muzzle * 0.86 {
                    "muzzle"
                } else if low.x > self.magazine.max(0.0) + 4.4 && !core {
                    "front"
                } else if core && low.x > 4.0 {
                    return false;
                } else {
                    "receiver"
                }
            }
        };
        self.areas.iter().any(|a| a == area)
    }
}

pub(super) fn add(b: &mut Bench, body: &Body, fit: Fit) {
    for f in &body.forms {
        let part = PART_NAMES
            .iter()
            .find(|p| p.0 == f.part)
            .map_or(Part::Body, |p| p.1);
        b.part(part, |b| {
            if b.wanted() {
                let (tris, lines) = mesh(f, fit);
                b.on(|m| {
                    for (paint, tris) in tris.into_iter().chain(lines) {
                        let slot = PAINTS.iter().position(|p| p.0 == paint).unwrap_or(0);
                        m.paint(
                            if paint == "glow" {
                                Material::Glowing
                            } else {
                                Material::Polymer
                            },
                            super::skin::PLAIN[slot],
                        );
                        for (p, n) in tris {
                            m.tri(p, n);
                        }
                    }
                });
            }
        });
    }
}

pub(super) type Faces = Vec<([Vec3; 3], [Vec3; 3])>;

struct Edge {
    a: Vec2,
    b: Vec2,
}
impl Edge {
    fn nearest(&self, p: Vec2) -> Vec2 {
        let d = self.b - self.a;
        self.a + d * ((p - self.a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0)
    }
}
struct Flat {
    edges: Vec<Edge>,
    sharp: Vec<Vec2>,
}
impl Flat {
    fn inside(&self, p: Vec2) -> bool {
        self.edges
            .iter()
            .filter(|e| {
                (e.a.y > p.y) != (e.b.y > p.y)
                    && p.x < (e.b.x - e.a.x) * (p.y - e.a.y) / (e.b.y - e.a.y) + e.a.x
            })
            .count()
            % 2
            == 1
    }
    fn near(&self, p: Vec2) -> (f32, Vec2) {
        let q = self
            .edges
            .iter()
            .map(|e| e.nearest(p))
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap_or(p);
        (q.distance(p), q)
    }
    /// The nearest place of an edge on another side than this one.
    fn across(&self, p: Vec2, way: Vec2) -> Option<(f32, Vec2)> {
        self.edges
            .iter()
            .map(|e| e.nearest(p))
            .filter(|q| (*q - p).normalize_or_zero().dot(way) < 0.55)
            .map(|q| (q.distance(p), q))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// The faces of a form by their paint, and those of its lines.
fn mesh(f: &Form, fit: Fit) -> (Vec<(String, Faces)>, Vec<(String, Faces)>) {
    let mut flat = Flat {
        edges: vec![],
        sharp: vec![],
    };
    let mut loops: Vec<Vec<Vec2>> = vec![];
    for (i, l) in std::iter::once(&f.outline).chain(&f.holes).enumerate() {
        let corners: Vec<(f32, f32, f32)> = l
            .iter()
            .map(|p| {
                let q = fit.at(vec2(p[0], p[1]));
                (q.x, q.y, p[2])
            })
            .collect();
        let mut line = rounded(&corners);
        if line.len() > 2 && line[0].distance(line[line.len() - 1]) < 1e-4 {
            line.pop();
        }
        let area: f32 = (0..line.len())
            .map(|k| line[k].perp_dot(line[(k + 1) % line.len()]))
            .sum();
        // The outline goes around to the left, and holes to the right.
        if (area < 0.0) == (i == 0) {
            line.reverse();
        }
        let n = line.len();
        for k in 0..n {
            let (a, b, c) = (line[(k + n - 1) % n], line[k], line[(k + 1) % n]);
            flat.edges.push(Edge { a: b, b: c });
            if (b - a).normalize_or_zero().dot((c - b).normalize_or_zero()) < 0.86 {
                flat.sharp.push(b);
            }
        }
        loops.push(line);
    }
    let (low, high) = loops[0]
        .iter()
        .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
            (l.min(*p), h.max(*p))
        });
    let size = high - low;
    let cell = ((size.x * size.y).sqrt() / 46.0).clamp(0.14, 0.42);
    let (wide, tall) = ((size.x / cell) as usize + 4, (size.y / cell) as usize + 4);
    let from = low - cell * 1.5;
    let bevel = f.bevel;

    // Points of a net, pulled onto what has to be crisp: corners, the outline, the inner end of the slant, and ridges.
    #[derive(Clone, Copy, PartialEq)]
    enum On {
        Nothing,
        Rim,
        Step,
        Ridge,
    }
    let mut at: Vec<Vec2> = (0..wide * tall)
        .map(|i| from + vec2((i % wide) as f32, (i / wide) as f32) * cell)
        .collect();
    let mut on = vec![On::Nothing; at.len()];
    for s in &flat.sharp {
        let g = ((*s - from) / cell).round();
        let i = g.y as usize * wide + g.x as usize;
        if i < at.len() && on[i] == On::Nothing {
            (at[i], on[i]) = (*s, On::Rim);
        }
    }
    for i in 0..at.len() {
        if on[i] != On::Nothing {
            continue;
        }
        let p = at[i];
        let (d, q) = flat.near(p);
        if d < cell * 0.55 {
            (at[i], on[i]) = (q, On::Rim);
            continue;
        }
        if !flat.inside(p) {
            continue;
        }
        let way = (q - p).normalize_or_zero();
        if (d - bevel).abs() < cell * 0.5 {
            let moved = p - way * (bevel - d);
            if flat.near(moved).0 > bevel - cell * 0.12 {
                (at[i], on[i]) = (moved, On::Step);
                continue;
            }
        }
        if d < bevel + cell {
            let mut r = p;
            for _ in 0..4 {
                let (d, q) = flat.near(r);
                let way = (q - r).normalize_or_zero();
                let Some((d2, q2)) = flat.across(r, way) else {
                    break;
                };
                let bend = (way - (q2 - r).normalize_or_zero()).length().max(0.5);
                r -= way * ((d2 - d) / bend).min(cell);
            }
            if r.distance(p) < cell * 0.55 && flat.near(r).0 < bevel {
                (at[i], on[i]) = (r, On::Ridge);
            }
        }
    }
    let deep: Vec<f32> = (0..at.len())
        .map(|i| {
            if on[i] == On::Rim {
                0.0
            } else {
                flat.near(at[i]).0
            }
        })
        .collect();
    let taper = |x: f32| {
        let t = &f.taper;
        let k = t.iter().position(|t| fit.at(vec2(t[0], 0.0)).x > x);
        match k {
            _ if t.is_empty() => 1.0,
            None => t[t.len() - 1][1],
            Some(0) => t[0][1],
            Some(k) => {
                let (a, b) = (
                    fit.at(vec2(t[k - 1][0], 0.0)).x,
                    fit.at(vec2(t[k][0], 0.0)).x,
                );
                let s = (x - a) / (b - a).max(1e-4);
                t[k - 1][1] + (t[k][1] - t[k - 1][1]) * s * s * (3.0 - 2.0 * s)
            }
        }
    };
    let (rim, full) = (f.rim * 0.5, f.wide * 0.5);
    let height = |p: Vec2, d: f32| {
        let t = (d / bevel).clamp(0.0, 1.0);
        let t = t + ((t * std::f32::consts::FRAC_PI_2).sin() - t) * f.round;
        (rim + (full - rim) * t) * taper(p.x)
    };

    let mut faces: Vec<[usize; 3]> = vec![];
    for y in 0..tall - 1 {
        for x in 0..wide - 1 {
            let q = [
                y * wide + x,
                y * wide + x + 1,
                (y + 1) * wide + x + 1,
                (y + 1) * wide + x,
            ];
            if q.iter()
                .all(|i| on[*i] == On::Nothing && !flat.inside(at[*i]))
            {
                continue;
            }
            // Along a crisp line rather than across it.
            let like = |a: usize, b: usize| {
                let m = (at[a] + at[b]) * 0.5;
                (height(m, if flat.inside(m) { flat.near(m).0 } else { 0.0 })
                    - (height(at[a], deep[a]) + height(at[b], deep[b])) * 0.5)
                    .abs()
                    + if flat.inside(m) { 0.0 } else { flat.near(m).0 }
            };
            let pair = if like(q[0], q[2]) <= like(q[1], q[3]) {
                [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
            } else {
                [[q[0], q[1], q[3]], [q[1], q[2], q[3]]]
            };
            for t in pair {
                let p = t.map(|i| at[i]);
                let middle = (p[0] + p[1] + p[2]) / 3.0;
                if (p[1] - p[0]).perp_dot(p[2] - p[0]) > 1e-4 * cell && flat.inside(middle) {
                    faces.push(t);
                }
            }
        }
    }
    let spot = |i: usize| at[i].extend(height(at[i], deep[i]));
    let normal = |t: &[usize; 3]| {
        let p = t.map(spot);
        (p[1] - p[0]).cross(p[2] - p[0])
    };
    let all: Vec<Vec3> = faces.iter().map(normal).collect();
    let mut around: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, t) in faces.iter().enumerate() {
        t.iter().for_each(|i| around.entry(*i).or_default().push(k));
    }
    let limit = (16.0 + 30.0 * f.round).to_radians().cos();
    let soft = |i: usize, own: Vec3| {
        around[&i]
            .iter()
            .map(|k| all[*k])
            .filter(|n| n.normalize_or_zero().dot(own) > limit)
            .sum::<Vec3>()
            .normalize_or(own)
    };
    let edge_paint = if f.edge_paint.is_empty() {
        &f.paint
    } else {
        &f.edge_paint
    };
    let (mut top, mut slant): (Faces, Faces) = (vec![], vec![]);
    for (k, t) in faces.iter().enumerate() {
        let own = all[k].normalize_or(Vec3::Z);
        let one = (t.map(spot), t.map(|i| soft(i, own)));
        if t.iter().all(|i| deep[*i] > bevel - cell * 0.15) {
            top.push(one)
        } else {
            slant.push(one)
        }
    }
    // The rim: edges that only one face has.
    let mut open: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    for t in &faces {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if open.remove(&(b, a)).is_none() {
                open.insert((a, b), (a, b));
            }
        }
    }
    let mut open: Vec<(usize, usize)> = open.into_keys().collect();
    open.sort_unstable();
    let mut beside: HashMap<usize, Vec<Vec3>> = HashMap::new();
    let out_of = |a: usize, b: usize| {
        let d = at[b] - at[a];
        vec3(d.y, -d.x, 0.0).normalize_or_zero()
    };
    for (a, b) in &open {
        for i in [a, b] {
            beside.entry(*i).or_default().push(out_of(*a, *b));
        }
    }
    let mirror = |v: Vec3| vec3(v.x, v.y, -v.z);
    let turned = |(p, n): &([Vec3; 3], [Vec3; 3])| {
        (
            [p[2], p[1], p[0]].map(mirror),
            [n[2], n[1], n[0]].map(mirror),
        )
    };
    for list in [&mut top, &mut slant] {
        let back: Faces = list.iter().map(turned).collect();
        list.extend(back);
    }
    if rim > 0.0 {
        for (a, b) in open {
            let own = out_of(a, b);
            let n = |i: usize| {
                beside[&i]
                    .iter()
                    .filter(|n| n.dot(own) > 0.8)
                    .sum::<Vec3>()
                    .normalize_or(own)
            };
            let (p, q) = (spot(a), spot(b));
            let (na, nb) = (n(a), n(b));
            slant.push(([p, mirror(p), mirror(q)], [na, na, nb]));
            slant.push(([p, mirror(q), q], [na, nb, nb]));
        }
    }

    let deep_at = |p: Vec2| {
        if flat.inside(p) {
            flat.near(p).0
        } else {
            -flat.near(p).0
        }
    };
    let mut carver = Carver {
        high: &|p| height(p, deep_at(p).max(0.0)),
        deep: &deep_at,
        own: &f.paint,
        out: vec![],
    };
    f.seams.iter().for_each(|s| carver.seam(s, &loops));
    f.drawing.iter().for_each(|d| carver.drawing(d, low, high));
    f.bits.iter().for_each(|b| carver.bit(b, |p| fit.at(p)));
    let mut lines = carver.out;
    for (_, list) in &mut lines {
        let back: Faces = list.iter().map(turned).collect();
        list.extend(back);
    }
    for l in &f.lines {
        let path: Vec<Vec2> = l.path.iter().map(|p| fit.at((*p).into())).collect();
        let long: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        let n = ((long / 0.4) as usize).clamp(6, 120);
        let rows: Vec<[Vec3; 4]> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let p = crate::kit::brush::through(&path, t);
                let way = (crate::kit::brush::through(&path, (t + 0.01).min(1.0))
                    - crate::kit::brush::through(&path, (t - 0.01).max(0.0)))
                .normalize_or(Vec2::X)
                .perp();
                // Pointed at both ends.
                let w = l.wide * 0.5 * (t.min(1.0 - t) * 8.0).min(1.0).max(0.05);
                let up = |q: Vec2, more: f32| {
                    q.extend(height(q, if flat.inside(q) { flat.near(q).0 } else { 0.0 }) + more)
                };
                [
                    up(p + way * w, -0.06),
                    up(p + way * w * 0.8, 0.05),
                    up(p - way * w * 0.8, 0.05),
                    up(p - way * w, -0.06),
                ]
            })
            .collect();
        let mut all: Faces = vec![];
        for w in rows.windows(2) {
            for k in 0..3 {
                let q = [w[0][k + 1], w[1][k + 1], w[1][k], w[0][k]];
                let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Z);
                all.push(([q[0], q[1], q[2]], [n; 3]));
                all.push(([q[0], q[2], q[3]], [n; 3]));
            }
        }
        let back: Faces = all.iter().map(turned).collect();
        all.extend(back);
        lines.push((l.paint.clone(), all));
    }
    // Where it is flat, the net is much finer than needed.
    let net: Vec<_> = top
        .iter()
        .map(|t| (t.0, t.1, 0))
        .chain(slant.iter().map(|t| (t.0, t.1, 1)))
        .collect();
    let net = crate::levels::thin(&net, 0.008);
    let of = |paint: u32| -> Faces {
        net.iter()
            .filter(|t| t.2 == paint)
            .map(|t| (t.0, t.1))
            .collect()
    };
    let mut faces = vec![(f.paint.clone(), of(0)), (edge_paint.clone(), of(1))];
    if f.out > 0.0 {
        // Small things only lie on the outer side of each.
        for (_, list) in &mut lines {
            list.retain(|(p, _)| p[0].z + p[1].z + p[2].z > 0.0);
            let other: Faces = list
                .iter()
                .map(turned)
                .map(|(p, n)| (p.map(|p| p - Vec3::Z * f.out), n))
                .collect();
            list.iter_mut()
                .for_each(|(p, _)| *p = p.map(|p| p + Vec3::Z * f.out));
            list.extend(other);
        }
        for (_, list) in faces.iter_mut() {
            let other: Faces = list
                .iter()
                .map(|(p, n)| (p.map(|p| p - Vec3::Z * f.out), *n))
                .collect();
            list.iter_mut()
                .for_each(|(p, _)| *p = p.map(|p| p + Vec3::Z * f.out));
            list.extend(other);
        }
    }
    (faces, lines)
}

pub fn guide() -> String {
    format!(
        "  bodies       a shape of its own for some weapons. Parts of the plain weapon are left out, and sculpted forms take their place. This makes the strongest skins:
    [{{\"for\": [\"rifle\", \"carbine\"], \"like\": \"rifle\", \"without\": [\"stock\", \"receiver\", \"front\"], \"forms\": [
       {{\"outline\": [[-9, 10.4, 1], [-28, 11, 2], [-30, 1, 1], [-26, 0, 1], [-9, 5, 3]], \"holes\": [], \"paint\": \"main\", \"edge_paint\": \"accent\", \"wide\": 3, \"bevel\": 1, \"rim\": 1}}]}}]
    for      names of weapons. like: what the numbers are drawn for, rifle, pistol or knife. On the others they are stretched to fit
    without  {}
    outline  corners seen from the side, each [ahead, up, rounding] in centimetres. 0, 0 is in the hand. On a rifle the barrel runs at 7.9, the muzzle is at 56, the back end at -29,
             the magazine goes in at 12.5, the left hand lies under 27.5 at 4, and one looks through 14.4, so keep the top below 11.5. On a pistol the barrel runs at 7.3 and ends at 14.3
    wide     from left to right, 2 to 5 for most. bevel: how far its slanted edge goes in. rim: how wide it is at the very edge, 0 for a blade. round: 0 flat slants, 1 round
             A form that is narrower than two bevels has a sharp ridge along its middle: good for blades, fins, claws and feathers
    out      0 is one in the middle, otherwise a pair this far to both sides, such as plates that lie on another form (half of its wide). taper: [[ahead, part of wide], ..]
    lines    thin lines on it: {{\"path\": [[0, 8], [14, 9]], \"paint\": \"glow\", \"wide\": 0.25}}
{}
    part     body, magazine or action, for what moves when loading and firing
    shells   in a body they count instead of those of the skin",
        AREAS.iter().map(|(n, a)| format!("{n} ({a})")).collect::<Vec<_>>().join(", "),
        carve::guide()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arms::{self, skin::Skin};
    use crate::kept::Kept;
    use std::path::Path;

    /// Every ready skin on every weapon it has a shape for, and its plates on those it has none for.
    #[test]
    fn ready_skins_give_every_weapon_a_shape() {
        let none = Path::new("none");
        let jobs: Vec<(String, &str)> = Skin::ready()
            .iter()
            .flat_map(|(n, _)| {
                arms::ALL
                    .iter()
                    .filter(|a| a.group != "gadget")
                    .map(move |a| (n.to_string(), a.name))
            })
            .collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
                s.spawn(|| {
                    while let Some((skin, arm)) =
                        jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        let m = arms::make(&format!("arms/{arm}/{skin}"), none)
                            .unwrap_or_else(|e| panic!("{skin} on {arm}: {e}"));
                        let count = m.mesh.indices.len() / 3;
                        println!("{skin} {arm} {count}");
                        assert!(
                            (200..60_000).contains(&count),
                            "{skin} on {arm} has {count} triangles"
                        );
                        assert!(m.size.max_element() < 1.9, "{skin} on {arm} is {}", m.size);
                        assert!(
                            m.mesh.vertices.iter().all(|v| v
                                .pos
                                .iter()
                                .chain(&v.normal)
                                .all(|x| x.is_finite())),
                            "{skin} on {arm}"
                        );
                    }
                });
            }
        });
    }

    #[test]
    fn wrong_bodies_are_explained() {
        let form = Form {
            outline: vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [5.0, 5.0, 1.0]],
            ..Default::default()
        };
        let good = Body {
            fits: vec!["rifle".into()],
            like: "rifle".into(),
            without: vec!["stock".into()],
            forms: vec![form.clone()],
            shells: vec![],
        };
        good.check().unwrap();
        let with = |f: &dyn Fn(&mut Body)| {
            let mut b = good.clone();
            f(&mut b);
            b.check().unwrap_err()
        };
        assert!(with(&|b| b.fits = vec!["spoon".into()]).contains("spoon"));
        assert!(with(&|b| b.like = "boat".into()).contains("rifle, pistol, knife"));
        assert!(with(&|b| b.without = vec!["hat".into()]).contains("stock"));
        assert!(with(&|b| b.without = vec!["magazine".into()]).contains("\"part\": \"magazine\""));
        assert!(with(&|b| b.forms[0].outline.truncate(2)).contains("form 0"));
        assert!(with(&|b| b.forms[0].paint = "plaid".into()).contains("plaid"));
        assert!(with(&|b| b.forms[0].rim = 9.0).contains("rim"));
    }

    #[test]
    fn a_shape_reaches_the_ends_of_other_weapons() {
        let fit = Fit::new("rifle", [-20.0, 9.0, 40.0, 6.0]);
        for (from, to) in [
            (-29.2, -20.0),
            (0.0, 0.0),
            (12.5, 9.0),
            (56.0, 40.0),
            (60.0, 44.0),
        ] {
            assert!(
                (fit.at(vec2(from, 7.9)) - vec2(to, 6.0)).length() < 1e-3,
                "{from}"
            );
        }
    }
}

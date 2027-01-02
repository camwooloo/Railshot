//! Small things on a form: grooves, seams along its edge, screws, rivets, rings, marks and engraved drawings.
//! They are thin pieces that lie on the surface. A groove is no hole: its two sides face each other, and light does the rest.

use super::body::Faces;
use crate::kit::brush::luck;
use crate::living::PAINTS;
use glam::{Vec2, Vec3, vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const MAX_BITS: usize = 40;
pub const BITS: [(&str, &str); 14] = [
    ("screw", "a round head with a slot"),
    ("bolt", "a head with six sides"),
    ("dome", "half a ball: a rivet, a planet or a gem"),
    ("ring", "a raised ring, as thick as `wide`"),
    (
        "ticks",
        "marks around a circle as on a clock, `count` of them, every sixth one longer",
    ),
    ("vent", "a long slot, `size` long and `wide` high"),
    (
        "plate",
        "a small raised plate with slanted edges, `size` long and `wide` high",
    ),
    ("star", "a star with four points, like a compass"),
    ("sun", "a star with `count` points"),
    ("moon", "a crescent"),
    ("drop", "a pointed drop, for a row of feathers or petals"),
    (
        "knurl",
        "rows of small pyramids for a good grip, `size` long and `wide` high",
    ),
    (
        "signs",
        "a row of `count` small engraved signs of a made up writing, `size` high",
    ),
    ("bar", "a raised ridge, `size` long and `wide` high"),
];
pub const DRAWINGS: [(&str, &str); 4] = [
    (
        "stars",
        "a star chart: constellations, and orbits with small planets",
    ),
    ("circuit", "tracks with corners and round pads"),
    ("vines", "curling shoots with leaves"),
    ("cracks", "lines that branch like cracks in stone"),
];

/// A line that follows the outline and the holes, this far inside.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Seam {
    pub at: f32,
    pub paint: String,
    pub wide: f32,
    /// Engraved rather than raised.
    pub sunk: bool,
}
impl Default for Seam {
    fn default() -> Self {
        Self {
            at: 1.0,
            paint: "dark".into(),
            wide: 0.12,
            sunk: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bit {
    pub kind: String,
    /// Centimetres ahead of the grip, and up.
    pub at: [f32; 2],
    pub paint: String,
    pub size: f32,
    pub wide: f32,
    /// Degrees.
    pub turn: f32,
    pub count: u32,
    pub copies: u32,
    /// From one copy to the next.
    pub step: [f32; 2],
    /// More than 0 puts the copies around `at` in a circle this large.
    pub around: f32,
}
impl Default for Bit {
    fn default() -> Self {
        Self {
            kind: "screw".into(),
            at: [0.0; 2],
            paint: "metal".into(),
            size: 0.6,
            wide: 0.2,
            turn: 0.0,
            count: 12,
            copies: 1,
            step: [1.0, 0.0],
            around: 0.0,
        }
    }
}
/// A drawing that fills the level part of a form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Drawing {
    pub kind: String,
    pub paint: String,
    /// About how many centimetres there are from one thing to the next.
    pub scale: f32,
    pub wide: f32,
    /// How far it stays away from the edge.
    pub margin: f32,
    pub seed: u32,
}
impl Default for Drawing {
    fn default() -> Self {
        Self {
            kind: "stars".into(),
            paint: "accent".into(),
            scale: 2.2,
            wide: 0.08,
            margin: 1.2,
            seed: 1,
        }
    }
}

fn paint(p: &str) -> Result<(), String> {
    if PAINTS.iter().any(|a| a.0 == p) {
        Ok(())
    } else {
        Err(format!(
            "there is no paint '{p}'. There are: {}",
            PAINTS.map(|p| p.0).join(", ")
        ))
    }
}
fn names(all: &[(&str, &str)]) -> String {
    all.iter().map(|a| a.0).collect::<Vec<_>>().join(", ")
}
impl Seam {
    pub fn check(&self) -> Result<(), String> {
        paint(&self.paint)?;
        if !(0.02..=20.0).contains(&self.at) || !(0.02..=2.0).contains(&self.wide) {
            return Err("a seam has at from 0.02 to 20 cm and wide from 0.02 to 2".into());
        }
        Ok(())
    }
}
impl Bit {
    pub fn check(&self) -> Result<(), String> {
        paint(&self.paint)?;
        if !BITS.iter().any(|b| b.0 == self.kind) {
            return Err(format!(
                "there is no bit '{}'. There are: {}",
                self.kind,
                names(&BITS)
            ));
        }
        let near = |v: f32| (-110.0..=110.0).contains(&v);
        if !self.at.iter().chain(&self.step).all(|v| near(*v))
            || !(0.05..=30.0).contains(&self.size)
            || !(0.02..=10.0).contains(&self.wide)
            || !(0.0..=30.0).contains(&self.around)
            || !self.turn.is_finite()
        {
            return Err(
                "a bit has size from 0.05 to 30 cm, wide from 0.02 to 10 and around from 0 to 30"
                    .into(),
            );
        }
        if !(1..=72).contains(&self.count) || !(1..=40).contains(&self.copies) {
            return Err("a bit has count from 1 to 72 and copies from 1 to 40".into());
        }
        Ok(())
    }
}
impl Drawing {
    pub fn check(&self) -> Result<(), String> {
        paint(&self.paint)?;
        if !DRAWINGS.iter().any(|b| b.0 == self.kind) {
            return Err(format!(
                "there is no drawing '{}'. There are: {}",
                self.kind,
                names(&DRAWINGS)
            ));
        }
        if !(0.6..=20.0).contains(&self.scale)
            || !(0.02..=1.0).contains(&self.wide)
            || !(0.0..=10.0).contains(&self.margin)
        {
            return Err("a drawing has scale from 0.6 to 20 cm, wide from 0.02 to 1 and margin from 0 to 10".into());
        }
        Ok(())
    }
}

/// Where things are carved: how high the surface is at a place, and how far inside the edge that place is, below 0 outside.
pub(super) struct Carver<'a> {
    pub high: &'a dyn Fn(Vec2) -> f32,
    pub deep: &'a dyn Fn(Vec2) -> f32,
    /// The paint of the form itself, for the sides of grooves.
    pub own: &'a str,
    pub out: Vec<(String, Faces)>,
}

const LOW: f32 = 0.018;
const TOP: f32 = 0.034;

impl Carver<'_> {
    fn add(&mut self, paint: &str, p: [Vec3; 3], n: [Vec3; 3]) {
        let list = match self.out.iter().position(|o| o.0 == paint) {
            Some(i) => &mut self.out[i].1,
            None => {
                self.out.push((paint.into(), vec![]));
                &mut self.out.last_mut().unwrap().1
            }
        };
        // Seen from outside, whichever way the corners were given.
        if (p[1] - p[0]).cross(p[2] - p[0]).z < 0.0 {
            list.push(([p[0], p[2], p[1]], [n[0], n[2], n[1]]))
        } else {
            list.push((p, n))
        }
    }
    fn on(&self, p: Vec2, up: f32) -> Vec3 {
        p.extend((self.high)(p) + up)
    }
    fn face(&mut self, paint: &str, p: &[(Vec2, f32)]) {
        let q: Vec<Vec3> = p.iter().map(|(p, up)| self.on(*p, *up)).collect();
        let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Z);
        let n = if n.z < 0.0 { -n } else { n };
        for i in 1..q.len() - 1 {
            self.add(paint, [q[0], q[i], q[i + 1]], [n; 3]);
        }
    }
    /// A ring of faces between two outlines with as many corners.
    fn between(&mut self, paint: &str, a: &[Vec2], ua: f32, b: &[Vec2], ub: f32) {
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            self.face(paint, &[(a[i], ua), (a[j], ua), (b[j], ub), (b[i], ub)]);
        }
    }
    fn slope(&self, p: Vec2) -> Vec3 {
        let h = |d: Vec2| (self.high)(p + d * 0.05) - (self.high)(p - d * 0.05);
        Vec3::new(-h(Vec2::X) / 0.1, -h(Vec2::Y) / 0.1, 1.0).normalize()
    }

    /// A raised or engraved line. Level ground needs few points.
    pub fn line(
        &mut self,
        name: &str,
        path: &[Vec2],
        wide: f32,
        sunk: bool,
        closed: bool,
        pointed: bool,
    ) {
        let own = self.own.to_string();
        self.groove(name, &own, path, wide, sunk, closed, pointed);
    }
    /// The sides of an engraved line are in the paint `own`.
    #[allow(clippy::too_many_arguments)]
    fn groove(
        &mut self,
        name: &str,
        own: &str,
        path: &[Vec2],
        wide: f32,
        sunk: bool,
        closed: bool,
        pointed: bool,
    ) {
        let mut all: Vec<Vec2> = vec![];
        let count = path.len();
        for i in 0..if closed { count } else { count - 1 } {
            let (a, b) = (path[i], path[(i + 1) % count]);
            // Finer where the ground isn't level.
            let bent = (1..8).any(|k| {
                let t = k as f32 / 8.0;
                ((self.high)(a.lerp(b, t)) - (self.high)(a) * (1.0 - t) - (self.high)(b) * t).abs()
                    > 0.01
            });
            let parts = (a.distance(b) / if bent { 0.16 } else { 1.4 })
                .ceil()
                .max(1.0) as usize;
            all.extend((0..parts).map(|k| a.lerp(b, k as f32 / parts as f32)));
        }
        if !closed {
            all.push(path[count - 1]);
        }
        let n = all.len();
        if n < 2 {
            return;
        }
        let rows: Vec<([Vec3; 4], Vec3, Vec3)> = (0..n)
            .map(|i| {
                let before = if i > 0 {
                    all[i] - all[i - 1]
                } else if closed {
                    all[0] - all[n - 1]
                } else {
                    all[1] - all[0]
                }
                .normalize_or(Vec2::X);
                let after = if i + 1 < n {
                    all[i + 1] - all[i]
                } else if closed {
                    all[0] - all[n - 1]
                } else {
                    before
                }
                .normalize_or(Vec2::X);
                let side = (before + after).normalize_or(after).perp();
                let w = wide * 0.5 / side.dot(after.perp()).max(0.5)
                    * if pointed && !closed && (i == 0 || i == n - 1) {
                        0.1
                    } else {
                        1.0
                    };
                let (edge, mid) = if sunk {
                    (TOP, LOW)
                } else {
                    (LOW * 0.3, TOP + wide * 0.22)
                };
                let p = all[i];
                (
                    [
                        self.on(p + side * w, edge),
                        self.on(p + side * w * 0.42, mid),
                        self.on(p - side * w * 0.42, mid),
                        self.on(p - side * w, edge),
                    ],
                    self.slope(p),
                    side.extend(0.0),
                )
            })
            .collect();
        for i in 0..if closed { n } else { n - 1 } {
            let (a, b) = (&rows[i], &rows[(i + 1) % n]);
            let tilt = if sunk {
                [-1.1, 0.0, 1.1]
            } else {
                [1.2, 0.0, -1.2]
            };
            for k in 0..3 {
                let (na, nb) = (
                    (a.1 + a.2 * tilt[k]).normalize(),
                    (b.1 + b.2 * tilt[k]).normalize(),
                );
                let paint = if sunk && k != 1 { own } else { name };
                self.add(paint, [a.0[k], b.0[k], b.0[k + 1]], [na, nb, nb]);
                self.add(paint, [a.0[k], b.0[k + 1], a.0[k + 1]], [na, nb, na]);
            }
        }
    }

    pub fn seam(&mut self, s: &Seam, loops: &[Vec<Vec2>]) {
        for l in loops {
            let n = l.len();
            let inside: Vec<Option<Vec2>> = (0..n)
                .map(|i| {
                    let (a, b, c) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n]);
                    let (p, q) = (
                        (b - a).normalize_or_zero().perp(),
                        (c - b).normalize_or_zero().perp(),
                    );
                    let way = (p + q).normalize_or(p);
                    let at = b + way * s.at / way.dot(p).max(0.3);
                    ((self.deep)(at) > s.at * 0.96 - 0.01).then_some(at)
                })
                .collect();
            if inside.iter().all(Option::is_some) {
                let all: Vec<Vec2> = inside.into_iter().flatten().collect();
                self.line(&s.paint, &all, s.wide, s.sunk, true, false);
                continue;
            }
            // Runs between places where the form is too narrow.
            let start = inside.iter().position(Option::is_none).unwrap_or(0);
            let mut run: Vec<Vec2> = vec![];
            for k in 0..=n {
                match inside[(start + k) % n] {
                    Some(p) if k < n => run.push(p),
                    _ => {
                        if run.len() > 1
                            && run.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
                                > s.wide * 6.0
                        {
                            self.line(&s.paint, &run, s.wide, s.sunk, false, true);
                        }
                        run.clear();
                    }
                }
            }
        }
    }

    pub fn bit(&mut self, b: &Bit, at: impl Fn(Vec2) -> Vec2) {
        for k in 0..b.copies {
            let (c, turn) = if b.around > 0.0 {
                let a = (b.turn / 360.0 + k as f32 / b.copies as f32) * TAU;
                (at(b.at.into()) + Vec2::from_angle(a) * b.around, a)
            } else {
                (
                    at(Vec2::from(b.at) + Vec2::from(b.step) * k as f32),
                    b.turn.to_radians(),
                )
            };
            // What doesn't fit on the form any more is left out.
            if (self.deep)(c) > 0.06 {
                self.one(b, c, turn, k);
            }
        }
    }
    fn one(&mut self, b: &Bit, c: Vec2, turn: f32, number: u32) {
        let (r, w) = (b.size * 0.5, b.wide);
        let name = b.paint.as_str();
        let to = |p: Vec2| c + Vec2::from_angle(turn).rotate(p);
        let round = |r: f32, n: usize| -> Vec<Vec2> {
            (0..n)
                .map(|i| to(Vec2::from_angle(i as f32 / n as f32 * TAU) * r))
                .collect()
        };
        let boxed = |x: f32, y: f32| -> Vec<Vec2> {
            let e = y.min(x) * 0.35;
            [
                (-x + e, -y),
                (x - e, -y),
                (x, -y + e),
                (x, y - e),
                (x - e, y),
                (-x + e, y),
                (-x, y - e),
                (-x, -y + e),
            ]
            .map(|p| to(p.into()))
            .to_vec()
        };
        // A dark line around what sits on the surface, as if it cast a small shadow.
        let up = (b.size * 0.16).clamp(0.05, 0.16);
        match b.kind.as_str() {
            "screw" | "bolt" => {
                let n = if b.kind == "bolt" { 6 } else { 14 };
                let (rim, a, t) = (round(r * 1.22, n), round(r, n), round(r * 0.78, n));
                self.between("dark", &rim, LOW, &a, LOW);
                self.between(name, &a, LOW, &t, up);
                self.face(name, &t.iter().map(|p| (*p, up)).collect::<Vec<_>>());
                if n == 14 {
                    let s = [(-0.62, -0.1), (0.62, -0.1), (0.62, 0.1), (-0.62, 0.1)]
                        .map(|p| (to(Vec2::from(p) * r), up + 0.012));
                    self.face("dark", &s);
                } else {
                    let s: Vec<(Vec2, f32)> = round(r * 0.36, 8)
                        .into_iter()
                        .map(|p| (p, up + 0.012))
                        .collect();
                    self.face("dark", &s);
                }
            }
            "dome" => {
                let n = if r > 0.5 { 20 } else { 12 };
                let steps = if r > 0.5 { 5 } else { 3 };
                let high = self.on(c, 0.0).z;
                let p = |i: usize, k: usize| {
                    let (a, t) = (
                        i as f32 / n as f32 * TAU,
                        k as f32 / steps as f32 * TAU * 0.25,
                    );
                    let n = (Vec2::from_angle(a) * t.cos()).extend(t.sin());
                    ((n * r * Vec3::new(1.0, 1.0, 0.75)) + c.extend(high), n)
                };
                for i in 0..n {
                    for k in 0..steps {
                        let q = [p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)];
                        self.add(name, [q[0].0, q[1].0, q[2].0], [q[0].1, q[1].1, q[2].1]);
                        if k + 1 < steps {
                            self.add(name, [q[0].0, q[2].0, q[3].0], [q[0].1, q[2].1, q[3].1]);
                        }
                    }
                }
            }
            "ring" => self.line(
                name,
                &round(r, ((r * 18.0) as usize).clamp(14, 56)),
                w,
                false,
                true,
                false,
            ),
            "ticks" => {
                for i in 0..b.count {
                    let way = Vec2::from_angle(i as f32 / b.count as f32 * TAU);
                    let long = if i % 6 == 0 { 2.0 } else { 1.0 };
                    let t = (r * 6.0 / b.count as f32 * 0.16).clamp(0.02, 0.07)
                        * if i % 6 == 0 { 1.5 } else { 1.0 };
                    let (p, q) = (way * r, way * (r - w * long));
                    let s = way.perp() * t;
                    self.face(
                        name,
                        &[
                            (to(p + s), TOP),
                            (to(q + s), TOP),
                            (to(q - s), TOP),
                            (to(p - s), TOP),
                        ],
                    );
                }
            }
            "vent" => {
                let half = (r - w * 0.2).max(w * 0.3);
                self.groove(
                    "dark",
                    name,
                    &[
                        to(vec2(-half, 0.0)),
                        to(vec2(-half * 0.9, 0.0)),
                        to(vec2(half * 0.9, 0.0)),
                        to(vec2(half, 0.0)),
                    ],
                    w,
                    true,
                    false,
                    false,
                );
            }
            "plate" | "bar" => {
                let e = (w * 0.3).min(0.16);
                let (rim, a, t) = (
                    boxed(r + 0.07, w * 0.5 + 0.07),
                    boxed(r, w * 0.5),
                    boxed(r - e, w * 0.5 - e),
                );
                let up = if b.kind == "bar" {
                    (w * 0.5).min(0.35)
                } else {
                    0.11
                };
                self.between("dark", &rim, LOW, &a, LOW);
                self.between(name, &a, LOW, &t, up);
                self.face(name, &t.iter().map(|p| (*p, up)).collect::<Vec<_>>());
            }
            "star" | "sun" => {
                let n = if b.kind == "star" {
                    4
                } else {
                    b.count.max(3) as usize
                };
                let (slim, up) = (if n == 4 { 0.24 } else { 0.55 }, (r * 0.3).min(0.35));
                let middle = (c, up);
                for i in 0..n {
                    let a = |k: f32| (i as f32 + k) / n as f32 * TAU;
                    let (tip, left, right) = (
                        to(Vec2::from_angle(a(0.0)) * r),
                        to(Vec2::from_angle(a(0.5)) * r * slim),
                        to(Vec2::from_angle(a(-0.5)) * r * slim),
                    );
                    self.face(name, &[middle, (tip, LOW), (left, LOW)]);
                    self.face(name, &[middle, (tip, LOW), (right, LOW)]);
                }
            }
            "moon" => {
                let n = 16;
                let at = |i: usize, k: f32| {
                    let a = (0.5 + i as f32 / n as f32) * TAU * 0.5;
                    let (o, q) = (
                        Vec2::from_angle(a) * r,
                        vec2(0.0, 0.0) + vec2(a.cos() * 0.45 + 0.0, a.sin()) * r,
                    );
                    to(o.lerp(q, k))
                };
                for i in 0..n {
                    self.face(
                        name,
                        &[
                            (at(i, 0.0), LOW),
                            (at(i + 1, 0.0), LOW),
                            (at(i + 1, 0.5), 0.12),
                            (at(i, 0.5), 0.12),
                        ],
                    );
                    self.face(
                        name,
                        &[
                            (at(i, 0.5), 0.12),
                            (at(i + 1, 0.5), 0.12),
                            (at(i + 1, 1.0), LOW),
                            (at(i, 1.0), LOW),
                        ],
                    );
                }
            }
            "drop" => {
                let (tip, back) = (to(vec2(r, 0.0)), to(vec2(-r, 0.0)));
                let ridge = (to(vec2(-r * 0.35, 0.0)), (w * 0.3).min(0.3));
                for s in [-0.5, 0.5] {
                    let (a, e) = (to(vec2(-r * 0.3, w * s)), to(vec2(-r * 0.8, w * s * 0.7)));
                    self.face(name, &[ridge, (tip, LOW), (a, LOW)]);
                    self.face(name, &[ridge, (a, LOW), (e, LOW)]);
                    self.face(name, &[ridge, (e, LOW), (back, LOW)]);
                }
            }
            "knurl" => {
                let cell = 0.34;
                let (nx, ny) = (
                    (b.size / cell).round().max(1.0) as i32,
                    (w / cell).round().max(1.0) as i32,
                );
                for i in 0..nx {
                    for j in 0..ny {
                        let m = vec2(
                            (i as f32 + 0.5 + 0.5 * (j % 2) as f32 - nx as f32 * 0.5) * cell,
                            (j as f32 + 0.5 - ny as f32 * 0.5) * cell,
                        );
                        let q = [
                            vec2(0.52, 0.0),
                            vec2(0.0, 0.52),
                            vec2(-0.52, 0.0),
                            vec2(0.0, -0.52),
                        ]
                        .map(|d| to(m + d * cell * 0.95));
                        if q.iter().any(|p| (self.deep)(*p) < 0.0) {
                            continue;
                        }
                        for k in 0..4 {
                            self.face(
                                name,
                                &[
                                    (to(m), 0.12),
                                    (q[k], LOW * 0.5),
                                    (q[(k + 1) % 4], LOW * 0.5),
                                ],
                            );
                        }
                    }
                }
            }
            "signs" => {
                // Two or three strokes each, on a small grid.
                let grid = [
                    vec2(0.0, 0.0),
                    vec2(0.3, 0.0),
                    vec2(0.6, 0.0),
                    vec2(0.0, 0.5),
                    vec2(0.3, 0.5),
                    vec2(0.6, 0.5),
                    vec2(0.0, 1.0),
                    vec2(0.3, 1.0),
                    vec2(0.6, 1.0),
                ];
                for i in 0..b.count {
                    let pick = |k: i32| {
                        (luck(
                            i as i32 * 37
                                + k * 911
                                + number as i32 * 7001
                                + (b.at[0] * 10.0) as i32,
                        ) * 8.99) as usize
                    };
                    for s in 0..3 {
                        let (p, mut q) = (pick(s), pick(s + 20));
                        if p == q {
                            q = (q + 4) % 9;
                        }
                        let by = vec2(i as f32 * 0.95, -0.5);
                        let (p, q) = (to((grid[p] + by) * b.size), to((grid[q] + by) * b.size));
                        let side = (q - p).normalize_or(Vec2::X).perp() * b.size * 0.1;
                        self.face(
                            name,
                            &[
                                (p + side, TOP),
                                (q + side, TOP),
                                (q - side, TOP),
                                (p - side, TOP),
                            ],
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pub fn drawing(&mut self, d: &Drawing, low: Vec2, high: Vec2) {
        let seed = d.seed as i32 * 7919;
        let room = |c: &Self, p: Vec2, more: f32| (c.deep)(p) > d.margin + more;
        // Places spread over the form, none too near to another one.
        let mut spots: Vec<Vec2> = vec![];
        let tries = (((high.x - low.x) * (high.y - low.y) / (d.scale * d.scale) * 24.0) as i32)
            .clamp(40, 3000);
        for i in 0..tries {
            let p = low + (high - low) * vec2(luck(seed + i * 2), luck(seed + i * 2 + 1));
            if room(self, p, 0.0) && spots.iter().all(|s| s.distance(p) > d.scale * 0.72) {
                spots.push(p);
            }
        }
        // A straight or bent line, as far as there is room for it.
        let run = |c: &mut Self, all: &[Vec2], wide: f32| {
            let free: Vec<bool> = all.iter().map(|p| room(c, *p, -0.1)).collect();
            for part in all
                .iter()
                .copied()
                .zip(free)
                .collect::<Vec<_>>()
                .split(|p| !p.1)
                .filter(|r| r.len() > 1)
            {
                let part: Vec<Vec2> = part.iter().map(|p| p.0).collect();
                c.line(&d.paint, &part, wide, true, false, true);
            }
        };
        match d.kind.as_str() {
            "stars" => {
                // Orbits around a place below the form.
                let centre = vec2(
                    low.x + (high.x - low.x) * (0.25 + 0.5 * luck(seed + 9001)),
                    low.y - (high.y - low.y) * 0.9,
                );
                let first = centre.distance(vec2(centre.x, (low.y + high.y) * 0.5));
                for (i, more) in [(0, -0.9), (1, 0.0), (2, 0.28)] {
                    let r = first + more * d.scale;
                    let arc: Vec<Vec2> = (0..=160)
                        .map(|k| centre + Vec2::from_angle(k as f32 / 160.0 * TAU * 0.5) * r)
                        .collect();
                    run(self, &arc, d.wide * if i == 1 { 1.3 } else { 0.7 });
                    for p in arc
                        .iter()
                        .skip(7 + i * 5)
                        .step_by(31)
                        .filter(|p| room(self, **p, 0.3))
                        .copied()
                        .collect::<Vec<_>>()
                    {
                        let size = d.scale * (0.14 + 0.1 * luck((p.x * 91.0) as i32));
                        self.one(
                            &Bit {
                                kind: "ring".into(),
                                paint: d.paint.clone(),
                                size: size * 2.0,
                                wide: d.wide * 0.9,
                                ..Default::default()
                            },
                            p,
                            0.0,
                            0,
                        );
                        self.one(
                            &Bit {
                                kind: "dome".into(),
                                paint: d.paint.clone(),
                                size,
                                ..Default::default()
                            },
                            p,
                            0.0,
                            0,
                        );
                    }
                }
                let mut joined: Vec<(usize, usize)> = vec![];
                for i in 0..spots.len() {
                    let mut near: Vec<usize> = (0..spots.len()).filter(|j| *j != i).collect();
                    near.sort_by(|a, b| {
                        spots[*a]
                            .distance(spots[i])
                            .total_cmp(&spots[*b].distance(spots[i]))
                    });
                    for j in near
                        .into_iter()
                        .take(1 + (luck(seed + 300 + i as i32) > 0.6) as usize)
                    {
                        let pair = (i.min(j), i.max(j));
                        let (a, b) = (spots[pair.0], spots[pair.1]);
                        if joined.contains(&pair)
                            || a.distance(b) > d.scale * 1.9
                            || !(1..8).all(|k| room(self, a.lerp(b, k as f32 / 8.0), -0.2))
                        {
                            continue;
                        }
                        joined.push(pair);
                        let way = (b - a).normalize() * d.scale * 0.2;
                        self.line(&d.paint, &[a + way, b - way], d.wide, true, false, false);
                    }
                }
                for (i, p) in spots.iter().enumerate() {
                    let big = luck(seed + 700 + i as i32);
                    let bit = Bit {
                        kind: if big > 0.35 { "star" } else { "dome" }.into(),
                        paint: d.paint.clone(),
                        size: d.scale * if big > 0.35 { 0.2 + 0.36 * big } else { 0.14 },
                        ..Default::default()
                    };
                    self.one(&bit, *p, TAU * 0.25, 0);
                }
            }
            "circuit" => {
                for (i, p) in spots.iter().enumerate() {
                    let r = |k: i32| luck(seed + i as i32 * 13 + k);
                    let long = d.scale * (1.2 + 2.0 * r(1));
                    let way = if r(2) > 0.5 { 1.0 } else { -1.0 };
                    let turn = d.scale * 0.45 * if r(3) > 0.5 { 1.0 } else { -1.0 };
                    let corners = [
                        *p,
                        *p + vec2(long * 0.5 * way, 0.0),
                        *p + vec2((long * 0.5 + turn.abs()) * way, turn),
                        *p + vec2((long + turn.abs()) * way, turn),
                    ];
                    let mut all = vec![];
                    for w in corners.windows(2) {
                        all.extend((0..8).map(|k| w[0].lerp(w[1], k as f32 / 8.0)));
                    }
                    run(self, &all, d.wide);
                    self.one(
                        &Bit {
                            kind: "ring".into(),
                            paint: d.paint.clone(),
                            size: d.scale * 0.24,
                            wide: d.wide,
                            ..Default::default()
                        },
                        *p,
                        0.0,
                        0,
                    );
                }
            }
            "vines" => {
                for (i, p) in spots.iter().enumerate() {
                    let r = |k: i32| luck(seed + i as i32 * 13 + k);
                    let (mut at, mut a, hand) =
                        (*p, (r(1) - 0.5) * 1.2, if i % 2 == 0 { 1.0 } else { -1.0 });
                    let mut all = vec![];
                    for k in 0..26 {
                        all.push(at);
                        at += Vec2::from_angle(a) * d.scale * (0.11 - 0.0028 * k as f32);
                        a += hand * 0.022 * k as f32;
                        if k % 7 == 3 && room(self, at, 0.1) {
                            self.one(
                                &Bit {
                                    kind: "drop".into(),
                                    paint: d.paint.clone(),
                                    size: d.scale * 0.34,
                                    wide: d.scale * 0.15,
                                    ..Default::default()
                                },
                                at - Vec2::from_angle(a + hand * 1.5) * d.scale * 0.18,
                                a - hand * 1.9,
                                0,
                            );
                        }
                    }
                    run(self, &all, d.wide * 1.2);
                }
            }
            _ => {
                for (i, p) in spots.iter().enumerate() {
                    let r = |k: i32| luck(seed + i as i32 * 131 + k);
                    for branch in 0..3 {
                        let (mut at, mut a) = (*p, (branch as f32 / 3.0 + r(branch) * 0.25) * TAU);
                        let mut all = vec![at];
                        for k in 0..5 {
                            a += (r(10 + k + branch * 7) - 0.5) * 1.5;
                            at += Vec2::from_angle(a) * d.scale * (0.24 - 0.03 * k as f32);
                            all.push(at);
                        }
                        run(self, &all, d.wide * (1.3 - 0.3 * branch as f32));
                    }
                }
            }
        }
    }
}

pub fn guide() -> String {
    let list = |all: &[(&str, &str)]| {
        all.iter()
            .map(|(n, a)| format!("               {n:<8} {a}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "    seams    lines along its edge, each this far inside: [{{\"at\": 0.9, \"paint\": \"dark\", \"wide\": 0.12, \"sunk\": true}}]. One where the slant ends, in a bright metal and not sunk, makes an edge crisp
    bits     small things on it, up to {MAX_BITS}. These and seams are what makes a weapon look finished: a few screws, vents and signs in groups, with calm places between them
             {{\"kind\": \"vent\", \"at\": [20, 9], \"size\": 2, \"wide\": 0.4, \"paint\": \"metal\", \"turn\": 20, \"copies\": 4, \"step\": [1.2, 0]}}. `around`: 2 puts the copies in a circle this large
{}
    drawing  fills the form with something engraved: {{\"kind\": \"stars\", \"paint\": \"accent\", \"scale\": 2.2, \"wide\": 0.08, \"margin\": 1.2, \"seed\": 1}}
{}",
        list(&BITS),
        list(&DRAWINGS)
    )
}

//! Hands with bones, which take hold of whatever is in them. `glove.rs` makes their shape once, half open. Here are the bones in it,
//! the poses that they know, and how fingers close around a weapon until they touch it.
//!
//! A hand has a space of its own in centimetres: x along the fingers, y from the small finger to the index finger, and z to its back.
//! All numbers are those of a right hand. The left one is the same with z turned around.

use super::{Bench, Part, glove};
use crate::assets::{Model, Tri};
use crate::kit::Maker;
use crate::rig::{Bone, Place, Raw, Rig, Share};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3, vec3};
use rapier3d::parry::{query, shape::{Segment, TriMesh}};
use rapier3d::prelude::Pose as At;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};

pub const BONES: [&str; 16] = [
    "palm", "index 1", "index 2", "index 3", "middle 1", "middle 2", "middle 3", "ring 1", "ring 2", "ring 3", "small 1", "small 2", "small 3", "thumb 1", "thumb 2", "thumb 3",
];
/// Where each finger begins, how long its parts are, and how thick it is.
const DIGITS: [(Vec3, [f32; 3], f32); 5] = [
    (vec3(0.5, 2.5, 2.35), [3.9, 2.5, 2.0], 0.93),
    (vec3(0.8, 0.55, 2.45), [4.3, 2.8, 2.1], 0.96),
    (vec3(0.5, -1.4, 2.4), [4.0, 2.6, 2.1], 0.92),
    (vec3(-0.1, -3.25, 2.2), [3.2, 2.0, 1.9], 0.82),
    (vec3(-3.3, 2.5, 0.7), [2.7, 2.3, 2.0], 1.06),
];
pub const WRIST: Vec3 = vec3(-5.0, -1.2, 0.9);
/// Half of what the palm is made for. It moves away from thicker things.
const USUAL: f32 = 1.45;

/// How far each finger is bent at its joints and turned to the index finger's side, in degrees. And the thumb: where its first bone points,
/// where its pad looks, and how far its other joints are bent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    fingers: [[f32; 4]; 4],
    thumb: (Vec3, Vec3, f32, f32),
}

const fn pose(fingers: [[f32; 4]; 4], dir: [f32; 3], pad: [f32; 3], a: f32, b: f32) -> Pose {
    Pose { fingers, thumb: (Vec3::from_array(dir), Vec3::from_array(pad), a, b) }
}
const HALF: Pose = pose([[22.0, 26.0, 16.0, 5.0], [22.0, 26.0, 16.0, 1.0], [22.0, 26.0, 16.0, -3.0], [22.0, 26.0, 16.0, -8.0]], [0.62, 0.66, -0.42], [0.5, -0.5, -0.5], 12.0, 12.0);
const FIST: [f32; 4] = [82.0, 98.0, 58.0, 0.0];
const OVER: ([f32; 3], [f32; 3]) = ([0.45, 0.1, -0.9], [0.25, -0.95, 0.1]);

/// Poses that are worked out for each weapon.
pub const HOLDS: [(&str, &str); 4] = [
    ("grip", "closed around the weapon"),
    ("ready", "the same with the index finger along its side"),
    ("pull", "the same with the trigger pulled"),
    ("loose", "open just as far as it takes to let go or to catch. Give it a sixth of a second before the weapon leaves, and after it is back"),
];

/// The poses that every hand knows, next to those that fit what it holds.
pub const POSES: [(&str, &str, Pose); 9] = [
    ("half", "relaxed and half open", HALF),
    ("open", "wide open, as when something is let go or caught", pose([[-6.0, 10.0, 6.0, 9.0], [-4.0, 9.0, 6.0, 1.0], [-4.0, 11.0, 7.0, -7.0], [-4.0, 13.0, 8.0, -16.0]], [0.42, 0.9, -0.1], [0.7, -0.4, -0.6], 4.0, 2.0)),
    ("flat", "a flat palm with the fingers together, for something that lies on it", pose([[4.0, 6.0, 4.0, 0.0], [4.0, 6.0, 4.0, 0.0], [5.0, 7.0, 4.0, 0.0], [7.0, 8.0, 5.0, 0.0]], [0.75, 0.62, 0.0], [0.6, -0.6, -0.5], 6.0, 4.0)),
    ("cup", "fingers curled a little, to catch something from below", pose([[34.0, 30.0, 18.0, 5.0], [36.0, 32.0, 20.0, 0.0], [38.0, 32.0, 20.0, -4.0], [40.0, 32.0, 20.0, -9.0]], [0.5, 0.62, -0.62], [0.4, -0.7, -0.3], 14.0, 12.0)),
    ("fist", "closed", pose([FIST; 4], OVER.0, OVER.1, 40.0, 45.0)),
    ("hook", "the index finger stands out of the fist to the side of the palm, and something spins around it", pose([[86.0, 6.0, 4.0, 0.0], [82.0, 102.0, 62.0, 0.0], [84.0, 102.0, 62.0, 0.0], [84.0, 102.0, 62.0, 0.0]], [0.55, 0.8, 0.05], [0.6, -0.5, -0.5], 14.0, 10.0)),
    ("point", "the index finger is straight, the others are closed", pose([[2.0, 5.0, 4.0, 0.0], FIST, FIST, FIST], OVER.0, OVER.1, 40.0, 45.0)),
    ("pinch", "index finger and thumb meet, the others stand off", pose([[52.0, 48.0, 28.0, 0.0], [34.0, 34.0, 20.0, -2.0], [24.0, 30.0, 18.0, -6.0], [16.0, 26.0, 16.0, -12.0]], [0.72, 0.28, -0.63], [0.55, 0.0, 0.6], 8.0, 14.0)),
    ("two", "two fingers stretched, as a sign", pose([[0.0, 4.0, 3.0, 7.0], [0.0, 4.0, 3.0, -6.0], FIST, FIST], OVER.0, OVER.1, 40.0, 45.0)),
];

impl Pose {
    /// How each bone is turned, seen from the one before.
    fn turns(&self) -> [Quat; 15] {
        std::array::from_fn(|i| {
            let (f, k) = (i / 3, i % 3);
            if f < 4 {
                let [a, b, c, side] = self.fingers[f].map(f32::to_radians);
                return match k {
                    0 => Quat::from_rotation_y(a) * Quat::from_rotation_z(side),
                    1 => Quat::from_rotation_y(b),
                    _ => Quat::from_rotation_y(c),
                };
            }
            let (dir, pad, a, b) = self.thumb;
            match k {
                0 => {
                    let x = dir.normalize_or(Vec3::X);
                    let z = -(pad - x * pad.dot(x)).normalize_or(x.any_orthonormal_vector());
                    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
                }
                1 => Quat::from_rotation_y(a.to_radians()),
                _ => Quat::from_rotation_y(b.to_radians()),
            }
        })
    }
    /// Where the joints and the tip of a finger are.
    fn joints(&self, digit: usize) -> [Vec3; 4] {
        joints(&self.turns(), digit)
    }
    /// What `o:bend` in a script takes: pitch, yaw and roll of every bone.
    fn list(&self, side: f32) -> Value {
        let (rest, now) = (HALF.turns(), self.turns());
        let all = (0..15).map(|i| {
            let (y, x, z) = mirrored(rest[i].inverse() * now[i], side).to_euler(EulerRot::YXZ);
            (BONES[i + 1].to_string(), json!([x, y, z].map(|v| (v.to_degrees() as f64 * 10.0).round() / 10.0)))
        });
        Value::Object(all.collect())
    }
}

fn mirrored(q: Quat, side: f32) -> Quat {
    if side > 0.0 { q } else { Quat::from_xyzw(-q.x, -q.y, q.z, q.w) }
}
fn joints(turns: &[Quat; 15], digit: usize) -> [Vec3; 4] {
    let (from, long, _) = DIGITS[digit];
    let (mut at, mut turn, mut all) = (from, Quat::IDENTITY, [from; 4]);
    for k in 0..3 {
        turn *= turns[digit * 3 + k];
        at += turn * Vec3::X * long[k];
        all[k + 1] = at;
    }
    all
}
fn thick(digit: usize, joint: usize) -> f32 {
    DIGITS[digit].2 * (1.0 - 0.2 * joint as f32 / 3.0)
}

/// Every bone of a hand as a stick: which bone carries it, both ends seen from there, and its thickness. In centimetres.
pub fn bones(side: f32) -> impl Iterator<Item = (usize, Vec3, Vec3, f32)> {
    let flip = move |v: Vec3| vec3(v.x, v.y, v.z * side);
    let fingers = (0..15).map(|i| (i + 1, Vec3::ZERO, Vec3::X * DIGITS[i / 3].1[i % 3], (thick(i / 3, i % 3) + thick(i / 3, i % 3 + 1)) * 0.5));
    let palm = (0..4).map(move |i| { let k = DIGITS[i].0; (0, flip(vec3(-4.3, k.y * 0.62 - 0.3, USUAL * 0.55 + 1.0)), flip(k), 1.1) });
    fingers.chain(palm).chain([(0, flip(WRIST + vec3(0.7, -0.5, 0.0)), flip(vec3(-2.6, -2.6, USUAL * 0.5 + 0.5)), 1.3)])
}

/// All poses for both hands, for scripts.
pub fn poses() -> &'static Value {
    static ALL: OnceLock<Value> = OnceLock::new();
    ALL.get_or_init(|| {
        let of = |side: f32| Value::Object(POSES.iter().map(|(n, _, p)| (n.to_string(), p.list(side))).collect());
        json!({ "right": of(1.0), "left": of(-1.0) })
    })
}

/// Where a hand is on the bench of a weapon, in centimetres.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub at: Vec3,
    pub rot: Quat,
    pub side: f32,
    /// What the thumb wants to reach.
    along: bool,
}
impl Seat {
    /// A hand around something this thick.
    pub fn around(at: Vec3, rot: Quat, side: f32, thick: f32) -> Self {
        Self { at: at + rot * Vec3::Z * side * (thick * 0.5 - USUAL), rot, side, along: at.x > 15.0 }
    }
    pub fn to_json(self) -> Value {
        let r = |v: f32| (v as f64 * 1000.0).round() / 1000.0 + 0.0;
        json!([r(self.at.x), r(self.at.y), r(self.at.z), r(self.rot.x), r(self.rot.y), r(self.rot.z), r(self.rot.w), if self.along { 1 } else { 0 }])
    }
    pub fn read(v: &Value, side: f32) -> Option<Self> {
        let n: Vec<f32> = v.as_array()?.iter().filter_map(|v| v.as_f64().map(|v| v as f32)).collect();
        let n: [f32; 8] = n.try_into().ok()?;
        Some(Self { at: vec3(n[0], n[1], n[2]), rot: Quat::from_xyzw(n[3], n[4], n[5], n[6]).normalize(), side, along: n[7] > 0.5 })
    }
    /// From the hand to the bench. The left hand lies there turned around.
    fn matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rot, self.at) * Mat4::from_scale(vec3(1.0, 1.0, self.side))
    }
    pub fn wrist(&self) -> Vec3 {
        self.matrix().transform_point3(WRIST)
    }
}

/// What is made once for each side, with this colour where the weapon's own accent belongs.
const ACCENT: u32 = 0x01fe02;
fn shape(arm: bool, side: f32) -> &'static [Tri] {
    static ALL: [OnceLock<Vec<Tri>>; 4] = [const { OnceLock::new() }; 4];
    ALL[arm as usize * 2 + (side < 0.0) as usize].get_or_init(|| {
        let c = glove::Colors { glove: 0x3a3f4a, guard: 0x6a7180, accent: ACCENT, dark: 0x22252d, cloth: 0x39404d };
        let mut m = Maker::new(7, 1);
        if arm {
            glove::sleeve(&mut m, Vec3::ZERO, Vec3::NEG_X, vec3(0.0, 1.0, side * 0.5), &c);
        } else {
            let flip = |v: Vec3| vec3(v.x, v.y, v.z * side);
            let path = |i: usize| HALF.joints(i).map(flip).to_vec();
            glove::hand(&mut m, side, USUAL, &[path(0), path(1), path(2), path(3)], &path(4), flip(WRIST), Vec3::NEG_X, &c);
        }
        m.tris
    })
}

impl Bench {
    /// A gloved hand that holds something, and the arm behind it.
    pub(super) fn seat(&mut self, seat: Seat) {
        let right = seat.side > 0.0;
        let (hand, arm) = if right { (Part::Hands, Part::Arm) } else { (Part::Left, Part::LeftArm) };
        self.points.push((if right { "palm_right" } else { "palm_left" }, seat.to_json()));
        let w = seat.wrist();
        self.point(if right { "wrist_right" } else { "wrist_left" }, w.x, w.y, w.z);
        for (part, is_arm) in [(hand, false), (arm, true)] {
            if self.want != Some(part) {
                continue;
            }
            let way = if is_arm { Mat4::IDENTITY } else { Mat4::from_rotation_translation(seat.rot, seat.at) };
            let way = bench() * way;
            let turn = way.to_scale_rotation_translation().1;
            let accent = self.f.accent;
            self.m.tris.extend(shape(is_arm, seat.side).iter().map(|t| Tri {
                pos: t.pos.map(|p| way.transform_point3(p)),
                normal: t.normal.map(|n| turn * n),
                part: if t.part & 0xff_ffff == ACCENT { t.part & !0xff_ffff | accent } else { t.part },
                grain: turn * t.grain,
            }));
            if !is_arm {
                self.bones = Some(seat);
            }
        }
    }
}

/// From the bench to the model, in metres.
fn bench() -> Mat4 {
    Mat4::from_quat(super::turn()) * Mat4::from_scale(Vec3::splat(0.01))
}

fn soft(x: f32, half: f32) -> f32 {
    let t = (x / half * 0.5 + 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which bones move a place on the hand, as it was made.
fn share(p: Vec3, paths: &[[Vec3; 4]; 5]) -> Share {
    let far = |d: usize| (0..3).map(|k| {
        let (a, b) = (paths[d][k], paths[d][k + 1]);
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * t) - thick(d, k)
    }).fold(f32::MAX, f32::min);
    let all: [f32; 5] = std::array::from_fn(far);
    let near = all.iter().copied().fold(f32::MAX, f32::min);
    let mut list = vec![(0u16, 0.0f32)];
    let parts: [f32; 5] = all.map(|d| (-(d - near).max(0.0) / 0.12).exp());
    let sum: f32 = parts.iter().sum();
    for (d, part) in parts.iter().enumerate().map(|(d, w)| (d, w / sum)).filter(|w| w.1 > 0.02) {
        let j = &paths[d];
        let way = |k: usize| (j[k + 1] - j[k]).normalize();
        let first = soft((p - j[0]).dot(way(0)) - if d == 4 { 0.5 } else { 0.1 }, if d == 4 { 1.7 } else { 1.0 });
        let second = first * soft((p - j[1]).dot((way(0) + way(1)).normalize()), 0.75);
        let third = second * soft((p - j[2]).dot((way(1) + way(2)).normalize()), 0.65);
        list[0].1 += part * (1.0 - first);
        for (k, w) in [first - second, second - third, third].into_iter().enumerate() {
            list.push(((d * 3 + k + 1) as u16, part * w));
        }
    }
    Share::new(list)
}

/// Gives the finished model of a hand its bones.
pub(super) fn join(model: &mut Model, seat: Seat) {
    let to_hand = (bench() * seat.matrix()).inverse();
    let paths: [[Vec3; 4]; 5] = std::array::from_fn(|d| HALF.joints(d));
    // Guards are hard, so each of their corners follows one bone alone.
    let soft = crate::assets::part_code(glove::LEATHER, None) >> 24 & 15;
    let shares = model.mesh.vertices.iter().map(|v| {
        let s = share(to_hand.transform_point3(Vec3::from(v.pos) * model.size + model.centre), &paths);
        if v.part >> 24 & 15 == soft { s } else { Share::new(vec![(s.joints[0], 1.0)]) }
    }).collect();
    let flip = |v: Vec3| vec3(v.x, v.y, v.z * seat.side);
    let turns = HALF.turns();
    let mut raw = Raw::default();
    raw.bones.push(Bone { name: BONES[0].into(), parent: None });
    raw.rest.push(Place::new(seat.at, seat.rot, Vec3::ONE));
    for i in 0..15 {
        let (d, k) = (i / 3, i % 3);
        raw.bones.push(Bone { name: BONES[i + 1].into(), parent: Some(if k == 0 { 0 } else { i as u16 }) });
        let at = if k == 0 { flip(DIGITS[d].0) } else { Vec3::X * DIGITS[d].1[k - 1] };
        raw.rest.push(Place::new(at, mirrored(turns[i], seat.side), Vec3::ONE));
    }
    for (b, m) in raw.globals().into_iter().enumerate() {
        raw.joint(b, m.inverse());
    }
    // A joint goes from the shape to its bone, and the shape is measured on the bench here.
    let mut rig = Rig::new(raw, Mat4::from_translation(-model.centre) * bench(), shares);
    rig.by_hand = true;
    let corners = crate::import::corners(&model.mesh);
    rig.measure(&corners, model.size);
    for (_, _, p) in POSES {
        let mut pose = rig.rest.clone();
        for (p, t) in pose[1..].iter_mut().zip(p.turns()) {
            p.turn = mirrored(t, seat.side).to_array();
        }
        let f = rig.figure(&pose);
        for i in (0..corners.len()).step_by(37) {
            rig.reach = rig.reach.max((rig.moved(&f, i, corners[i] * model.size) / model.size).abs() * 1.05);
        }
    }
    model.rig = Some(Arc::new(rig));
}

/// Things near a hand, in its own space.
struct Near {
    mesh: Option<TriMesh>,
    /// Fingers of the other hand: from, to, and how thick.
    others: Vec<(Vec3, Vec3, f32)>,
}
impl Near {
    fn new<'a>(parts: impl Iterator<Item = &'a Model>, seat: &Seat, others: Vec<(Vec3, Vec3, f32)>) -> Self {
        let to_hand = (bench() * seat.matrix()).inverse();
        let (mut points, mut faces) = (vec![], vec![]);
        for m in parts {
            let at: Vec<Vec3> = m.mesh.vertices.iter().map(|v| to_hand.transform_point3(Vec3::from(v.pos) * m.size + m.centre)).collect();
            for t in m.mesh.indices.as_chunks::<3>().0 {
                let t = t.map(|i| at[i as usize]);
                let (low, high) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                if low.cmplt(vec3(11.5, 11.0, 6.0)).all() && high.cmpgt(vec3(-6.0, -8.0, -9.0)).all() {
                    faces.push([0, 1, 2].map(|k| points.len() as u32 + k));
                    points.extend(t);
                }
            }
        }
        Self { mesh: TriMesh::new(points, faces).ok(), others }
    }
    /// How far a finger's bone is from everything.
    fn gap(&self, a: Vec3, b: Vec3, r: f32) -> f32 {
        let me = Segment::new(a, b);
        let mesh = self.mesh.as_ref().map_or(9.0, |m| query::distance(&At::IDENTITY, m, &At::IDENTITY, &me).map_or(9.0, |d| d.distance));
        let others = self.others.iter().map(|(c, d, o)| query::distance(&At::IDENTITY, &Segment::new(*c, *d), &At::IDENTITY, &me).map_or(9.0, |d| d.distance) - o).fold(9.0, f32::min);
        mesh.min(others) - r
    }
}

/// Look for the numbers that cost least: from the best few of these starts, in smaller and smaller steps.
fn search<const N: usize>(starts: impl Iterator<Item = [f32; N]>, low: [f32; N], high: [f32; N], step: f32, cost: impl Fn(&[f32; N]) -> f32) -> [f32; N] {
    let mut all: Vec<(f32, [f32; N])> = starts.map(|s| (cost(&s), s)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.truncate(3);
    for (best, at) in &mut all {
        let (mut step, mut rounds) = (step, 0);
        while step > 0.7 && rounds < 40 {
            rounds += 1;
            let before = *best;
            for i in 0..N {
                for way in [step, -step] {
                    let mut next = *at;
                    next[i] = (next[i] + way).clamp(low[i], high[i]);
                    let c = cost(&next);
                    if c < *best {
                        (*best, *at) = (c, next);
                    }
                }
            }
            if *best > before - 2e-3 {
                step *= 0.5;
            }
        }
    }
    all.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1).unwrap_or(low)
}

/// A glove gives way this far, in centimetres.
pub const GIVES: f32 = 0.14;

#[derive(Clone, Copy, PartialEq)]
enum Wish {
    /// Close around it.
    Close,
    /// Lie straight along it.
    Straight,
    /// Put its last part here.
    Reach(Vec3),
    /// Be out of the way when the hand leaves, and come there from this without touching anything.
    Free([f32; 4]),
}
/// A hand leaves to its back, and nothing may hold on to it there. In centimetres.
const LEAVES: [f32; 4] = [0.0, 1.2, 2.6, 4.2];

type Thumb = (Vec3, Vec3, f32, f32);

fn finger(near: &Near, digit: usize, wish: Wish) -> [f32; 4] {
    let usual = HALF.fingers[digit][3] * 0.3;
    let cost = |x: &[f32; 4]| {
        let mut p = HALF;
        p.fingers[digit] = *x;
        let j = p.joints(digit);
        let mut sum = 0.0;
        for k in 0..3 {
            let r = (thick(digit, k) + thick(digit, k + 1)) * 0.5;
            if let Wish::Free(from) = wish {
                sum += LEAVES.iter().map(|z| (0.12 - near.gap(j[k] + Vec3::Z * *z, j[k + 1] + Vec3::Z * *z, r)).max(0.0).powi(2) * 50.0).sum::<f32>();
                for u in [0.2, 0.45, 0.7] {
                    let mut p = HALF;
                    p.fingers[digit] = std::array::from_fn(|i| from[i] + (x[i] - from[i]) * u);
                    let j = p.joints(digit);
                    sum += (-GIVES - near.gap(j[k], j[k + 1], r)).max(0.0).powi(2) * 40.0;
                }
                continue;
            }
            let gap = near.gap(j[k], j[k + 1], r);
            sum += (-GIVES * 0.5 - gap).max(0.0).powi(2) * 60.0;
            if k > 0 && wish == Wish::Close {
                sum += gap.clamp(0.0, 1.5).powi(2) * 0.25;
            }
        }
        // The last joint follows the one before.
        sum += ((x[2] - x[1] * 0.55) / 60.0).powi(2) + ((x[3] - usual) / 12.0).powi(2) * 0.2;
        sum + match wish {
            Wish::Close => ((240.0 - x[0] - x[1] - x[2]) / 100.0).max(0.0).powi(2) * 0.6,
            Wish::Straight => ((x[0] + x[1] + x[2] - 12.0) / 60.0).powi(2) + near.gap(j[2], j[3], thick(digit, 2)).clamp(0.0, 2.0).powi(2) * 0.3,
            Wish::Free(_) => ((x[0] - 4.0) / 70.0).powi(2) + ((x[1] - 14.0) / 70.0).powi(2),
            Wish::Reach(to) => j[3].lerp(j[2], 0.25).distance_squared(to) * 2.0,
        }
    };
    // What goes right through costs the same everywhere, so only many starts find the ways around.
    let starts = [-15.0, 0.0, 15.0, 30.0, 50.0, 70.0].into_iter().flat_map(|a| [5.0, 25.0, 45.0, 65.0, 85.0, 103.0].into_iter().flat_map(move |b| [0.25, 0.6].into_iter().flat_map(move |c| [0.0, 9.0, -9.0].map(move |d| [a, b, b * c, usual + d]))));
    // To open there are not as many ways.
    let starts = starts.enumerate().filter(|(i, _)| !matches!(wish, Wish::Free(_)) || i / 6 % 2 == 0 && i % 6 < 3).map(|s| s.1);
    search(starts, [-20.0, 0.0, 0.0, -14.0], [88.0, 104.0, 64.0, 18.0], 12.0, cost)
}

fn thumb(near: &Near, to: Vec3, pad: Vec3, free: Option<(Thumb, &[f32], f32)>) -> (Vec3, Vec3, f32, f32) {
    let of = |x: &[f32; 4]| {
        let (a, b) = (x[0].to_radians(), x[1].to_radians());
        (vec3(a.cos() * b.cos(), a.sin() * b.cos(), -b.sin()), pad, x[2], x[3])
    };
    let cost = |x: &[f32; 4]| {
        let mut p = HALF;
        p.thumb = of(x);
        let j = p.joints(4);
        if let Some((from, leaves, draws)) = free {
            let now = p.thumb;
            let on_the_way: f32 = [0.2, 0.45, 0.7].iter().map(|u| {
                let mut p = HALF;
                p.thumb = (from.0.lerp(now.0, *u), from.1.lerp(now.1, *u), from.2 + (now.2 - from.2) * u, from.3 + (now.3 - from.3) * u);
                let j = p.joints(4);
                (0..3).map(|k| (if k == 0 { -0.4 } else { -GIVES } - near.gap(j[k], j[k + 1], (thick(4, k) + thick(4, k + 1)) * 0.5)).max(0.0).powi(2) * 40.0).sum::<f32>()
            }).sum();
            let hit: f32 = leaves.iter().flat_map(|z| (0..3).map(move |k| (k, *z))).map(|(k, z)| (if k == 0 { -0.2 } else { 0.12 } - near.gap(j[k] + Vec3::Z * z, j[k + 1] + Vec3::Z * z, (thick(4, k) + thick(4, k + 1)) * 0.5)).max(0.0).powi(2) * 50.0).sum();
            return hit + on_the_way + j[3].distance_squared(to) * draws + ((x[2] - 8.0) / 60.0).powi(2) + ((x[3] - 8.0) / 60.0).powi(2);
        }
        let hit: f32 = (0..3).map(|k| (-GIVES * 0.5 - near.gap(j[k], j[k + 1], (thick(4, k) + thick(4, k + 1)) * 0.5)).max(0.0).powi(2) * if k == 0 { 10.0 } else { 60.0 }).sum();
        let touch = near.gap(j[2], j[3], thick(4, 2)).clamp(0.0, 1.5).powi(2) * 0.5;
        hit + touch + j[3].distance_squared(to) * 0.4 + ((x[2] - 20.0) / 60.0).powi(2) * 0.3 + ((x[3] - 15.0) / 60.0).powi(2) * 0.3
    };
    let starts = [0.0, 20.0, 40.0, 60.0, 85.0].into_iter().flat_map(|a| [-20.0, 0.0, 25.0, 50.0, 75.0].into_iter().flat_map(move |b| [0.0, 30.0].map(move |c| [a, b, c, c])));
    let few = [20.0, 60.0, 100.0, 130.0].into_iter().flat_map(|a| [-20.0, 10.0, 45.0].map(|b| [a, b, 5.0, 5.0]));
    let starts: Vec<[f32; 4]> = if free.is_some() { few.collect() } else { starts.collect() };
    of(&search(starts.into_iter(), [-20.0, -30.0, -15.0, -10.0], [if free.is_some() { 135.0 } else { 110.0 }, 85.0, 60.0, 75.0], 12.0, cost))
}

/// How both hands hold a weapon: poses called `grip`, and `ready` with the index finger along its side.
pub struct Grip {
    pub right: Option<(Seat, [(&'static str, Pose); 5], Room)>,
    pub left: Option<(Seat, Pose, [Pose; 2], Room)>,
    /// The left hand at the magazine while loading.
    pub magazine: Option<(Seat, Pose, [Pose; 2], Room)>,
}
type Room = (Vec3, f32);

/// Where the left hand takes a magazine: from its side if that stands free in front of the handle, and from below if it is inside of it.
pub fn at_magazine(model: &Model) -> Seat {
    let to_bench = bench().inverse();
    let all: Vec<Vec3> = model.mesh.vertices.iter().map(|v| to_bench.transform_point3(Vec3::from(v.pos) * model.size + model.centre)).collect();
    let (low, high) = all.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let end = all.iter().filter(|p| p.y < low.y + (high.y - low.y).min(8.0) * 0.6);
    let (a, b) = end.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let middle = (a + b) * 0.5;
    if middle.x > 4.0 {
        Seat::around(vec3(middle.x, low.y + 4.6, middle.z), Quat::from_rotation_z(0.3), -1.0, b.z - a.z)
    } else {
        let (fingers, thumb) = (vec3(0.45, 0.0, 0.89), vec3(0.89, 0.0, -0.45));
        let rot = Quat::from_mat3(&Mat3::from_cols(fingers, thumb, fingers.cross(thumb)));
        Seat { at: vec3(middle.x, low.y - USUAL, middle.z) - fingers * 1.5, rot, side: -1.0, along: false }
    }
}

/// Put the palm where it touches and doesn't go inside. Each weapon has a handle of its own, and a skin can make that thicker.
fn settle(parts: &[&Model], seat: &Seat, others: &[(Vec3, Vec3, f32)]) -> Seat {
    let near = Near::new(parts.iter().copied(), seat, others.to_vec());
    let thumb = HALF.joints(4);
    let sticks: Vec<(Vec3, Vec3, f32, f32)> = bones(1.0).filter(|b| b.0 == 0).map(|(_, a, b, r)| (a, b, r, 0.25)).chain([(thumb[0], thumb[0].lerp(thumb[1], 0.4), 1.0, 0.25)])
        // The fingers begin beside the handle and not in it.
        .chain(DIGITS[..4].iter().map(|d| (d.0, d.0 + Vec3::X * 1.6, d.2, 0.2))).collect();
    let cost = |d: &[f32; 3]| {
        let by = Vec3::from_array(*d) * 0.1;
        sticks.iter().map(|(a, b, r, give)| (-give - near.gap(*a + by, *b + by, *r)).max(0.0).powi(2)).sum::<f32>() * 40.0 + (by * vec3(1.3, 1.6, 1.0)).length_squared() * 0.12
    };
    // In millimetres.
    let along = if seat.along { 50.0 } else { 12.0 };
    let starts = [-12.0, 0.0].into_iter().flat_map(|x| [-1.0, -0.5, 0.0, 0.5, 1.0].into_iter().flat_map(move |y| [0.0, 8.0, 16.0, 25.0, 35.0, 48.0].map(move |z| [x, y * along, z])));
    let d = Vec3::from_array(search(starts, [-25.0, -along, -10.0], [25.0, along, 55.0], 6.0, cost)) * 0.1;
    Seat { at: seat.matrix().transform_point3(d), ..*seat }
}

/// Open just as far as it takes to let go.
fn loosen(parts: &[&Model], seat: &Seat, grip: &Pose, others: &[(Vec3, Vec3, f32)]) -> [Pose; 2] {
    let near = Near::new(parts.iter().copied(), seat, others.to_vec());
    let mut p = HALF;
    std::thread::scope(|s| {
        let near = &near;
        for (d, f) in p.fingers.iter_mut().enumerate() {
            s.spawn(move || *f = finger(near, d, Wish::Free(grip.fingers[d])));
        }
    });
    // The thumb first swings out to the palm's side, and only then past the weapon.
    let tip = grip.joints(4)[3];
    let mut half = p;
    for (f, g) in half.fingers.iter_mut().zip(&grip.fingers) {
        *f = std::array::from_fn(|i| (f[i] + g[i]) * 0.5);
    }
    let mid = |a: &Thumb, b: &Thumb, u: f32| (a.0.lerp(b.0, u), a.1.lerp(b.1, u), a.2 + (b.2 - a.2) * u, a.3 + (b.3 - a.3) * u);
    let inside = |t: Thumb| {
        let j = Pose { thumb: t, ..HALF }.joints(4);
        (0..3).map(|k| (-0.2 - near.gap(j[k], j[k + 1], (thick(4, k) + thick(4, k + 1)) * 0.5)).max(0.0)).sum::<f32>()
    };
    // There are several ways around, and the best touches nothing.
    let ways = [vec3(0.0, 2.5, -1.6), vec3(-2.5, 4.0, -1.0), vec3(-5.5, 3.0, -1.2), vec3(-5.0, 4.5, 0.0), vec3(0.0, 0.5, -3.0)];
    let aside = |from: Thumb| thumb(&near, HALF.joints(4)[3] + vec3(0.0, 2.0, 0.5), vec3(0.5, -0.5, -0.5), Some((from, &LEAVES, 0.01)));
    let bad = |out: &Thumb, gone: &Thumb| (1..8).map(|i| i as f32 / 8.0).map(|u| inside(mid(&grip.thumb, out, u)) + inside(mid(out, gone, u))).sum::<f32>();
    p.thumb = aside(HALF.thumb);
    let found: Vec<(f32, Thumb)> = std::thread::scope(|s| {
        let (near, bad, gone) = (&near, &bad, &p.thumb);
        let jobs: Vec<_> = ways.iter().map(|w| s.spawn(move || {
            let out = thumb(near, tip + *w, grip.thumb.1, Some((grip.thumb, &LEAVES[..1], 0.25)));
            (bad(&out, gone), out)
        })).collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    });
    if let Some((worst, out)) = found.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
        half.thumb = out;
        if worst > 0.0 {
            let other = aside(out);
            if bad(&out, &other) < worst {
                p.thumb = other;
            }
        }
    }
    [half, p]
}

/// Where the forearm can go from the wrist without touching anything: the middle of all those directions, seen from the weapon, and the
/// cosine of how far it may be from that.
fn room(parts: &[&Model], seat: &Seat, likes: Vec3, widest: f32) -> (Vec3, f32) {
    let to_model = bench();
    let (mut points, mut faces) = (vec![], vec![]);
    for m in parts {
        let first = points.len() as u32;
        points.extend(m.mesh.vertices.iter().map(|v| (Vec3::from(v.pos) * m.size + m.centre) * 100.0));
        faces.extend(m.mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i + first)));
    }
    let Ok(mesh) = TriMesh::new(points, faces) else { return (likes, widest.to_radians().cos()) };
    let wrist = to_model.transform_point3(seat.wrist()) * 100.0;
    let back = to_model.transform_vector3(seat.rot * Vec3::NEG_X).normalize();
    // Evenly spread over a ball.
    let all: Vec<Vec3> = (0..1400).map(|i| {
        let (y, a) = (1.0 - (i as f32 + 0.5) / 700.0, i as f32 * 2.399_963);
        vec3((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin())
    }).filter(|d| d.dot(back) > 0.3).collect();
    let free: Vec<bool> = all.iter().map(|d| {
        d.dot(back) > 0.5 && [(3.0, 9.0, 2.7), (9.0, 30.0, 3.4)].iter().all(|(a, b, r)| {
            query::distance(&At::IDENTITY, &mesh, &At::IDENTITY, &Segment::new(wrist + *d * *a, wrist + *d * *b)).map_or(9.0, |g| g.distance) > r - 0.25
        })
    }).collect();
    let (_, wide, d) = all.iter().zip(&free).filter(|f| *f.1).map(|(d, _)| {
        let wide = all.iter().zip(&free).filter(|f| !f.1).map(|(o, _)| o.angle_between(*d).to_degrees()).fold(widest + 3.0, f32::min) - 3.0;
        (wide - 0.2 * d.angle_between(likes).to_degrees(), wide, *d)
    }).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0.0, likes));
    (d, wide.max(0.0).to_radians().cos())
}

/// The middle of the hole for a finger near this place on the bench: the ring of a knife, or a trigger guard. And how wide it is.
pub fn hole(parts: &[&Model], near: Vec3) -> Option<(Vec3, f32)> {
    let to_bench = bench().inverse();
    let (mut points, mut faces) = (vec![], vec![]);
    for m in parts {
        let at: Vec<Vec3> = m.mesh.vertices.iter().map(|v| to_bench.transform_point3(Vec3::from(v.pos) * m.size + m.centre)).collect();
        for t in m.mesh.indices.as_chunks::<3>().0 {
            let t = t.map(|i| at[i as usize]);
            if t.iter().any(|p| p.distance(near) < 8.0) {
                faces.push([0, 1, 2].map(|k| points.len() as u32 + k));
                points.extend(t);
            }
        }
    }
    let mesh = TriMesh::new(points, faces).ok()?;
    let far = |a: Vec3, b: Vec3| query::distance(&At::IDENTITY, &mesh, &At::IDENTITY, &Segment::new(a, b)).map_or(9.0, |d| d.distance);
    let mut best: Option<(Vec3, f32)> = None;
    for i in 0..29 * 29 {
        let p = near + vec3((i % 29 - 14) as f32 * 0.25, (i / 29 - 14) as f32 * 0.25, 0.0);
        let wide = far(p - Vec3::Z * 1.2, p + Vec3::Z * 1.2);
        if wide < 0.45 || best.is_some_and(|b| b.1 >= wide) {
            continue;
        }
        // Closed all around, or it is only the air beside it.
        let closed = (0..12).all(|k| { let a = k as f32 * std::f32::consts::TAU / 12.0; far(p, p + vec3(a.cos(), a.sin(), 0.0) * 4.5) < 0.05 });
        if closed {
            best = Some((p, wide));
        }
    }
    best
}

/// Close both hands around a weapon. `trigger` is measured on the bench, and there is none on blades.
pub fn hold(parts: &[&Model], right: Option<Seat>, left: Option<Seat>, magazine: Option<Seat>, trigger: Option<Vec3>) -> Grip {
    let once = |old: &Seat, seat: Seat, others: &[(Vec3, Vec3, f32)], trigger: Option<Vec3>| {
        let to_new = seat.matrix().inverse() * old.matrix();
        let others_empty = others.is_empty();
        let others = others.iter().map(|(a, b, r)| (to_new.transform_point3(*a), to_new.transform_point3(*b), *r)).collect();
        let near = Near::new(parts.iter().copied(), &seat, others);
        let mut p = HALF;
        let second = seat.side < 0.0 && !seat.along && !others_empty;
        let (to, pad) = if second { (vec3(2.2, 4.4, 1.4), vec3(0.2, 0.0, -1.0)) } else if seat.along { (vec3(-2.6, 7.0, -0.9), vec3(0.2, 0.0, -1.0)) } else { (vec3(1.4, 3.2, -2.1), vec3(0.0, -0.45, 0.9)) };
        let t = trigger.map(|t| seat.matrix().inverse().transform_point3(t));
        // Each looks for its place without the others, so they do it at the same time.
        let mut index = [[0.0; 4]; 3];
        std::thread::scope(|s| {
            let near = &near;
            for (d, f) in p.fingers.iter_mut().enumerate() {
                s.spawn(move || *f = finger(near, d, Wish::Close));
            }
            if let Some(t) = t {
                for (f, wish) in index.iter_mut().zip([Wish::Reach(t), Wish::Straight, Wish::Reach(t - Vec3::X * 0.5)]) {
                    s.spawn(move || *f = finger(near, 0, wish));
                }
            }
            p.thumb = thumb(near, to, pad, None);
        });
        let mut all = [p; 3];
        if t.is_some() {
            all.iter_mut().zip(index).for_each(|(p, f)| p.fingers[0] = f);
        }
        // How much of it is still inside of something.
        let inside = |p: &Pose| (0..5).map(|d| { let j = p.joints(d); (0..3).map(|k| (-0.3 - near.gap(j[k], j[k + 1], (thick(d, k) + thick(d, k + 1)) * 0.5)).max(0.0)).sum::<f32>() }).sum::<f32>();
        let bad = all.iter().map(inside).sum::<f32>();
        (bad, (seat, all))
    };
    let close = |seat: &Seat, others: Vec<(Vec3, Vec3, f32)>, trigger: Option<Vec3>| {
        let first = settle(parts, seat, &others);
        let mut best = once(seat, first, &others, trigger);
        // A little further away there may be room for every finger.
        for by in [vec3(0.0, 0.0, 0.5), vec3(0.0, 0.0, 1.0), vec3(-0.8, 0.0, 0.3), vec3(0.8, 0.0, 0.5), vec3(0.0, 1.2, 0.3), vec3(0.0, -1.2, 0.3), vec3(0.0, 0.0, 1.6)] {
            if best.0 <= 0.0 {
                break;
            }
            let next = once(seat, Seat { at: first.matrix().transform_point3(by), ..first }, &others, trigger);
            if next.0 < best.0 {
                best = next;
            }
        }
        best.1
    };
    let mine = right.map(|s| close(&s, vec![], trigger));
    let theirs = |s: Seat| {
        // A left hand around the right one has its fingers in the way.
        let others = mine.filter(|_| trigger.is_some() && !s.along).map_or(vec![], |(r, p)| {
            let way = s.matrix().inverse() * r.matrix();
            [&p[0], &p[1]].into_iter().flat_map(|p| (0..5).flat_map(|d| { let j = p.joints(d); (0..3).map(move |k| (j[k], j[k + 1], thick(d, k))) })).map(|(a, b, r)| (way.transform_point3(a), way.transform_point3(b), r)).collect()
        });
        let old = s;
        let (s, p) = close(&s, others.clone(), None);
        let way = s.matrix().inverse() * old.matrix();
        let others: Vec<_> = others.iter().map(|(a, b, r)| (way.transform_point3(*a), way.transform_point3(*b), *r)).collect();
        let back = bench().transform_vector3(s.rot * Vec3::NEG_X).normalize();
        let likes = if trigger.is_none() { vec3(0.15, 0.5, -0.85) } else if s.along { vec3(0.62, -0.42, -1.0) } else { back + vec3(0.3, -0.4, 0.0) };
        (s, p[0], loosen(parts, &s, &p[0], &others), room(parts, &s, likes.normalize(), if trigger.is_none() { 42.0 } else { 34.0 }))
    };
    let likes = if trigger.is_none() { vec3(-0.15, 0.5, -0.85) } else { vec3(-0.34, -0.45, -1.0) }.normalize();
    let widest = if trigger.is_none() { 42.0 } else { 32.0 };
    Grip { right: mine.map(|(s, [grip, ready, pull])| {
        let [half, loose] = loosen(parts, &s, &grip, &[]);
        (s, [("grip", grip), ("ready", ready), ("pull", pull), ("half loose", half), ("loose", loose)], room(parts, &s, likes, widest))
    }), left: left.map(theirs), magazine: magazine.map(theirs) }
}

impl Grip {
    /// The poses for scripts, and how far each hand sits from where its model has it, in metres.
    pub fn to_json(&self, plain: [Option<Seat>; 2]) -> Value {
        let moved = |now: &Seat, was: Option<Seat>| {
            let d = bench().transform_vector3(now.at - was.map_or(now.at, |w| w.at));
            json!(d.to_array().map(super::neat))
        };
        // The left hand's model is made where it usually is. This is its palm, and where that goes and how it turns to take the magazine.
        let out = |s: &Seat| json!(bench().transform_vector3(s.rot * Vec3::Z * s.side).normalize().to_array().map(super::neat));
        let place = |s: &Seat| json!(bench().transform_point3(s.at).to_array().map(super::neat));
        let cone = |r: &Room, turned: Quat| json!({ "way": (turned.inverse() * r.0).to_array().map(super::neat), "cos": super::neat(r.1) });
        let take = self.magazine.as_ref().zip(plain[1]).map(|((s, _, _, room), was)| {
            let turned = super::turn() * s.rot * was.rot.inverse() * super::turn().inverse();
            let (y, x, z) = turned.to_euler(EulerRot::YXZ);
            json!({ "at": place(s), "turn": json!([x, y, z].map(|v| super::neat(v.to_degrees()))), "out": out(s), "arm": cone(room, turned) })
        });
        let mut left = self.left.as_ref().map(|l| json!({ "grip": l.1.list(-1.0), "half loose": l.2[0].list(-1.0), "loose": l.2[1].list(-1.0) }));
        if let (Some(l), Some(m)) = (&mut left, &self.magazine) {
            l["magazine"] = m.1.list(-1.0);
            l["half magazine loose"] = m.2[0].list(-1.0);
            l["magazine loose"] = m.2[1].list(-1.0);
        }
        let hook = POSES.iter().find(|p| p.0 == "hook").map(|p| p.2.joints(0)).unwrap_or_default();
        let finger = self.right.as_ref().map(|r| json!(bench().transform_point3(r.0.matrix().transform_point3(hook[1].lerp(hook[3], 0.6))).to_array().map(super::neat)));
        json!({
            "take": take,
            "finger": finger,
            "arm": { "right": self.right.as_ref().map(|r| cone(&r.2, Quat::IDENTITY)), "left": self.left.as_ref().map(|l| cone(&l.3, Quat::IDENTITY)) },
            "palm": { "right": plain[0].as_ref().map(place), "left": plain[1].as_ref().map(place) },
            "out": { "right": plain[0].as_ref().map(out), "left": plain[1].as_ref().map(out) },
            "right": self.right.as_ref().map(|(_, all, _)| Value::Object(all.iter().map(|(n, p)| (n.to_string(), p.list(1.0))).collect())),
            "left": left,
            "moved": { "right": self.right.as_ref().map(|r| moved(&r.0, plain[0])), "left": self.left.as_ref().map(|l| moved(&l.0, plain[1])) },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn fingers_close_around_every_weapon() {
        for a in super::super::ALL.iter().filter(|a| a.can_be_held()) {
            let parts: Vec<Model> = ["body", "magazine", "action"].iter().filter_map(|p| super::super::make(&format!("arms/{}-{p}/1", a.name), Path::new("none")).ok()).collect();
            let at = &super::super::points()[a.name];
            let trigger = at["trigger"].as_array().filter(|_| !a.blade()).map(|v| { let v = [0, 1, 2].map(|i| v[i].as_f64().unwrap() as f32 * 100.0); vec3(v[2], v[1], -v[0]) });
            let t = std::time::Instant::now();
            let g = hold(&parts.iter().collect::<Vec<_>>(), Seat::read(&at["palm_right"], 1.0), Seat::read(&at["palm_left"], -1.0), parts.get(1).filter(|_| !a.blade()).map(at_magazine), trigger);
            println!("{} {:?}", a.name, t.elapsed());
            for (n, p) in g.right.unwrap().1.iter().chain([&("left", g.left.unwrap().1)]).chain(g.magazine.map(|m| ("magazine", m.1)).iter()) {
                println!("   {n} {:?}", p);
            }
        }
    }
}

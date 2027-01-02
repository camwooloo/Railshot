//! What can be done with a motion before a figure gets it: cut it, repeat its steps, turn it into its mirror image, join it to others, put
//! another one over the arms, change single joints, and make steps of any speed.

use super::fit::Manner;
use super::library;
use super::read::{JOINTS, body};
use crate::rig::{Clip, Place};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn none<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// A motion as people and AI tools put it together. Kept as `motions/NAME.json` in the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// A motion of the library, or the name of an imported one in the project.
    #[serde(default, skip_serializing_if = "none")]
    pub motion: String,
    /// Steps made for a speed in metres a second, instead of a motion.
    #[serde(default, skip_serializing_if = "none")]
    pub steps: Option<f32>,
    /// Seconds of it to use.
    #[serde(default, skip_serializing_if = "none")]
    pub from: f32,
    #[serde(default, skip_serializing_if = "none")]
    pub to: Option<f32>,
    /// Find two equal moments of its steps and repeat what is between them.
    #[serde(default, skip_serializing_if = "none")]
    pub repeat: bool,
    #[serde(default, skip_serializing_if = "none")]
    pub mirror: bool,
    /// How fast it is played.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub pace: f32,
    /// Goes its way by itself, instead of staying in place while the game moves the figure.
    #[serde(default, skip_serializing_if = "none")]
    pub travels: bool,
    /// What comes after it.
    #[serde(default, skip_serializing_if = "none")]
    pub then: Vec<Next>,
    /// Other motions for a part of the body.
    #[serde(default, skip_serializing_if = "none")]
    pub over: Vec<Over>,
    /// Changes to single joints.
    #[serde(default, skip_serializing_if = "none")]
    pub edits: Vec<Edit>,
    /// How much the arms move.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub arms: f32,
    /// Degrees that the upper body leans ahead.
    #[serde(default, skip_serializing_if = "none")]
    pub lean: f32,
    /// How much lower the hips are, and how much further apart the feet, in metres for somebody of usual size.
    #[serde(default, skip_serializing_if = "none")]
    pub low: f32,
    #[serde(default, skip_serializing_if = "none")]
    pub wide: f32,
    /// How much the hips go up and down and from side to side.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub bounce: f32,
    /// How far the hands are closed beyond what they do, from 0 to 1.
    #[serde(default, skip_serializing_if = "none")]
    pub fists: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Next {
    pub motion: String,
    #[serde(default, skip_serializing_if = "none")]
    pub from: f32,
    #[serde(default, skip_serializing_if = "none")]
    pub to: Option<f32>,
    #[serde(default, skip_serializing_if = "none")]
    pub mirror: bool,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub pace: f32,
    /// Seconds in which one goes over into the other.
    #[serde(default = "usual_blend")]
    pub blend: f32,
}
fn usual_blend() -> f32 {
    0.3
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// Everything above the hips.
    #[default]
    Upper,
    Arms,
    LeftArm,
    RightArm,
    Head,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Over {
    pub motion: String,
    #[serde(default)]
    pub part: Part,
    /// When it begins, and which seconds of it are used.
    #[serde(default, skip_serializing_if = "none")]
    pub at: f32,
    #[serde(default, skip_serializing_if = "none")]
    pub from: f32,
    #[serde(default, skip_serializing_if = "none")]
    pub to: Option<f32>,
    #[serde(default, skip_serializing_if = "none")]
    pub mirror: bool,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub amount: f32,
    #[serde(default = "usual_blend")]
    pub blend: f32,
}

/// Turns one joint further than the motion does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub joint: String,
    /// Each has a time and three turns in degrees: ahead, to the left and over to the left, as the body sees it. Smooth in between.
    pub keys: Vec<[f32; 4]>,
}

/// What became of a recipe, for the body of the library.
#[derive(Clone, Debug)]
pub struct Made {
    pub clip: Clip,
    pub manner: Manner,
    /// Goes on from its end to its beginning.
    pub repeats: bool,
    /// Where it has gone and how it has turned since its beginning, in metres and radians, for every picture. Empty for what stays in place by itself.
    pub path: Vec<Vec3>,
}

/// The joints that can be changed, as AI tools and the page call them.
pub const EDITS: &[&str] = &["Hips", "Spine", "Chest", "Neck", "Head", "LeftShoulder", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightShoulder", "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot"];

const RATE: f32 = crate::rig::RATE;
fn frames(c: &Clip) -> usize {
    c.places.len() / JOINTS
}
fn joint(name: &str) -> Option<usize> {
    body().bones.iter().position(|b| b.name.eq_ignore_ascii_case(name.trim()))
}
fn blend(a: &Place, b: &Place, t: f32) -> Place {
    let (x, y) = (a.turned(), b.turned());
    Place::new(a.at.lerp(b.at, t), x.slerp(if x.dot(y) < 0.0 { -y } else { y }, t), Vec3::ONE)
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// The pose at a moment.
fn at(c: &Clip, time: f32) -> Vec<Place> {
    let last = frames(c) - 1;
    let x = (time / c.seconds).clamp(0.0, 1.0) * last as f32;
    let (i, t) = ((x as usize).min(last), x.fract());
    (0..JOINTS).map(|j| blend(&c.places[i * JOINTS + j], &c.places[(i + 1).min(last) * JOINTS + j], t)).collect()
}
/// Pictures at the usual rate, one for each time that is asked for.
fn remade(name: &str, seconds: f32, mut pose: impl FnMut(f32) -> Vec<Place>) -> Clip {
    let n = (seconds * RATE).round().max(1.0) as usize;
    Clip { name: name.into(), seconds, speed: 0.0, places: (0..=n).flat_map(|i| pose(i as f32 / n as f32 * seconds)).collect() }
}

/// Seconds `from` to `to`, played so fast.
fn cut(c: &Clip, from: f32, to: Option<f32>, pace: f32) -> Result<Clip, String> {
    let (from, to, pace) = (from.clamp(0.0, c.seconds), to.unwrap_or(c.seconds).clamp(0.0, c.seconds), pace.clamp(0.1, 5.0));
    if to - from < 0.05 {
        return Err(format!("{} is {:.2} seconds long, and nothing of it is between {from} and {to}", c.name, c.seconds));
    }
    Ok(remade(&c.name, (to - from) / pace, |t| at(c, from + t * pace)))
}

fn mirrored(c: &mut Clip) {
    let bones = &body().bones;
    let other: Vec<usize> = bones.iter().map(|b| {
        let n = if let Some(r) = b.name.strip_prefix("Left") { format!("Right{r}") } else if let Some(r) = b.name.strip_prefix("Right") { format!("Left{r}") } else { b.name.clone() };
        bones.iter().position(|b| b.name == n).unwrap_or(0)
    }).collect();
    for pose in c.places.chunks_exact_mut(JOINTS) {
        let old = pose.to_vec();
        for (j, p) in pose.iter_mut().enumerate() {
            let [x, y, z, w] = old[other[j]].turn;
            p.turn = [x, -y, -z, w];
        }
        pose[0].at.x = -old[0].at.x;
    }
}

/// How the hips are turned around the vertical.
fn heading(p: &Place) -> f32 {
    let z = p.turned() * Vec3::Z;
    z.x.atan2(z.z)
}
/// Turn a pose around the vertical through the middle of the world, and move it.
fn moved(pose: &mut [Place], turn: f32, by: Vec3) {
    let q = Quat::from_rotation_y(turn);
    pose[0].at = q * pose[0].at + by;
    pose[0].turn = (q * pose[0].turned()).to_array();
}
fn wrapped(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Begins in the middle and looks ahead.
fn straight(c: &mut Clip, steps: bool) {
    let (first, last) = (c.places[0], c.places[(frames(c) - 1) * JOINTS]);
    let way = last.at - first.at;
    // Steps go ahead, however the hips swing at that moment. Everything else looks ahead when it begins.
    let few = frames(c).min(7);
    let looks = (0..few).map(|i| Quat::from_rotation_y(heading(&c.places[i * JOINTS])) * Vec3::Z).sum::<Vec3>();
    let ahead = if steps && Vec3::new(way.x, 0.0, way.z).length() > 0.2 { way } else { looks };
    let turn = -ahead.x.atan2(ahead.z);
    let start = Quat::from_rotation_y(turn) * first.at;
    for p in c.places.chunks_exact_mut(JOINTS) {
        moved(p, turn, Vec3::new(-start.x, 0.0, -start.z));
    }
}

/// How unlike two moments are, by what the eye sees: the turns of the body, thighs, shins and arms, and how fast they go.
fn unlike(c: &Clip, a: f32, b: f32) -> f32 {
    let step = 1.0 / RATE;
    let [a0, a1, b0, b1] = [a, a + step, b, b + step].map(|t| at(c, t));
    let turn = heading(&a0[0]) - heading(&b0[0]);
    let level = |p: &Place| Quat::from_rotation_y(-heading(p)) * p.turned();
    let mut sum = level(&a0[0]).angle_between(level(&b0[0])).powi(2) * 3.0 + (a0[0].at.y - b0[0].at.y).powi(2) * 40.0 + wrapped(turn).powi(2);
    for (j, b) in body().bones.iter().enumerate().skip(1) {
        let n = b.name.as_str();
        let weight = if n.ends_with("Leg") || n.ends_with("Foot") { 2.0 } else if n.ends_with("Arm") || n == "Chest" { 1.0 } else { continue };
        let (x, y) = (a0[j].turned(), b0[j].turned());
        let speed = |p: &Place, q: &Place| (p.turned().inverse() * q.turned()).to_scaled_axis() / step;
        sum += weight * (x.angle_between(y).powi(2) + 0.004 * (speed(&a0[j], &a1[j]) - speed(&b0[j], &b1[j])).length_squared());
    }
    sum
}

/// The moments at which a foot comes down.
pub fn landings(c: &Clip, left: bool) -> Vec<f32> {
    let b = body();
    let foot = joint(if left { "LeftFoot" } else { "RightFoot" }).unwrap_or(0);
    let low: Vec<f32> = c.places.chunks_exact(JOINTS).map(|p| b.sole(p, foot)).collect();
    let n = low.len();
    let mut all = vec![];
    for i in 2..n {
        // It was up, and now it touches the ground.
        if low[i] < 0.022 && low[i - 1] >= 0.022 && low[i.saturating_sub(4)..i].iter().any(|v| *v > 0.035) {
            let t = (low[i - 1] - 0.022) / (low[i - 1] - low[i]).max(1e-5);
            all.push((i as f32 - 1.0 + t) * c.seconds / (n - 1) as f32);
        }
    }
    all
}

/// One double step that ends as it begins, from about `near` on. It begins when the left foot comes down.
fn round(c: &Clip, near: f32) -> Result<Clip, String> {
    let down = landings(c, true);
    let mut best: Option<(f32, f32, f32)> = None;
    for w in down.windows(2).filter(|w| w[0] >= near - 0.8 && (0.25..2.5).contains(&(w[1] - w[0]))) {
        // A little longer or shorter may fit better.
        for k in -12..=12 {
            let end = w[1] + k as f32 / RATE * 0.2;
            if end + 0.04 > c.seconds {
                continue;
            }
            let u = unlike(c, w[0], end) + (w[0] - near).abs() * 0.02;
            if best.is_none_or(|b| u < b.0) {
                best = Some((u, w[0], end));
            }
        }
    }
    let (_, from, to) = best.ok_or_else(|| format!("no two equal steps were found in {}. Choose another part with from and to", c.name))?;
    let mut all = cut(c, from, Some(to), 1.0)?;
    straight(&mut all, true);
    closed(&mut all);
    Ok(all)
}

/// Spreads what differs between the end and the beginning over all of it, so that it can go round and round.
fn closed(c: &mut Clip) {
    let n = frames(c) - 1;
    let (first, last) = (c.places[..JOINTS].to_vec(), c.places[n * JOINTS..].to_vec());
    let off: Vec<Vec3> = (0..JOINTS).map(|j| {
        let d = (first[j].turned() * last[j].turned().inverse()).normalize();
        (if d.w < 0.0 { -d } else { d }).to_scaled_axis()
    }).collect();
    let up = first[0].at.y - last[0].at.y;
    let side = first[0].at.x - last[0].at.x;
    for (i, pose) in c.places.chunks_exact_mut(JOINTS).enumerate() {
        // Half of it comes before the seam and half after it.
        let k = i as f32 / n as f32 - 0.5;
        for (p, o) in pose.iter_mut().zip(&off) {
            p.turn = (Quat::from_scaled_axis(*o * k) * p.turned()).normalize().to_array();
        }
        pose[0].at.y += up * k;
        pose[0].at.x += side * k;
    }
}

/// Steps in the library that go round, by their speed, and whether they are walked.
const PACES: &[(&str, bool)] = &[("Stroll", true), ("Walk", true), ("Brisk walk", true), ("Jog", false), ("Easy run", false), ("Run", false), ("Fast run", false), ("Sprint", false)];
/// How much faster the usual figure goes than the body of the library, because its legs are longer.
pub const LARGER: f32 = 1.17;

struct Round {
    clip: Clip,
    speed: f32,
}
fn paces() -> &'static [Round] {
    static ALL: std::sync::OnceLock<Vec<Round>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| PACES.iter().filter_map(|(n, _)| {
        let e = library::find(n)?;
        let clip = round(&library::clip(e), e.steps?).ok()?;
        let speed = clip.places[(frames(&clip) - 1) * JOINTS].at.z / clip.seconds;
        Some(Round { clip, speed })
    }).collect())
}

/// One double step for a speed of the usual figure, between the two nearest ones of the library.
fn steps(speed: f32) -> Result<Clip, String> {
    if !(0.3..=12.0).contains(&speed) {
        return Err("steps are made for 0.3 to 12 metres a second".into());
    }
    let v = speed / LARGER;
    let all = paces();
    let walks = PACES.iter().filter(|p| p.1).count();
    // Somebody runs from a bit over two metres a second on. Nobody does something between walking and running.
    let some = if v < 2.05 { &all[..walks] } else { &all[walks..] };
    let i = some.iter().position(|r| r.speed > v).unwrap_or(some.len() - 1).max(1);
    let (a, b) = (&some[i - 1], &some[i]);
    let k = ((v - a.speed) / (b.speed - a.speed)).clamp(0.0, 1.0);
    let own = a.speed + (b.speed - a.speed) * k;
    // Beyond the slowest and the fastest the same steps come slower or faster.
    let seconds = (a.clip.seconds + (b.clip.seconds - a.clip.seconds) * k) * (own / v).powf(0.6);
    let way = v * seconds;
    Ok(remade(&format!("Steps {speed}"), seconds, |t| {
        let u = t / seconds;
        let (x, y) = (at(&a.clip, u * a.clip.seconds), at(&b.clip, u * b.clip.seconds));
        let mut p: Vec<Place> = x.iter().zip(&y).map(|(x, y)| blend(x, y, k)).collect();
        // Both go their own way, apart from how the hips swing around it.
        let sway = |p: &[Place], r: &Round| p[0].at.z - u * r.speed * r.clip.seconds;
        p[0].at.z = u * way + sway(&x, a) * (1.0 - k) + sway(&y, b) * k;
        p
    }))
}

/// What a name stands for: a motion of the library or one of the project.
pub type Find<'a> = &'a dyn Fn(&str) -> Result<Clip, String>;

fn part(p: Part) -> Vec<bool> {
    let bones = &body().bones;
    let under = |mut i: usize, top: &str| loop {
        if bones[i].name == top {
            break true;
        }
        match bones[i].parent {
            Some(p) => i = p as usize,
            None => break false,
        }
    };
    (0..bones.len()).map(|i| match p {
        Part::Upper => under(i, "Spine"),
        Part::Arms => under(i, "LeftShoulder") || under(i, "RightShoulder"),
        Part::LeftArm => under(i, "LeftShoulder"),
        Part::RightArm => under(i, "RightShoulder"),
        Part::Head => under(i, "Neck"),
    }).collect()
}

/// Puts the second one behind the first. It goes on from where the first one has got to.
fn join(a: &Clip, b: &Clip, seconds: f32) -> Clip {
    let blending = seconds.clamp(0.0, a.seconds.min(b.seconds) * 0.9);
    let (cut, whole) = (a.seconds - blending, a.seconds + b.seconds - blending);
    // While one goes over into the other, the second one is laid where the first one is, as it is in the middle of that.
    let (x, y) = (at(a, cut + blending * 0.5), at(b, blending * 0.5));
    let turn = wrapped(heading(&x[0]) - heading(&y[0]));
    let by = x[0].at - Quat::from_rotation_y(turn) * y[0].at;
    remade(&a.name, whole, |t| {
        if t <= cut {
            return at(a, t);
        }
        let mut q = at(b, t - cut);
        moved(&mut q, turn, Vec3::new(by.x, 0.0, by.z));
        if t >= a.seconds {
            return q;
        }
        let k = smooth((t - cut) / blending);
        at(a, t).iter().zip(&q).map(|(a, b)| blend(a, b, k)).collect()
    })
}

/// A smooth way through keys with a time each. Steps that go round take as long as `round`.
pub fn held(keys: &[[f32; 4]], t: f32, round: Option<f32>) -> Vec3 {
    let v = |k: &[f32; 4]| Vec3::new(k[1], k[2], k[3]);
    let Some(i) = keys.iter().rposition(|k| k[0] <= t) else {
        return match round {
            Some(s) if keys.len() > 1 => {
                let (a, b) = (keys[keys.len() - 1], keys[0]);
                v(&a).lerp(v(&b), smooth((t + s - a[0]) / (b[0] + s - a[0]).max(1e-3)))
            }
            _ => v(&keys[0]),
        };
    };
    match (keys.get(i + 1), round) {
        (Some(b), _) => v(&keys[i]).lerp(v(b), smooth((t - keys[i][0]) / (b[0] - keys[i][0]).max(1e-3))),
        (None, Some(s)) if keys.len() > 1 => v(&keys[i]).lerp(v(&keys[0]), smooth((t - keys[i][0]) / (keys[0][0] + s - keys[i][0]).max(1e-3))),
        _ => v(&keys[i]),
    }
}

impl Recipe {
    /// A motion of the library as games want it: steps repeat, and all others play once.
    pub fn plain(name: &str) -> Self {
        let e = library::find(name);
        Self { motion: e.map_or(name, |e| &e.name).into(), repeat: e.is_some_and(|e| e.steps.is_some()), pace: 1.0, arms: 1.0, bounce: 1.0, ..Default::default() }
    }

    pub fn make(&self, find: Find) -> Result<Made, String> {
        for (what, v, low, high) in [("pace", self.pace, 0.1, 5.0), ("arms", self.arms, 0.0, 2.5), ("lean", self.lean, -45.0, 60.0), ("low", self.low, -0.05, 0.6), ("wide", self.wide, -0.1, 0.5), ("bounce", self.bounce, 0.0, 2.5), ("fists", self.fists, 0.0, 1.0)] {
            if !(low..=high).contains(&v) {
                return Err(format!("{what} is {v}, but goes from {low} to {high}"));
            }
        }
        let mut repeats = self.repeat;
        let mut c = if let Some(speed) = self.steps {
            repeats = true;
            cut(&steps(speed)?, 0.0, None, self.pace)?
        } else {
            if self.motion.trim().is_empty() {
                return Err("say which motion, or make steps for a speed".into());
            }
            let all = find(&self.motion)?;
            if self.repeat {
                let near = if self.from > 0.0 { self.from } else { library::find(&self.motion).and_then(|e| e.steps).unwrap_or(all.seconds * 0.3) };
                let all = if let Some(to) = self.to { cut(&all, 0.0, Some(to), 1.0)? } else { all };
                cut(&round(&all, near)?, 0.0, None, self.pace)?
            } else {
                cut(&all, self.from, self.to, self.pace)?
            }
        };
        straight(&mut c, repeats);
        if self.mirror {
            mirrored(&mut c);
        }
        for n in &self.then {
            let mut b = cut(&find(&n.motion)?, n.from, n.to, n.pace)?;
            if n.mirror {
                mirrored(&mut b);
            }
            c = join(&c, &b, n.blend);
            repeats = false;
        }
        if c.seconds > crate::rig::LONGEST {
            return Err(format!("this is {:.0} seconds long, and at most {} are possible", c.seconds, crate::rig::LONGEST));
        }
        if self.arms != 1.0 {
            self.swing_arms(&mut c);
        }
        for o in &self.over {
            over(&mut c, o, find, repeats)?;
        }
        for e in &self.edits {
            edit(&mut c, e, repeats)?;
        }
        if self.bounce != 1.0 {
            let n = frames(&c);
            let line = path(&c, 0.25, repeats);
            let high = c.places.iter().step_by(JOINTS).map(|p| p.at.y).sum::<f32>() / n as f32;
            for (p, l) in c.places.iter_mut().step_by(JOINTS).zip(&line) {
                let to = Vec3::new(l.x, high, l.y);
                // What is high in the air stays there. Only the swing of the steps changes.
                let d = p.at - to;
                p.at = to + Vec3::new(d.x * self.bounce, if d.y.abs() < 0.12 { d.y * self.bounce } else { d.y }, d.z);
            }
        }
        if self.fists > 0.0 {
            fists(&mut c, self.fists);
        }
        let way = c.places[(frames(&c) - 1) * JOINTS].at - c.places[0].at;
        let mut made = vec![];
        if repeats {
            c.speed = Vec3::new(way.x, 0.0, way.z).length() / c.seconds;
        }
        let round = heading(&c.places[(frames(&c) - 1) * JOINTS]) - heading(&c.places[0]);
        if !self.travels && !repeats && (Vec3::new(way.x, 0.0, way.z).length() > 0.25 || wrapped(round).abs() > 0.5 || furthest(&c) > 0.6) {
            made = path(&c, 0.16, false);
            let first = made[0];
            for (p, l) in c.places.chunks_exact_mut(JOINTS).zip(&mut made) {
                // The figure itself goes along the path, so what is left is only how the body moves around it.
                let back = Quat::from_rotation_y(-l.z);
                p[0].at = back * (p[0].at - Vec3::new(l.x, 0.0, l.y));
                p[0].turn = (back * p[0].turned()).normalize().to_array();
                *l -= first;
            }
        } else if !self.travels && repeats {
            let n = frames(&c) as f32 - 1.0;
            for (i, p) in c.places.iter_mut().step_by(JOINTS).enumerate() {
                p.at -= Vec3::new(way.x, 0.0, way.z) * (i as f32 / n);
            }
        }
        Ok(Made { clip: c, manner: Manner { lean: self.lean.to_radians(), low: self.low, wide: self.wide }, repeats, path: made })
    }

    /// Arms that swing more or less around how they are held on average.
    fn swing_arms(&self, c: &mut Clip) {
        let n = frames(c);
        for (j, b) in body().bones.iter().enumerate() {
            if !b.name.ends_with("Arm") && !b.name.ends_with("Shoulder") {
                continue;
            }
            let first = c.places[j].turned();
            let sum = (0..n).fold(glam::Vec4::ZERO, |s, i| {
                let q = c.places[i * JOINTS + j].turned();
                s + glam::Vec4::from(if q.dot(first) < 0.0 { -q } else { q })
            });
            let usual = Quat::from_vec4(sum.normalize_or(glam::Vec4::W));
            for i in 0..n {
                let p = &mut c.places[i * JOINTS + j];
                let d = usual.inverse() * p.turned();
                let d = (if d.w < 0.0 { -d } else { d }).to_scaled_axis();
                p.turn = (usual * Quat::from_scaled_axis(d * self.arms)).normalize().to_array();
            }
        }
    }
}

fn furthest(c: &Clip) -> f32 {
    let first = c.places[0].at;
    c.places.iter().step_by(JOINTS).map(|p| Vec3::new(p.at.x - first.x, 0.0, p.at.z - first.z).length()).fold(0.0, f32::max)
}

/// Where the body goes (x, z) and how it is turned, without what belongs to single steps.
fn path(c: &Clip, soft: f32, round: bool) -> Vec<Vec3> {
    let n = frames(c);
    let mut all: Vec<Vec3> = Vec::with_capacity(n);
    for p in c.places.iter().step_by(JOINTS) {
        let last = all.last().map_or(0.0, |v| v.z);
        all.push(Vec3::new(p.at.x, p.at.z, last + wrapped(heading(p) - last)));
    }
    let wide = soft * RATE;
    let reach = (wide * 2.5) as i32;
    let around = |i: i32| {
        let last = n as i32 - 1;
        // Beyond its ends it goes on as it went there.
        if round {
            let (turns, k) = (i.div_euclid(last), i.rem_euclid(last));
            return all[k as usize] + (all[last as usize] - all[0]) * turns as f32;
        }
        if i < 0 { all[0] * 2.0 - all[(-i).min(last) as usize] } else if i > last { all[last as usize] * 2.0 - all[(2 * last - i).max(0) as usize] } else { all[i as usize] }
    };
    (0..n as i32).map(|i| {
        let (mut sum, mut total) = (Vec3::ZERO, 0.0);
        for k in -reach..=reach {
            let w = (-0.5 * (k as f32 / wide).powi(2)).exp();
            (sum, total) = (sum + around(i + k) * w, total + w);
        }
        sum / total
    }).collect()
}

fn over(c: &mut Clip, o: &Over, find: Find, round: bool) -> Result<(), String> {
    let mut b = cut(&find(&o.motion)?, o.from, o.to, 1.0)?;
    if o.mirror {
        mirrored(&mut b);
    }
    let which = part(o.part);
    let (seconds, n) = (c.seconds, frames(c));
    let blending = o.blend.clamp(0.02, b.seconds * 0.5);
    // As long as the whole, it is there all the time.
    let always = round && o.at == 0.0 && b.seconds >= seconds;
    for (i, pose) in c.places.chunks_exact_mut(JOINTS).enumerate() {
        let t = i as f32 / (n - 1) as f32 * seconds - o.at;
        if t < 0.0 || t > b.seconds {
            continue;
        }
        let k = if always { 1.0 } else { smooth(t / blending) * smooth((b.seconds - t) / blending) } * o.amount.clamp(0.0, 1.0);
        let q = at(&b, t);
        for j in (0..JOINTS).filter(|j| which[*j]) {
            pose[j].turn = blend(&pose[j], &q[j], k).turn;
        }
    }
    Ok(())
}

fn edit(c: &mut Clip, e: &Edit, round: bool) -> Result<(), String> {
    let name = EDITS.iter().find(|n| n.eq_ignore_ascii_case(e.joint.trim())).ok_or_else(|| format!("there is no joint {}. There are {}", e.joint, EDITS.join(", ")))?;
    let j = joint(name).unwrap_or(0);
    let mut keys = e.keys.clone();
    if keys.is_empty() {
        return Ok(());
    }
    if keys.iter().flatten().any(|v| !v.is_finite()) {
        return Err(format!("a key of {name} is no number"));
    }
    keys.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (n, seconds) = (frames(c), c.seconds);
    for (i, pose) in c.places.chunks_exact_mut(JOINTS).enumerate() {
        let v = held(&keys, i as f32 / (n - 1) as f32 * seconds, round.then_some(seconds)) * (PI / 180.0);
        let more = Quat::from_rotation_y(v.y) * Quat::from_rotation_x(v.x) * Quat::from_rotation_z(-v.z);
        // Seen from what it hangs on.
        pose[j].turn = (more * pose[j].turned()).normalize().to_array();
    }
    Ok(())
}

fn fists(c: &mut Clip, k: f32) {
    for (j, b) in body().bones.iter().enumerate() {
        let n = &b.name;
        if !["Index", "Middle", "Ring", "Little"].iter().any(|f| n.contains(f)) {
            continue;
        }
        let s = if n.starts_with("Left") { 1.0 } else { -1.0 };
        let bend = if n.ends_with("Proximal") { 1.15 } else if n.ends_with("Intermediate") { 1.5 } else { 0.8 };
        // Across the palm.
        let to = Quat::from_rotation_z(-s * bend);
        for p in c.places.iter_mut().skip(j).step_by(JOINTS) {
            p.turn = p.turned().slerp(to, k).normalize().to_array();
        }
    }
}

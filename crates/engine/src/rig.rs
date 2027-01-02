//! Skeletons of imported models: their bones, their animations, and which bones move each corner.
//!
//! The graphics card moves the corners (`shaders/pose.wgsl`). Here it is decided which animation plays,
//! and where every bone is at a moment.

use crate::limbs::{Below, Feet, Limbs};
use crate::player::{Act, Leap};
use crate::world::STEP;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

mod heft;
mod hold;
mod steps;

/// Animations are kept as this many poses a second, and blended in between.
pub const RATE: f32 = 30.0;
/// Longer animations are cut.
pub const LONGEST: f32 = 120.0;
/// Seconds to go over from one animation to the next.
const FADE: f32 = 0.18;

/// Where a bone is, seen from the one it hangs on.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Place {
    pub at: Vec3,
    pub turn: [f32; 4],
    pub size: Vec3,
}

impl Default for Place {
    fn default() -> Self {
        Self::new(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
    }
}

impl Place {
    pub fn new(at: Vec3, turn: Quat, size: Vec3) -> Self {
        Self { at, turn: turn.to_array(), size }
    }
    pub fn turned(&self) -> Quat {
        Quat::from_array(self.turn)
    }
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.size, self.turned(), self.at)
    }
    fn blend(&self, to: &Place, t: f32) -> Place {
        let (a, b) = (Vec4::from(self.turn), Vec4::from(to.turn));
        // The short way round.
        let b = if a.dot(b) < 0.0 { -b } else { b };
        Place { at: self.at.lerp(to.at, t), turn: a.lerp(b, t).normalize_or(Vec4::W).to_array(), size: self.size.lerp(to.size, t) }
    }
    fn is_near(&self, o: &Place) -> bool {
        self.at.abs_diff_eq(o.at, 1e-4 * (1.0 + self.at.length())) && self.turned().dot(o.turned()).abs() > 0.99999 && self.size.abs_diff_eq(o.size, 1e-3)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bone {
    pub name: String,
    /// Always comes before this one in the list.
    pub parent: Option<u16>,
}

/// Bones in a row that swing by themselves, such as a lock of hair or the end of a scarf.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spring {
    pub bones: Vec<u16>,
    /// Where the last bone ends, seen from its start.
    pub tip: [f32; 3],
    /// How strongly it is pulled back to where the animation has it, and how quickly it comes to rest.
    pub stiff: f32,
    pub drag: f32,
    /// Metres a second, each second.
    pub gravity: f32,
    pub wind: f32,
    /// How thick it is, to stay outside of the body.
    pub radius: f32,
    /// How far each bone may bend away from where the animation has it, in radians, so that hair never ends up in front of the face.
    #[serde(default = "any_way")]
    pub reach: f32,
}
fn any_way() -> f32 {
    std::f32::consts::PI
}

/// A joint that somebody can move: a door, a drawer, the arm of a robot. Its bone turns around its own middle, or slides away from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hinge {
    pub bone: u16,
    pub name: String,
    /// It slides, in metres. Otherwise it turns, in degrees.
    pub slides: bool,
    /// As its bone sees it.
    pub axis: [f32; 3],
    /// What it says where the model was made.
    pub rest: f32,
    /// How far it goes, if anything stops it.
    pub low: Option<f32>,
    pub high: Option<f32>,
    /// It goes along with another one, as the fingers of a gripper do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<Follow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Follow {
    pub hinge: u16,
    pub times: f32,
    pub plus: f32,
}

impl Hinge {
    pub fn within(&self, v: f32) -> f32 {
        let v = if v.is_finite() { v } else { self.rest };
        v.max(self.low.unwrap_or(f32::MIN)).min(self.high.unwrap_or(f32::MAX))
    }
    /// A button, which only goes a little way in.
    pub fn tiny(&self) -> bool {
        self.slides && self.low.zip(self.high).is_some_and(|(a, b)| b - a < 0.03)
    }
    pub fn shown(&self, v: f32) -> String {
        if self.tiny() { format!("{:.1} mm", v * 1000.0) } else if self.slides { format!("{:.1} cm", v * 100.0) } else { format!("{v:.0}°") }
    }
}

/// How the joints of something stand and where they are going.
#[derive(Clone, Debug, Default)]
struct Bend {
    old: Vec<f32>,
    now: Vec<f32>,
    goal: Vec<f32>,
    /// Units a second. 0 goes at the usual pace.
    pace: Vec<f32>,
}

/// A part of the body that swinging things don't go through.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ball {
    pub bone: u16,
    pub at: [f32; 3],
    pub radius: f32,
}

/// How four joints share a corner of the mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Pod, Zeroable)]
pub struct Share {
    pub joints: [u16; 4],
    pub parts: [u8; 4],
}

impl Share {
    pub fn new(mut all: Vec<(u16, f32)>) -> Self {
        all.retain(|w| w.1 > 0.0 && w.1.is_finite());
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.truncate(4);
        let sum: f32 = all.iter().map(|w| w.1).sum();
        let mut s = Self { joints: [0; 4], parts: [0; 4] };
        for (i, (joint, part)) in all.iter().enumerate() {
            s.joints[i] = *joint;
            s.parts[i] = (part / sum * 255.0).round() as u8;
        }
        if s.parts == [0; 4] {
            s.parts[0] = 255;
        }
        s
    }
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    /// How fast somebody walks with it, in metres a second at the model's own size. 0 when it stays in place.
    pub speed: f32,
    /// One pose after the other, each with a place for every bone.
    pub places: Vec<Place>,
}

/// What a file says about its skeleton, in the measure of the file.
#[derive(Default)]
pub struct Raw {
    pub bones: Vec<Bone>,
    pub rest: Vec<Place>,
    /// Which bone each joint follows, and the way from the imported shape to that bone.
    pub joints: Vec<(u16, Mat4)>,
    pub clips: Vec<Clip>,
    /// Its shape hangs on bones, so animations from other files can move it too.
    pub skin: bool,
    pub springs: Vec<Spring>,
    pub balls: Vec<Ball>,
    pub hinges: Vec<Hinge>,
    /// Its points are joints behind those above.
    pub cloth: Option<crate::cloth::Cloth>,
}

impl Raw {
    pub fn globals(&self) -> Vec<Mat4> {
        globals(&self.bones, &self.rest)
    }
    pub fn joint(&mut self, bone: usize, from: Mat4) -> u16 {
        self.joints.push((bone as u16, from));
        (self.joints.len() - 1) as u16
    }
    /// Names are tidied, and animations in which nothing moves are left out.
    pub fn tidy(&mut self, file: &str) {
        let n = self.bones.len();
        self.clips.retain(|c| c.places.len() >= n * 2 && c.places.chunks_exact(n).any(|p| p.iter().zip(&c.places).any(|(a, b)| !a.is_near(b))));
        let one = self.clips.len() == 1;
        let mut used: HashMap<String, u32> = HashMap::new();
        for c in &mut self.clips {
            let name = c.name.rsplit('|').next().unwrap_or("").trim();
            let nameless = name.is_empty() || ["mixamo.com", "take 001", "take001", "animation", "scene", "default"].contains(&name.to_lowercase().as_str());
            let name: String = if nameless && one { file } else if name.is_empty() { "animation" } else { name }.chars().take(60).collect();
            let count = used.entry(name.to_lowercase()).or_insert(0);
            *count += 1;
            c.name = if *count > 1 { format!("{name} {count}") } else { name };
        }
    }
}

fn globals(bones: &[Bone], pose: &[Place]) -> Vec<Mat4> {
    let mut all: Vec<Mat4> = Vec::with_capacity(bones.len());
    for (b, p) in bones.iter().zip(pose) {
        let own = p.matrix();
        all.push(b.parent.map_or(own, |i| all[i as usize] * own));
    }
    all
}

#[derive(Clone, Debug)]
pub struct Rig {
    pub bones: Vec<Bone>,
    pub rest: Vec<Place>,
    joints: Vec<(u16, Mat4)>,
    /// From the measure of the file to metres around the middle of the model.
    base: Mat4,
    /// One for each corner of the mesh.
    pub shares: Vec<Share>,
    pub clips: Vec<Clip>,
    /// How far it gets from its middle in any animation, where the resting shape is one metre wide.
    pub reach: Vec3,
    /// Metres from its lowest to its highest point at rest.
    pub height: f32,
    /// The same without what the project has given it, so that this can be taken away again.
    pub bare: Option<std::sync::Arc<Rig>>,
    springs: Vec<Spring>,
    balls: Vec<Ball>,
    /// What hangs and moves by itself, see `cloth.rs`.
    pub cloth: Option<std::sync::Arc<crate::cloth::Cloth>>,
    /// Joints that can be moved one by one.
    pub hinges: Vec<Hinge>,
    /// Its arms and legs, when it has them.
    pub limbs: Option<Limbs>,
    /// Faces that it makes by itself for a moment now and then. None: it only blinks.
    pub moods: Vec<u8>,
    /// Without animations, for scripts that bend it.
    pub by_hand: bool,
    /// How heavy it moves, see `heft.rs`. 0 for figures that don't care, 1 for a big man.
    pub heft: f32,
    /// One of a crowd, who stands well at rest: seen from far away it isn't bent, and all of its kind are drawn at once.
    pub crowd: bool,
    /// For animations that were given to it (`motion/`): where the figure goes with them (x, z) and how it turns, in its own metres and
    /// radians, for every picture. By the number of the animation.
    pub paths: HashMap<usize, Vec<Vec3>>,
    /// Which animation is for what. Names are only read for it once, as every figure asks for it many times in a step.
    /// Whoever changes `clips` empties it.
    known: std::sync::OnceLock<[Option<u32>; ROLES.len()]>,
}

/// Where each joint has moved the shape, as the rows of a matrix. For the graphics card.
pub type Figure = Vec<[Vec4; 3]>;

#[derive(Serialize, Deserialize)]
pub struct Head {
    bones: Vec<Bone>,
    joints: Vec<(u16, [f32; 16])>,
    base: [f32; 16],
    clips: Vec<(String, f32, f32, usize)>,
    reach: [f32; 3],
    height: f32,
    shares: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    springs: Vec<Spring>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    balls: Vec<Ball>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hinges: Vec<Hinge>,
}

/// The bones from the hips to the chest.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    hips: usize,
    spine: usize,
    chest: usize,
}

impl Rig {
    /// `base` goes from the measure of the file to metres around the middle of the model.
    pub fn new(raw: Raw, base: Mat4, shares: Vec<Share>) -> Self {
        let back = base.inverse();
        let joints = raw.joints.iter().map(|(b, m)| (*b, *m * back)).collect();
        let mut rig = Self { moods: vec![], by_hand: false, heft: 0.0, crowd: false, bare: None, paths: HashMap::new(), known: Default::default(), limbs: Limbs::find(&raw.bones).filter(|_| raw.skin), bones: raw.bones, rest: raw.rest, joints, base, shares, clips: vec![], reach: Vec3::splat(0.5), height: 1.0, springs: raw.springs, balls: raw.balls, hinges: raw.hinges, cloth: raw.cloth.map(|c| std::sync::Arc::new(c.moved(base))) };
        for c in raw.clips {
            rig.add(c);
        }
        rig
    }

    /// Take in an animation for exactly these bones. One of the same name is replaced.
    pub fn add(&mut self, mut c: Clip) {
        // Who made it may know its speed better than what can be seen.
        let own = c.speed;
        c.speed = self.keep_in_place(&mut c);
        if own > 0.0 {
            c.speed = own;
        }
        self.known = Default::default();
        match self.clips.iter_mut().find(|o| o.name.eq_ignore_ascii_case(&c.name)) {
            Some(old) => *old = c,
            None => self.clips.push(c),
        }
    }

    /// Take in an animation that is ready as it is, made by `motion/` for exactly these bones. `corners` are those of the mesh, as in `measure`.
    pub fn teach(&mut self, c: Clip, path: Vec<Vec3>, corners: &[Vec3], size: Vec3) {
        let (frames, n) = (self.frames(&c), c.name.clone());
        let step = (corners.len() / 600).max(1);
        let mut reach = self.reach / 1.05;
        for f in (0..frames).step_by((frames / 16).max(1)) {
            let figure = self.figure(self.frame(&c, f));
            for i in (0..corners.len()).step_by(step) {
                reach = reach.max((self.moved(&figure, i, corners[i] * size) / size).abs());
            }
        }
        if reach.is_finite() {
            self.reach = self.reach.max(reach * 1.05);
        }
        self.known = Default::default();
        let i = self.find(&n).unwrap_or(self.clips.len());
        if i == self.clips.len() {
            self.clips.push(c);
        } else {
            self.clips[i] = c;
        }
        self.paths.remove(&i);
        if !path.is_empty() {
            self.paths.insert(i, path);
        }
    }
    /// Take over what an older model of the same bones could do and this one can't.
    pub fn keep_clips(&mut self, old: &Rig) {
        if old.bones.len() == self.bones.len() && old.bones.iter().zip(&self.bones).all(|(a, b)| a.name == b.name) {
            let new: Vec<Clip> = old.clips.iter().filter(|c| self.find(&c.name).is_none()).cloned().collect();
            self.clips.extend(new);
            self.known = Default::default();
        }
    }

    /// Whether its corners follow several bones, as skin does. A windmill's don't.
    pub fn has_skin(&self) -> bool {
        self.shares.iter().any(|s| s.parts[1] > 0)
    }
    /// The bone that a corner follows most.
    pub fn bone_of(&self, corner: usize) -> usize {
        let joint = self.shares[corner].joints[0] as usize;
        let joint = self.cloth.as_ref().and_then(|c| c.dots.get(joint.checked_sub(self.joints.len())?)).map_or(joint, |d| d.share.joints[0] as usize);
        self.joints[joint].0 as usize
    }
    /// Whether its bones have to be worked out at all.
    pub fn moves(&self) -> bool {
        !self.clips.is_empty() || !self.hinges.is_empty() || self.by_hand
    }
    pub fn joint_count(&self) -> usize {
        self.joints.len() + self.cloth.as_ref().map_or(0, |c| c.dots.len())
    }
    fn frames(&self, c: &Clip) -> usize {
        c.places.len() / self.bones.len().max(1)
    }
    fn frame<'a>(&self, c: &'a Clip, i: usize) -> &'a [Place] {
        &c.places[i * self.bones.len()..][..self.bones.len()]
    }
    /// Where a body can be turned in its middle.
    pub fn trunk(&self) -> Option<Trunk> {
        let l = self.limbs.as_ref()?;
        // The first bone above the hips that leads to the chest.
        let mut spine = l.chest;
        while let Some(p) = self.bones[spine].parent.map(usize::from).filter(|p| *p != l.hips) {
            spine = p;
        }
        (spine != l.hips && self.bones[spine].parent == Some(l.hips as u16)).then_some(Trunk { hips: l.hips, spine, chest: l.chest })
    }
    fn hangs_on(&self, bone: usize, on: usize) -> bool {
        let mut at = Some(bone);
        while let Some(i) = at.filter(|i| *i >= on) {
            if i == on {
                return true;
            }
            at = self.bones[i].parent.map(usize::from);
        }
        false
    }
    /// How everything above a bone is turned.
    fn turn_above(&self, pose: &[Place], bone: usize) -> Quat {
        let mut turn = Quat::IDENTITY;
        let mut at = self.bones[bone].parent;
        while let Some(i) = at {
            turn = pose[i as usize].turned() * turn;
            at = self.bones[i as usize].parent;
        }
        turn
    }
    /// What a bone hangs on, in metres around the middle of the model.
    pub fn above(&self, pose: &[Place], bone: usize) -> Mat4 {
        self.bones[bone].parent.map_or(self.base, |p| self.at(pose, p as usize))
    }
    /// Where a bone is, in metres around the middle of the model.
    pub fn at(&self, pose: &[Place], bone: usize) -> Mat4 {
        self.above(pose, bone) * pose[bone].matrix()
    }
    pub fn globals(&self, pose: &[Place]) -> Vec<Mat4> {
        globals(&self.bones, pose).into_iter().map(|m| self.base * m).collect()
    }

    /// Where someone goes is up to the game, so walking animations stay in place. Returns how fast it walks.
    fn keep_in_place(&self, c: &mut Clip) -> f32 {
        let (n, frames) = (self.bones.len(), self.frames(c));
        if frames < 2 {
            return 0.0;
        }
        let last = frames - 1;
        let base = self.base.to_scale_rotation_translation().0.x.abs().max(1e-6);
        // Falling over also ends somewhere else. Walking ends as it began, only further on.
        let alike = self.frame(c, 0).iter().zip(self.frame(c, last)).filter(|(a, b)| a.turned().dot(b.turned()).abs() > 0.98).count();
        let loops = alike * 10 >= n * 9;
        let start = globals(&self.bones, self.frame(c, 0));
        let end = globals(&self.bones, self.frame(c, last));
        let flat = |v: Vec3| {
            let v = self.base.transform_vector3(v);
            self.base.inverse().transform_vector3(Vec3::new(v.x, 0.0, v.z))
        };
        let gone = (0..n).map(|b| (b, flat(end[b].w_axis.truncate() - start[b].w_axis.truncate()))).find(|(_, g)| loops && g.length() * base > 0.25);
        if let Some((bone, gone)) = gone {
            for f in 0..frames {
                let above = self.bones[bone].parent.map_or(Mat4::IDENTITY, |p| globals(&self.bones, self.frame(c, f))[p as usize]);
                c.places[f * n + bone].at -= above.inverse().transform_vector3(gone * (f as f32 / last as f32));
            }
            return gone.length() * base / c.seconds;
        }
        // Otherwise the foot on the ground tells: it goes backwards as fast as the body goes ahead.
        let has_child: Vec<bool> = (0..n).map(|i| self.bones.iter().any(|b| b.parent == Some(i as u16))).collect();
        let used: Vec<usize> = (0..n).filter(|i| self.joints.iter().any(|j| j.0 as usize == *i) || !has_child[*i]).collect();
        let places: Vec<Vec<Vec3>> = (0..frames).map(|f| {
            let g = self.globals(self.frame(c, f));
            used.iter().map(|i| g[*i].w_axis.truncate()).collect()
        }).collect();
        let time = c.seconds / last as f32;
        let mut speeds: Vec<f32> = places.windows(2).filter_map(|w| {
            let low = (0..used.len()).min_by(|a, b| w[0][*a].y.total_cmp(&w[0][*b].y))?;
            let d = w[1][low] - w[0][low];
            Some(Vec3::new(d.x, 0.0, d.z).length() / time)
        }).collect();
        speeds.sort_by(f32::total_cmp);
        speeds.get(speeds.len() / 2).copied().filter(|s| *s > 0.2).unwrap_or(0.0)
    }

    /// How far the shape gets from its middle. `corners` are those of the mesh, one metre wide.
    pub fn measure(&mut self, corners: &[Vec3], size: Vec3) {
        self.height = size.y;
        let step = (corners.len() / 1500).max(1);
        let mut reach = corners.iter().fold(Vec3::ZERO, |a, v| a.max(v.abs()));
        let mut look = |pose: &[Place]| {
            let f = self.figure(pose);
            for i in (0..corners.len()).step_by(step) {
                reach = reach.max((self.moved(&f, i, corners[i] * size) / size).abs());
            }
        };
        look(&self.rest);
        for c in &self.clips {
            let frames = self.frames(c);
            for f in (0..frames).step_by((frames / 16).max(1)) {
                look(self.frame(c, f));
            }
        }
        // Each joint at both of its ends, and a half turn for those that nothing stops.
        for (i, h) in self.hinges.iter().enumerate().take(200) {
            for v in [h.low.unwrap_or(h.rest - 90.0), h.high.unwrap_or(h.rest + 90.0), h.rest + 180.0] {
                let mut all: Vec<f32> = self.hinges.iter().map(|h| h.rest).collect();
                all[i] = if h.slides { h.within(v.clamp(-5.0, 5.0)) } else { h.within(v) };
                let mut pose = self.rest.clone();
                self.bend(&mut pose, &all);
                look(&pose);
            }
        }
        // What swings can point anywhere.
        let k = self.base.to_scale_rotation_translation().0.x.abs();
        let long = |s: &Spring| (Vec3::from(s.tip).length() + s.bones[1..].iter().map(|b| self.rest[*b as usize].at.length()).sum::<f32>()) * k;
        reach += Vec3::splat(self.springs.iter().map(long).fold(0.0, f32::max) * 0.7) / size;
        // Cloth flies up in a spin.
        reach += Vec3::splat(self.cloth.iter().flat_map(|c| &c.dots).map(|d| d.root.1).fold(0.0, f32::max) * 0.5) / size;
        // A little more, for what lies between the corners and the moments that were looked at.
        self.reach = if reach.is_finite() { reach * 1.05 } else { Vec3::ONE };
    }

    /// Where a corner goes, in metres. The graphics card does the same.
    pub fn moved(&self, f: &Figure, corner: usize, at: Vec3) -> Vec3 {
        let s = self.shares[corner];
        let p = at.extend(1.0);
        let sum: f32 = s.parts.iter().map(|w| *w as f32).sum();
        let one = |j: u16| f.get(j as usize).map_or(at, |m| Vec3::new(m[0].dot(p), m[1].dot(p), m[2].dot(p)));
        s.joints.iter().zip(s.parts).map(|(j, w)| one(*j) * (w as f32 / sum)).sum()
    }

    pub fn figure(&self, pose: &[Place]) -> Figure {
        let mut f = self.bent(pose);
        if let Some(c) = &self.cloth {
            c.carried(&mut f);
        }
        f
    }
    /// The same without the cloth that hangs on it.
    fn bent(&self, pose: &[Place]) -> Figure {
        let g = self.globals(pose);
        self.joints.iter().map(|(b, from)| {
            let m = (g[*b as usize] * *from).transpose();
            [m.x_axis, m.y_axis, m.z_axis]
        }).collect()
    }

    pub fn hinge(&self, name: &str) -> Option<usize> {
        self.hinges.iter().position(|h| h.name.eq_ignore_ascii_case(name.trim()))
    }
    /// What every joint says, with these in place of how it was made.
    pub fn joints(&self, set: &BTreeMap<String, f32>) -> Vec<f32> {
        let mut all: Vec<f32> = self.hinges.iter().map(|h| h.rest).collect();
        for (name, v) in set {
            if let Some(i) = self.hinge(name) {
                all[i] = self.hinges[i].within(*v);
            }
        }
        self.pull(&mut all);
        all
    }
    /// Those that follow others.
    fn pull(&self, all: &mut [f32]) {
        for (i, h) in self.hinges.iter().enumerate() {
            if let Some(f) = h.follows {
                all[i] = h.within(all[f.hinge as usize] * f.times + f.plus);
            }
        }
    }
    /// Move the bones to where the joints are.
    pub fn bend(&self, pose: &mut [Place], all: &[f32]) {
        for (h, v) in self.hinges.iter().zip(all) {
            let (by, axis) = (v - h.rest, Vec3::from(h.axis));
            let p = &mut pose[h.bone as usize];
            if h.slides {
                p.at += p.turned() * (axis * by);
            } else {
                p.turn = (p.turned() * Quat::from_axis_angle(axis, by.to_radians())).normalize().to_array();
            }
        }
    }

    fn sample(&self, clip: usize, time: f32) -> Vec<Place> {
        let c = &self.clips[clip];
        let last = self.frames(c).saturating_sub(1);
        let at = (time / c.seconds).clamp(0.0, 1.0) * last as f32;
        let (a, t) = ((at as usize).min(last), at.fract());
        let (a, b) = (self.frame(c, a), self.frame(c, (a + 1).min(last)));
        a.iter().zip(b).map(|(a, b)| a.blend(b, t)).collect()
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name.eq_ignore_ascii_case(name.trim()))
    }
    pub fn names(&self) -> Vec<&str> {
        self.clips.iter().map(|c| c.name.as_str()).collect()
    }
    /// The animation whose name says that it is for this. Short names are the plain ones, such as Walk before Walk_Backwards.
    fn role(&self, role: Role) -> Option<usize> {
        let known = self.known.get_or_init(|| ROLES.map(|words| self.named(words).map(|i| i as u32)));
        known[role.0].map(|i| i as usize)
    }
    fn named(&self, words: &[&str]) -> Option<usize> {
        let fits = |c: &Clip, w: &str| c.name.to_lowercase().split(|x: char| !x.is_alphabetic()).any(|p| p == w || w.len() > 2 && w != "air" && (p.starts_with(w) || p.ends_with(w)));
        words.iter().find_map(|w| (0..self.clips.len()).filter(|i| fits(&self.clips[*i], w)).min_by_key(|i| self.clips[*i].name.len()))
    }

    /// Its fastest way to go, if it has one beside running.
    fn sprint(&self) -> Option<usize> {
        self.role(SPRINT).filter(|s| Some(*s) != self.role(RUN))
    }

    /// How it stands before anything has happened, and in the editor.
    pub fn still(&self, wanted: Option<&str>, joints: &BTreeMap<String, f32>) -> Figure {
        let clip = match wanted {
            Some("none") => None,
            Some(name) => self.find(name),
            None => self.role(IDLE).or((self.clips.len() == 1).then_some(0)),
        };
        let mut pose = clip.map_or_else(|| self.rest.clone(), |c| self.sample(c, 0.0));
        self.bend(&mut pose, &self.joints(joints));
        self.figure(&pose)
    }

    /// Give an animation for another skeleton to this one, by the names of the bones. Also says how many bones fit.
    pub fn adopt(&self, bones: &[Bone], rest: &[Place], c: &Clip) -> (Clip, usize) {
        let simple = |s: &str| s.rsplit([':', '|']).next().unwrap_or("").to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect::<String>();
        let theirs: HashMap<String, usize> = bones.iter().enumerate().map(|(i, b)| (simple(&b.name), i)).collect();
        let pairs: Vec<Option<usize>> = self.bones.iter().map(|b| theirs.get(&simple(&b.name)).copied()).collect();
        let n = bones.len();
        let frames = c.places.len() / n.max(1);
        // With the same bones the turns can be used as they are. Otherwise only how far they turn from the resting shape.
        let sides: Vec<bool> = pairs.iter().enumerate().filter_map(|(b, i)| {
            let (a, o) = (self.rest[b].at.try_normalize()?, rest[(*i)?].at.try_normalize()?);
            Some(a.dot(o) > 0.98)
        }).collect();
        let same = sides.iter().filter(|s| **s).count() * 5 >= sides.len() * 4;
        let travels = |i: usize| (0..frames).any(|f| !c.places[f * n + i].at.abs_diff_eq(c.places[i].at, 1e-3 * (1.0 + c.places[i].at.length())));
        // Only the hips really move from their place. Other bones keep the length that this body gives them.
        let hips = (0..pairs.len()).find(|b| pairs[*b].is_some_and(travels));
        let mut places = Vec::with_capacity(frames * self.bones.len());
        for f in 0..frames {
            for (b, own) in self.rest.iter().enumerate() {
                let Some(i) = pairs[b] else {
                    places.push(*own);
                    continue;
                };
                let (now, was) = (c.places[f * n + i], rest[i]);
                let mut p = *own;
                p.turn = if same { now.turn } else { (own.turned() * was.turned().inverse() * now.turned()).normalize().to_array() };
                if hips == Some(b) {
                    let k = if was.at.length() > 1e-4 { own.at.length() / was.at.length() } else { 1.0 };
                    p.at = own.at + (now.at - was.at) * if k > 1e-4 { k } else { 1.0 };
                }
                places.push(p);
            }
        }
        (Clip { name: c.name.clone(), seconds: c.seconds, speed: 0.0, places }, pairs.iter().flatten().count())
    }

    // Saving

    pub fn head(&self) -> Head {
        Head {
            bones: self.bones.clone(),
            joints: self.joints.iter().map(|(b, m)| (*b, m.to_cols_array())).collect(),
            base: self.base.to_cols_array(),
            clips: self.clips.iter().map(|c| (c.name.clone(), c.seconds, c.speed, c.places.len())).collect(),
            reach: self.reach.to_array(),
            height: self.height,
            shares: self.shares.len(),
            springs: self.springs.clone(),
            balls: self.balls.clone(),
            hinges: self.hinges.clone(),
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = bytemuck::cast_slice(&self.rest).to_vec();
        out.extend_from_slice(bytemuck::cast_slice(&self.shares));
        for c in &self.clips {
            out.extend_from_slice(bytemuck::cast_slice(&c.places));
        }
        out
    }
    /// Nothing when the file is damaged.
    pub fn read(h: Head, bytes: &[u8], corners: usize) -> Option<Self> {
        let n = h.bones.len();
        let sound = n > 0
            && h.shares == corners
            && h.bones.iter().enumerate().all(|(i, b)| b.parent.is_none_or(|p| (p as usize) < i))
            && h.joints.iter().all(|j| (j.0 as usize) < n)
            && h.clips.iter().all(|c| c.1 > 0.0 && c.3 >= n && c.3 % n == 0)
            && h.springs.iter().all(|s| !s.bones.is_empty() && s.bones.iter().all(|b| (*b as usize) < n))
            && h.balls.iter().all(|b| (b.bone as usize) < n)
            && h.hinges.iter().all(|j| (j.bone as usize) < n && j.follows.is_none_or(|f| (f.hinge as usize) < h.hinges.len()));
        if !sound {
            return None;
        }
        let mut rest = bytes;
        let mut take = |count: usize, each: usize| -> Option<&[u8]> {
            let (a, b) = rest.split_at_checked(count.checked_mul(each)?)?;
            rest = b;
            Some(a)
        };
        let places = bytemuck::pod_collect_to_vec(take(n, size_of::<Place>())?);
        let shares: Vec<Share> = bytemuck::pod_collect_to_vec(take(h.shares, size_of::<Share>())?);
        let mut clips = vec![];
        for (name, seconds, speed, count) in h.clips {
            clips.push(Clip { name, seconds, speed, places: bytemuck::pod_collect_to_vec(take(count, size_of::<Place>())?) });
        }
        let joints: Vec<_> = h.joints.iter().map(|(b, m)| (*b, Mat4::from_cols_array(m))).collect();
        let fits = rest.is_empty() && shares.iter().all(|s| s.joints.iter().all(|j| (*j as usize) < joints.len()));
        let skin = shares.iter().any(|s| s.parts[1] > 0);
        fits.then_some(Self { moods: vec![], by_hand: false, heft: 0.0, crowd: false, bare: None, paths: HashMap::new(), known: Default::default(), limbs: Limbs::find(&h.bones).filter(|_| skin), bones: h.bones, rest: places, joints, base: Mat4::from_cols_array(&h.base), shares, clips, reach: h.reach.into(), height: h.height, springs: h.springs, balls: h.balls, hinges: h.hinges, cloth: None })
    }
}

/// What an animation can be for: a line of `ROLES`.
#[derive(Clone, Copy, PartialEq)]
struct Role(usize);
const IDLE: Role = Role(0);
const WALK: Role = Role(1);
const RUN: Role = Role(2);
/// Faster than running, for models that have both.
const SPRINT: Role = Role(3);
const JUMP: Role = Role(4);
const FALL: Role = Role(5);
/// Falling, but never a jump instead.
const ONLY_FALL: Role = Role(6);
const FALL_OR_AIR: Role = Role(7);
const LAND: Role = Role(8);
/// The words in the names of the animations for each.
const ROLES: [&[&str]; 21] = [
    &["idle", "stand", "breath", "wait"], &["walk"], &["run", "jog", "sprint", "gallop"], &["sprint", "gallop"], &["jump", "leap"],
    &["fall", "air", "jump"], &["fall"], &["fall", "air"], &["land"],
    // What agile players do. Models without such an animation run, jump or fall instead.
    &["dash"], &["airdash", "dash"], &["slide", "sliding"], &["crouch", "sneak"], &["climb", "mantle", "vault"], &["wall"], &["hang", "zipline", "ride"],
    &["dive"], &["wallrun", "run"], &["roll"], &["glide"], &["grapple", "hang"],
];
impl Role {
    fn of(act: Act) -> Option<Self> {
        Some(Self(9 + match act {
            Act::None => return None,
            Act::Dash => 0,
            Act::AirDash => 1,
            Act::Slide => 2,
            Act::Crouch => 3,
            Act::Climb => 4,
            Act::Wall => 5,
            Act::Ride => 6,
            Act::Dive => 7,
            Act::Run => 8,
            Act::Roll => 9,
            Act::Glide => 10,
            Act::Grapple => 11,
        }))
    }
}

/// How something moves right now, which decides what it plays by itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Going {
    /// Metres a second along the ground.
    pub speed: f32,
    /// Up or down, only while in the air.
    pub air: Option<f32>,
    /// The same with its direction, in the world.
    pub way: Vec3,
    /// How large it is, compared with the model.
    pub scale: f32,
    /// Where its middle is and how it is turned.
    pub at: Vec3,
    pub turn: Quat,
    /// Too far away for anybody to see its clothes move.
    pub distant: bool,
    /// Tells figures apart, so that they don't all blink at once.
    pub seed: u32,
    /// What an agile player does, and how many seconds that takes. 0 for as long as the animation is.
    pub act: Act,
    pub seconds: f32,
    /// How many jumps a player has made, and which was the last. None for everybody else.
    pub leapt: Option<(u8, Leap)>,
}

/// Everything about a figure that swings by itself, in the world.
#[derive(Clone, Debug, Default)]
struct Swing {
    /// For each swinging bone: where it ends now, and a step ago.
    ends: Vec<(Vec3, Vec3)>,
    /// The turns of those bones, a step ago and now.
    turns: Vec<(Quat, Quat)>,
    last: (Vec3, Quat),
    time: f32,
}

impl Swing {
    fn step(&mut self, rig: &Rig, pose: &[Place], g: &Going) {
        let to_world = Mat4::from_scale_rotation_translation(Vec3::splat(g.scale), g.turn, g.at);
        let mut all: Vec<Mat4> = rig.globals(pose).into_iter().map(|m| to_world * m).collect();
        // On the page for characters, somebody can get other hair while they move.
        if self.ends.len() != rig.springs.iter().map(|s| s.bones.len()).sum::<usize>() {
            (self.ends, self.turns) = (vec![], vec![]);
        }
        let first = self.ends.is_empty();
        self.time += STEP;
        // After a jump to another place, everything comes along at once.
        let gone = g.at.distance(self.last.0) > 1.5;
        let (old_at, old_turn) = if first { (g.at, g.turn) } else { self.last };
        let round = g.turn * old_turn.inverse();
        self.last = (g.at, g.turn);
        let balls: Vec<(Vec3, f32)> = rig.balls.iter().map(|b| {
            let m = all[b.bone as usize];
            (m.transform_point3(b.at.into()), b.radius * m.x_axis.truncate().length())
        }).collect();
        // A breeze from the side that comes and goes.
        let t = self.time + g.seed as f32 * 3.1;
        let breeze = Vec3::new(0.8, 0.12, -0.35) * (0.45 + 0.35 * (t * 0.9).sin() + 0.25 * (t * 2.3 + 1.0).sin());
        let plain = all.clone();
        let mut i = 0;
        for s in &rig.springs {
            for (k, bone) in s.bones.iter().enumerate() {
                let (bone, local) = (*bone as usize, &pose[*bone as usize]);
                let above = rig.bones[bone].parent.map_or(to_world, |p| all[p as usize]);
                let own = above * local.matrix();
                let next: Vec3 = s.bones.get(k + 1).map_or(s.tip.into(), |b| pose[*b as usize].at);
                let head = own.w_axis.truncate();
                // Pulled towards where the animation has it, not further round with the bone before, or long hair would curl up.
                let aim = head + plain[bone].transform_vector3(next);
                let long = aim.distance(head).max(1e-5);
                if first {
                    self.ends.push((aim, aim));
                    self.turns.push((local.turned(), local.turned()));
                }
                let (now, before) = &mut self.ends[i];
                if gone {
                    for p in [&mut *now, &mut *before] {
                        *p = g.at + round * (*p - old_at);
                    }
                }
                // Most of the air goes along with the body, or hair would stand straight back while running.
                let along = (g.at + round * (*now - old_at) - *now) * if gone { 0.0 } else { 0.86 };
                let gust = breeze * s.wind * (1.0 + 0.6 * (t * 3.1 + i as f32 * 0.7).sin());
                let pull = (aim - *now) * s.stiff - Vec3::Y * s.gravity + gust;
                let mut p = *now + along + (*now - *before - along) * (1.0 - s.drag * STEP) + pull * STEP * STEP;
                p = head + (p - head).normalize_or(aim - head) * long;
                for (at, r) in &balls {
                    let r = r + s.radius * g.scale;
                    // What lies inside at rest has to be allowed to stay there.
                    let r = r.min(aim.distance(*at));
                    let d = p - *at;
                    if d.length_squared() < r * r {
                        p = *at + d.normalize_or(Vec3::Y) * r;
                        p = head + (p - head).normalize_or(aim - head) * long;
                    }
                }
                let (rest, mut way) = ((aim - head) / long, (p - head) / long);
                let (angle, side) = (rest.angle_between(way), rest.cross(way));
                if angle > s.reach {
                    way = Quat::from_axis_angle(side.normalize_or(rest.any_orthonormal_vector()), s.reach) * rest;
                    p = head + way * long;
                    // Come to a stop there instead of pushing on against the limit.
                    *now = p - along - (p - *now - along) * 0.5;
                }
                (*before, *now) = (*now, p);
                let turn = Quat::from_rotation_arc(rest, way);
                let own_turn = plain[bone].to_scale_rotation_translation().1;
                let local_turn = (above.to_scale_rotation_translation().1.inverse() * turn * own_turn).normalize();
                self.turns[i] = (self.turns[i].1, local_turn);
                all[bone] = above * Place { turn: local_turn.to_array(), ..*local }.matrix();
                i += 1;
            }
        }
    }
}

/// An animation that leads from one thing into the next and is left out as soon as something else begins.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lead {
    clip: usize,
    rate: f32,
    air: bool,
    /// Only while it is about so fast.
    speeds: (f32, f32),
}

/// What somebody did a step ago.
#[derive(Clone, Copy, Debug, Default)]
struct Was {
    act: Act,
    air: Option<f32>,
    /// How many seconds in the air, and whether that began with a move of its own, so that no second jump is shown.
    aloft: f32,
    off: bool,
    leapt: u8,
    /// How fast it went lately.
    fast: f32,
    known: bool,
}

/// What one figure is playing.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    clip: Option<usize>,
    time: f32,
    rate: f32,
    /// Started by a script: this one plays to its end first.
    once: bool,
    /// Stay in the last pose, for somebody who has fallen down.
    stay: bool,
    loops: bool,
    /// The pose to come from, and how far that is done.
    from: Option<Vec<Place>>,
    fade: f32,
    /// What is left of the movement before this one, which runs out while this one begins.
    carry: Option<Box<heft::Carry>>,
    lean: heft::Lean,
    /// It takes the figure along its path, and how far that was in the last step: ahead, to the side, and turned.
    goes: bool,
    pub gone: Option<Vec3>,
    /// Seconds that this takes. 0 is the usual time.
    slow: f32,
    /// End what a script has started after so many seconds, before its own end.
    until: Option<f32>,
    started: bool,
    /// Something short in between, such as a landing, as far as the model has it.
    lead: Option<Lead>,
    was: Was,
    /// That one begins right now.
    fresh: bool,
    /// Stopping and setting off by the metres, not by the clock.
    steps: steps::Steps,
    /// Only while one movement goes over into another.
    hold: Option<Box<hold::Hold>>,
    swing: Swing,
    worn: Option<Box<crate::cloth::Worn>>,
    /// What the arms and the chest do while the legs go on by themselves.
    upper: Option<Box<Upper>>,
    /// Where the chest is turned for that: to the left and up, in radians, a step ago and now.
    aim: [Vec2; 2],
    towards: Option<Vec3>,
    stride: Stride,
    /// How its joints stand, once anything has been asked of them.
    bend: Bend,
    /// Made when it first stands on uneven ground that it has to fit.
    feet: Option<Box<Feet>>,
    /// Where physics has put the bones of somebody who has fallen, a step ago and now.
    limp: Option<Box<[Vec<Place>; 2]>>,
    /// How far a script has turned each bone on top of everything else, a step ago and now.
    bent: Option<Box<[Vec<Quat>; 2]>>,
    /// Which of the faces in its picture a script wants.
    pub face: Option<u8>,
    seed: u32,
    /// Seconds since it was made.
    age: f32,
}

/// The face that a figure shows, and the one that a script has asked for. Drawn figures blink by themselves and only need the second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    pub shown: u8,
    pub wanted: Option<u8>,
}

/// An animation for everything from the spine up.
#[derive(Clone, Debug)]
struct Upper {
    clip: usize,
    time: f32,
    rate: f32,
    /// How many seconds it goes on after its end, in its last pose.
    hold: f32,
    /// How much of it counts, a step ago and now.
    much: [f32; 2],
    /// What it did before, when it starts again in the middle, and how much of that is left.
    from: Option<(Vec<Place>, f32)>,
}

/// Somebody who looks one way and goes another turns their hips to where they go, and steps backwards when that is behind them.
#[derive(Clone, Copy, Debug, Default)]
struct Stride {
    back: bool,
    /// How far the hips are turned to the left, a step ago and now.
    turn: [f32; 2],
}

const MOST_STRIDE: f32 = 1.05;

impl Stride {
    /// Returns whether the hips turn.
    fn step(&mut self, g: &Going) -> bool {
        let way = g.turn.inverse() * g.way;
        let free = g.act == Act::None && g.air.is_none() && g.speed > 0.6 * g.scale.sqrt() && way.x.hypot(way.z) > 0.3;
        let mut to = 0.0;
        if free {
            let side = way.x.atan2(way.z);
            self.back = side.abs() > if self.back { 1.45 } else { 1.85 };
            to = if self.back { side - std::f32::consts::PI * side.signum() } else { side };
            // Those who just turn round a corner lean into it instead.
            to = if to.abs() < 0.2 { 0.0 } else { to.clamp(-MOST_STRIDE, MOST_STRIDE) };
        } else if g.speed < 0.3 {
            self.back = false;
        }
        let now = self.turn[1];
        let next = now + (to - now) * (1.0 - (-STEP * 11.0).exp());
        self.turn = [now, if (next - to).abs() < 1e-3 { to } else { next }];
        self.turn[0] != self.turn[1]
    }
}

impl Motion {
    /// Play something with the arms and the chest alone. `hold` is how long its last pose stays. Returns how many seconds it takes.
    pub fn play_upper(&mut self, rig: &Rig, name: &str, rate: f32, hold: f32) -> Result<f32, String> {
        let clip = rig.find(name).ok_or_else(|| no_such(rig, name))?;
        if rig.trunk().is_none() {
            return self.play(rig, name, rate, false);
        }
        self.fit(rig);
        let rate = rate.clamp(0.05, 20.0);
        let (much, from) = self.upper.take().map_or(([0.0; 2], None), |u| (u.much, Some((u.pose(rig, 0.0), 1.0))));
        self.upper = Some(Box::new(Upper { clip, time: 0.0, rate, hold: hold.clamp(0.0, 600.0), much, from }));
        Ok(rig.clips[clip].seconds / rate)
    }
    /// Turn what `play_upper` plays towards somewhere, as seen in the world.
    pub fn aim(&mut self, way: Vec3) {
        self.towards = way.try_normalize();
    }
    /// Which face to show: the one that a script wants, or an open one that blinks now and then.
    /// Between two blinks it sometimes makes one of its `moods`, so that the change hides behind closed eyes.
    pub fn shown_face(&self, moods: &[u8]) -> u8 {
        self.face.unwrap_or_else(|| {
            let t = self.age + (self.seed % 97) as f32 * 0.71;
            // From one count, so that both always belong to the same blink.
            let turn = (t / 3.4) as u32;
            let t = (t - turn as f32 * 3.4).max(0.0);
            // Sometimes twice in a row.
            let t = if turn % 4 == 1 && t > 0.26 { t - 0.26 } else { t };
            match t {
                t if t < 0.035 => 1,
                t if t < 0.115 => 2,
                t if t < 0.165 => 1,
                _ => {
                    // One of five times between blinks, and then not always.
                    let chance = (turn / 5).wrapping_mul(0x9e37_79b1).wrapping_add(self.seed.wrapping_mul(0x85eb_ca6b)) >> 8;
                    if turn % 5 == 3 && chance % 4 != 0 && !moods.is_empty() { moods[(chance / 4) as usize % moods.len()] } else { 0 }
                }
            }
        })
    }

    fn start(&mut self, rig: &Rig, clip: Option<usize>) {
        self.start_at(rig, clip, 0.0);
    }
    fn start_at(&mut self, rig: &Rig, clip: Option<usize>, time: f32) {
        self.fit(rig);
        let flows = self.started && clip.is_some();
        let old = flows.then(|| [self.whole(rig, 0.0), self.whole(rig, 1.0)]);
        self.carry = None;
        if self.started && !flows {
            self.from = Some(self.whole(rig, 1.0));
            self.fade = 0.0;
        }
        if flows {
            self.from = None;
        }
        self.until = None;
        (self.clip, self.time, self.rate, self.loops) = (clip, time, 1.0, true);
        (self.started, self.once, self.stay, self.goes) = (true, false, false, false);
        if let (Some([a, b]), Some(c)) = (old, clip) {
            // What it did before runs out while this begins.
            // Backwards it comes from the other side.
            let ahead = if self.stride.back && self.lead.is_none() { time + rig.clips[c].seconds - STEP } else { time + STEP };
            let new = [time, ahead % rig.clips[c].seconds.max(STEP)].map(|t| rig.sample(c, t));
            self.carry = Some(Box::new(heft::Carry::new([&a, &b], [&new[0], &new[1]], 0.30)));
            if let Some(h) = &mut self.hold {
                h.given();
            }
        }
    }

    /// Play something to its end, and then go on as before. Returns how many seconds it takes.
    pub fn play(&mut self, rig: &Rig, name: &str, rate: f32, stay: bool) -> Result<f32, String> {
        let clip = rig.find(name).ok_or_else(|| no_such(rig, name))?;
        self.start(rig, Some(clip));
        // The wind-up of a blow has to be seen.
        if let Some(c) = &mut self.carry {
            c.seconds(0.17);
        }
        (self.once, self.loops, self.rate, self.stay) = (true, false, rate.clamp(0.05, 20.0), stay);
        Ok(rig.clips[clip].seconds / self.rate)
    }
    /// Turn bones by hand, on top of what the animation does. Those that are left out go back to it.
    pub fn bend(&mut self, rig: &Rig, turns: impl Iterator<Item = (usize, Quat)>) {
        let n = rig.bones.len();
        let [_, now] = &mut **self.bent.get_or_insert_with(|| Box::new([vec![Quat::IDENTITY; n], vec![Quat::IDENTITY; n]]));
        now.fill(Quat::IDENTITY);
        turns.for_each(|(b, t)| now[b] = t);
    }
    /// A new step begins.
    pub fn settle(&mut self) {
        if let Some([old, now]) = self.bent.as_deref_mut() {
            old.copy_from_slice(now);
        }
    }
    pub fn is_bending(&self) -> bool {
        self.bent.as_deref().is_some_and(|[a, b]| a != b)
    }
    /// Stand still at this moment of an animation. For looking at one.
    pub fn show(&mut self, rig: &Rig, clip: usize, time: f32) {
        if !self.started || self.clip != Some(clip) {
            self.start(rig, Some(clip));
        }
        (self.time, self.rate, self.once, self.stay, self.loops, self.carry, self.from) = (time.min(rig.clips[clip].seconds), 0.0, true, true, false, None, None);
    }
    /// The same, and the figure goes where the movement takes it. Returns whether it goes anywhere.
    pub fn go_along(&mut self, rig: &Rig) -> bool {
        self.goes = self.once && self.clip.is_some_and(|c| rig.paths.contains_key(&c));
        self.goes
    }
    /// Physics has moved the bones to here.
    pub fn lie(&mut self, pose: Vec<Place>) {
        match &mut self.limp {
            Some(l) => {
                let [old, now] = &mut **l;
                *old = std::mem::replace(now, pose);
            }
            None => self.limp = Some(Box::new([pose.clone(), pose])),
        }
    }
    pub fn lies(&self) -> bool {
        self.limp.is_some()
    }
    /// Get up from a pose, over one knee when the model knows how to kneel. Returns how many seconds it takes.
    pub fn rise(&mut self, rig: &Rig, pose: Vec<Place>) -> f32 {
        self.limp = None;
        let knee = rig.find("Kneel");
        self.start(rig, knee.or_else(|| rig.role(IDLE)));
        (self.from, self.fade, self.slow, self.carry) = (Some(pose), 0.0, 0.7, None);
        if knee.is_some() {
            (self.once, self.loops, self.until) = (true, false, Some(0.75));
        }
        self.slow + if knee.is_some() { 0.5 } else { 0.0 }
    }
    /// End what a script has started.
    pub fn stop(&mut self) {
        (self.once, self.stay) = (false, false);
        if let Some(u) = &mut self.upper {
            u.hold = f32::MIN;
        }
    }
    /// It has begun to play something, or to stand.
    pub fn playing_any(&self) -> bool {
        self.started
    }
    pub fn playing<'a>(&self, rig: &'a Rig) -> Option<&'a str> {
        self.clip.map(|c| rig.clips[c].name.as_str())
    }

    /// Move the joints towards these, each at its own pace. The first time they are there at once. Returns whether any has moved.
    pub fn reach(&mut self, rig: &Rig, joints: &BTreeMap<String, f32>) -> bool {
        if rig.hinges.is_empty() {
            return false;
        }
        let goal = rig.joints(joints);
        let b = &mut self.bend;
        if b.now.len() != goal.len() {
            *b = Bend { old: goal.clone(), now: goal.clone(), pace: vec![0.0; goal.len()], goal };
            return true;
        }
        b.goal = goal;
        let was = std::mem::replace(&mut b.old, b.now.clone());
        for (i, h) in rig.hinges.iter().enumerate() {
            let usual = if h.slides { 0.6 } else { 120.0 };
            let step = if b.pace[i] > 0.0 { b.pace[i] } else { usual } * STEP;
            b.now[i] += (b.goal[i] - b.now[i]).clamp(-step, step);
        }
        rig.pull(&mut b.now);
        // One step more after the last, so that what lies between two steps comes to rest as well.
        b.now != b.old || was != b.old
    }
    /// Take so many seconds from where a joint is now to there.
    pub fn take(&mut self, rig: &Rig, hinge: usize, to: f32, seconds: f32) {
        let now = self.joint(rig, hinge);
        if self.bend.pace.len() != rig.hinges.len() {
            self.reach(rig, &BTreeMap::new());
        }
        self.bend.pace[hinge] = ((to - now).abs() / seconds.max(STEP)).max(1e-4);
    }
    pub fn joint(&self, rig: &Rig, hinge: usize) -> f32 {
        self.bend.now.get(hinge).copied().unwrap_or(rig.hinges[hinge].rest)
    }

    /// Whether everything that it does is there in this model, so that it can show a pose. See `fit`.
    pub fn fits(&self, rig: &Rig) -> bool {
        let (clips, bones) = (rig.clips.len(), rig.bones.len());
        let whole = self.clip.is_none_or(|c| c < clips) && self.from.as_ref().is_none_or(|f| f.len() == bones);
        whole && self.upper.as_ref().is_none_or(|u| u.clip < clips && u.from.as_ref().is_none_or(|f| f.0.len() == bones))
    }
    /// Begin anew when the model has been replaced by one with other bones or fewer animations, as when somebody changes a character's look.
    pub fn fit(&mut self, rig: &Rig) {
        if self.bend.now.len() != rig.hinges.len() {
            self.bend = Bend::default();
        }
        if !self.fits(rig) {
            *self = Self { face: self.face, seed: self.seed, age: self.age, ..Default::default() };
        }
    }

    /// One step of the game. Returns whether anything moves.
    pub fn step(&mut self, rig: &Rig, wanted: Option<&str>, going: Going) -> bool {
        self.step_on(rig, wanted, going, None)
    }
    /// The same for somebody whose feet fit the ground. `ground` is where the eye is that sees them, and what finds the ground.
    pub fn step_on(&mut self, rig: &Rig, wanted: Option<&str>, going: Going, ground: Option<(Vec3, Below)>) -> bool {
        self.fit(rig);
        self.seed = going.seed;
        self.age += STEP;
        let turns = rig.limbs.is_some() && !self.lies() && self.stride.step(&going);
        let mut moves = if self.lies() { false } else { self.go_on(rig, wanted, going) };
        moves |= turns;
        let aim = self.towards.map_or(Vec2::ZERO, |w| {
            let w = going.turn.inverse() * w;
            Vec2::new(w.x.atan2(w.z).clamp(-1.5, 1.5), w.y.clamp(-1.0, 1.0).asin().clamp(-1.0, 1.0))
        });
        self.aim = [if self.upper.as_ref().is_some_and(|u| u.much[1] > 0.0) { self.aim[1] } else { aim }, aim];
        if let Some(u) = &mut self.upper {
            moves = true;
            if !u.step(rig.clips[u.clip].seconds) || self.limp.is_some() {
                self.upper = None;
            }
        }
        let calm = going.speed < 1.5 * going.scale.max(1e-3) && self.carry.is_some();
        let holds = rig.limbs.is_some() && !self.lies() && going.air.is_none() && going.act == Act::None && (calm || self.steps.busy());
        if holds || self.hold.is_some() {
            let pose = self.loose(rig, 1.0);
            let mut h = self.hold.take().unwrap_or_default();
            self.hold = h.step(rig, &pose, &going, holds).then_some(h);
        }
        if rig.heft > 0.0 && !self.lies() {
            // Moves such as a slide lean by themselves.
            let busy = going.act != Act::None && going.act != Act::Crouch;
            let free = Going { air: going.air.or(busy.then_some(0.0)), ..going };
            moves |= self.lean.step(rig.heft, &free, rig.role(LAND).is_none());
        }
        if let Some((eye, below)) = ground.filter(|_| rig.limbs.is_some() && !self.lies()) {
            let pose = self.plain(rig, 1.0);
            moves |= self.feet.get_or_insert_default().step(rig, &pose, &going, eye, below);
        } else {
            self.feet = None;
        }
        if !rig.springs.is_empty() {
            let pose = self.standing(rig, 1.0);
            self.swing.step(rig, &pose, &going);
            moves = true;
        }
        if going.distant {
            self.worn = None;
        } else if let Some(c) = &rig.cloth {
            let bones = rig.bent(&self.pose(rig, 1.0));
            self.worn.get_or_insert_default().step(c, bones, &going);
            moves = true;
        }
        moves
    }
    /// Where its bones and its cloth are. `t` goes from the last step (0) to this one (1).
    pub fn figure(&self, rig: &Rig, t: f32) -> Figure {
        let mut f = rig.bent(&self.pose(rig, t));
        match (&rig.cloth, &self.worn) {
            (Some(c), Some(w)) => w.show(c, &mut f, t),
            (Some(c), None) => c.carried(&mut f),
            _ => {}
        }
        f
    }
    fn over(&self) -> f32 {
        if self.slow > 0.0 { self.slow } else { FADE }
    }
    fn go_on(&mut self, rig: &Rig, wanted: Option<&str>, going: Going) -> bool {
        let over = self.clip.is_none_or(|c| self.time >= self.until.unwrap_or(f32::MAX).min(rig.clips[c].seconds));
        if !self.once || over && !self.stay {
            let was = self.was.act;
            let (clip, rate) = match wanted {
                Some("none") => (None, 1.0),
                Some(name) => (rig.find(name), 1.0),
                None => self.lead(rig, going).or_else(|| self.steps(rig, going)).unwrap_or_else(|| self.choose(rig, going)),
            };
            let stepping = wanted.is_none() && self.steps.busy();
            let again = wanted.is_none() && (self.lead.is_some() || stepping) && self.fresh;
            if !self.started || self.once || clip != self.clip || again {
                // From walking to running, the feet stay in step.
                let step = |c: Option<usize>| c.is_some() && (c == rig.role(WALK) || c == rig.role(RUN) || c == rig.sprint());
                let part = self.clip.filter(|_| step(self.clip) && step(clip)).map(|c| self.time / rig.clips[c].seconds);
                let rising = self.until.is_some();
                let time = if let (Some(part), Some(c)) = (part, clip) { part.fract() * rig.clips[c].seconds } else if stepping { self.steps.from } else { 0.0 };
                let changed = was != going.act;
                self.start_at(rig, clip, time);
                if let Some(c) = &mut self.carry {
                    c.seconds(if changed && matches!(was, Act::Dash | Act::Roll) && self.lead.is_some_and(|l| l.air) { 0.5 } else { length(going, self.lead, changed) });
                }
                self.slow = if rising { 0.5 } else { 0.0 };
                self.loops = wanted.is_some() || self.lead.is_none() && !stepping && (going.air.is_none() || clip == rig.role(ONLY_FALL) || going.act != Act::None && going.seconds == 0.0);
            }
            self.rate = rate;
        }
        let carried = self.carry.is_some();
        if self.carry.as_mut().is_some_and(|c| !c.step()) {
            self.carry = None;
        }
        let fading = self.from.is_some() || carried;
        if self.from.is_some() {
            self.fade += STEP / self.over();
            if self.fade >= 1.0 {
                (self.from, self.slow) = (None, 0.0);
            }
        }
        let Some(c) = self.clip else { return fading };
        let seconds = rig.clips[c].seconds;
        let still = !self.loops && self.time >= seconds;
        let before = self.time;
        self.time += STEP * self.rate;
        self.time = if self.loops { self.time.rem_euclid(seconds) } else { self.time.clamp(0.0, seconds) };
        self.gone = rig.paths.get(&c).filter(|_| self.goes && self.time > before).map(|p| {
            let at = |t: f32| {
                let x = (t / seconds).clamp(0.0, 1.0) * (p.len() - 1) as f32;
                p[x as usize].lerp(p[(x as usize + 1).min(p.len() - 1)], x.fract())
            };
            let (a, b) = (at(before), at(self.time));
            // Seen from how it was turned a step ago.
            let way = Quat::from_rotation_y(-a.z) * Vec3::new(b.x - a.x, 0.0, b.y - a.y);
            Vec3::new(way.x, way.z, b.z - a.z)
        });
        fading || !still
    }

    /// What comes between the last thing and the next: jumps of every kind, landings, getting up from a slide and stopping.
    fn lead(&mut self, rig: &Rig, g: Going) -> Option<(Option<usize>, f32)> {
        self.fresh = false;
        let k = g.scale.max(1e-3);
        let speed = g.speed / k.sqrt();
        let old = self.was;
        let now = &mut self.was;
        (now.act, now.air, now.known) = (g.act, g.air, true);
        now.fast = speed.max(old.fast - (old.fast + 4.0) * 3.0 * STEP);
        now.aloft = if g.air.is_some() { old.aloft + STEP } else { 0.0 };
        now.off = g.air.is_some() && (old.off || g.act != Act::None);
        let jump = g.leapt.filter(|l| l.0 != old.leapt && old.known && g.air.is_some());
        now.leapt = g.leapt.map_or(0, |l| l.0);
        now.off |= jump.is_some();
        let find = |name: &str, rate: f32, air: bool, speeds: (f32, f32)| rig.find(name).map(|clip| Lead { clip, rate, air, speeds });
        let any = (0.0, f32::MAX);
        let paced = (speed / 8.8).clamp(0.6, 1.4);
        let new = if g.act != Act::None {
            self.lead = None;
            None
        } else if let Some((_, kind)) = jump {
            find(match kind { Leap::Ground => "Jump", Leap::Air => "AirJump", Leap::Dash => "DashJump", Leap::Wall => "WallJump" }, 1.0, true, any)
        } else if let (None, Some(_)) = (g.air, old.air.filter(|f| *f < -2.5 * k.sqrt() && old.aloft > 0.2)) {
            if speed > 3.0 { find("LandRun", paced, false, (2.0, f32::MAX)) } else { find("Land", 1.0, false, (0.0, 3.4)) }
        } else if old.act == Act::Slide && g.air.is_none() && speed > 2.0 {
            find("SlideUp", paced, false, (1.6, f32::MAX))
        } else if g.air.is_none() && self.lead.is_none() && speed < 1.2 && old.fast > 4.0 && !rig.find("Stop").is_some_and(|c| rig.paths.contains_key(&c)) && self.clip.is_some_and(|c| Some(c) == rig.role(WALK) || Some(c) == rig.role(RUN) || Some(c) == rig.sprint()) {
            self.was.fast = speed;
            find("Stop", 1.0, false, (0.0, 1.8))
        } else {
            None
        };
        // Nobody lands or stops ahead who goes backwards.
        let new = new.filter(|l| l.air || !self.stride.back);
        if let Some(l) = new {
            (self.lead, self.fresh) = (Some(l), true);
        }
        let l = self.lead?;
        let over = !self.fresh && (self.clip != Some(l.clip) || self.time >= rig.clips[l.clip].seconds);
        if over || l.air != g.air.is_some() || speed < l.speeds.0 || speed > l.speeds.1 {
            self.lead = None;
            return None;
        }
        Some((Some(l.clip), l.rate))
    }

    /// Standing, walking, running and jumping, as far as the model can do them.
    fn choose(&self, rig: &Rig, g: Going) -> (Option<usize>, f32) {
        let (idle, walk, run, sprint) = (rig.role(IDLE), rig.role(WALK), rig.role(RUN), rig.sprint());
        if let Some(c) = Role::of(g.act).and_then(|r| rig.role(r))
        {
            // Crouching stands still when its player does.
            let rate = if g.act == Act::Crouch { (g.speed / (2.4 * g.scale.max(1e-3))).min(1.8) } else if g.seconds > 0.0 { rig.clips[c].seconds / g.seconds * 0.99 } else { 1.0 };
            return (Some(c), rate);
        }
        if let Some(up) = g.air
            && let Some(c) = if up > 0.0 && !self.was.off { rig.role(JUMP) } else { rig.role(FALL) }
        {
            // The same jump goes on when it turns into a fall.
            let same = rig.role(JUMP).filter(|j| self.clip == Some(*j) && rig.role(FALL_OR_AIR).is_none());
            return (same.or(Some(c)), 1.0);
        }
        let k = g.scale.max(1e-3);
        if g.speed > 0.15 * k.sqrt() && (walk.is_some() || run.is_some()) {
            let pace = |c: Option<usize>, usual: f32| c.map(|c| rig.clips[c].speed).filter(|s| *s > 0.0).unwrap_or(usual) * k;
            let (slow, fast) = (pace(walk, 1.5), pace(run, 4.0));
            let back = if self.stride.back { -1.0 } else { 1.0 };
            // Not to and fro between the two at the border.
            let border = (slow.max(0.1) * fast.max(0.1)).sqrt() * if self.clip == run || self.clip == sprint { 0.9 } else { 1.1 };
            if let Some(s) = sprint {
                let full = pace(sprint, 8.0);
                if g.speed > (fast * full).sqrt() * if self.clip == sprint { 0.93 } else { 1.04 } {
                    return (Some(s), (g.speed / full).clamp(0.4, 2.5) * back);
                }
            }
            let (clip, own) = if walk.is_none() || run.is_some() && g.speed > border { (run, fast) } else { (walk, slow) };
            return (clip, (g.speed / own).clamp(0.4, 2.5) * back);
        }
        // A model with only one animation, such as a windmill, always plays it.
        (idle.or((rig.clips.len() == 1 && walk.is_none() && run.is_none()).then_some(0)), 1.0)
    }

    /// Where the bones are. `t` goes from the last step (0) to this one (1).
    pub fn pose(&self, rig: &Rig, t: f32) -> Vec<Place> {
        let mut pose = self.standing(rig, t);
        for (bone, (a, b)) in rig.springs.iter().flat_map(|s| &s.bones).zip(&self.swing.turns) {
            pose[*bone as usize].turn = a.lerp(*b, t).to_array();
        }
        if let Some([a, b]) = self.bent.as_deref().filter(|b| b[0].len() == pose.len()) {
            for (p, (a, b)) in pose.iter_mut().zip(a.iter().zip(b)) {
                p.turn = (p.turned() * a.lerp(*b, t)).to_array();
            }
        }
        pose
    }
    /// The same without anything that swings by itself.
    pub fn standing(&self, rig: &Rig, t: f32) -> Vec<Place> {
        if let Some([a, b]) = self.limp.as_deref() {
            return a.iter().zip(b).map(|(a, b)| a.blend(b, t)).collect();
        }
        let mut pose = self.plain(rig, t);
        if let Some(f) = &self.feet {
            f.apply(rig, &mut pose, t);
        }
        if rig.heft > 0.0 {
            self.lean.apply(rig, &mut pose, t);
        }
        pose
    }
    /// What the animations do, with the legs towards where it goes and the chest towards where it looks.
    fn plain(&self, rig: &Rig, t: f32) -> Vec<Place> {
        let mut pose = self.loose(rig, t);
        if let Some(h) = &self.hold {
            h.apply(rig, &mut pose, t);
        }
        let Some((trunk, u)) = rig.trunk().zip(self.upper.as_ref()) else { return pose };
        let late = (1.0 - t) * STEP;
        let much = u.much[0] + (u.much[1] - u.much[0]) * t;
        u.apply(rig, trunk, &mut pose, late, much * much * (3.0 - 2.0 * much), self.aim[0].lerp(self.aim[1], t));
        pose
    }
    /// The same before feet are held where they stand, and without what the arms do by themselves.
    fn loose(&self, rig: &Rig, t: f32) -> Vec<Place> {
        let mut pose = self.whole(rig, t);
        let turn = self.stride.turn[0] + (self.stride.turn[1] - self.stride.turn[0]) * t;
        let Some(trunk) = rig.trunk().filter(|_| turn != 0.0) else { return pose };
        let hips = &mut pose[trunk.hips];
        hips.turn = (Quat::from_rotation_y(turn) * hips.turned()).normalize().to_array();
        // The chest goes on looking ahead.
        let spine = &mut pose[trunk.spine];
        spine.turn = (Quat::from_rotation_y(-turn) * spine.turned()).normalize().to_array();
        pose
    }
    /// What the animation of the whole body alone does.
    fn whole(&self, rig: &Rig, t: f32) -> Vec<Place> {
        let late = (1.0 - t) * STEP;
        let mut now = self.clip.map_or_else(|| rig.rest.clone(), |c| {
            let seconds = rig.clips[c].seconds;
            let time = self.time - late * self.rate;
            rig.sample(c, if self.loops { time.rem_euclid(seconds.max(1e-3)) } else { time })
        });
        if let Some(c) = &self.carry {
            c.apply(&mut now, late);
        }
        if self.bend.now.len() == rig.hinges.len() {
            let all: Vec<f32> = self.bend.old.iter().zip(&self.bend.now).map(|(a, b)| a + (b - a) * t).collect();
            rig.bend(&mut now, &all);
        }
        let Some(from) = &self.from else { return now };
        let k = (self.fade - late / self.over()).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        from.iter().zip(&now).map(|(a, b)| a.blend(b, k)).collect()
    }
}

impl Upper {
    /// Returns false when it is over and nothing of it is left.
    fn step(&mut self, seconds: f32) -> bool {
        self.time += STEP * self.rate;
        let over = self.hold == f32::MIN || self.time > seconds + self.hold * self.rate;
        let now = self.much[1];
        self.much = [now, if over { (now - STEP / 0.26).max(0.0) } else { (now + STEP / 0.07).min(1.0) }];
        if let Some(f) = &mut self.from {
            f.1 -= STEP / 0.06;
            if f.1 <= 0.0 {
                self.from = None;
            }
        }
        self.much != [0.0; 2]
    }
    fn pose(&self, rig: &Rig, late: f32) -> Vec<Place> {
        let now = rig.sample(self.clip, (self.time - late * self.rate).clamp(0.0, rig.clips[self.clip].seconds));
        match &self.from {
            Some((from, left)) if from.len() == now.len() => now.iter().zip(from).map(|(a, b)| a.blend(b, left.clamp(0.0, 1.0))).collect(),
            _ => now,
        }
    }
    fn apply(&self, rig: &Rig, trunk: Trunk, pose: &mut [Place], late: f32, much: f32, aim: Vec2) {
        let own = self.pose(rig, late);
        let (below, own_below) = (rig.turn_above(pose, trunk.spine), rig.turn_above(&own, trunk.spine));
        // How the spine and the chest are turned in the animation, and from there towards what is aimed at, half of it each.
        let aimed = |part: f32| Quat::from_rotation_y(aim.x * part) * Quat::from_rotation_x(-aim.y * part);
        let spine = own_below * own[trunk.spine].turned();
        let chest = own[trunk.chest].turned();
        for (i, o) in own.iter().enumerate() {
            if rig.hangs_on(i, trunk.spine) {
                let mut o = *o;
                if i == trunk.spine {
                    o.turn = (below.inverse() * aimed(0.5) * spine).normalize().to_array();
                } else if i == trunk.chest {
                    o.turn = ((aimed(0.5) * spine).inverse() * aimed(1.0) * spine * chest).normalize().to_array();
                }
                pose[i] = pose[i].blend(&o, much);
            }
        }
    }
}

/// How many seconds it takes until nothing of the last movement is left. Quick moves have to be seen at once.
fn length(g: Going, lead: Option<Lead>, changed: bool) -> f32 {
    match (g.act, lead) {
        (Act::Dash | Act::AirDash | Act::Climb | Act::Roll, _) => 0.20,
        (Act::Slide, _) => 0.28,
        (Act::None, Some(l)) => if l.air { 0.16 } else { 0.18 },
        (Act::None, None) if !changed || g.air.is_some() => 0.30,
        (Act::None, None) => 0.20,
        _ => 0.26,
    }
}

pub fn no_such(rig: &Rig, name: &str) -> String {
    if rig.clips.is_empty() {
        return format!("there is no animation '{name}', because this model has none");
    }
    format!("there is no animation '{name}'. This model has: {}", rig.names().join(", "))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Two bones, one above the other. The upper one bends in "Idle", and the whole walks two metres in "Walk".
    pub fn pole() -> Raw {
        let bones = vec![Bone { name: "Hips".into(), parent: None }, Bone { name: "Head".into(), parent: Some(0) }];
        let up = |y: f32| Place::new(Vec3::Y * y, Quat::IDENTITY, Vec3::ONE);
        let rest = vec![up(0.0), up(1.0)];
        let clip = |name: &str, seconds: f32, make: &dyn Fn(f32) -> [Place; 2]| Clip {
            name: name.into(), seconds, speed: 0.0, places: (0..=30).flat_map(|i| make(i as f32 / 30.0)).collect(),
        };
        let clips = vec![
            clip("Rig|Idle", 2.0, &|t| [up(0.0), Place { turn: Quat::from_rotation_z(t).to_array(), ..up(1.0) }]),
            clip("Rig|Walk", 1.0, &|t| [Place::new(Vec3::Z * 2.0 * t, Quat::IDENTITY, Vec3::ONE), up(1.0)]),
            clip("Rig|Run", 1.0, &|t| [Place::new(Vec3::Z * 6.0 * t, Quat::IDENTITY, Vec3::ONE), up(1.0)]),
            clip("Rig|Attack", 0.5, &|t| [up(t), up(1.0)]),
        ];
        let mut raw = Raw { bones, rest, joints: vec![], clips, skin: true, ..Default::default() };
        raw.joints = raw.globals().iter().enumerate().map(|(i, m)| (i as u16, m.inverse())).collect();
        raw.tidy("pole");
        raw
    }

    pub fn model() -> crate::assets::Model {
        let mut mesh = crate::mesh::Mesh::default();
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5)] {
            mesh.vertices.push(crate::mesh::Vertex { pos: [x, y, 0.0], normal: [0.0, 0.0, 1.0], tangent: [1.0, 0.0, 0.0], uv: [0.0; 2], part: 0 });
        }
        mesh.indices = vec![0, 1, 2];
        let shares = vec![Share::new(vec![(0, 1.0)]), Share::new(vec![(0, 0.5), (1, 0.5)]), Share::new(vec![(1, 1.0)])];
        let mut rig = Rig::new(pole(), Mat4::from_translation(-Vec3::Y), shares);
        let size = Vec3::new(0.5, 2.0, 0.5);
        rig.measure(&crate::import::corners(&mesh), size);
        crate::assets::Model { mesh, size, parts: vec![], surfaces: vec![], centre: Vec3::ZERO, lamps: vec![], rig: Some(std::sync::Arc::new(rig)), drawing: None }
    }

    fn rig() -> Rig {
        let shares = vec![Share::new(vec![(0, 1.0)]), Share::new(vec![(1, 1.0)]), Share::new(vec![(0, 0.5), (1, 0.5)])];
        Rig::new(pole(), Mat4::IDENTITY, shares)
    }

    #[test]
    fn moods_come_between_two_blinks_and_scripts_go_first() {
        let mut m = Motion { seed: 5, ..Default::default() };
        let (mut last, mut seen) = (0, 0);
        for i in 0..24_000 {
            m.age = i as f32 / 120.0;
            let face = m.shown_face(&[6]);
            assert!(m.shown_face(&[]) < 3);
            // Never straight from one to the other.
            assert!(!(last == 0 && face == 6 || last == 6 && face == 0), "at {} seconds", m.age);
            (seen, last) = (seen + (face == 6) as u32, face);
        }
        assert!((1_000..8_000).contains(&seen), "{seen}");
        m.face = Some(4);
        assert_eq!(m.shown_face(&[6]), 4);
    }

    #[test]
    fn bones_carry_their_corners() {
        let r = rig();
        let corner = Vec3::new(0.0, 2.0, 0.0);
        let rest = r.figure(&r.rest);
        for i in 0..3 {
            assert!(r.moved(&rest, i, corner).distance(corner) < 1e-3);
        }
        let bent = r.figure(&r.sample(r.find("idle").unwrap(), 2.0));
        assert!(r.moved(&bent, 0, corner).distance(corner) < 1e-3, "the lower bone stays");
        let up = r.moved(&bent, 1, corner);
        assert!(up.distance(Vec3::new(-1f32.sin(), 1.0 + 1f32.cos(), 0.0)) < 1e-3, "{up}");
        assert!(r.moved(&bent, 2, corner).distance((corner + up) / 2.0) < 1e-2);
    }

    #[test]
    fn walking_stays_in_place_and_knows_its_speed() {
        let r = rig();
        assert_eq!(r.names(), ["Idle", "Walk", "Run", "Attack"]);
        let walk = &r.clips[1];
        assert!((walk.speed - 2.0).abs() < 1e-3, "{}", walk.speed);
        assert!(walk.places.iter().all(|p| p.at.z.abs() < 1e-3));
    }

    #[test]
    fn movement_decides_what_plays() {
        let r = rig();
        let mut m = Motion::default();
        let go = |speed| Going { speed, scale: 1.0, ..Default::default() };
        for (speed, name) in [(0.0, "Idle"), (2.0, "Walk"), (6.0, "Run"), (0.0, "Idle")] {
            for _ in 0..60 {
                assert!(m.step(&r, None, go(speed)));
            }
            assert_eq!(m.playing(&r), Some(name));
        }
        // Something a script starts goes to its end, and then everything is as before.
        assert_eq!(m.play(&r, "attack", 1.0, false), Ok(0.5));
        m.step(&r, None, go(2.0));
        assert_eq!(m.playing(&r), Some("Attack"));
        for _ in 0..70 {
            m.step(&r, None, go(2.0));
        }
        assert_eq!(m.playing(&r), Some("Walk"));
        assert!(m.play(&r, "Dance", 1.0, false).unwrap_err().contains("Attack"));
        // Told to stand still, it comes to rest, so that nothing has to be drawn again.
        for _ in 0..60 {
            m.step(&r, Some("none"), go(0.0));
        }
        assert!(!m.step(&r, Some("none"), go(0.0)));
    }

    #[test]
    fn hair_swings_and_comes_to_rest() {
        let mut raw = pole();
        raw.clips.truncate(1);
        raw.springs = vec![Spring { bones: vec![1], tip: [0.0, 0.0, 0.5], stiff: 60.0, drag: 6.0, gravity: 0.0, wind: 0.0, radius: 0.0, reach: 0.6 }];
        let r = Rig::new(raw, Mat4::IDENTITY, vec![]);
        let mut m = Motion::default();
        let tip = |m: &Motion, at: Vec3| at + globals(&r.bones, &m.pose(&r, 1.0))[1].transform_point3(Vec3::Z * 0.5);
        let mut at = Vec3::ZERO;
        let mut go = |m: &mut Motion, by: f32| {
            at.x += by * STEP;
            m.step(&r, Some("none"), Going { scale: 1.0, at, ..Default::default() });
            at
        };
        for _ in 0..240 {
            let at = go(&mut m, 0.0);
            assert!(tip(&m, at).distance(at + Vec3::new(0.0, 1.0, 0.5)) < 1e-3);
        }
        // It stays behind when the body starts, keeps its length, and is back soon after a stop.
        let mut at = Vec3::ZERO;
        for _ in 0..30 {
            at = go(&mut m, 3.0);
        }
        let p = tip(&m, at);
        assert!(p.x < at.x - 0.02 && (p.distance(at + Vec3::Y) - 0.5).abs() < 1e-3, "{p}");
        for _ in 0..360 {
            at = go(&mut m, 0.0);
        }
        assert!(tip(&m, at).distance(at + Vec3::new(0.0, 1.0, 0.5)) < 0.01);
        // Shaken wildly, it never bends further than it may.
        for i in 0..400 {
            at = go(&mut m, if i % 23 < 11 { 30.0 } else { -30.0 });
            let way = tip(&m, at) - at - Vec3::Y;
            assert!(way.angle_between(Vec3::Z) < 0.61, "{way}");
        }
        for _ in 0..360 {
            go(&mut m, 0.0);
        }
        // Set down far away, it does not fly there.
        at = go(&mut m, 5000.0);
        assert!(tip(&m, at).distance(at + Vec3::new(0.0, 1.0, 0.5)) < 0.05);
    }

    #[test]
    fn hair_can_change_while_somebody_moves() {
        let strand = Spring { bones: vec![1], tip: [0.0, 0.0, 0.5], stiff: 60.0, drag: 6.0, gravity: 0.0, wind: 0.0, radius: 0.0, reach: 0.6 };
        let rig = |strands: usize| {
            let mut raw = pole();
            raw.springs = vec![strand.clone(); strands];
            Rig::new(raw, Mat4::IDENTITY, vec![])
        };
        let mut m = Motion::default();
        for strands in [1, 3, 2, 0, 1] {
            let r = rig(strands);
            (0..3).for_each(|_| _ = m.step(&r, None, Going { scale: 1.0, ..Default::default() }));
            assert_eq!(m.pose(&r, 0.5).len(), r.bones.len());
        }
    }

    /// What is known about the names is always that of the animations it has now.
    #[test]
    fn names_are_read_again_when_animations_come_along() {
        let mut r = std::sync::Arc::unwrap_or_clone(crate::character::Character::read("{}").unwrap().make().unwrap().rig.unwrap());
        let same = |r: &Rig| (0..ROLES.len()).all(|i| r.role(Role(i)) == r.named(ROLES[i]));
        assert!(same(&r) && r.role(WALK).is_some() && r.role(Role::of(Act::Slide).unwrap()).is_some());
        let n = r.clips.len();
        r.add(Clip { name: "Leap".into(), ..r.clips[0].clone() });
        assert_eq!((r.role(JUMP), r.named(ROLES[JUMP.0])), (r.find("Jump"), r.find("Jump")));
        r.teach(Clip { name: "Jog".into(), ..r.clips[0].clone() }, vec![], &[], Vec3::ONE);
        assert!(r.clips.len() == n + 2 && same(&r));
        let mut bare = r.clone();
        bare.clips.truncate(1);
        bare.known = Default::default();
        assert!(same(&bare) && bare.role(WALK).is_none());
        bare.keep_clips(&r);
        assert!(same(&bare) && bare.role(WALK).is_some());
    }

    /// A whole run over the roofs: every move shows its own animation, and the limbs never jump on the way from one to the next.
    #[test]
    fn a_quick_player_flows_from_move_to_move() {
        let rig = std::sync::Arc::unwrap_or_clone(crate::character::Character::read("{}").unwrap().make().unwrap().rig.unwrap());
        let mut m = Motion::default();
        let l = rig.limbs.clone().unwrap();
        let (mut jumps, mut last, mut at) = (0u8, None::<Vec<Vec3>>, Vec3::Y);
        // Steps, speed, up or down, move, its seconds, a jump, and what has to be seen at the end.
        let (no, up, down) = (None, Some(4.0), Some(-6.0));
        let way: &[(u32, f32, Option<f32>, Act, f32, Option<Leap>, &str)] = &[
            (60, 0.0, no, Act::None, 0.0, None, "Idle"), (80, 8.8, no, Act::None, 0.0, None, "Sprint"), (30, 8.8, up, Act::None, 0.0, Some(Leap::Ground), "Jump"),
            (20, 8.8, up, Act::None, 0.0, Some(Leap::Air), "AirJump"), (20, 9.0, up, Act::None, 0.0, Some(Leap::Air), "AirJump"), (80, 8.8, down, Act::None, 0.0, None, "Fall"), (20, 8.8, no, Act::None, 0.0, None, "LandRun"),
            (81, 14.0, no, Act::Dash, 0.68, None, "Dash"), (40, 8.8, no, Act::None, 0.0, None, "Sprint"), (60, 14.0, no, Act::Slide, 0.0, None, "Slide"), (20, 9.0, no, Act::None, 0.0, None, "SlideUp"),
            (40, 14.0, no, Act::Dash, 0.68, None, "Dash"), (40, 19.0, up, Act::None, 0.0, Some(Leap::Dash), "DashJump"), (56, 17.0, Some(0.0), Act::AirDash, 0.47, None, "AirDash"), (30, 2.0, down, Act::Wall, 0.0, None, "Wall"),
            (30, 8.0, up, Act::None, 0.0, Some(Leap::Wall), "WallJump"), (50, 2.0, up, Act::Climb, 0.42, None, "Climb"), (60, 14.0, no, Act::Slide, 0.0, None, "Slide"), (90, 8.8, no, Act::None, 0.0, None, "Sprint"),
            (25, 0.0, no, Act::None, 0.0, None, "Stop"), (80, 0.0, no, Act::None, 0.0, None, "Idle"), (40, 0.0, down, Act::None, 0.0, Some(Leap::Ground), "Jump"), (20, 0.0, no, Act::None, 0.0, None, "Land"), (90, 4.0, no, Act::None, 0.0, None, "Run"),
        ];
        let mut pace = 0.0f32;
        for (k, (n, speed, air, act, seconds, leap, name)) in way.iter().enumerate() {
            jumps += leap.is_some() as u8;
            let mut most = 0.0f32;
            for _ in 0..*n {
                pace += (speed - pace) * 0.12;
                at.z += pace * STEP;
                m.step(&rig, None, Going { speed: pace, air: *air, act: *act, seconds: *seconds, leapt: Some((jumps, leap.unwrap_or_default())), scale: 1.0, at, ..Default::default() });
                let pose = m.standing(&rig, 1.0);
                let now: Vec<Vec3> = [l.hips, l.head, l.legs[0][2], l.legs[1][2], l.arms[0][2], l.arms[1][2]].map(|b| rig.at(&pose, b).w_axis.truncate()).to_vec();
                if let Some(old) = &last {
                    most = old.iter().zip(&now).fold(most, |m, (a, b)| m.max(a.distance(*b)));
                }
                last = Some(now);
            }
            println!("{k} {name}: {most:.3}");
            // A stop may begin on either foot.
            assert_eq!(m.playing(&rig).map(|n| n.trim_end_matches("Other")), Some(*name), "number {k}");
            // A hand that is thrown ahead does up to 28 metres a second for a moment.
            assert!(most < 0.24, "{name} jumps {most} m in a step");
        }
    }
    #[test]
    fn a_model_with_fewer_animations_can_take_over() {
        let r = rig();
        let mut m = Motion { seed: 7, face: Some(2), ..Default::default() };
        m.play(&r, "Attack", 1.0, false).unwrap();
        m.step(&r, None, Going { scale: 1.0, ..Default::default() });
        let mut fewer = r.clone();
        fewer.clips.truncate(1);
        fewer.known = Default::default();
        // Something new can begin before the next step too, as on the Motions page.
        for begin in [|m: &mut Motion, r: &Rig| m.show(r, 0, 0.0), |m: &mut Motion, r: &Rig| _ = m.play(r, "Idle", 1.0, false).unwrap()] {
            let mut m = m.clone();
            begin(&mut m, &fewer);
            assert_eq!((m.playing(&fewer), m.pose(&fewer, 1.0).len()), (Some("Idle"), fewer.bones.len()));
        }
        m.step(&fewer, None, Going { scale: 1.0, ..Default::default() });
        assert_eq!((m.playing(&fewer), m.face), (Some("Idle"), Some(2)));
        assert_eq!(m.pose(&fewer, 1.0).len(), fewer.bones.len());
    }

    #[test]
    fn changes_are_smooth() {
        let r = rig();
        let mut m = Motion::default();
        let go = |speed| Going { speed, scale: 1.0, ..Default::default() };
        let tip = |m: &Motion, t: f32| r.moved(&r.figure(&m.pose(&r, t)), 1, Vec3::new(0.0, 2.0, 0.0));
        let mut last = None;
        for i in 0..400 {
            m.step(&r, None, go(if (100..200).contains(&i) { 2.0 } else { 0.0 }));
            for t in [0.5, 1.0] {
                let now = tip(&m, t);
                // The end of "Idle" jumps back to its start on purpose. Nothing else may.
                assert!(last.is_none_or(|l: Vec3| l.distance(now) < 0.05) || m.time < 0.02, "a jump at step {i}: {last:?} {now}");
                last = Some(now);
            }
        }
    }

    #[test]
    fn saved_and_read_again_it_is_the_same() {
        let r = rig();
        let head: Head = serde_json::from_str(&serde_json::to_string(&r.head()).unwrap()).unwrap();
        let again = Rig::read(head, &r.bytes(), 3).unwrap();
        assert_eq!(again.shares, r.shares);
        assert_eq!(again.clips[2].places, r.clips[2].places);
        let bytes = r.bytes();
        assert!(Rig::read(r.head(), &bytes[..bytes.len() - 4], 3).is_none());
        assert!(Rig::read(r.head(), &bytes, 4).is_none());
    }

    #[test]
    fn another_body_takes_over_an_animation() {
        let mut other = pole();
        for b in &mut other.bones {
            b.name = format!("mixamorig:{}", b.name);
        }
        let r = rig();
        let (c, fit) = r.adopt(&other.bones, &other.rest, &other.clips[0]);
        assert_eq!(fit, 2);
        assert!(c.places.iter().zip(&other.clips[0].places).all(|(a, b)| a.is_near(b)));
    }
}

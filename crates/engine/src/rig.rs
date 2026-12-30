//! Skeletons of imported models: their bones, their animations, and which bones move each corner.
//!
//! The graphics card moves the corners (`shaders/pose.wgsl`). Here it is decided which animation plays,
//! and where every bone is at a moment.

use crate::world::STEP;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

/// How four joints share a corner of the mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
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
}

impl Rig {
    /// `base` goes from the measure of the file to metres around the middle of the model.
    pub fn new(raw: Raw, base: Mat4, shares: Vec<Share>) -> Self {
        let back = base.inverse();
        let joints = raw.joints.iter().map(|(b, m)| (*b, *m * back)).collect();
        let mut rig = Self { bones: raw.bones, rest: raw.rest, joints, base, shares, clips: vec![], reach: Vec3::splat(0.5), height: 1.0 };
        for c in raw.clips {
            rig.add(c);
        }
        rig
    }

    /// Take in an animation for exactly these bones. One of the same name is replaced.
    pub fn add(&mut self, mut c: Clip) {
        c.speed = self.keep_in_place(&mut c);
        match self.clips.iter_mut().find(|o| o.name.eq_ignore_ascii_case(&c.name)) {
            Some(old) => *old = c,
            None => self.clips.push(c),
        }
    }

    /// Whether its corners follow several bones, as skin does. A windmill's don't.
    pub fn has_skin(&self) -> bool {
        self.shares.iter().any(|s| s.parts[1] > 0)
    }
    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }
    fn frames(&self, c: &Clip) -> usize {
        c.places.len() / self.bones.len().max(1)
    }
    fn frame<'a>(&self, c: &'a Clip, i: usize) -> &'a [Place] {
        &c.places[i * self.bones.len()..][..self.bones.len()]
    }
    fn globals(&self, pose: &[Place]) -> Vec<Mat4> {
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
        let g = self.globals(pose);
        self.joints.iter().map(|(b, from)| {
            let m = (g[*b as usize] * *from).transpose();
            [m.x_axis, m.y_axis, m.z_axis]
        }).collect()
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
    fn role(&self, words: &[&str]) -> Option<usize> {
        let fits = |c: &Clip, w: &str| c.name.to_lowercase().split(|x: char| !x.is_alphabetic()).any(|p| p == w || w.len() > 2 && w != "air" && (p.starts_with(w) || p.ends_with(w)));
        words.iter().find_map(|w| (0..self.clips.len()).filter(|i| fits(&self.clips[*i], w)).min_by_key(|i| self.clips[*i].name.len()))
    }

    /// How it stands before anything has happened, and in the editor.
    pub fn still(&self, wanted: Option<&str>) -> Figure {
        let clip = match wanted {
            Some("none") => None,
            Some(name) => self.find(name),
            None => self.role(IDLE).or((self.clips.len() == 1).then_some(0)),
        };
        self.figure(&clip.map_or_else(|| self.rest.clone(), |c| self.sample(c, 0.0)))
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
            && h.clips.iter().all(|c| c.1 > 0.0 && c.3 >= n && c.3 % n == 0);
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
        fits.then_some(Self { bones: h.bones, rest: places, joints, base: Mat4::from_cols_array(&h.base), shares, clips, reach: h.reach.into(), height: h.height })
    }
}

const IDLE: &[&str] = &["idle", "stand", "breath", "wait"];
const WALK: &[&str] = &["walk"];
const RUN: &[&str] = &["run", "jog", "sprint", "gallop"];
const JUMP: &[&str] = &["jump", "leap"];
const FALL: &[&str] = &["fall", "air", "jump"];

/// How something moves right now, which decides what it plays by itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Going {
    /// Metres a second along the ground.
    pub speed: f32,
    /// Up or down, only while in the air.
    pub air: Option<f32>,
    /// How large it is, compared with the model.
    pub scale: f32,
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
    started: bool,
}

impl Motion {
    fn start(&mut self, rig: &Rig, clip: Option<usize>) {
        if self.started {
            self.from = Some(self.pose(rig, 1.0));
            self.fade = 0.0;
        }
        (self.clip, self.time, self.rate, self.loops) = (clip, 0.0, 1.0, true);
        (self.started, self.once, self.stay) = (true, false, false);
    }

    /// Play something to its end, and then go on as before. Returns how many seconds it takes.
    pub fn play(&mut self, rig: &Rig, name: &str, rate: f32, stay: bool) -> Result<f32, String> {
        let clip = rig.find(name).ok_or_else(|| no_such(rig, name))?;
        self.start(rig, Some(clip));
        (self.once, self.loops, self.rate, self.stay) = (true, false, rate.clamp(0.05, 20.0), stay);
        Ok(rig.clips[clip].seconds / self.rate)
    }
    /// End what a script has started.
    pub fn stop(&mut self) {
        (self.once, self.stay) = (false, false);
    }
    pub fn playing<'a>(&self, rig: &'a Rig) -> Option<&'a str> {
        self.clip.map(|c| rig.clips[c].name.as_str())
    }

    /// One step of the game. Returns whether anything moves.
    pub fn step(&mut self, rig: &Rig, wanted: Option<&str>, going: Going) -> bool {
        let over = self.clip.is_none_or(|c| self.time >= rig.clips[c].seconds);
        if !self.once || over && !self.stay {
            let (clip, rate) = match wanted {
                Some("none") => (None, 1.0),
                Some(name) => (rig.find(name), 1.0),
                None => self.choose(rig, going),
            };
            if !self.started || self.once || clip != self.clip {
                // From walking to running, the feet stay in step.
                let step = |c: Option<usize>| c.is_some() && (c == rig.role(WALK) || c == rig.role(RUN));
                let part = self.clip.filter(|_| step(self.clip) && step(clip)).map(|c| self.time / rig.clips[c].seconds);
                self.start(rig, clip);
                if let (Some(part), Some(c)) = (part, clip) {
                    self.time = part.fract() * rig.clips[c].seconds;
                }
                self.loops = wanted.is_some() || going.air.is_none();
            }
            self.rate = rate;
        }
        let fading = self.from.is_some();
        if fading {
            self.fade += STEP / FADE;
            if self.fade >= 1.0 {
                self.from = None;
            }
        }
        let Some(c) = self.clip else { return fading };
        let seconds = rig.clips[c].seconds;
        let still = !self.loops && self.time >= seconds;
        self.time += STEP * self.rate;
        self.time = if self.loops { self.time % seconds } else { self.time.min(seconds) };
        fading || !still
    }

    /// Standing, walking, running and jumping, as far as the model can do them.
    fn choose(&self, rig: &Rig, g: Going) -> (Option<usize>, f32) {
        let (idle, walk, run) = (rig.role(IDLE), rig.role(WALK), rig.role(RUN));
        if let Some(up) = g.air
            && let Some(c) = if up > 0.0 { rig.role(JUMP) } else { rig.role(FALL) }
        {
            // The same jump goes on when it turns into a fall.
            let same = rig.role(JUMP).filter(|j| self.clip == Some(*j) && rig.role(&FALL[..2]).is_none());
            return (same.or(Some(c)), 1.0);
        }
        let k = g.scale.max(1e-3);
        if g.speed > 0.15 * k.sqrt() && (walk.is_some() || run.is_some()) {
            let pace = |c: Option<usize>, usual: f32| c.map(|c| rig.clips[c].speed).filter(|s| *s > 0.0).unwrap_or(usual) * k;
            let (slow, fast) = (pace(walk, 1.5), pace(run, 4.0));
            // Not to and fro between the two at the border.
            let border = (slow.max(0.1) * fast.max(0.1)).sqrt() * if self.clip == run { 0.9 } else { 1.1 };
            let (clip, own) = if walk.is_none() || run.is_some() && g.speed > border { (run, fast) } else { (walk, slow) };
            return (clip, (g.speed / own).clamp(0.4, 2.5));
        }
        // A model with only one animation, such as a windmill, always plays it.
        (idle.or((rig.clips.len() == 1 && walk.is_none() && run.is_none()).then_some(0)), 1.0)
    }

    /// Where the bones are. `t` goes from the last step (0) to this one (1).
    pub fn pose(&self, rig: &Rig, t: f32) -> Vec<Place> {
        let late = (1.0 - t) * STEP;
        let now = self.clip.map_or_else(|| rig.rest.clone(), |c| {
            let seconds = rig.clips[c].seconds;
            let time = self.time - late * self.rate;
            rig.sample(c, if time < 0.0 && self.loops { time + seconds } else { time })
        });
        let Some(from) = &self.from else { return now };
        let k = (self.fade - late / FADE).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        from.iter().zip(&now).map(|(a, b)| a.blend(b, k)).collect()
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
        let mut raw = Raw { bones, rest, joints: vec![], clips, skin: true };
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
        let go = |speed| Going { speed, air: None, scale: 1.0 };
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
    fn changes_are_smooth() {
        let r = rig();
        let mut m = Motion::default();
        let go = |speed| Going { speed, air: None, scale: 1.0 };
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

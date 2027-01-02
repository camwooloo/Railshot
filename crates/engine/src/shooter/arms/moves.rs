//! Every movement of our weapons in the shooter. It is taken from `arms::motion`, where the script `gun` plays it, so that hands, fingers and
//! weapons move the same in both kinds of game. Here it becomes clips of bones.

use super::worn::{Style, moment_of, timing};
use super::*;
use crate::arms::motion::{Frame, Part, Place, Recorder};
use crate::arms::skin;
use crate::doc::Doc;
use glam::Mat4;
use std::path::Path;

/// A hand that isn't needed waits down there, out of sight.
const BELOW: Vec3 = vec3(-0.25, -0.8, -0.2);
/// How much further ahead a weapon is for somebody who aims.
const AIMED: Vec3 = vec3(0.0, 0.0, -0.06);
const FINGERS: usize = crate::arms::hand::BONES.len();

/// One of the hands and the arm behind it.
struct Hand {
    at: usize,
    arm: Option<usize>,
    /// The middle of its model, and where each finger bone is in it at rest.
    centre: Vec3,
    rest: Vec<Mat4>,
    above: Vec<Option<usize>>,
}

/// A weapon whose movements can be asked for.
pub(super) struct Moves {
    recorder: Recorder,
    doc: Doc,
    parts: Vec<Part>,
    hands: [Option<Hand>; 2],
    body: usize,
    /// Of the added parts: how much larger than it was made, and whether it is in the way of the sight.
    pub extras: Vec<(f32, bool)>,
    /// How much higher the eye has to be than there.
    higher: f32,
    /// How the right hand holds the weapon.
    hold: At,
    pub idle: Frame,
}

/// What somebody does, from its start to its end.
pub(super) struct Act {
    frames: Vec<Frame>,
    aims: bool,
}

fn seen(p: &Place, by: Vec3) -> At {
    At(p.at + by, p.rot)
}

impl Moves {
    /// `skin`: the name of one, or the number of a finish.
    pub fn of(arm: &str, skin: &str, root: &Path, held: &Held) -> Result<Self, String> {
        let mut doc = Doc::shelf(root);
        let mut recorder = Recorder::new(&mut doc, arm, skin)?;
        recorder.keep_still();
        let idle = recorder.take(&doc, "", 0.0, RATE, false);
        let parts = idle.parts;
        let find = |n: &str| parts.iter().position(|p| p.name == n);
        let hand = |name: &str, arm: &str| -> Option<Hand> {
            let at = find(name)?;
            let m = &doc.library.models[doc.library.find(&parts[at].model)?].1;
            let rig = m.rig.as_ref()?;
            Some(Hand { at, arm: find(arm), centre: m.centre, rest: rig.globals(&rig.rest), above: rig.bones.iter().map(|b| b.parent.map(usize::from)).collect() })
        };
        let hands = [hand("hands", "arm"), hand("left", "left-arm")];
        let body = find("body").ok_or("a weapon without a body")?;
        let frame = idle.frames.first().cloned().ok_or("nothing moves")?;
        let hold = hands[0].as_ref().map_or(At::HERE, |h| seen(&frame.places[h.at], Vec3::ZERO).back().then(seen(&frame.places[body], Vec3::ZERO)));
        let mut all = Self { recorder, doc, parts, hands, body, extras: vec![], higher: 0.0, hold, idle: frame };
        if !held.blade {
            let aims = all.act(&[], "", 0.0, true);
            let there = -aims.frames[0].places[body].at.y - held.eye().y;
            all.higher = -there;
        }
        Ok(all)
    }
    pub fn model(&self, name: &str) -> Option<&Model> {
        let p = self.parts.iter().find(|p| p.name == name)?;
        Some(&self.doc.library.models[self.doc.library.find(&p.model)?].1)
    }
    /// `before`: what was done right before it.
    pub fn act(&mut self, before: &[&str], name: &str, seconds: f32, aims: bool) -> Act {
        Act { frames: self.recorder.after(&self.doc, before, name, seconds, RATE, aims).frames, aims }
    }
    fn moved(&self, aims: bool) -> Vec3 {
        // The view looks along -Z.
        if aims { AIMED - Vec3::Y * self.higher } else { vec3(AWAY.x, AWAY.y, -AWAY.z) }
    }

    /// The bones of the arms in one picture.
    pub fn arms(&self, f: &Frame, aims: bool) -> Vec<Bone> {
        let by = self.moved(aims);
        let spine = At(Vec3::Z * EYE, Quat::IDENTITY);
        let whole = self.whole(f, aims).in_arms();
        let mut all = vec![At::HERE; ARMS.len()];
        (all[1], all[SPINE]) = (spine, spine);
        for (k, hand) in self.hands.iter().enumerate() {
            let side = if k == 0 { 1.0 } else { -1.0 };
            let first = if k == 0 { usize::from(R_HAND) } else { usize::from(L_HAND) } - 2;
            let shoulder = At(vec3(-6.0, side * 17.0, EYE - 24.0), Quat::IDENTITY);
            let (elbow, wrist) = hand.as_ref().map_or((shoulder, shoulder), |h| {
                let at = self.hand(h, f, by);
                (h.arm.map_or(at, |a| seen(&f.places[a], if f.places[h.at].seen { by } else { BELOW })), at)
            });
            (all[first], all[first + 1], all[first + 2]) = (shoulder, if hand.is_some() { elbow.in_arms() } else { elbow }, if hand.is_some() { wrist.in_arms() } else { wrist });
        }
        // How the socket of a hand is turned for every weapon there.
        let socket = At(whole.0, whole.1 * Quat::from_xyzw(0.5, -0.5, 0.5, 0.5).inverse());
        let hand = all[usize::from(R_HAND)];
        for (k, at) in [socket, hand, whole, socket].into_iter().enumerate() {
            all[usize::from(R_HAND) + 1 + k] = at;
        }
        for (k, hand) in self.hands.iter().enumerate() {
            for b in 0..FINGERS {
                all.push(hand.as_ref().map_or(spine, |h| self.hand(h, f, by).then(h.bone(&f.fingers[k], b)).in_arms()));
            }
        }
        self.bones().iter().zip(&all).map(|((_, parent), at)| usize::try_from(*parent).map_or(*at, |k| all[k].back().then(*at)).bone(1.0)).collect()
    }
    /// The arms as their models are made: every finger straight.
    pub fn rest(&self) -> Vec<Bone> {
        let mut f = self.idle.clone();
        for (k, hand) in self.hands.iter().enumerate() {
            f.fingers[k] = hand.as_ref().map_or(vec![], |h| h.rest.clone());
        }
        self.arms(&f, false)
    }
    pub fn bones(&self) -> Vec<(String, i32)> {
        let mut all: Vec<(String, i32)> = ARMS.iter().map(|(n, p)| ((*n).into(), *p)).collect();
        for (k, side) in ["R", "L"].into_iter().enumerate() {
            let first = ARMS.len() + k * FINGERS;
            let wrist = if k == 0 { R_HAND } else { L_HAND };
            for (b, name) in crate::arms::hand::BONES.iter().enumerate() {
                let above = self.hands[k].as_ref().and_then(|h| h.above[b]);
                all.push((format!("{side} {name}"), above.map_or(i32::from(wrist), |a| (first + a) as i32)));
            }
        }
        all
    }
    fn hand(&self, h: &Hand, f: &Frame, by: Vec3) -> At {
        let p = &f.places[h.at];
        seen(p, if p.seen { by } else { BELOW })
    }
    /// The weapon as the right hand holds it, whatever the weapon does in the hand.
    fn whole(&self, f: &Frame, aims: bool) -> At {
        let by = self.moved(aims);
        self.hands[0].as_ref().map_or_else(|| seen(&f.places[self.body], by), |h| self.hand(h, f, by).then(self.hold))
    }

    /// The bones of the weapon in one picture.
    pub fn weapon(&self, f: &Frame, aims: bool, held: &Held) -> Vec<Bone> {
        let by = self.moved(aims);
        let body = seen(&f.places[self.body], by);
        let on_body = |name: &str| {
            let p = self.parts.iter().position(|p| p.name == name).map(|i| &f.places[i]);
            p.map_or(STILL, |p| body.back().then(seen(p, by)).on_weapon().bone(p.size.max(0.01)))
        };
        let mut all = held.bones(self.whole(f, aims).back().then(body).on_weapon().bone(1.0), on_body("magazine"), on_body("action"));
        all.extend(self.extras.iter().enumerate().map(|(i, (grown, blocks))| {
            let mut b = on_body(&format!("piece-{i}"));
            let k = if aims && *blocks { 0.01 } else { 1.0 } / grown;
            b.s = V { x: b.s.x * k, y: b.s.y * k, z: b.s.z * k };
            b
        }));
        all
    }
    pub fn lifted(&mut self, lift: f32) {
        self.higher += lift;
    }

    /// Hands and sleeves, with their corners on the bones of `arms`.
    pub fn shape(&self, coat: &mut Coat) -> Shape {
        let mut to = Sorted::default();
        let by = self.moved(false);
        for (k, h) in self.hands.iter().enumerate().filter_map(|(k, h)| Some((k, h.as_ref()?))) {
            let first = ARMS.len() + k * FINGERS;
            if let Some(m) = self.model(&self.parts[h.at].name)
                && let Some(rig) = &m.rig
            {
                let bones = |i: u32| {
                    let s = &rig.shares[i as usize];
                    // They have to make 1 exactly: what is missing pulls a corner towards the middle of the map.
                    let all = s.parts.iter().map(|p| f32::from(*p)).sum::<f32>().max(1.0);
                    (s.joints.map(|j| (first + usize::from(j)) as u8), s.parts.map(|p| f32::from(p) / all))
                };
                coat.part(&mut to, m, &bones, self.hand(h, &self.idle, by).in_arms());
            }
            if let Some(a) = h.arm
                && let Some(m) = self.model(&self.parts[a].name)
            {
                let bone = if k == 0 { R_HAND } else { L_HAND } - 1;
                let at = seen(&self.idle.places[a], if self.idle.places[h.at].seen { by } else { BELOW });
                coat.part(&mut to, m, &|_| ([bone, 0, 0, 0], WHOLE), at.in_arms());
            }
        }
        let bones = self.bones();
        let bones: Vec<(&str, i32)> = bones.iter().map(|(n, p)| (n.as_str(), *p)).collect();
        to.shape(&bones, self.rest())
    }
}

impl Hand {
    /// Where a finger bone is on the hand, turned only as far as it is bent.
    fn bone(&self, now: &[Mat4], b: usize) -> At {
        let rest = self.rest[b];
        let foot = rest.w_axis.truncate();
        let bent = now.get(b).map_or(Mat4::IDENTITY, |m| *m * rest.inverse());
        At(self.centre + bent.transform_point3(foot), Quat::from_mat4(&bent).normalize())
    }
}

/// Makes the clips of one weapon.
pub(super) struct Player<'a> {
    pub held: Held<'a>,
    pub moves: Moves,
    pub clips: Vec<Clip>,
}

impl Player<'_> {
    /// An action for the arms and for the weapon. Its pictures are spread over the time that it takes here.
    fn add(&mut self, name: &str, seconds: f32, blend: [f32; 2], sounds: &[(f32, usize)], act: &Act) {
        for of in 0..2 {
            let one = |f: &Frame| if of == 0 { self.moves.arms(f, act.aims) } else { self.moves.weapon(f, act.aims, &self.held) };
            let sounds = if of == 0 { sounds.to_vec() } else { vec![] };
            self.clips.push(Clip { name: name.into(), of, enters: blend[0], exits: blend[1], sounds, casings: vec![], added: false, seconds, frames: act.frames.iter().map(one).collect() });
        }
    }
    /// Everything moves a little around the eye, on top of the rest: `way` gives centimetres ahead, to the right and up, and degrees.
    fn sway(&mut self, name: &str, seconds: f32, frames: usize, way: impl Fn(f32) -> (Vec3, Vec3)) {
        let count = self.moves.bones().len();
        let one = |k: usize| {
            let (by, turn) = way(k as f32 / (frames - 1).max(1) as f32);
            let turn = turn * (PI / 180.0);
            let mut all = vec![STILL; count];
            all[SPINE] = At(by, Quat::from_euler(EulerRot::ZYX, turn.z, turn.y, turn.x)).bone(1.0);
            all
        };
        self.clips.push(Clip { name: name.into(), of: 0, enters: 0.0, exits: 0.0, sounds: vec![], casings: vec![], added: true, seconds, frames: (0..frames).map(one).collect() });
    }

    pub fn sways(&mut self, heavy: f32) {
        let wave = |t: f32| (t * TAU).sin();
        self.sway(names::BREATHE, 3.6, 25, |t| (vec3(0.0, 0.0, 0.22 * wave(t)), vec3(0.0, 0.12 * wave(t + 0.2), 0.0)));
        // Two steps in one round.
        let step = move |t: f32, much: f32| (vec3(-0.25 * wave(t * 2.0), 0.9 * wave(t), -0.7 * wave(t).abs() + 0.35) * much, vec3(0.5 * wave(t), 0.25 * wave(t * 2.0), 0.4 * wave(t)) * much);
        self.sway(names::WALK, 0.9, 37, |t| step(t, 0.45));
        self.sway(names::RUN, 0.68, 33, |t| step(t, 0.8));
        self.sway(names::AIM_RUNNING, 0.68, 33, |t| step(t, 0.12));
        self.sway(names::JUMP, 0.35, 15, |t| (vec3(0.0, 0.0, -1.6 * soft(t)), vec3(0.0, 1.6 * soft(t), 0.0)));
        self.sway(names::LAND, 0.4, 21, |t| (vec3(0.0, 0.0, -2.2 * (t * PI).sin() * (1.0 - t * 0.5)), vec3(0.0, -1.2 * (t * PI).sin(), 0.0)));
        // Behind the view when it turns: east, west, up and down.
        let sides = [(names::LOOK1_E, [1.0, 0.0]), (names::LOOK1_W, [-1.0, 0.0]), (names::LOOK1_N, [0.0, 1.0]), (names::LOOK1_S, [0.0, -1.0])];
        for (name, [x, y]) in sides {
            self.sway(name, 0.1, 1, |_| (vec3(0.0, -2.2 * x, -1.6 * y) * heavy, vec3(3.0 * x, 1.8 * y, -2.0 * x) * heavy));
        }
    }

    /// Every action that isn't laid over others.
    pub fn play_all(&mut self, gun: Option<&Gun>, s: &Sounds, style: &Style) {
        let blade = gun.is_none();
        // How long the weapon itself takes, and how long it is there, where a skin doesn't say.
        let mut play = |name: &str, usual: f32, there: f32, blend: [f32; 2], sounds: &[(f32, usize)], before: &[&str], moment: &str, aims: bool| {
            let own = moment_of(style, name, gun).and_then(|n| Some((n, style.find(n)?)));
            let (seconds, rate) = timing(name, own.map(|m| m.1), usual);
            let long = if own.is_some() { seconds * rate } else { there };
            let sounds = own.map_or(sounds.to_vec(), |m| style.sounds(m.0, 1.0 / rate, sounds));
            let act = self.moves.act(before, own.map_or(moment, |m| if m.0.starts_with("fire") { moment } else { m.0 }), long, aims);
            self.add(name, seconds, blend, &sounds, &act);
        };
        play(names::IDLE, 1.0 / RATE, 0.0, [0.0; 2], &[], &[], "", false);
        let draw = gun.map_or(0.5, |g| g.draw);
        play(names::EQUIP, draw, draw, [0.0, 0.1], &[(0.02, s.out)], &[], "draw", false);
        play(names::FAST_EQUIP, draw * 0.6, draw, [0.0, 0.1], &[(0.02, s.out)], &[], "draw", false);
        let look = if blade { 2.6 } else { 3.4 };
        play(names::INSPECT, look, look, [0.15, 0.2], &[], &[], "look", false);
        let Some(g) = gun else {
            play(names::ATTACK1, 0.45, 0.45, [0.0, 0.1], &[(0.01, s.swing)], &[], "fire", false);
            play(names::ATTACK2, 0.45, 0.45, [0.0, 0.1], &[(0.01, s.swing)], &["fire"], "fire-2", false);
            play(names::ATTACK3, 0.45, 0.45, [0.0, 0.1], &[(0.01, s.swing)], &["fire", "fire-2"], "fire-3", false);
            play(names::ATTACK_ALT, 0.9, 0.45, [0.0, 0.12], &[(0.2, s.swing)], &["fire", "fire-2"], "fire-3", false);
            return;
        };
        play(names::AIM, 1.0 / RATE, 0.0, [0.0; 2], &[], &[], "", true);
        let (out, into, bolt) = ((g.reload * 0.2, s.out), (g.reload * 0.62, s.into), (g.reload * 0.84, s.bolt));
        play(names::RELOAD, g.reload, skin::length(&skin::Skin::default(), "reload"), [0.08, 0.12], &[out, into, bolt], &[], "reload", false);
        let worked = [(0.32, s.bolt)];
        let lasts = shot_lasts(g);
        for (name, aims) in [(names::SHOOT, false), (names::SHOOT_AIMING, true)] {
            play(name, lasts, lasts, [0.0, 0.08], if g.pump { &worked } else { &[] }, &[], "fire", aims);
        }
        if g.pump {
            // It flies out when the action is drawn back.
            self.clips.iter_mut().filter(|c| c.of == 1 && (c.name == names::SHOOT || c.name == names::SHOOT_AIMING)).for_each(|c| c.casings = vec![0.42]);
        }
    }
}

fn shot_lasts(g: &Gun) -> f32 {
    if g.pump { (0.95 / g.rate).min(0.85) } else { 0.28 }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_corner_goes_along_whole() {
        let held = Held { at: points("rifle"), blade: false, lift: 0.0 };
        let m = Moves::of("rifle", "1", Path::new(""), &held).unwrap();
        let shape = m.shape(&mut Coat::new(&|_, _| [image::RgbaImage::new(4, 4), image::RgbaImage::new(4, 4)], WeaponFile::default()));
        let off = shape.corners.iter().filter(|c| (c.parts.iter().sum::<f32>() - 1.0).abs() > 1e-5).count();
        assert_eq!(off, 0, "of {}", shape.corners.len());
    }
    #[test]
    fn hands_come_along() {
        let held = Held { at: points("rifle"), blade: false, lift: 0.0 };
        let mut m = Moves::of("rifle", "1", Path::new(""), &held).unwrap();
        assert!(m.idle.places.iter().all(|p| p.seen), "everything is in the hands");
        let places = |m: &Moves, f: &Frame| {
            let mut all: Vec<Bone> = vec![];
            for ((_, p), b) in m.bones().iter().zip(m.arms(f, false)) {
                all.push(usize::try_from(*p).map_or(b, |p| b.inside(&all[p])));
            }
            all
        };
        let rest = places(&m, &m.idle);
        let at = |all: &[Bone], k: u8| vec3(all[usize::from(k)].t.x, all[usize::from(k)].t.y, all[usize::from(k)].t.z);
        for hand in [R_HAND, L_HAND] {
            let p = at(&rest, hand) - Vec3::Z * EYE;
            assert!(p.x > 15.0 && p.length() < 90.0, "in front of the eye: {p}");
        }
        let load = m.act(&[], "reload", 2.3, false);
        let far = load.frames.iter().map(|f| at(&places(&m, f), L_HAND).distance(at(&places(&m, f), R_HAND))).fold(0.0, f32::max);
        assert!(far > at(&rest, L_HAND).distance(at(&rest, R_HAND)) + 2.0 || load.frames.iter().any(|f| at(&places(&m, f), L_HAND).distance(at(&rest, L_HAND)) > 8.0), "the left hand fetches a magazine");
    }
}

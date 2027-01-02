//! Bones for building blocks made of solids, such as troops and creatures: which piece hangs on which bone, and movements written as turns over time.

use super::Maker;
use crate::assets::{Model, Tri};
use crate::rig::{Bone, Clip, Place, RATE, Raw, Rig, Share, Spring};
use glam::*;
use std::sync::Arc;

/// What the solids that are made next hang on.
#[derive(Clone)]
enum Hold {
    One(u16),
    /// By height, as cloth does: bones at heights that go up, and between two of them a part of each.
    Cloth(Vec<(f32, u16)>),
    /// From one place to another, for the ends of scarves.
    Way([(Vec3, u16); 2]),
}

pub(super) struct Puppet {
    bones: Vec<(&'static str, Option<u16>, Vec3)>,
    hold: Hold,
    /// For every triangle what its corners hang on.
    shares: Vec<[Share; 3]>,
    clips: Vec<Clip>,
    springs: Vec<Spring>,
}

/// All bones at one moment.
pub struct Stance<'a> {
    bones: &'a [(&'static str, Option<u16>, Vec3)],
    places: Vec<Place>,
}

impl Stance<'_> {
    /// Bones that this one doesn't have are left out, so that several can share a movement.
    fn at(&mut self, bone: &str, f: impl FnOnce(&mut Place)) -> &mut Self {
        if let Some(i) = self.bones.iter().position(|b| b.0 == bone) {
            f(&mut self.places[i]);
        }
        self
    }
    /// Degrees: ahead, to the left, and over to the left. Arms that hang swing ahead with numbers below 0.
    pub fn turn(&mut self, bone: &str, ahead: f32, left: f32, over: f32) -> &mut Self {
        self.at(bone, |p| p.turn = Quat::from_euler(EulerRot::YXZ, left.to_radians(), ahead.to_radians(), -over.to_radians()).to_array())
    }
    pub fn shift(&mut self, bone: &str, x: f32, y: f32, z: f32) -> &mut Self {
        self.at(bone, |p| p.at += vec3(x, y, z))
    }
    pub fn size(&mut self, bone: &str, size: Vec3) -> &mut Self {
        self.at(bone, |p| p.size = size)
    }
}

/// How far somebody is from one key to the next, slow at both ends. Each key is a time and a value.
pub fn key(t: f32, keys: &[(f32, f32)]) -> f32 {
    let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0);
    let Some(next) = keys.get(i + 1) else { return keys[i].1 };
    let x = ((t - keys[i].0) / (next.0 - keys[i].0)).clamp(0.0, 1.0);
    keys[i].1 + (next.1 - keys[i].1) * x * x * (3.0 - 2.0 * x)
}

impl Maker {
    /// A new bone at a place of the block. Everything that is made from now on hangs on it, until `on` says something else.
    pub fn bone(&mut self, name: &'static str, parent: Option<u16>, at: Vec3) -> u16 {
        let p = self.puppet.get_or_insert_with(|| Box::new(Puppet { bones: vec![], hold: Hold::One(0), shares: vec![], clips: vec![], springs: vec![] }));
        p.bones.push((name, parent, at));
        let n = p.bones.len() as u16 - 1;
        p.hold = Hold::One(n);
        n
    }
    pub fn on(&mut self, bone: u16) {
        self.puppet.as_mut().unwrap().hold = Hold::One(bone);
    }
    pub fn on_cloth(&mut self, bones: &[(f32, u16)]) {
        self.puppet.as_mut().unwrap().hold = Hold::Cloth(bones.to_vec());
    }
    pub fn on_way(&mut self, ends: [(Vec3, u16); 2]) {
        self.puppet.as_mut().unwrap().hold = Hold::Way(ends);
    }
    /// Bones in a row that swing by themselves. `tip` is where the last one ends, seen from its start.
    pub fn swings(&mut self, bones: &[u16], tip: Vec3, stiff: f32, drag: f32, reach: f32) {
        self.puppet.as_mut().unwrap().springs.push(Spring { bones: bones.to_vec(), tip: tip.to_array(), stiff, drag, gravity: 2.0, wind: 1.0, radius: 0.0, reach });
    }
    /// A movement. `speed` is how fast it walks, in metres a second, and 0 when it stays in place. `f` gets the time in seconds.
    pub fn clip(&mut self, name: &str, seconds: f32, speed: f32, f: impl Fn(&mut Stance, f32)) {
        let p = self.puppet.as_mut().unwrap();
        let frames = (seconds * RATE).round().max(2.0) as usize;
        let rest = rest(&p.bones);
        let places = (0..=frames).flat_map(|i| {
            let mut s = Stance { bones: &p.bones, places: rest.clone() };
            f(&mut s, i as f32 / frames as f32 * seconds);
            s.places
        }).collect();
        p.clips.push(Clip { name: name.into(), seconds, speed, places });
    }
}

fn rest(bones: &[(&'static str, Option<u16>, Vec3)]) -> Vec<Place> {
    bones.iter().map(|(_, parent, at)| Place::new(*at - parent.map_or(Vec3::ZERO, |p| bones[p as usize].2), Quat::IDENTITY, Vec3::ONE)).collect()
}

impl Puppet {
    /// A triangle has been made with these corners.
    pub fn note(&mut self, t: &Tri) {
        let share = |p: Vec3| match &self.hold {
            Hold::One(b) => Share::new(vec![(*b, 1.0)]),
            Hold::Way([a, b]) => {
                let k = ((p - a.0).dot(b.0 - a.0) / a.0.distance_squared(b.0).max(1e-6)).clamp(0.0, 1.0);
                Share::new(vec![(a.1, 1.0 - k), (b.1, k)])
            }
            Hold::Cloth(all) => {
                let i = all.iter().rposition(|a| a.0 <= p.y).unwrap_or(0);
                let Some(next) = all.get(i + 1).filter(|_| p.y > all[i].0) else { return Share::new(vec![(all[i].1, 1.0)]) };
                let k = (p.y - all[i].0) / (next.0 - all[i].0);
                Share::new(vec![(all[i].1, 1.0 - k), (next.1, k)])
            }
        };
        self.shares.push(t.pos.map(share));
    }

    /// Give the finished model its bones. `kept` says for each triangle that was made whether the model has it.
    pub fn join(self, model: &mut Model, kept: &[bool]) {
        let mut shares = vec![Share::new(vec![(0, 1.0)]); model.mesh.vertices.len()];
        let all = self.shares.iter().zip(kept).filter(|(_, k)| **k).flat_map(|(s, _)| s);
        for (i, s) in model.mesh.indices.iter().zip(all) {
            shares[*i as usize] = *s;
        }
        let raw = Raw {
            rest: rest(&self.bones),
            joints: self.bones.iter().enumerate().map(|(i, b)| (i as u16, Mat4::from_translation(-b.2))).collect(),
            bones: self.bones.iter().map(|b| Bone { name: b.0.into(), parent: b.1 }).collect(),
            clips: self.clips,
            skin: true,
            springs: self.springs,
            hinges: vec![],
            cloth: None,
            balls: vec![],
        };
        let mut rig = Rig::new(raw, Mat4::from_translation(-model.centre), shares);
        let corners: Vec<Vec3> = model.mesh.vertices.iter().map(|v| v.pos.into()).collect();
        rig.measure(&corners, model.size);
        rig.crowd = true;
        model.rig = Some(Arc::new(rig));
    }
}

/// Whether the model keeps a triangle: the same test as in `Model::build_with`.
pub(super) fn keeps(t: &Tri) -> bool {
    t.pos.iter().all(|p| p.is_finite()) && (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]).length() > 1e-12
}

/// How a walker with the bones Root, Body, Chest, Head, Left and Right Arm, Fore, Leg and Foot goes about.
pub struct Gait {
    /// Metres a second, and seconds for two steps.
    pub speed: f32,
    pub seconds: f32,
    /// How high the feet are lifted, and how high the hips are.
    pub lift: f32,
    pub hips: f32,
    /// Degrees: how far the arms swing, and how much the left one of that, which may hold something.
    pub swing: f32,
    pub left: f32,
    /// 0 quick and light, 1 slow and heavy.
    pub heavy: f32,
}

impl Gait {
    /// Where a foot is at a part of two steps: on the ground it goes back as fast as the body goes ahead.
    fn foot(&self, part: f32) -> (f32, f32, f32) {
        let part = part.rem_euclid(1.0);
        let down = 0.38 + 0.2 * self.heavy;
        let long = self.speed * self.seconds * down;
        if part < down {
            let u = part / down;
            return (long * (0.5 - u), 0.0, 40.0 * ((u - 0.6) / 0.4).max(0.0).powi(2));
        }
        let u = (part - down) / (1.0 - down);
        let s = u * u * (3.0 - 2.0 * u);
        (long * (s - 0.5), self.lift * (u * std::f32::consts::PI).sin().powf(1.2), 40.0 * (1.0 - u).powi(2) + 20.0 * (u * std::f32::consts::PI).sin() - 16.0 * u.powi(3))
    }
    fn walk(&self, s: &mut Stance, part: f32) {
        use std::f32::consts::TAU;
        let wave = |at: f32, n: f32| ((part - at) * TAU * n).cos();
        for (side, from, k) in [("Left", 0.0, self.left), ("Right", 0.5, 1.0)] {
            let (z, y, pitch) = self.foot(part + from);
            s.shift(&format!("{side}Foot"), 0.0, y, z).turn(&format!("{side}Foot"), pitch, 0.0, 0.0);
            s.turn(&format!("{side}Leg"), -(z / self.hips).atan().to_degrees(), 0.0, 0.0);
            // The arm goes with the other leg.
            let w = ((part + from - 0.04) * TAU).cos();
            s.turn(&format!("{side}Arm"), self.swing * k * w - 8.0 * k, 0.0, if side == "Left" { -5.0 } else { 5.0 } * k);
            s.turn(&format!("{side}Fore"), self.swing * 0.5 * k * (w - 1.0), 0.0, 0.0);
        }
        let bounce = self.lift * 0.28;
        s.shift("Body", 0.025 * self.hips * wave(0.2, 1.0), -bounce * wave(0.1, 2.0) - bounce * 0.5, 0.0);
        s.turn("Body", 5.0, 7.0 * wave(0.02, 1.0) * -1.0, 3.0 * wave(0.2, 1.0) * (1.0 + self.heavy));
        s.turn("Chest", 9.0 - 4.0 * self.heavy + 2.5 * wave(0.18, 2.0), 15.0 * wave(0.05, 1.0), -3.0 * wave(0.25, 1.0) * (1.0 + self.heavy));
        s.turn("Head", -9.0 - 3.0 * wave(0.28, 2.0), -7.0 * wave(0.08, 1.0), 0.0);
    }
    fn stand(&self, s: &mut Stance, part: f32) {
        use std::f32::consts::TAU;
        let (b, w) = ((part * TAU * 2.0).sin(), (part * TAU).sin());
        s.shift("Body", 0.008 * self.hips * w, -0.02 * self.hips + 0.012 * self.hips * b, 0.0);
        s.turn("Body", 2.0, -6.0, w).turn("Chest", 4.0 + 1.6 * b, -4.0 + 2.0 * w, -w).turn("Head", -3.0 + 1.5 * (part * TAU * 2.0 - 0.7).sin(), 6.0 + 5.0 * (part * TAU - 0.6).sin(), 0.0);
        s.turn("LeftArm", 2.0 * b - 4.0, 0.0, -4.0 + b).turn("RightArm", 4.0 - 2.0 * b, 0.0, 4.0 - b);
        s.shift("LeftFoot", 0.0, 0.0, 0.07 * self.hips).shift("RightFoot", 0.0, 0.0, -0.07 * self.hips).turn("LeftLeg", -4.0, 0.0, 0.0).turn("RightLeg", 4.0, 0.0, 0.0);
    }

    /// Standing, walking, a shot from the right hand, a blow with the right fist, something that is lifted, and being hit.
    pub fn clips(self, m: &mut Maker) {
        let slow = 1.0 + 0.5 * self.heavy;
        m.clip("Idle", 2.6 * slow, 0.0, |s, t| self.stand(s, t / (2.6 * slow)));
        m.clip("Walk", self.seconds, self.speed, |s, t| self.walk(s, t / self.seconds));
        // Laid over how it stands at the beginning.
        let over = |s: &mut Stance, ahead: f32, left: f32, sink: f32, right: [f32; 3], other: [f32; 2]| {
            self.stand(s, 0.0);
            s.shift("Body", 0.0, -sink * self.hips, 0.06 * self.hips * ahead / 20.0);
            s.turn("Body", ahead * 0.35, left * 0.35, 0.0).turn("Chest", ahead * 0.65 + 4.0, left * 0.65, 0.0).turn("Head", -ahead * 0.6, -left * 0.6, 0.0);
            s.turn("RightArm", right[0], right[2], 4.0).turn("RightFore", right[1], 0.0, 0.0).turn("LeftArm", other[0], 0.0, -6.0).turn("LeftFore", other[1], 0.0, 0.0);
        };
        m.clip("Shoot", 0.55, 0.0, |s, t| {
            let k = |a: f32, b: f32, c: f32| key(t, &[(0.0, a), (0.07, b), (0.26, c), (0.55, 0.0)]);
            over(s, k(10.0, -9.0, 4.0), k(30.0, 8.0, 10.0), k(0.04, 0.02, 0.02), [k(-62.0, -92.0, -44.0), k(-4.0, -30.0, -20.0), k(6.0, 0.0, 0.0)], [k(24.0, 14.0, 8.0) * self.left, k(-26.0, -20.0, -10.0) * self.left]);
        });
        let blow = 0.85 * slow;
        m.clip("Strike", blow, 0.0, |s, t| {
            let k = |a: f32, b: f32, c: f32| key(t / slow, &[(0.0, 0.0), (0.17, a), (0.27, b), (0.40, c), (0.85, 0.0)]);
            over(s, k(-8.0, 26.0, 30.0), k(-52.0, 48.0, 62.0), k(0.05, 0.10, 0.12), [k(48.0, -84.0, -66.0), k(-60.0, -2.0, -14.0), k(0.0, 10.0, 24.0)], [k(-40.0, 34.0, 30.0) * self.left, k(-40.0, -40.0, -30.0) * self.left]);
        });
        m.clip("Smash", 1.25, 0.0, |s, t| {
            let k = |a: f32, b: f32, c: f32| key(t, &[(0.0, 0.0), (0.34, a), (0.42, a * 1.05), (0.54, b), (0.74, c), (1.25, 0.0)]);
            over(s, k(-26.0, 46.0, 42.0), k(-8.0, 6.0, 4.0), k(-0.02, 0.24, 0.22), [k(-158.0, -58.0, -50.0), k(-30.0, 4.0, 0.0), 0.0], [k(-158.0, -58.0, -50.0), k(-30.0, 4.0, 0.0)]);
        });
        m.clip("Hurl", 1.0, 0.0, |s, t| {
            let k = |a: f32, b: f32, c: f32| key(t, &[(0.0, 0.0), (0.30, a), (0.42, b), (0.58, c), (1.0, 0.0)]);
            over(s, k(-18.0, 26.0, 34.0), k(-46.0, 34.0, 50.0), k(0.02, 0.12, 0.14), [k(-170.0, -96.0, -40.0), k(-60.0, -4.0, 0.0), 0.0], [k(-60.0, 30.0, 34.0), k(-20.0, -30.0, -20.0)]);
        });
        m.clip("Mend", 1.0, 0.0, |s, t| {
            let k = |a: f32, b: f32| key(t, &[(0.0, 0.0), (0.14, a), (0.34, b), (0.60, b), (1.0, 0.0)]);
            over(s, k(12.0, -14.0), k(6.0, -10.0), k(0.06, -0.03), [k(-20.0, -95.0), k(-20.0, -30.0), k(0.0, 20.0)], [k(8.0, -42.0), k(0.0, 14.0)]);
        });
        m.clip("Hurt", 0.34, 0.0, |s, t| {
            let k = |a: f32, b: f32| key(t, &[(0.0, 0.0), (0.06, a), (0.16, b), (0.34, 0.0)]);
            over(s, k(-24.0, 6.0), k(-18.0, -8.0), k(0.03, 0.06), [k(-34.0, 6.0), k(-30.0, -10.0), 0.0], [k(-30.0, 4.0) * self.left, k(-30.0, -8.0) * self.left]);
            s.turn("Head", key(t, &[(0.0, 0.0), (0.09, 26.0), (0.20, -8.0), (0.34, 0.0)]), 0.0, 0.0);
        });
    }

    /// Nobody is left in the clothes: they sink down, and the hat comes last.
    pub fn empties(m: &mut Maker, tall: f32) {
        m.clip("Defeat", 1.1, 0.0, |s, t| {
            let fall = key(t, &[(0.0, 0.0), (0.10, -0.04), (0.55, 1.0)]);
            let fall = if fall > 0.0 { fall * fall } else { fall };
            let flat = 1.0 - 0.80 * fall.max(0.0);
            let wide = 1.0 + 0.28 * fall.max(0.0);
            s.shift("Body", 0.0, -0.40 * tall * fall, -0.05 * fall).size("Body", vec3(wide, flat, wide));
            s.turn("Body", key(t, &[(0.0, 0.0), (0.10, -12.0), (0.5, 8.0)]), 24.0 * fall, 0.0);
            s.turn("Chest", key(t, &[(0.0, 0.0), (0.09, -22.0), (0.45, 26.0)]), 0.0, 8.0 * fall).turn("Head", key(t, &[(0.0, 0.0), (0.12, 20.0), (0.5, 30.0)]), 0.0, 0.0);
            s.turn("LeftArm", key(t, &[(0.0, 0.0), (0.12, -50.0), (0.5, 20.0)]), 0.0, -46.0 * fall).turn("RightArm", key(t, &[(0.0, 0.0), (0.12, -40.0), (0.5, 30.0)]), 0.0, 52.0 * fall);
            // It stays in the air for a moment, and then sways down.
            let up = key(t, &[(0.0, 0.0), (0.14, 0.05 * tall), (0.30, 0.30 * tall), (1.0, 0.03 * tall)]);
            s.shift("Hat", key(t, &[(0.2, 0.0), (0.45, 0.07), (0.7, -0.06), (1.0, 0.04)]), if flat < 0.999 { up / flat } else { up }, 0.0).size("Hat", vec3(1.0 / wide, 1.0 / flat, 1.0 / wide));
            s.turn("Hat", key(t, &[(0.1, 0.0), (0.4, 18.0), (0.7, -14.0), (1.0, 6.0)]), 60.0 * fall, key(t, &[(0.2, 0.0), (0.5, -16.0), (0.8, 12.0), (1.0, 5.0)]));
            s.turn("LeftFoot", 0.0, 24.0 * fall, -78.0 * key(t, &[(0.1, 0.0), (0.42, 1.0)])).shift("LeftFoot", 0.05 * fall, 0.045 * fall, 0.0);
            s.turn("RightFoot", 0.0, -20.0 * fall, 78.0 * key(t, &[(0.14, 0.0), (0.48, 1.0)])).shift("RightFoot", -0.05 * fall, 0.045 * fall, 0.0);
        });
    }
    /// What held it together is gone, and every piece falls by itself. `tall` is how high it stands.
    pub fn breaks(m: &mut Maker, tall: f32) {
        m.clip("Defeat", 1.5, 0.0, |s, t| {
            // Falls faster and faster, and jumps once.
            let drop = |from: f32, takes: f32| {
                let u = ((t - from) / takes).max(0.0);
                if u < 1.0 { u * u } else { 1.0 - 0.10 * (((u - 1.0) * 2.0).min(1.0) * std::f32::consts::PI).sin() }
            };
            let sway = key(t, &[(0.0, 0.0), (0.16, -14.0), (0.34, 9.0), (0.5, 9.0)]);
            let (body, chest, arms, head) = (drop(0.36, 0.34), drop(0.34, 0.40), drop(0.22, 0.40), drop(0.42, 0.50));
            s.shift("Body", 0.0, -0.15 * tall * body, 0.0).turn("Body", sway, 10.0 * body, -8.0 * body);
            s.shift("Chest", 0.0, -0.13 * tall * chest, 0.03 * tall * chest).turn("Chest", sway + 20.0 * chest, 0.0, 12.0 * chest);
            s.shift("Head", 0.05 * tall * head, -0.24 * tall * head, 0.24 * tall * head).turn("Head", 96.0 * head, 0.0, 30.0 * head);
            s.shift("LeftArm", 0.10 * tall * arms, -0.17 * tall * arms, 0.02 * tall * arms).turn("LeftArm", -26.0 * arms, 0.0, -66.0 * arms);
            s.shift("RightArm", -0.10 * tall * arms, -0.16 * tall * arms, -0.03 * tall * arms).turn("RightArm", 30.0 * arms, 0.0, 70.0 * arms);
            s.turn("LeftLeg", -28.0 * body, 0.0, -16.0 * body).turn("RightLeg", 22.0 * body, 0.0, 18.0 * body);
        });
    }
}

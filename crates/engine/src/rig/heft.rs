//! Weight, for figures whose `Rig::heft` is above 0: they go on with the movement they were in when they begin another one, lean into starts,
//! stops and turns while their feet stay where they are, and give way in the knees when they land. Everybody else pays nothing for it.

use super::{Going, Place, Rig};
use crate::limbs::{reach, set_turn, turn_of};
use crate::world::STEP;
use glam::{Quat, Vec3, Vec4};

/// What is left of the movement before this one. It runs out on its own way, like a door that falls shut, instead of stopping at once.
#[derive(Clone, Debug)]
pub struct Carry {
    /// For each bone how far it is turned and moved away from the new movement, and how fast that changes.
    parts: Vec<[Vec3; 4]>,
    time: f32,
    seconds: f32,
}

fn turned(p: &Place) -> Quat {
    Quat::from_vec4(Vec4::from(p.turn))
}
/// The shorter way around.
fn way(from: Quat, to: Quat) -> Vec3 {
    let d = to * from.inverse();
    (if d.w < 0.0 { -d } else { d }).normalize().to_scaled_axis()
}

impl Carry {
    /// `old` and `new` are the two movements, each a step ago and now.
    pub fn new(old: [&[Place]; 2], new: [&[Place]; 2], seconds: f32) -> Self {
        let parts = (0..old[1].len()).map(|i| {
            let [a, b] = [0, 1].map(|k| (way(turned(&new[k][i]), turned(&old[k][i])), Vec3::from(old[k][i].at) - Vec3::from(new[k][i].at)));
            // Blows can be fast, but nothing may fly off.
            let fast = |d: Vec3, most: f32| (d / STEP).clamp_length_max(most);
            // Somebody in the middle of a roll goes on over, not back.
            let whirl = way(turned(&old[0][i]), turned(&old[1][i])) / STEP;
            let angle = b.0.length();
            if i == 0 && angle > 1.2 && whirl.length() > 6.0 && whirl.dot(b.0) > 0.0 {
                let over = b.0 * ((angle - std::f32::consts::TAU) / angle);
                return [over, whirl.clamp_length_max(9.0), b.1, fast(b.1 - a.1, 2.0)];
            }
            [b.0, if a.0.distance(b.0) < 1.0 { fast(b.0 - a.0, 9.0) } else { Vec3::ZERO }, b.1, fast(b.1 - a.1, 2.0)]
        }).collect();
        Self { parts, time: 0.0, seconds }
    }
    /// Another length than the usual one.
    pub fn seconds(&mut self, seconds: f32) {
        self.seconds = seconds;
    }
    /// One step further. False when nothing is left.
    pub fn step(&mut self) -> bool {
        self.time += STEP;
        self.time < self.seconds * 1.25
    }
    /// `late` is how many seconds before the last step it is.
    pub fn apply(&self, pose: &mut [Place], late: f32) {
        let (t, w) = ((self.time - late).max(0.0), 8.5 / self.seconds);
        // The end is cut off where less than a thousandth is left.
        let k = (-w * t).exp();
        for (p, [x, v, at, fast]) in pose.iter_mut().zip(&self.parts) {
            let left = |x: Vec3, v: Vec3| (x + (v + x * w) * t) * k;
            p.turn = (Quat::from_scaled_axis(left(*x, *v)) * turned(p)).normalize().to_array();
            p.at = (Vec3::from(p.at) + left(*at, *fast)).into();
        }
    }
}

/// How far somebody leans, in radians forward and to the right, and how deep the knees give way, in metres at the model's own size.
#[derive(Clone, Debug, Default)]
pub struct Lean {
    now: Vec3,
    old: Vec3,
    speed: Vec3,
    at: Option<Vec3>,
    /// How fast it went lately.
    going: Vec3,
    falling: f32,
    air: bool,
}

impl Lean {
    /// Returns whether it still moves. `lands` is for figures without an animation for landing.
    pub fn step(&mut self, heft: f32, g: &Going, lands: bool) -> bool {
        self.old = self.now;
        let scale = g.scale.max(1e-3);
        let gone = self.at.map_or(Vec3::ZERO, |a| g.at - a);
        self.at = Some(g.at);
        // Put somewhere else, which is no way to go.
        if gone.length() > 0.4 * scale {
            *self = Self { at: self.at, now: self.now, old: self.old, air: g.air.is_some(), ..Default::default() };
            return true;
        }
        let v = Vec3::new(gone.x, 0.0, gone.z) / STEP / scale;
        const LATELY: f32 = 9.0;
        let pull = g.turn.inverse() * ((v - self.going) * LATELY).clamp_length_max(14.0);
        self.going += (v - self.going) * (1.0 - (-STEP * LATELY).exp());
        let lean = |a: f32, most: f32| (a * 0.021 * heft).clamp(-most, most);
        let goal = if g.air.is_some() { Vec3::ZERO } else { Vec3::new(lean(pull.z, 0.20), lean(-pull.x, 0.18), -(pull.length() - 5.0).clamp(0.0, 9.0) * 0.004 * heft) };
        match g.air {
            Some(up) => self.falling = (-up / scale).max(0.0),
            None if self.air && lands => self.speed.z -= (self.falling * 0.17).min(1.3) * heft,
            None => {}
        }
        self.air = g.air.is_some();
        let (w, damp) = (Vec3::new(8.0, 8.0, 11.0), Vec3::new(0.62, 0.62, 0.60));
        self.speed += (w * w * (goal - self.now) - 2.0 * damp * w * self.speed) * STEP;
        self.now += self.speed * STEP;
        self.now.z = self.now.z.clamp(-0.20, 0.03);
        self.now.distance_squared(self.old) > 1e-10 || self.speed.length_squared() > 1e-6
    }

    pub fn apply(&self, rig: &Rig, pose: &mut [Place], t: f32) {
        let Some(l) = &rig.limbs else { return };
        let lean = self.old.lerp(self.now, t);
        if lean.abs().max_element() < 1e-3 {
            return;
        }
        let tall = rig.height / 1.9;
        let feet = l.legs.map(|l| rig.at(pose, l[2]));
        let [hips, chest, head] = [l.hips, l.chest, l.head].map(|b| turn_of(&rig.at(pose, b)));
        let over = |k: f32| Quat::from_rotation_z(lean.y * k) * Quat::from_rotation_x(lean.x * k);
        let moved = Vec3::new(-lean.y * 0.30, lean.z, lean.x * 0.30 + lean.z * 0.25) * tall;
        let moved = rig.above(pose, l.hips).inverse().transform_vector3(moved);
        pose[l.hips].at = (Vec3::from(pose[l.hips].at) + moved).into();
        // When the knees give way, the back bends too. The head looks where it did.
        let bow = Quat::from_rotation_x(-lean.z * 1.3);
        set_turn(rig, pose, l.hips, over(0.55) * hips);
        set_turn(rig, pose, l.chest, over(1.0) * bow * chest);
        set_turn(rig, pose, l.head, over(0.35) * head);
        if !self.air {
            for (leg, old) in l.legs.into_iter().zip(feet) {
                reach(rig, pose, leg, old.w_axis.truncate(), turn_of(&old) * Vec3::Z);
                set_turn(rig, pose, leg[2], turn_of(&old));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    /// A hero, or an anime character.
    fn heavy(hero: bool) -> Rig {
        let c = crate::character::Character::read(if hero { r#"{"look":"hero","height":1.95}"# } else { "{}" }).unwrap();
        std::sync::Arc::unwrap_or_clone(c.make().unwrap().rig.unwrap())
    }

    /// Everything that a figure does in a game, without any jump from one step to the next.
    #[test]
    fn a_heavy_figure_never_jumps_to_another_pose() {
        for hero in [true, false] {
            goes_through_everything(&heavy(hero), if hero { ["Strike", "Smash"] } else { ["Wave", "Cast"] });
        }
    }
    fn goes_through_everything(rig: &Rig, blows: [&str; 2]) {
        assert!(rig.heft > 0.0);
        let mut m = Motion::default();
        let (mut at, mut speed, mut last) = (Vec3::Y, 0.0f32, None::<Vec<Vec3>>);
        let mut most = (0.0f32, 0);
        for i in 0..1800 {
            let goal = match i { 200..500 => 1.25, 500..900 => 5.0, _ => 0.0 };
            speed += (goal - speed).clamp(-0.2, 0.1);
            at.z += speed * STEP;
            match i {
                1000 => _ = m.play(rig, blows[0], 1.0, false).unwrap(),
                1060 => _ = m.play(rig, blows[1], 1.0, false).unwrap(),
                1300 => _ = m.play(rig, "Hurt", 1.5, false).unwrap(),
                _ => {}
            }
            let air = (1500..1560).contains(&i).then_some(3.0 - (i - 1500) as f32 * 0.1);
            m.step(rig, None, Going { speed, air, scale: 1.0, at, ..Default::default() });
            let l = rig.limbs.as_ref().unwrap();
            let pose = m.standing(rig, 1.0);
            let now: Vec<Vec3> = [l.hips, l.head, l.legs[0][2], l.legs[1][2], l.arms[0][2], l.arms[1][2]].map(|b| rig.at(&pose, b).w_axis.truncate()).to_vec();
            if let Some(old) = &last {
                for (a, b) in old.iter().zip(&now) {
                    if a.distance(*b) > most.0 { most = (a.distance(*b), i); }
                }
            }
            last = Some(now);
        }
        // A fist flies at 15 metres a second, which is 12 cm in a step.
        assert!(most.0 < 0.16, "{most:?}");
    }

    #[test]
    fn leaning_keeps_the_feet_where_they_are() {
        let rig = heavy(true);
        let l = rig.limbs.clone().unwrap();
        let mut lean = super::Lean::default();
        let (mut at, mut v, mut deep) = (Vec3::ZERO, 0.0, 0.0f32);
        for i in 0..240 {
            v = if i < 60 { v + 0.07 } else { (v - 0.14f32).max(0.0) };
            at.z += v * STEP;
            lean.step(1.0, &Going { scale: 1.0, at, ..Default::default() }, true);
            let plain = rig.sample(rig.find("Idle").unwrap(), 0.0);
            let mut pose = plain.clone();
            lean.apply(&rig, &mut pose, 1.0);
            for leg in &l.legs {
                let gap = rig.at(&pose, leg[2]).w_axis.distance(rig.at(&plain, leg[2]).w_axis);
                assert!(gap < 0.012, "{gap} at {i}");
            }
            deep = deep.max(rig.at(&pose, l.head).w_axis.distance(rig.at(&plain, l.head).w_axis));
        }
        assert!((0.03..0.35).contains(&deep), "{deep}");
    }
}

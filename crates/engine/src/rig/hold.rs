//! Keeps a foot where it stands while one movement goes over into another. Mixing two poses alone lets feet slide, and lets them sink into
//! the ground. It works only during such a change, so it costs nothing for somebody who just stands, walks or runs.

use super::*;
use crate::limbs::reach;

/// Metres that the ball of a foot may be up and still stands, how fast it may be then, and how far it may be held back. For somebody of
/// usual size, as everything here.
const LOW: f32 = 0.022;
const CALM: f32 = 3.2;
const FURTHEST: f32 = 0.26;
const SIZE: f32 = 1.7;
/// Seconds in which a foot that was let go comes back to its movement.
const BACK: f32 = 0.07;

#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    /// Where its ball stands in the world.
    at: Option<Vec3>,
    /// Where it would be by itself, a step ago.
    free: Option<Vec3>,
    /// How far it is from where its movement has it, a step ago and now.
    old: Vec3,
    now: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct Hold {
    feet: [Foot; 2],
}

impl Hold {
    /// `pose` is what the movement alone does. Returns whether there is anything left to do.
    pub fn step(&mut self, rig: &Rig, pose: &[Place], g: &Going, on: bool) -> bool {
        let Some(l) = &rig.limbs else { return false };
        let k = rig.height / SIZE;
        let back = g.turn.inverse();
        let mut any = on;
        for (side, f) in self.feet.iter_mut().enumerate() {
            f.old = f.now;
            let ball = l.toes[side].unwrap_or(l.legs[side][2]);
            let floor = rig.at(&rig.rest, ball).w_axis.y;
            let p = rig.at(pose, ball).w_axis.truncate();
            let free = g.at + g.turn * (p * g.scale);
            let speed = f.free.map_or(0.0, |o| (free - o).length() / STEP / g.scale);
            f.free = Some(free);
            let low = p.y - floor < LOW * k;
            if !on || !low {
                f.at = None;
            } else if f.at.is_none() && speed < CALM * k {
                f.at = Some(free + g.turn * (f.now * g.scale));
            }
            let held = f.at.map(|a| back * (a - g.at) / g.scale - p).map(|o| Vec3::new(o.x, 0.0, o.z)).filter(|o| o.length() < FURTHEST * k);
            if held.is_none() {
                f.at = None;
            }
            let flat = held.unwrap_or(Vec3::new(f.now.x, 0.0, f.now.z) * (1.0 - STEP / BACK));
            f.now = flat + Vec3::Y * if on { (floor - p.y).clamp(0.0, 0.2 * k) } else { f.now.y * (1.0 - STEP / BACK) };
            any |= f.now.length_squared() > 1e-6;
        }
        any
    }
    /// The pose has taken over what was held.
    pub fn given(&mut self) {
        for f in &mut self.feet {
            (f.old, f.now) = (Vec3::ZERO, Vec3::ZERO);
        }
    }
    pub fn apply(&self, rig: &Rig, pose: &mut [Place], t: f32) {
        let Some(l) = &rig.limbs else { return };
        for (side, f) in self.feet.iter().enumerate() {
            let by = f.old.lerp(f.now, t);
            if by.length_squared() < 1e-8 {
                continue;
            }
            let foot = rig.at(pose, l.legs[side][2]);
            let ahead = l.toes[side].map_or(Vec3::Z, |t| (rig.at(pose, t).w_axis - foot.w_axis).truncate());
            reach(rig, pose, l.legs[side], foot.w_axis.truncate() + by, Vec3::new(ahead.x, 0.0, ahead.z));
            crate::limbs::set_turn(rig, pose, l.legs[side][2], crate::limbs::turn_of(&foot));
        }
    }
}

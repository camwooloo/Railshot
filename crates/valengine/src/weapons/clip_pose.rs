//! Clips on the bones of a model, and where the eye is. And what makes the things in the hands trail the camera.
use crate::bots::pose::{Additive, BotClip};
use crate::math::clamp;
use crate::render::model::Model;
use crate::render::renderer::Camera;
use crate::skeleton::{Bone, Matrix, Quat, times};

/// What is added turns each bone in the space of the model, as nearly all the files do, or in its own.
pub fn play(m: &Model, c: &BotClip, t: f32, repeats: bool, weight: f32, pose: &mut [Bone]) {
    let q = &c.frames[0];
    if q.is_empty() || weight <= 0.0 {
        return;
    }
    let d = c.dur.max(1e-3);
    let at = (if repeats { t % d } else { clamp(t, 0.0, d) }) / d * (q.len() - 1) as f32;
    let i = (at as usize).min(q.len() - 1);
    let f = (i + 1).min(q.len() - 1);
    let now = |o: usize| q[i][o].mix(&q[f][o], at - i as f32);
    if c.additive != Additive::InModel {
        for (o, &b) in c.bones.iter().enumerate() {
            let n = now(o);
            let r = &mut pose[b as usize];
            if c.additive == Additive::InBone {
                r.r = (Quat::default().mix(n.r, weight) * r.r).normal();
                r.t = r.t + n.t * weight;
            } else {
                *r = if weight >= 1.0 { n } else { r.mix(&n, weight) };
            }
        }
        return;
    }
    let mut before = vec![Quat::default(); pose.len()];
    let mut after = before.clone();
    let mut o = 0;
    for k in 0..pose.len() {
        let p = usize::try_from(m.parents[k]).ok();
        before[k] = p.map_or(pose[k].r, |p| before[p] * pose[k].r);
        after[k] = p.map_or(pose[k].r, |p| before[p] * pose[k].r);
        if c.bones.get(o).is_some_and(|b| *b as usize == k) {
            let n = now(o);
            o += 1;
            after[k] = (Quat::default().mix(n.r, weight) * before[k]).normal();
            pose[k].t = pose[k].t + n.t * weight;
        }
        pose[k].r = p.map_or(after[k], |p| (after[p].inverse() * after[k]).normal());
    }
}

pub fn placed(m: &Model, pose: &[Bone]) -> Vec<Matrix> {
    let mut g: Vec<Matrix> = Vec::with_capacity(pose.len());
    for (b, &p) in pose.iter().zip(&m.parents) {
        let own = b.matrix();
        g.push(usize::try_from(p).map_or(own, |p| times(&own, &g[p])));
    }
    g
}

pub fn eye_of(c: &Camera) -> Matrix {
    let (cy, sy, cp, sp) = (c.yaw.cos(), c.yaw.sin(), c.tilt.cos(), c.tilt.sin());
    [
        cy * cp,
        sy * cp,
        sp,
        0.0,
        -sy,
        cy,
        0.0,
        0.0,
        -cy * sp,
        -sy * sp,
        cp,
        0.0,
        c.eye.x,
        c.eye.y,
        c.eye.z,
        1.0,
    ]
}

/// A spring the camera pulls, and how much of each of four poses (east, west, north and south) shows for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LookSpring {
    /// Degrees, across and up.
    pub x: [f32; 2],
    pub v: [f32; 2],
}

impl LookSpring {
    pub fn step(&mut self, turned: [f32; 2], stiffness: f32, damping: f32, dt: f32) {
        let steps = ((dt * 480.0).ceil() as i32).clamp(1, 64);
        let h = dt / steps as f32;
        let c = 2.0 * damping * stiffness.sqrt();
        for ((x, v), turned) in self.x.iter_mut().zip(&mut self.v).zip(turned) {
            for _ in 0..steps {
                *x -= turned / steps as f32;
                *v += (-stiffness * *x - c * *v) * h;
                *x += *v * h;
            }
        }
    }

    /// `limit`: how much a pose may change per second, 0 for any; `degrees`: where it shows whole.
    pub fn show(&self, weight: &mut [f32; 4], limit: f32, degrees: f32, dt: f32, much: f32) {
        let x = self.x;
        let p = [x[0], -x[0], x[1], -x[1]].map(|x| x.max(0.0) * much);
        let sum = p[0] + p[1] + p[2] + p[3];
        let most = if limit > 0.0 { limit * dt } else { 1.0 };
        for (w, p) in weight.iter_mut().zip(p) {
            *w += clamp(p / degrees.max(sum) - *w, -most, most);
        }
    }
}

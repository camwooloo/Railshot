//! What goes along with the weapon: loose pieces that trail it, what falls from it, and the other weapons of a pair.
use crate::assets::names;
use crate::math::{DEGREES, Vec3, clamp, cross, dot, length, vec3};
use crate::skeleton::{Bone, IDENTITY, Matrix, Quat, is_mirrored, quat, rigid_inverse, times};
use crate::weapons::draw::{Placed, chain};
use crate::weapons::load::Anims;
use crate::weapons::particles::place_of;
use crate::weapons::pose::{
    INSPECT_STEPS, add, difference, globals, in_socket, sample, splice_over, turned,
};
use crate::weapons::weapon::{Falling, Item, Pendulum, SPLICE, Weapon, id_of};

fn unit(v: Vec3) -> Vec3 {
    let n = length(v);
    if n > 1e-6 {
        v * (1.0 / n)
    } else {
        vec3(0.0, 0.0, 1.0)
    }
}

fn turn(r: Quat) -> Matrix {
    Bone {
        r,
        t: Vec3::default(),
        s: vec3(1.0, 1.0, 1.0),
    }
    .matrix()
}

fn arc(a: Vec3, b: Vec3) -> Quat {
    let (la, lb) = (length(a), length(b));
    if la < 1e-4 || lb < 1e-4 {
        return Quat::default();
    }
    let (a, b) = (a * (1.0 / la), b * (1.0 / lb));
    quat(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
        1.0 + a.x * b.x + a.y * b.y + a.z * b.z,
    )
    .normal()
}

impl Weapon {
    /// Loose pieces trailing the movement (Cyrax spike, Popmonz capsules). This is the public math of the KawaiiPhysics node, with the skin's
    /// numbers: the tip keeps its speed, feels part of what the weapon moved and turned in the world, returns to the animation's place and
    /// keeps its distance from the bone that holds it. The original's choice: the factors, which in the game apply per frame at 60 per
    /// second, follow real time.
    pub(super) fn release(&mut self, item: &Item, g: &mut [Matrix], world: &Matrix, dt: f32) {
        let p = item.package(1);
        if p.loose.is_empty() {
            return;
        }
        let m = item.model(1);
        let these = id_of(p);
        let fresh = self.pendulums_of != these || self.pendulums.len() != p.loose.len();
        if fresh {
            self.pendulums_of = these;
            self.pendulums = vec![Pendulum::default(); p.loose.len()];
        }
        let before = &self.previous_owner;
        let walks = if fresh || is_mirrored(before) != is_mirrored(world) {
            IDENTITY
        } else {
            times(before, &rigid_inverse(world))
        };
        if fresh || dt > 0.0 {
            self.previous_owner = *world;
        }
        let dt = dt.min(0.1);
        let n = dt * 60.0;
        self.turned.clear();
        self.turned.resize(p.loose.len(), 0.0);
        let mut went = place_of(&walks);
        if length(went) > 300.0 {
            went = Vec3::default();
        }
        let cos = clamp((walks[0] + walks[5] + walks[10] - 1.0) / 2.0, -1.0, 1.0);
        // a turn that is too sudden does not count, as in the game (10 degrees per frame)
        let jumped = cos.acos() / DEGREES > 10.0 * n.max(1.0);
        for ((c, q), most) in p
            .loose
            .iter()
            .zip(&mut self.pendulums)
            .zip(&mut self.turned)
        {
            let Some(root) = m.bone(&c.bone) else {
                continue;
            };
            let parent_of = |i: usize| m.parents[i].max(0) as usize;
            let mut branch = Vec::new();
            let mut children = vec![0; g.len()];
            let mut inside = vec![false; g.len()];
            for i in root..g.len() {
                if i == root || usize::try_from(m.parents[i]).is_ok_and(|p| inside[p]) {
                    inside[i] = true;
                    branch.push(i);
                    if i != root {
                        children[parent_of(i)] += 1;
                    }
                }
            }
            if q.places.len() != g.len() {
                q.places = g.iter().map(place_of).collect();
                q.before.clone_from(&q.places);
            }
            for &o in &branch {
                let now = place_of(&g[o]);
                if o == root {
                    q.before[o] = q.places[o];
                    q.places[o] = now;
                    continue;
                }
                if dt <= 0.0 {
                    continue;
                }
                let parent = parent_of(o);
                let was = q.places[o];
                let vel = (was - q.before[o]) * (1.0 - c.loses).powf(n);
                q.before[o] = was;
                let mut x = was + vel;
                x = x + went * (1.0 - c.world_pos);
                if !jumped {
                    x = x + (turned(was, &walks) - was) * (1.0 - c.world_spin);
                }
                let turns_on = now - place_of(&g[parent]);
                let base = q.places[parent] + turns_on;
                x = x + (base - x) * (1.0 - (1.0 - c.recovery).powf(n));
                let mut d = x - q.places[parent];
                let long = length(turns_on);
                if c.limit > 0.0 && long > 1e-4 && length(d) > 1e-4 {
                    let cos = clamp(dot(d, turns_on) / (length(d) * long), -1.0, 1.0);
                    let angle = cos.acos() / DEGREES;
                    if angle > c.limit {
                        let part = Quat::default().mix(arc(turns_on, d), c.limit / angle);
                        d = turned(turns_on, &turn(part));
                    }
                }
                q.places[o] = q.places[parent] + d * (long / length(d).max(1e-4));
            }
            // The holding bone turns towards the tip, in proportion to the weight; attached pieces go along.
            let old = g.to_vec();
            let mut turns = vec![Quat::default(); g.len()];
            for &o in &branch {
                let parent = parent_of(o);
                if o == root || children[parent] != 1 {
                    continue;
                }
                let to = arc(
                    place_of(&g[o]) - place_of(&g[parent]),
                    q.places[o] - q.places[parent],
                );
                turns[parent] = Quat::default().mix(to, clamp(c.weight, 0.0, 1.0));
                let w = clamp(turns[parent].w.abs(), 0.0, 1.0);
                *most = most.max(2.0 * w.acos() / DEGREES);
            }
            for &o in &branch {
                let parent = parent_of(o);
                let mut t = place_of(&old[o]);
                if o != root {
                    t = place_of(&g[parent])
                        + turned(t - place_of(&old[parent]), &turn(turns[parent]));
                }
                let mut r = times(&old[o], &turn(turns[o]));
                r[12..15].copy_from_slice(&[t.x, t.y, t.z]);
                g[o] = r;
            }
        }
    }

    /// Casings and magazines that left the weapon. Speed and cone come from the game; the magazine takes the hand's speed. Assumption of the
    /// original: with no ground hit, they vanish in the time the game declares (the magazine, in 1.5 s).
    pub(super) fn fall(&mut self, item: &Item, dt: f32, at: &Placed, smaller: f32) {
        for c in &mut self.falling {
            c.t += dt;
            c.vel.z -= 980.0 * dt;
            let (sin, cos) = (c.turns * dt).sin_cos();
            let p = place_of(&c.m);
            let e = c.axis;
            for l in 0..3 {
                let r = &mut c.m[l * 4..l * 4 + 3];
                let v = vec3(r[0], r[1], r[2]);
                let v = v * cos + cross(e, v) * sin + e * (dot(e, v) * (1.0 - cos));
                r.copy_from_slice(&[v.x, v.y, v.z]);
            }
            let q = p + c.vel * dt;
            c.m[12..15].copy_from_slice(&[q.x, q.y, q.z]);
        }
        self.falling.retain(|c| c.t <= c.life);
        let space = times(&in_socket(), &at.socket);
        let main = item.model(1).bone("Magazine_Main");
        let magazine = main.map(|o| times(&at.common[o], &space));
        let p = item.package(1);
        for kind in self.eject.drain(..) {
            let Some(e) = p.ammo.released.get(kind).and_then(Option::as_ref) else {
                continue;
            };
            let is_magazine = kind == 1;
            let has = if is_magazine {
                magazine.is_some() && p.models[2].is_some()
            } else {
                e.model.is_some()
            };
            if !has || self.falling.len() > 40 {
                continue;
            }
            let from = if is_magazine {
                magazine
            } else {
                item.place(&e.point, &at.common).map(|m| times(&m, &space))
            };
            let Some(from) = from else { continue };
            let mut m = times(&from, &at.world_b);
            let dice = &mut self.dice;
            let mut u = || dice.between(-1.0, 1.0);
            let mut vel = Vec3::default();
            let (axis, turns);
            if e.inherits {
                if let (Some(now), Some(before)) = (&magazine, &self.previous_magazine)
                    && dt > 1e-5
                {
                    vel = turned((place_of(now) - place_of(before)) * (1.0 / dt), &at.world_b);
                }
                axis = unit(turned(vec3(0.0, 1.0, 0.0), &m));
                turns = 2.0 * u();
            } else {
                let d = unit(e.dir);
                let h = u() * e.cone_h * DEGREES;
                let v = u() * e.cone_v * DEGREES;
                let x = d.x * h.cos() - d.y * h.sin();
                let y = d.x * h.sin() + d.y * h.cos();
                let d = unit(vec3(x, y, d.z + clamp(v, -1.2, 1.2).tan()));
                vel = turned(d, &m) * (e.min + (e.max - e.min) * (u() * 0.5 + 0.5));
                let (x, y) = (u(), u());
                axis = unit(turned(vec3(x, y, 1.0), &m));
                turns = if e.spin > 0.0 {
                    e.spin * DEGREES
                } else {
                    12.0 + 8.0 * u()
                };
            }
            for l in 0..3 {
                m[l * 4..l * 4 + 3].iter_mut().for_each(|x| *x *= smaller);
            }
            self.falling.push(Falling {
                magazine: is_magazine,
                m,
                vel: vel * smaller,
                axis,
                turns,
                life: if e.life > 0.0 { e.life.max(0.35) } else { 1.5 },
                t: 0.0,
                owner: p.clone(),
            });
        }
        if magazine.is_some() {
            self.previous_magazine = magazine;
        }
    }

    /// Name of the current action in a list of animations: the inspection can have one for each press.
    fn action_step(&self, anims: &Anims) -> &'static str {
        if self.action == names::INSPECT {
            let steps = &INSPECT_STEPS[..self.inspects.saturating_sub(1)];
            if let Some(s) = steps.iter().rfind(|s| anims.contains_key(**s)) {
                return s;
            }
        }
        self.action
    }

    /// Pose and place of the other weapons of a melee skin, attached to a socket of the arms.
    pub(super) fn pose_others(
        &mut self,
        dt: f32,
        arms: &[Matrix],
        weapon: &[Matrix],
        world_b: &Matrix,
    ) {
        let Some(item) = self.item.clone() else {
            return;
        };
        let p = item.package(1);
        if self.of_others != id_of(p) || self.others.len() != p.others.len() {
            self.others.clear();
            self.others.resize_with(p.others.len(), Default::default);
        }
        self.of_others = id_of(p);
        let knife = item.num().knife.exists;
        let action = self.action;
        let mut others = std::mem::take(&mut self.others);
        for (o, s) in p.others.iter().zip(&mut others) {
            let mut r = o.model.base.clone();
            if let Some(still) = o.anims.get(names::IDLE) {
                if still.whole() {
                    r = sample(still, self.t_step, true);
                } else {
                    add(&o.model, &mut r, Some(still), self.t_step, true, 1.0);
                }
            }
            let acts = o
                .anims
                .get(self.action_step(&o.anims))
                .filter(|_| !action.is_empty());
            if let Some(n) = acts {
                let t = n.in_loop(self.t_action);
                let enters = if n.enters <= 0.0 {
                    1.0
                } else {
                    clamp(self.t_action / n.enters, 0.0, 1.0)
                };
                let k = enters.min(n.left(t, 0.05));
                if n.whole() {
                    for (r, q) in r.iter_mut().zip(&sample(n, t, false)) {
                        *r = r.mix(q, k);
                    }
                } else {
                    add(&o.model, &mut r, Some(n), t, false, k);
                }
            }
            // the action changed: it starts from the pose on screen, except on equip and on swings that cut straight in
            let cuts = knife && acts.is_some_and(|a| a.enters <= 0.0);
            if !s.pose.is_empty() && (s.action != action || self.t_action < s.t) {
                s.splice.dif.clear();
                if !self.equipping() && !cuts && s.action != names::INSPECT {
                    s.splice.t = 0.0;
                    s.splice.dur = SPLICE;
                    let all = s.pose.iter().zip(&r);
                    s.splice.dif.extend(all.map(|(a, b)| difference(a, b)));
                }
            }
            s.action = action;
            s.t = self.t_action;
            splice_over(&s.splice, &mut r);
            s.splice.t += dt;
            s.g = globals(&o.model, &r);
            s.pose = r;
            if o.follows {
                for (g, n) in s.g.iter_mut().zip(&o.model.names) {
                    if let Some(k) = item.model(1).bone(n) {
                        *g = weapon[k];
                    }
                }
            }
            let m = item.model(0);
            let socket = || {
                let name = format!("{}{}", names::BODY_PREFIX, o.point);
                let points = item.base.effects.points.iter();
                points
                    .filter(|k| k.name.eq_ignore_ascii_case(&name))
                    .filter_map(|k| Some(times(&k.local.matrix(), &arms[m.bone(&k.bone)?])))
                    .last()
            };
            let on = match m.bone(&o.point) {
                Some(k) => arms[k],
                None => socket().unwrap_or_else(|| arms[m.bone("L_Hand").unwrap_or(0)]),
            };
            // with the socket's scale (SnapToTarget): the animations shrink it to hide this weapon
            s.world = chain(&[&o.local.matrix(), &on, world_b]);
        }
        self.others = others;
    }
}

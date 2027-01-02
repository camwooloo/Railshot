//! Which animation plays and the pose it gives: actions, blends, sway and the bones of arms, weapon and pieces.
use crate::assets::names;
use crate::bots::pose::Additive;
use crate::math::{DEGREES, Vec3, clamp, cross, dot, length, remainder, vec3};
use crate::render::model::Model;
use crate::skeleton::{Bone, Matrix, Quat, quat, rigid_inverse, times, transform_point};
use crate::weapons::load::{Anim, Clip, Piece, Spin};
use crate::weapons::particles::place_of;
use crate::weapons::weapon::{Draw, Plumb, Running, SPLICE, Splice, Spring, Weapon, id_of};
use std::sync::Arc;

/// The inspection can have one animation, and one effect, for each press.
pub(super) const INSPECT_STEPS: [&str; 7] = [
    "inspecionar#1",
    "inspecionar#2",
    "inspecionar#3",
    "inspecionar#4",
    "inspecionar#5",
    "inspecionar#6",
    "inspecionar#7",
];

/// How the hand socket (R_WeaponPointSocket) is turned over its bone, the same for every weapon. The model itself may rest turned another
/// way (the knife of Champions 2026): it is its animation that puts it in place.
pub(crate) fn in_socket() -> Matrix {
    Bone {
        r: quat(0.5, -0.5, 0.5, 0.5),
        t: Vec3::default(),
        s: vec3(1.0, 1.0, 1.0),
    }
    .matrix()
}

/// A direction, turned by a matrix.
pub(super) fn turned(v: Vec3, m: &Matrix) -> Vec3 {
    vec3(
        v.x * m[0] + v.y * m[4] + v.z * m[8],
        v.x * m[1] + v.y * m[5] + v.z * m[9],
        v.x * m[2] + v.y * m[6] + v.z * m[10],
    )
}

fn turn_by(a: Quat, v: Vec3) -> Vec3 {
    let z = a * quat(v.x, v.y, v.z, 0.0) * a.inverse();
    vec3(z.x, z.y, z.z)
}

fn smooth(x: f32) -> f32 {
    1.0 - x * x * x * (10.0 - 15.0 * x + 6.0 * x * x)
}

/// The bones of a model at one moment of an animation.
pub(super) fn sample(a: &Anim, t: f32, repeats: bool) -> Vec<Bone> {
    let n = (a.frames.len() - 1) as f32;
    let d = a.dur.max(1e-3);
    let x = if repeats {
        t % d / d * n
    } else {
        (t / d).min(1.0) * n
    };
    let i = x as usize;
    let k = (i + 1).min(a.frames.len() - 1);
    let x = x - i as f32;
    let jumps = a.jump != 0 && k == a.jump && x > 0.0;
    let (from, to) = (&a.frames[i], &a.frames[k]);
    from.iter()
        .zip(to)
        .enumerate()
        .map(|(o, (p, q))| {
            // A piece that moves more than a meter from one recorded frame to the next was put away or brought back, it did not fly there:
            // halfway, the Mystbloom flower showed up for an instant away from the hand.
            let v = q.t - p.t;
            if jumps && a.jumps[o] {
                *q
            } else if dot(v, v) > 100.0 * 100.0 {
                *p
            } else {
                p.mix(q, x)
            }
        })
        .collect()
}

/// Two poses of a clip, mixed.
pub(super) fn between(a: &[Bone], b: &[Bone], x: f32) -> Vec<Bone> {
    a.iter().zip(b).map(|(a, b)| a.mix(b, x)).collect()
}

fn of_clip(c: &Clip, t: f32, repeats: bool) -> Vec<Bone> {
    let d = c.dur.max(1e-3);
    let t = if repeats { t % d } else { t.min(d) };
    let x = t / d * (c.frames.len() - 1) as f32;
    let i = x as usize;
    let k = (i + 1).min(c.frames.len() - 1);
    between(&c.frames[i], &c.frames[k], x - i as f32)
}

/// Additive animation: it applies the rotation in model space or in the bone's own, as the animation declares.
pub(super) fn add(
    m: &Model,
    r: &mut [Bone],
    a: Option<&Arc<Anim>>,
    t: f32,
    rep: bool,
    weight: f32,
) {
    let Some(a) = a else { return };
    if a.whole() || weight <= 0.0 {
        return;
    }
    let q = sample(a, t, rep);
    let none = Quat::default();
    if a.additive == Additive::InBone {
        for (r, q) in r.iter_mut().zip(&q) {
            r.t = r.t + q.t * weight;
            r.r = (none.mix(q.r, weight) * r.r).normal();
        }
        return;
    }
    let mut spins: Vec<(Quat, Quat)> = Vec::with_capacity(r.len());
    for ((r, q), &parent) in r.iter_mut().zip(&q).zip(&m.parents) {
        r.t = r.t + q.t * weight;
        let above = usize::try_from(parent).ok().map(|p| spins[p]);
        let before = above.map_or(r.r, |p| p.0 * r.r);
        let after = (none.mix(q.r, weight) * before).normal();
        r.r = above.map_or(after, |p| (p.1.inverse() * after).normal());
        spins.push((before, after));
    }
}

pub(super) fn splice_over(e: &Splice, r: &mut [Bone]) {
    if e.fades() && e.from.len() == r.len() {
        for (r, from) in r.iter_mut().zip(&e.from) {
            *r = from.mix(r, e.t / e.dur);
        }
        return;
    }
    if e.t >= e.dur || e.dif.len() != r.len() {
        return;
    }
    let k = smooth(e.t / e.dur);
    for (r, d) in r.iter_mut().zip(&e.dif) {
        r.r = (Quat::default().mix(d.r, k) * r.r).normal();
        r.t = r.t + d.t * k;
        r.s = r.s + d.s * k;
    }
}

pub(super) fn difference(a: &Bone, b: &Bone) -> Bone {
    Bone {
        r: (a.r * b.r.inverse()).normal(),
        t: a.t - b.t,
        s: a.s - b.s,
    }
}

/// The matrices of all the bones. Scales stay apart until the end, as in Unreal.
pub(super) fn globals(m: &Model, p: &[Bone]) -> Vec<Matrix> {
    let mut o: Vec<Bone> = Vec::with_capacity(p.len());
    for (b, &parent) in p.iter().zip(&m.parents) {
        o.push(match usize::try_from(parent) {
            Ok(k) => b.inside(&o[k]),
            Err(_) => *b,
        });
    }
    o.iter().map(Bone::matrix).collect()
}

/// How each bone is turned in the model.
fn spins_of(m: &Model, p: &[Bone]) -> Vec<Quat> {
    let mut q: Vec<Quat> = Vec::with_capacity(p.len());
    for (b, &parent) in p.iter().zip(&m.parents) {
        q.push(match usize::try_from(parent) {
            Ok(k) => q[k] * b.r,
            Err(_) => b.r,
        });
    }
    q
}

/// The turn from one direction to another.
fn arc(a: Vec3, b: Vec3) -> Quat {
    let c = cross(a, b);
    quat(c.x, c.y, c.z, (dot(a, a) * dot(b, b)).sqrt() + dot(a, b)).normal()
}

/// A shoulder, its elbow and its hand.
#[derive(Clone, Copy)]
struct Limb {
    upper: usize,
    lower: usize,
    hand: usize,
}

impl Limb {
    fn of(m: &Model, hand: usize) -> Option<Self> {
        let lower = usize::try_from(m.parents[hand]).ok()?;
        let upper = usize::try_from(m.parents[lower]).ok()?;
        Some(Self { upper, lower, hand })
    }

    /// Two bones to a target (TwoBoneIK): how each of the three turns in its parent so that the hand gets there, turned as `grip`.
    fn reach(
        &self,
        m: &Model,
        g: &[Matrix],
        q: &[Quat],
        target: Vec3,
        grip: Quat,
    ) -> Option<[Quat; 3]> {
        let (a, b, c) = (
            place_of(&g[self.upper]),
            place_of(&g[self.lower]),
            place_of(&g[self.hand]),
        );
        let (l1, l2) = (length(b - a), length(c - b));
        let d = target - a;
        let straight = length(d);
        if l1 < 1e-3 || l2 < 1e-3 || straight < 1e-3 {
            return None;
        }
        let d = d * (1.0 / straight);
        let al = clamp(straight, (l1 - l2).abs() + 1e-2, (l1 + l2) * 0.9999);
        let x = (l1 * l1 - l2 * l2 + al * al) / (2.0 * al);
        let y = (l1 * l1 - x * x).max(0.0).sqrt();
        let side = b - a - d * dot(b - a, d);
        let n = length(side);
        if n < 1e-3 {
            return None;
        }
        let b2 = a + d * x + side * (y / n);
        let c2 = a + d * al;
        let upper = arc(b - a, b2 - a) * q[self.upper];
        let lower = arc(c - b, c2 - b2) * q[self.lower];
        let above = usize::try_from(m.parents[self.upper]).ok();
        Some([
            above.map_or(upper, |p| q[p].inverse() * upper).normal(),
            (upper.inverse() * lower).normal(),
            (lower.inverse() * grip).normal(),
        ])
    }
}

/// Of arms, weapon and attachments.
pub(super) type Snapshot = [Vec<Bone>; 3];

const LOOK: [[&str; 4]; 2] = [
    [
        names::LOOK1_E,
        names::LOOK1_W,
        names::LOOK1_N,
        names::LOOK1_S,
    ],
    [
        names::LOOK2_E,
        names::LOOK2_W,
        names::LOOK2_N,
        names::LOOK2_S,
    ],
];
const AIM_LOOK: [[&str; 4]; 2] = [
    [
        names::LOOK1_AIM_E,
        names::LOOK1_AIM_W,
        names::LOOK1_AIM_N,
        names::LOOK1_AIM_S,
    ],
    [
        names::LOOK2_AIM_E,
        names::LOOK2_AIM_W,
        names::LOOK2_AIM_N,
        names::LOOK2_AIM_S,
    ],
];

impl Weapon {
    pub(super) fn anim(&self, n: &str, m: usize) -> Option<&Arc<Anim>> {
        let item = self.item.as_ref()?;
        if let Some(skin) = &item.skin {
            // In the middle of an action that changed the knife's form, the arms go on with what they were doing.
            let acts = !self.action.is_empty() && n == self.action;
            if item.acting.is_some() && acts && m > 0 {
                return self.anim(names::ARRIVE, m);
            }
            let s = match (&item.acting, &item.other) {
                (Some(a), _) if acts => a,
                (_, Some(o)) if item.turned && !acts => o,
                _ => skin,
            };
            // the skin's weapon has its own bones
            if self.inspects > 1 && n == names::INSPECT {
                for k in (1..self.inspects).rev() {
                    if let Some(step) = s.anims[m].get(INSPECT_STEPS[k - 1]) {
                        return Some(step);
                    }
                }
            }
            if let Some(a) = s.anims[m].get(n) {
                return Some(a);
            }
            if m > 0 {
                return None;
            }
        }
        item.base.anims[m].get(n)
    }

    /// The animation of the running action.
    pub(super) fn acting(&self, m: usize) -> Option<&Arc<Anim>> {
        if self.action.is_empty() {
            None
        } else {
            self.anim(self.action, m)
        }
    }

    /// Knives with two forms (Nocturnum, Naru-Kami, Holoflare and Protocol) alternate between them: the first two in the middle of the
    /// inspection, with another model, the others on each swing, where only the grip changes and the swing itself goes to its end.
    pub(super) fn change_form(&mut self) {
        let Some(item) = &mut self.item else { return };
        let Some(skin) = &item.skin else { return };
        if item.other.is_none() || item.acting.is_some() || item.turned {
            return;
        }
        if !skin.reshapes {
            item.turned = true;
            return;
        }
        item.acting = Some(skin.clone());
        item.swap_forms();
        self.splice[1].clear();
        self.splice[2].clear();
        self.fx.turn_off(names::ALWAYS);
        self.fx.turn_off(names::AIM_IDLE);
        self.new_fx = true;
    }

    fn settle_form(&mut self) {
        let Some(item) = &mut self.item else { return };
        item.acting = None;
        if std::mem::take(&mut item.turned) {
            item.swap_forms();
        }
    }

    pub(super) fn start_action(&mut self, n: &'static str) {
        let pulls = n == names::EQUIP || n == names::FAST_EQUIP;
        let splice = self.item.is_some() && !pulls;
        let before = if splice {
            self.snapshot()
        } else {
            Snapshot::default()
        };
        let from_inspection = self.action == names::INSPECT;
        if !self.action.is_empty() {
            self.was_cut = true;
        }
        self.settle_form();
        let now = self.now();
        self.quick =
            self.item.is_some() && *self.next_draw() == Draw::Quick && n == names::FAST_EQUIP;
        if !splice {
            *self.next_draw() = Draw::Normal;
            for e in &mut self.splice {
                e.clear();
            }
            // Knives with two grips come out in either of them. The files only show the change on the swings; the roll on the pullout is how
            // players see them in the game.
            if let Some(item) = &mut self.item
                && item.other.is_some()
                && item.skin.as_ref().is_some_and(|s| !s.reshapes)
                && now.as_micros() % 2 == 1
            {
                item.swap_forms();
            }
        }
        if let Some(s) = self.skin() {
            let mut fx = s.fx();
            if n == names::INSPECT {
                fx.pick(now);
                if !self.game.started {
                    let next = fx.is_new + 1;
                    fx.change(next, false);
                }
            }
            if !splice {
                fx.wear_player_variant();
            }
        }
        self.asked_fx.push((n, [0.0; 3]));
        self.action = n;
        self.inspects = if n == names::INSPECT {
            (self.inspects + 1).min(8)
        } else {
            0
        };
        self.t_action = 0.0;
        self.t_sound = -1.0;
        self.phase = 0;
        self.full = false;
        if !splice {
            return;
        }
        let knife = self.num().knife.exists;
        // Swings whose montage declares no blend cut straight in, as in the game. Blended, the first tenth of a second, almost the whole
        // swing, mixed two grips and the knife floated beside the hand. A knife's inspection that is cancelled leaves at once (CancelInspect
        // destroys its effect, which stops the montage with no blend): what comes next starts from the idle pose.
        let cuts = self
            .acting(0)
            .is_some_and(|a| a.whole() && (a.enters <= 0.0 || from_inspection));
        if knife && cuts {
            for e in &mut self.splice {
                e.clear();
            }
            return;
        }
        self.stitch(&before, SPLICE, 7, 1e9);
        // One montage over another: the new one fades in over the old. With the difference added on top of the pose, two grips that turn the
        // same way added up and bent the fingers backwards.
        if knife {
            for (im, from) in before.into_iter().enumerate() {
                let enters = self.acting(im).filter(|a| a.whole()).map(|a| a.enters);
                let e = &mut self.splice[im];
                if let Some(enters) = enters.filter(|t| *t > 0.0)
                    && !e.dif.is_empty()
                {
                    e.dif.clear();
                    e.from = from;
                    e.dur = enters;
                }
            }
        }
    }

    /// Animation notifies between two instants. `end`: the action finished or was cut, and what it hid comes back.
    pub(super) fn notify(&mut self, action: &str, from: f32, until: f32, end: bool) {
        for im in 0..3 {
            let Some(a) = self.anim(action, im).cloned() else {
                continue;
            };
            if im == 2 && self.anim(action, 1).is_some_and(|a| !a.banners.is_empty()) {
                continue;
            }
            for v in &a.banners {
                let skips = if end {
                    !v.end || v.t <= until
                } else {
                    v.t <= from || v.t > until
                };
                // from 10 on they are curves: see `turns_off`
                if v.kind >= 10 || skips {
                    continue;
                }
                match v.kind {
                    ..=2 => self.eject.push((v.kind - 1) as usize),
                    3 => self.shown_bullets = if v.valid != 0 { 99 } else { 0 },
                    4 => self.shown_magazine = v.valid != 0,
                    _ => self.shown_hold = v.valid != 0,
                }
            }
        }
    }

    /// End of an action. `stop`: it was cut, and the sounds its montage started stop with it (the game's Aud_AnimNotify ties each sound to
    /// the montage). If it finished by itself, they play to the end.
    pub(super) fn cut(&mut self, stop: bool) {
        if self.action.is_empty() {
            return;
        }
        let before = self.snapshot();
        if stop {
            self.was_cut = true;
        }
        self.action = "";
        self.settle_form();
        self.stitch(&before, SPLICE, 7, 1e9);
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        if self.item.is_none() {
            return Snapshot::default();
        }
        std::array::from_fn(|im| {
            let mut r = self.core(im, false).0;
            splice_over(&self.splice[im], &mut r);
            r
        })
    }

    /// `which`: one bit per model (1 arms, 2 weapon, 4 attachments). `jump`: a bone that moved more than this swapped places while hidden (the
    /// bullet returning to the magazine) and does not slide there.
    pub(super) fn stitch(&mut self, before: &Snapshot, dur: f32, which: u32, jump: f32) {
        for (im, a) in before.iter().enumerate() {
            if which >> im & 1 == 0 {
                continue;
            }
            self.splice[im].from.clear();
            let fresh = self.core(im, false).0;
            let e = &mut self.splice[im];
            e.dif.clear();
            if a.len() != fresh.len() {
                continue;
            }
            e.t = 0.0;
            e.dur = dur;
            e.of_shot = false;
            e.dif.extend(a.iter().zip(&fresh).map(|(a, b)| {
                let d = a.t - b.t;
                if dot(d, d) > jump * jump {
                    Bone::default()
                } else {
                    difference(a, b)
                }
            }));
        }
    }

    /// A sight that opens or closes with its own animation, reversed midway: the new animation starts at the point that matches the one on
    /// screen.
    pub(super) fn sight_swap(&self) -> f32 {
        let Some(item) = &self.item else { return 0.0 };
        let Some(p) = item.pieces().1.iter().find(|p| !p.silencer) else {
            return 0.0;
        };
        let dur = |k: usize, lacking: f32| {
            if p.clips[k].frames.is_empty() {
                lacking
            } else {
                p.clips[k].dur
            }
        };
        let opens = dur(0, 0.0);
        let closes = dur(1, opens);
        let (went, goes) = if self.opens {
            (closes, opens)
        } else {
            (opens, closes)
        };
        if went > 0.0 && self.t_sight < went {
            (1.0 - self.t_sight / went) * goes
        } else {
            0.0
        }
    }

    /// SplashX hanging bone: a weight 4.7 cm from the pin, with damping 10 from the physics file, inside the weapon. Gravity and animation
    /// jolts move it; the water in the tanks follows the angle. Gives the roll and pitch of the bone in the world, in degrees, as Unreal
    /// measures them.
    pub(super) fn hang(&mut self, dt: f32, bone: &Matrix, world: &Matrix) -> [f32; 2] {
        const L: f32 = 4.7;
        const BRAKE: f32 = 10.0;
        let uni = |v: Vec3| {
            let t = length(v);
            if t > 1e-6 {
                v * (1.0 / t)
            } else {
                vec3(0.0, 0.0, -1.0)
            }
        };
        let axis = |m: &Matrix, i: usize| vec3(m[i * 4], m[i * 4 + 1], m[i * 4 + 2]);
        let down = |i: usize| -uni(axis(world, i)).z;
        let g = vec3(down(0), down(1), down(2)) * 980.0;
        let pin = place_of(bone);
        let p = &mut self.plumb;
        if p.fresh || dt > 0.25 {
            *p = Plumb {
                fresh: false,
                d: uni(g),
                p: pin,
                ..Default::default()
            };
        }
        if dt > 1e-5 {
            let vp = (pin - p.p) * (1.0 / dt);
            let mut a = (vp - p.vp) * (-1.0 / dt);
            let t = length(a);
            if t > 10_000.0 {
                a = a * (10_000.0 / t);
            }
            p.p = pin;
            p.vp = vp;
            let n = ((dt * 480.0).ceil() as i32).clamp(1, 64);
            let h = dt / n as f32;
            for _ in 0..n {
                let f = (g + a) * (1.0 / L);
                let f = f - p.d * dot(f, p.d);
                p.v = (p.v + f * h) * (-BRAKE * h).exp();
                p.v = p.v - p.d * dot(p.v, p.d);
                p.d = uni(p.d + p.v * h);
            }
        }
        let mut b: [Vec3; 3] = std::array::from_fn(|i| uni(turned(axis(bone, i), world)));
        let from = b[2] * -1.0;
        let to = uni(turned(p.d, world));
        let k = cross(from, to);
        let c = dot(from, to);
        if c > -0.999 {
            for e in &mut b {
                *e = *e * c + cross(k, *e) + k * (dot(k, *e) / (1.0 + c));
            }
        }
        let yaw = b[0].y.atan2(b[0].x);
        let side = vec3(-yaw.sin(), yaw.cos(), 0.0);
        const TO_DEGREES: f32 = 57.295_78;
        [
            dot(b[2], side).atan2(dot(b[1], side)) * TO_DEGREES,
            b[0].z.atan2(b[0].x.hypot(b[0].y)) * TO_DEGREES,
        ]
    }

    /// Weapon trailing the camera, with the numbers and math of the game's animation program (FP_Core_AnimGraph): two springs follow the
    /// view rotation and their lag, in degrees, chooses how much of each look pose is applied. Assumption: the game computes the spring in
    /// code; here it is Unreal's usual damped spring.
    pub(super) fn apply_sway(&mut self, dt: f32, yaw: f32, tilt: f32, on_ground: bool) {
        let Some(item) = &self.item else { return };
        let n = item.base.num.clone();
        let target = [yaw / DEGREES, tilt / DEGREES];
        let mut rotates = [0.0; 2];
        for e in 0..2 {
            rotates[e] = remainder(target[e] - self.looked[e], 360.0);
            self.looked[e] = target[e];
        }
        // in the mirror, what goes to one side has to be asked for to the other
        let side = if self.left_handed { -1.0 } else { 1.0 };
        rotates[0] *= side;
        if self.fresh_spring || rotates[0].abs() > 170.0 {
            self.fresh_spring = false;
            self.springs = [Spring::default(); 2];
            rotates = [0.0; 2];
            self.tilts = [0.0; 4];
            self.t_air = 0.0;
            self.air = 0.0;
            self.t_ground = 99.0;
            self.in_air = false;
        }
        for (i, s) in self.springs.iter_mut().enumerate() {
            s.look.step(rotates, n.springs[i][0], n.springs[i][1], dt);
            // rifles: the file limits the weight change to 3 per second; pistols and the Operator have no limit
            for (weight, l) in s.weight.iter_mut().zip(&n.looks[i]) {
                s.look.show(weight, l.limit, l.degrees, dt, 1.0);
            }
        }
        // While walking, the weapon shifts, tilts and lowers. Applies when not aiming; the math comes from the same program.
        let g = yaw;
        let w = self.walking;
        let vx = (w.x * g.cos() + w.y * g.sin()) * 0.005;
        let vy = (-w.x * g.sin() + w.y * g.cos()) * 0.005 * side;
        let (strength, lowers) = if n.zoom.is_empty() {
            (0.67, 0.8)
        } else {
            (1.0, 1.0)
        };
        // Curve_FP_ProcedulraBobAlpha, over the speed with nothing in the hands: with a rifle it never gets to the end of the curve.
        const FREE_SPEED: f32 = 675.0 * 0.005;
        const FROM: f32 = 0.2;
        #[allow(clippy::excessive_precision)]
        const ARRIVES: f32 = 1.4955564;
        let t = clamp((vx.hypot(vy) / FREE_SPEED - FROM) / (1.0 - FROM), 0.0, 1.0);
        let curve = t * t * (3.0 - 2.0 * t) + t * t * (t - 1.0) * ARRIVES * (1.0 - FROM);
        let lower = (curve - self.turns_off(12)).max(0.0) * lowers;
        // straight from the velocity, with no smoothing: what makes the weapon swing when changing sides
        let more = if vy >= 0.0 { 1.6 } else { 2.0 };
        // Only guns have it (GetProceduralMovementValues asks for Gun_C): with a knife, the hand left its effects behind.
        self.tilts = if n.knife.exists {
            [0.0; 4]
        } else {
            [vx * strength, vy * strength, vy * more * strength, lower]
        };
        if self.in_air == on_ground {
            self.in_air = !on_ground;
            if self.in_air {
                self.t_air = 0.0;
            } else {
                self.t_ground = if self.t_air > 0.15 { 0.0 } else { 99.0 };
            }
        }
        self.t_air += dt;
        let goes = if self.in_air { dt } else { -dt };
        self.air = clamp(self.air + goes / 0.1, 0.0, 1.0);
        self.t_ground += dt;
    }

    /// How much the current action turns off the sway (0 to 1). These are curves recorded in the arms montage; without a curve, as in most
    /// weapon inspections, the sway continues.
    fn turns_off(&self, kind: i32) -> f32 {
        let Some(a) = self.acting(0) else { return 0.0 };
        let t = a.in_loop(self.time(a));
        let points = || a.banners.iter().filter(|v| v.kind == kind);
        let from = points().rfind(|v| v.t <= t);
        let until = points().find(|v| v.t > t);
        let x = match (from, until) {
            (None, None) => return 0.0,
            (Some(a), Some(b)) => {
                a.valid as f32 + (b.valid - a.valid) as f32 * (t - a.t) / (b.t - a.t).max(1e-4)
            }
            (Some(a), None) | (None, Some(a)) => a.valid as f32,
        };
        // the curve weighs as much as its montage: it fades with it, and the sway does not come back all at once when the action ends
        let leaves = a.left(t, 0.08);
        let much = clamp(self.t_action / 0.08, 0.0, 1.0).min(leaves);
        clamp(x / 1000.0 * much, 0.0, 1.0)
    }

    /// Where the right hand is, in arms space.
    pub fn hand(&self) -> Vec3 {
        let Some(item) = &self.item else {
            return Vec3::default();
        };
        let m = item.model(0);
        m.bone("R_Hand").map_or(Vec3::default(), |o| {
            place_of(&globals(m, &self.layer(0, false))[o])
        })
    }

    /// Moves the bone that carries the weapon and takes the hand along, bending the elbow, as in the game's animation program
    /// (FP_Core_AnimGraph): after the additive animations and the weapon tilt (WeaponGameOverride bone), the right hand returns through two
    /// bones to where the animation left it on the weapon. While aiming the game skips this part. The left hand is handled by `hold`.
    fn carry(&self, m: &Model, r: &mut [Bone]) {
        let released = 1.0 - self.view;
        if released <= 0.0 {
            return;
        }
        let Some(o) = m.bone("WeaponGameOverride") else {
            return;
        };
        let g = globals(m, r);
        let q = spins_of(m, r);
        let l = &self.tilts;
        let pitch = (-0.1 * l[0] + 0.5 * l[3]) * DEGREES / 2.0 * released;
        let roll = l[2] * DEGREES / 2.0 * released;
        let spin = quat(
            -roll.sin() * pitch.cos(),
            -roll.cos() * pitch.sin(),
            -roll.sin() * pitch.sin(),
            roll.cos() * pitch.cos(),
        );
        let axis = place_of(&g[o]);
        let walks = vec3(-5.0 * l[3], -0.6 * l[1], -0.1 * l[0] - 1.25 * l[3]) * released;
        if let Some(hand) = m.bone("R_Hand")
            && let Some(limb) = Limb::of(m, hand)
        {
            let target = m.bone("R_Weapon_HandTarget").unwrap_or(hand);
            let to = axis + turn_by(spin, place_of(&g[target]) - axis) + walks;
            if let Some([upper, lower, hand]) = limb.reach(m, &g, &q, to, spin * q[target]) {
                for (i, turn) in [(limb.upper, upper), (limb.lower, lower), (limb.hand, hand)] {
                    r[i].r = r[i].r.mix(turn, released).normal();
                }
            }
        }
        if let Ok(parent) = usize::try_from(m.parents[o]) {
            // and the weapon, attached to this bone
            let back = q[parent].inverse();
            let end = Bone {
                r: (back * (spin * q[o])).normal(),
                t: turn_by(back, axis + walks - place_of(&g[parent])),
                s: r[o].s,
            };
            r[o] = r[o].mix(&end, released);
        }
    }

    /// Guns follow their own bone, smoother than the hand's. A swing turns the whole arm in one or two recorded frames, and between them that
    /// bone takes a straight line while the hand goes around: the knife left the palm by up to 4 cm. It stays in the hand's socket.
    pub(super) fn carrier(&self, arms: &Model) -> Option<usize> {
        let own = if self.num().knife.exists {
            None
        } else {
            arms.bone("R_WeaponMaster")
        };
        own.or_else(|| arms.bone("R_WeaponPoint"))
    }

    /// Does the left hand touch the melee weapon in the idle pose?
    fn two_hands(&self, arms: &Model, weapon: &Model) -> bool {
        let Some(item) = &self.item else { return false };
        let (of, known) = self.two_hands.get();
        let these = id_of(item.package(1));
        if of == these {
            return known;
        }
        let r = self.touches(arms, weapon).unwrap_or(false);
        self.two_hands.set((these, r));
        r
    }

    fn touches(&self, arms: &Model, weapon: &Model) -> Option<bool> {
        /// The hand counts as touching when its bone is this close to the box around the weapon (cm). The original's choice: on two-handed
        /// weapons it is up to 6, on the others 16 or more.
        const GRIP: f32 = 10.0;
        let idle = self.anim(names::IDLE, 0).filter(|a| a.whole())?;
        let (hand, _, owner) = (
            arms.bone("L_Hand")?,
            weapon.bone("Root")?,
            self.carrier(arms)?,
        );
        let g = globals(arms, &idle.frames[0]);
        let back = rigid_inverse(&times(&in_socket(), &g[owner]));
        let p = transform_point(place_of(&g[hand]), &back);
        // The box is of the weapon as it is held: the model of a fan is open, and closed in the hand it is a third of that.
        let own = self.anim(names::IDLE, 1).filter(|a| a.whole());
        let held = own.and_then(|a| a.frames.first()).unwrap_or(&weapon.base);
        let gw = globals(weapon, held);
        let mut low = [1e9f32; 3];
        let mut high = [-1e9f32; 3];
        for (b, &(s, l)) in weapon.boxes.iter().enumerate() {
            if s.x > l.x {
                continue;
            }
            let place = times(&weapon.inverse[b], &gw[b]);
            for q in corners(s, l) {
                let q = transform_point(q, &place);
                for (e, q) in [q.x, q.y, q.z].into_iter().enumerate() {
                    low[e] = low[e].min(q);
                    high[e] = high[e].max(q);
                }
            }
        }
        let out: [f32; 3] = std::array::from_fn(|e| {
            let p = [p.x, p.y, p.z][e];
            (low[e] - p).max(p - high[e]).max(0.0)
        });
        Some(length(vec3(out[0], out[1], out[2])) < GRIP)
    }

    /// Left hand attached to the weapon: its place comes from the pose that holds the weapon (idle, aim, shot, reload), before breathing,
    /// walking, jumping, turning the view and tilting. After all of that moves the weapon, the arm bends until the hand lands on the same
    /// place of the weapon, also while aiming. Without it each movement takes the hand and the weapon along different paths, and the hand
    /// slips up to 4 cm.
    fn hold(&self, m: &Model, r: &mut [Bone], clean: &[Bone]) {
        let (Some(hand), Some(weapon)) = (m.bone("L_Hand"), self.carrier(m)) else {
            return;
        };
        let Some(limb) = Limb::of(m, hand) else {
            return;
        };
        let (g0, g) = (globals(m, clean), globals(m, r));
        let (q0, q) = (spins_of(m, clean), spins_of(m, r));
        let takes = (q[weapon] * q0[weapon].inverse()).normal();
        let target =
            place_of(&g[weapon]) + turn_by(takes, place_of(&g0[hand]) - place_of(&g0[weapon]));
        let Some(turns) = limb.reach(m, &g, &q, target, takes * q0[hand]) else {
            return;
        };
        for (i, turn) in [limb.upper, limb.lower, limb.hand].into_iter().zip(turns) {
            r[i].r = turn;
        }
        let mut its_own = vec![false; r.len()];
        its_own[hand] = true;
        for i in hand + 1..r.len() {
            if usize::try_from(m.parents[i]).is_ok_and(|p| its_own[p]) {
                // the fingers too: jumping and turning the view opened and closed them on top of the weapon
                its_own[i] = true;
                r[i] = clean[i];
            }
        }
    }

    /// Pose of a model. In layered skins the weapon comes from two poses: the common weapon's and the attachments', joined bone by bone using
    /// the weight the skin declares.
    pub(super) fn pose(&self, im: usize, no_shot: bool) -> Vec<Bone> {
        let mut r = self.layer(im, no_shot);
        let Some(item) = self.item.as_ref().filter(|_| im == 1) else {
            return r;
        };
        let (m, p) = (item.model(1), item.package(1));
        // what the hits set spinning: around X of the model, whatever way the piece points
        for (k, g) in self.running.iter().zip(&p.spins) {
            let Some(o) = m.bone(&g.bone).filter(|_| g.recovery < 0.0) else {
                continue;
            };
            let mut above = Quat::default();
            let mut up = m.parents[o];
            while let Ok(k) = usize::try_from(up) {
                above = r[k].r * above;
                up = m.parents[k];
            }
            let h = k.ang * DEGREES / 2.0;
            let spin = quat(-h.sin(), 0.0, 0.0, h.cos());
            r[o].r = (above.inverse() * spin * above * r[o].r).normal();
        }
        if p.attachment.is_empty() {
            return r;
        }
        let e = self.layer(2, no_shot);
        for ((r, e), &w) in r.iter_mut().zip(&e).zip(&p.attachment) {
            if w > 0.0 {
                *r = if w >= 1.0 { *e } else { r.mix(e, w) };
            }
        }
        let mv = self.view;
        let t = self.t_step;
        // an additive "idle" attachment applies to the whole weapon
        if let Some(a) = self
            .anim(names::IDLE_ONCE, 2)
            .filter(|a| self.t_idle < a.dur)
        {
            let much = ((a.dur - self.t_idle) / 0.25).min(1.0) * (self.t_idle / 0.1).min(1.0);
            add(m, &mut r, Some(a), self.t_idle, false, much * (1.0 - mv));
        }
        let aims = self.anim(names::AIM, 2);
        let idles = if aims.is_some() { 1.0 - mv } else { 1.0 };
        add(m, &mut r, self.anim(names::IDLE, 2), t, true, idles);
        add(m, &mut r, aims, t, true, mv);
        let runs = self.weight * (1.0 - mv);
        add(m, &mut r, self.anim(names::RUN, 2), t, true, runs);
        // strength read from the skin's animation program
        let empties = 1.0 - self.bullets as f32 / item.num().magazine.max(1) as f32;
        let shakes = empties * if self.aim >= 1.0 { 0.1 } else { 0.6 };
        add(m, &mut r, self.anim(names::UNSTABLE, 2), t, true, shakes);
        for (k, g) in self.running.iter().zip(&p.spins) {
            if let Some(o) = m.bone(&g.bone) {
                let h = k.ang * DEGREES / 2.0;
                r[o].r = (r[o].r * quat(0.0, 0.0, h.sin(), h.cos())).normal();
            }
        }
        r
    }

    /// Pieces that spin by themselves: they speed up while the weapon fires and slowly return to the idle speed.
    pub(super) fn run(&mut self, dt: f32) {
        let Some(item) = &self.item else { return };
        let p = item.package(1).clone();
        let heated = if p.spins.iter().any(|g| g.recovery < 0.0) && item.skin.is_some() {
            p.fx().heated
        } else {
            0.0
        };
        if self.running.len() != p.spins.len() {
            let born = |g: &Spin| Running {
                factor: g.start,
                vel: g.still,
                ang: 0.0,
            };
            self.running = p.spins.iter().map(born).collect();
        }
        let shoots = self.firing();
        let until = |x: f32, target: f32, step: f32| {
            if x < target {
                target.min(x + step)
            } else {
                target.max(x - step)
            }
        };
        for (k, g) in self.running.iter_mut().zip(&p.spins) {
            if g.recovery < 0.0 {
                k.ang = (k.ang + g.shooting * heated * dt) % 360.0;
                continue;
            }
            let (to, by) = if shoots {
                (g.shooting, g.rises)
            } else {
                (g.loose, g.descends)
            };
            k.factor = until(k.factor, to, by * dt);
            k.vel = if shoots {
                g.still * k.factor
            } else {
                k.vel + (g.still - k.vel) * (dt * g.recovery).min(1.0)
            };
            k.ang = (k.ang + k.vel * dt) % 360.0;
        }
    }

    /// Aim pose: opens and closes with its own animations. `opened`: only the final pose, used to center the view.
    pub(super) fn aim_pose(&self, p: &Piece, opened: bool) -> Vec<Bone> {
        let [open, close, still] = &p.clips;
        let base = || p.model.base.clone();
        if opened {
            return still
                .frames
                .first()
                .or(open.frames.last())
                .cloned()
                .unwrap_or_else(base);
        }
        if !self.action.is_empty()
            && !self.opens
            && self.aim <= 0.0
            && let Some(item) = &self.item
        {
            let bones = p.model.names.len();
            let v = item.package(1).live_sights.iter().find(|v| {
                v.action == self.action
                    && self.t_action < v.clip.dur
                    && v.clip.frames.first().is_some_and(|f| f.len() == bones)
            });
            if let Some(v) = v {
                return of_clip(&v.clip, self.t_action, false);
            }
        }
        let stays = || of_clip(still, self.t_step, true);
        if self.opens {
            return if !open.frames.is_empty()
                && (self.t_sight < open.dur || still.frames.is_empty())
            {
                of_clip(open, self.t_sight, false)
            } else if !still.frames.is_empty() {
                stays()
            } else {
                base()
            };
        }
        if !close.frames.is_empty() {
            of_clip(close, self.t_sight, false)
        } else if !open.frames.is_empty() {
            of_clip(open, (open.dur - self.t_sight).max(0.0), false)
        } else if !still.frames.is_empty() {
            stays()
        } else {
            base()
        }
    }

    /// Back to the sight after the shot, the bolt still moves; without losing strength it pulled the scope off center. The original's choice:
    /// a shot fired before aiming loses strength as the sight opens, so the sight reaches the center steady.
    fn shot_stays(&self, im: usize, closes: bool) -> f32 {
        if !closes && (im > 0 || self.arm_shot == names::SHOOT_AIMING) {
            1.0
        } else {
            1.0 - self.view
        }
    }

    /// Idle, aim, shot and action, before the additives. `im`: 0 arms, 1 weapon, 2 skin attachments (same bones as the weapon). Also gives
    /// the shot that plays.
    pub(super) fn core(&self, im: usize, no_shot: bool) -> (Vec<Bone>, Option<&Arc<Anim>>) {
        let Some(item) = &self.item else {
            return (Vec::new(), None);
        };
        let m = item.model(im.min(1));
        let idles = if im == 1 { self.t_rest } else { self.t_step };
        let mut r = match self.anim(names::IDLE, im).filter(|a| a.whole()) {
            Some(p) => sample(p, idles, true),
            None => m.base.clone(),
        };
        let mv = self.view;
        let join = |r: &mut [Bone], q: Vec<Bone>, k: f32| {
            if k > 0.0 {
                for (r, q) in r.iter_mut().zip(&q) {
                    *r = r.mix(q, k);
                }
            }
        };
        let whole = |n: &str| self.anim(n, im).filter(|a| a.whole());
        if im > 0
            && let Some(c) = whole(names::RUN)
        {
            let k = self.weight * (1.0 - mv);
            join(&mut r, sample(c, self.t_step, true), k);
        }
        if let Some(z) = whole(names::AIM) {
            join(&mut r, sample(z, self.t_step, true), mv);
        }
        // While aiming, the game only plays the sight's own animation on the arms (precision ones leave the sight and use the common one).
        // Without it, the previous shot's animation finishes by itself: cut midway, the weapon jumped.
        let (tt, which) = if im > 0 {
            (self.t_shot, self.shot_anim)
        } else {
            (self.t_arm_shot, self.arm_shot)
        };
        let shot = if tt < 90.0 && !no_shot {
            self.anim(which, im).filter(|a| tt < a.dur)
        } else {
            None
        };
        if let Some(s) = shot
            && s.whole()
            && self.action.is_empty()
        {
            let stays = self.shot_stays(im, item.closes());
            let k = if im > 0 {
                stays
            } else {
                let leaves = clamp((s.dur - tt) / s.exits.max(0.05), 0.0, 1.0);
                clamp(tt / 0.02, 0.0, 1.0).min(leaves) * stays
            };
            join(&mut r, sample(s, tt, false), k);
        }
        // Once the magazine is in, aiming again takes over from what is left of the reload. Kept whole under the sight, it leaned the weapon and
        // let go all at once when it ended.
        let holds = self.reloading() && self.still_loading();
        let Some(a) = self.acting(im).filter(|a| a.whole()) else {
            return (r, shot);
        };
        let ta = a.in_loop(self.time(a));
        let exits = a.left(ta, 0.05);
        let enters = if a.enters <= 0.0 || self.phase > 0 || self.splice[im].fades() {
            1.0
        } else {
            clamp(self.t_action / a.enters, 0.0, 1.0)
        };
        let k = enters.min(exits) * if holds { 1.0 } else { 1.0 - mv };
        if im == 0 {
            join(&mut r, sample(a, ta, false), k);
        } else if k > 0.0 {
            // Pieces that spin nonstop in both animations (ChronoVoid spheres): the shortest path changes side in the middle of the blend and
            // the piece jumped. The original's choice: it keeps going the way it already was.
            let q = sample(a, ta, false);
            let v = &mut self.recovery.borrow_mut()[im];
            if v.turns.len() != r.len()
                || self.t_action < v.time
                || v.action != self.action
                || k >= 1.0
            {
                v.turns.clear();
                v.turns.resize(r.len(), Quat::default());
            }
            v.time = self.t_action;
            v.action = self.action;
            for ((r, q), u) in r.iter_mut().zip(&q).zip(&mut v.turns) {
                let d = (r.r.inverse() * q.r).normal();
                let fresh = k >= 1.0 || *u == Quat::default();
                let side = if fresh {
                    d.w
                } else {
                    d.x * u.x + d.y * u.y + d.z * u.z + d.w * u.w
                };
                let d = if side < 0.0 {
                    quat(-d.x, -d.y, -d.z, -d.w)
                } else {
                    d
                };
                if k < 1.0 {
                    *u = d;
                }
                *r = Bone {
                    r: if k >= 1.0 {
                        q.r
                    } else {
                        (r.r * d.part_of_lap(k)).normal()
                    },
                    t: r.t + (q.t - r.t) * k,
                    s: r.s + (q.s - r.s) * k,
                };
            }
        }
        (r, shot)
    }

    /// The reload is not over for the game, which changes state before the animation ends.
    pub(super) fn still_loading(&self) -> bool {
        let r = self.reload();
        if r.per_bullet {
            self.phase < 2
        } else {
            self.t_action < r.intro + r.duration
        }
    }

    pub(super) fn layer(&self, im: usize, no_shot: bool) -> Vec<Bone> {
        let (mut r, shot) = self.core(im, no_shot);
        let Some(item) = &self.item else { return r };
        if !no_shot || !self.splice[im].of_shot {
            splice_over(&self.splice[im], &mut r);
        }
        let m = item.model(im.min(1));
        let mv = self.view;
        let t = self.t_step;
        let tt = if im > 0 { self.t_shot } else { self.t_arm_shot };
        let stays = self.shot_stays(im, item.closes());
        // the arms' shot montages fade in 0.1 s
        let shows = match shot {
            Some(s) if im == 0 => clamp((s.dur - tt) / 0.1, 0.0, 1.0) * stays,
            _ => stays,
        };
        if im > 0 {
            if im == 1 && item.package(1).attachment.is_empty() {
                for (n, k) in [
                    (names::IDLE, 1.0),
                    (names::RUN, self.weight * (1.0 - mv)),
                    (names::AIM, mv),
                ] {
                    add(m, &mut r, self.anim(n, 1), t, true, k);
                }
            }
            add(m, &mut r, shot, tt, false, shows);
            return r;
        }
        let mut clean = r.clone();
        add(m, &mut clean, shot, tt, false, shows);
        // Breathing, walking, jumping and landing come after the action, with a single weight: 1, minus 0.6 while firing, minus the montage
        // curve (FP_Core_AnimGraph).
        let fires = clamp((0.35 - self.t_shot) / 0.2, 0.0, 1.0);
        let only = (1.0 - 0.6 * fires - self.turns_off(10)).max(0.0);
        let (w, walks, hip) = (self.weight, self.walks, 1.0 - mv);
        for (n, k) in [
            (names::BREATHE, (1.0 - w) * hip * only),
            (names::RUN, w * hip * (1.0 - walks) * only),
            (names::WALK, w * hip * walks * only),
            (names::AIM_RUNNING, w * mv * only),
        ] {
            add(m, &mut r, self.anim(n, 0), t, true, k);
        }
        if self.air > 0.0 {
            // one fades into the other: swapped at once on landing, the weapon jumped up to 9 cm in a frame
            let a = self.anim(names::JUMP, 0);
            add(m, &mut r, a, self.t_air, false, self.air * hip * only);
        }
        if let Some(a) = self.anim(names::LAND, 0)
            && !self.in_air
            && self.t_ground < a.dur
        {
            let much = clamp((a.dur - self.t_ground) / 0.15, 0.0, 1.0).min(1.0 - self.air);
            add(m, &mut r, Some(a), self.t_ground, false, much * hip * only);
        }
        add(m, &mut r, shot, tt, false, shows);
        let closes = 1.0 - self.turns_off(11);
        for (i, s) in self.springs.iter().enumerate() {
            let swap = item.num().looks[i][1].poses >= 0;
            for e in 0..4 {
                let f = if i > 0 { 1.0 - 0.8 * mv } else { 1.0 } * closes;
                let k = s.weight[0][e] * f * if swap { 1.0 - mv } else { 1.0 };
                add(m, &mut r, self.anim(LOOK[i][e], 0), 0.0, false, k);
                if swap && mv > 0.0 {
                    let k = s.weight[1][e] * f * mv;
                    add(m, &mut r, self.anim(AIM_LOOK[i][e], 0), 0.0, false, k);
                }
            }
        }
        self.carry(m, &mut r);
        // most melee weapons are held by the right hand alone and the left one follows its own animation; on hammers and staffs it also grips the
        // handle, and walking slid the handle out of it
        if !item.num().knife.exists || self.two_hands(m, item.model(1)) {
            self.hold(m, &mut r, &clean);
        }
        r
    }
}

/// The eight corners of a box.
pub(super) fn corners(s: Vec3, l: Vec3) -> impl Iterator<Item = Vec3> {
    (0..8).map(move |k| {
        vec3(
            if k & 1 != 0 { l.x } else { s.x },
            if k & 2 != 0 { l.y } else { s.y },
            if k & 4 != 0 { l.z } else { s.z },
        )
    })
}

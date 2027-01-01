//! How a bot looks at each instant: joins the third person clips of the game the way its animation program does (TP_Core_AnimGraph).
//! The legs and the chest are animated apart, shots and hits are added on top, and the aim turns the chest over the legs. All of that
//! leaves the hands a little off the weapon, more so in the body with narrower shoulders, so in the end both arms reach for it again.
use crate::math::{Vec3, cross, dot, length, remainder, vec3};
use crate::skeleton::{Bone, Matrix, Quat, quat, times};
use crate::weapons::stats::catalog;
use std::collections::BTreeMap;
use std::sync::Arc;

const PI: f32 = std::f32::consts::PI;
const WAYS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
/// The aim clips are at this angle.
const AIM_LIMIT: f32 = 89.0 * PI / 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(usize)]
pub enum Region {
    #[default]
    Body,
    Head,
    Leg,
}

/// Capsule attached to a bone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hitbox {
    pub bone: usize,
    pub region: Region,
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Additive {
    #[default]
    No,
    /// Added in model space.
    InModel,
    /// In the bone's own space.
    InBone,
}

#[derive(Clone, Debug, Default)]
pub struct BotClip {
    pub additive: Additive,
    pub dur: f32,
    /// The ones it moves.
    pub bones: Vec<u32>,
    /// Of each body.
    pub frames: [Vec<Vec<Bone>>; 2],
}

/// The two hidden bodies of the game, with the same bones: every agent moves one of them.
#[derive(Clone, Debug, Default)]
pub struct BotSkeleton {
    pub names: Vec<String>,
    /// -1: none.
    pub parents: Vec<i32>,
    pub base: [Vec<Bone>; 2],
    pub boxes: Vec<Hitbox>,
    pub clips: Vec<BotClip>,
    /// Place in `clips`: weapons share many.
    pub clip_names: BTreeMap<String, usize>,
    /// Part of the reload clip of a weapon that repeats for each bullet.
    pub reload_loops: BTreeMap<String, (f32, f32)>,
}

impl BotSkeleton {
    pub fn clip(&self, name: &str) -> Option<&BotClip> {
        self.clip_names.get(name).map(|&i| &self.clips[i])
    }

    pub fn add(&mut self, name: &str, clip: BotClip) {
        self.clip_names.insert(name.into(), self.clips.len());
        self.clips.push(clip);
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }
}

/// Held as one more weapon, after those of `catalog()`.
pub const DEFUSER: usize = 20;
/// Where the Vandal is in `catalog()`.
const VANDAL: usize = 13;

/// What the bot is doing. Angles in radians, times in seconds since it happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotMotion {
    /// Where it aims and where the legs point.
    pub look: f32,
    pub pitch: f32,
    pub feet: f32,
    /// Laps of the walking cycle, and life of the bot.
    pub stride: f32,
    pub time: f32,
    /// Steps in place to follow the look.
    pub turn: f32,
    pub turn_side: f32,
    pub air: f32,
    pub landed: f32,
    pub shot: f32,
    pub hit: f32,
    pub reload: f32,
    pub death: f32,
    /// Seconds defusing the spike, and since it let go of it.
    pub defuse: f32,
    pub lets_go: f32,
    /// The weapon in hand, by its place in `catalog()`, or `DEFUSER`.
    pub gun: usize,
    /// The weapon raised to the eye.
    pub zoom: f32,
    pub hit_clip: &'static str,
    pub death_clip: &'static str,
}

impl BotMotion {
    pub const LETS_GO: f32 = 0.2;
}

impl Default for BotMotion {
    fn default() -> Self {
        Self {
            look: 0.0,
            pitch: 0.0,
            feet: 0.0,
            stride: 0.0,
            time: 0.0,
            turn: 9.0,
            turn_side: 0.0,
            air: 0.0,
            landed: 9.0,
            shot: 9.0,
            hit: 9.0,
            reload: 9.0,
            death: 0.0,
            defuse: 0.0,
            lets_go: 0.0,
            gun: VANDAL,
            zoom: 0.0,
            hit_clip: "",
            death_clip: "",
        }
    }
}

type Pose = Vec<Bone>;
type Clip = Option<usize>;

/// How a weapon is held: what changes from one to another is only from the chest up.
#[derive(Clone, Debug, Default)]
struct Grip {
    hold: [Clip; 2],
    /// The ninth is of the middle, which few have.
    aim: [[Clip; 9]; 2],
    shot: Clip,
}

/// The legs, and what they add to the chest. The machine guns have their own; the other weapons share one.
#[derive(Clone, Debug, Default)]
struct Legs {
    steps: [[Clip; 8]; 3],
    steps_add: [[Clip; 8]; 3],
    aim: [[Clip; 8]; 2],
    idle: [Clip; 2],
    turn: [[Clip; 2]; 2],
}

#[derive(Clone, Debug, Default)]
struct Gun {
    /// From the hip and raised to the eye.
    grips: [Grip; 2],
    legs: Legs,
    reload: Clip,
}

/// An arm: where its hand has to be and the side its elbow points to are bones that follow the weapon.
#[derive(Clone, Copy, Debug)]
struct Arm {
    shoulder: usize,
    elbow: usize,
    hand: usize,
    target: usize,
    pole: usize,
}

/// Bones that help the skin of the arms and thighs: a share of the turn of another bone around its own length.
#[derive(Clone, Copy, Debug)]
struct Twist {
    bone: usize,
    of: usize,
    share: f32,
}

#[derive(Clone, Debug, Default)]
pub struct BotPose {
    s: Arc<BotSkeleton>,
    twists: Vec<Twist>,
    /// The left one first, as in the game.
    arms: Vec<Arm>,
    /// What the weapon has of the hands: kept by the steps and the breathing, and by the hits.
    grip: Vec<bool>,
    hands: Vec<bool>,
    /// By the place in `catalog()`, and the defuser.
    guns: Vec<Gun>,
    /// Bones from the chest up, and the weapon.
    upper: Vec<bool>,
    /// Legs and chest: start and what repeats.
    defusal: [[Clip; 2]; 2],
    breathe: Clip,
    jump: Clip,
    land: Clip,
}

impl BotPose {
    pub fn new(s: Arc<BotSkeleton>) -> Self {
        let clip = |name: String| s.clip_names.get(&name).copied();
        let under = |roots: &[&str]| {
            let mut r = vec![false; s.names.len()];
            for i in 0..r.len() {
                r[i] = roots.contains(&s.names[i].as_str())
                    || (s.parents[i] >= 0 && r[s.parents[i] as usize]);
            }
            r
        };
        let arm = |names: [&str; 5]| {
            let [shoulder, elbow, hand, target, pole] = names.map(|n| s.bone(n));
            Some(Arm {
                shoulder: shoulder?,
                elbow: elbow?,
                hand: hand?,
                target: target?,
                pole: pole?,
            })
        };
        let arms = [
            [
                "L_Shoulder",
                "L_Elbow",
                "L_Hand",
                "L_Weapon_HandOffset",
                "L_Hand_IKpv_IUE",
            ],
            [
                "R_Shoulder",
                "R_Elbow",
                "R_Hand",
                "R_Weapon_HandTarget",
                "R_Hand_IKpv_IUE",
            ],
        ];
        // from TP_Core_AnimGraph_post; the right forearm does take a part from the left hand there
        let helpers = [
            ("L_Elbow_Twst3", "L_Hand", 0.7),
            ("L_Elbow_Twst2", "L_Hand", 0.3),
            ("R_Elbow_Twst3", "R_Hand", 0.7),
            ("R_Elbow_Twst2", "L_Hand", 0.3),
            ("L_Shoulder_Twst3", "L_Shoulder", -0.4),
            ("L_Shoulder_Twst1", "L_Shoulder", -0.9),
            ("R_Shoulder_Twst3", "R_Shoulder", -0.4),
            ("R_Shoulder_Twst1", "R_Shoulder", -0.9),
            ("R_Hip_Twst3", "R_Hip", -0.3),
            ("R_Hip_Twst1", "R_Hip", -1.0),
            ("L_Hip_Twst3", "L_Hip", -0.3),
            ("L_Hip_Twst1", "L_Hip", -1.0),
        ];
        let held = catalog().iter().map(|w| w.name).chain(["Defuser"]);
        let guns = held
            .map(|gun| {
                // its own clip, or the one all weapons share
                let own = |name: &str| clip(format!("{gun}{name}")).or_else(|| clip(name.into()));
                let mut g = Gun::default();
                for (k, way) in WAYS.iter().enumerate() {
                    for (pace, name) in ["Walk", "Run", "CrouchWalk"].iter().enumerate() {
                        g.legs.steps[pace][k] = own(&format!("{name}{way}_LB"));
                        g.legs.steps_add[pace][k] = own(&format!("{name}Add{way}_UB"));
                    }
                    for (c, pre) in ["", "Crouch"].iter().enumerate() {
                        g.legs.aim[c][k] = own(&format!("{pre}Aim{way}_LB"));
                    }
                }
                for (c, pre) in ["", "Crouch"].iter().enumerate() {
                    g.legs.idle[c] = own(&format!("{pre}Idle_LB"));
                    g.legs.turn[c] = [
                        own(&format!("{pre}TurnE90_LB")),
                        own(&format!("{pre}TurnW90_LB")),
                    ];
                }
                for (zoom, q) in g.grips.iter_mut().enumerate() {
                    // most pistols and shotguns are not raised to the eye
                    let raised = zoom == 1 && clip(format!("{gun}ZoomedIdlePose_UB")).is_some();
                    let its = format!("{gun}{}", if raised { "Zoomed" } else { "" });
                    q.hold = [
                        clip(format!("{its}IdlePose_UB")),
                        clip(format!("{its}CrouchPose_UB")),
                    ];
                    q.shot = clip(format!("{its}FireAdd"));
                    for (c, pre) in ["", "Crouch"].iter().enumerate() {
                        for (k, way) in WAYS.iter().chain(&["C"]).enumerate() {
                            q.aim[c][k] = clip(format!("{its}{pre}Aim{way}_UB"));
                        }
                    }
                }
                g.reload = clip(format!("{gun}Reload_UB"));
                g
            })
            .collect();
        Self {
            twists: helpers
                .iter()
                .filter_map(|&(b, of, share)| {
                    Some(Twist {
                        bone: s.bone(b)?,
                        of: s.bone(of)?,
                        share,
                    })
                })
                .collect(),
            arms: arms.into_iter().filter_map(arm).collect(),
            grip: under(&[
                "R_WeaponPoint",
                "L_WeaponPoint",
                "L_Weapon_HandTarget",
                "R_Weapon_HandTarget",
            ]),
            hands: under(&[
                "L_Hand",
                "L_Weapon_HandTarget",
                "L_WeaponMaster",
                "R_Hand",
                "R_Weapon_HandTarget",
                "R_WeaponMaster",
            ]),
            guns,
            upper: under(&["Spine1", "MasterWeaponAim"]),
            defusal: ["_LB", "_UB"]
                .map(|up| ["DefusalStart", "DefusalLoop"].map(|n| clip(format!("{n}{up}")))),
            breathe: clip("Idle_UB".into()),
            jump: clip("Jump_LB".into()),
            land: clip("JumpLandAdd".into()),
            s,
        }
    }

    pub fn skeleton(&self) -> &Arc<BotSkeleton> {
        &self.s
    }

    fn clip(&self, c: Clip) -> Option<&BotClip> {
        c.map(|c| &self.s.clips[c])
    }

    /// Only the bones the clip moves.
    fn read<'a>(
        &self,
        c: &'a BotClip,
        t: f32,
        repeats: bool,
        body: usize,
    ) -> impl Iterator<Item = (usize, Bone)> + use<'a> {
        let q = &c.frames[body];
        let d = c.dur.max(1e-3);
        let mut x = if repeats { t % d } else { t.clamp(0.0, d) } / d * (q.len() - 1) as f32;
        let i = (x as usize).min(q.len() - 1);
        let f = (i + 1).min(q.len() - 1);
        x -= i as f32;
        c.bones
            .iter()
            .zip(&q[i])
            .zip(&q[f])
            .map(move |((&bone, a), b)| (bone as usize, a.mix(b, x)))
    }

    fn join(
        &self,
        r: &mut Pose,
        c: Option<&BotClip>,
        t: f32,
        repeats: bool,
        body: usize,
        weight: f32,
    ) {
        let Some(c) = c.filter(|c| c.additive == Additive::No && weight > 0.0) else {
            return;
        };
        let mut whole = self.s.base[body].clone();
        for (i, bone) in self.read(c, t, repeats, body) {
            whole[i] = bone;
        }
        if weight >= 1.0 {
            *r = whole;
            return;
        }
        for (r, w) in r.iter_mut().zip(&whole) {
            *r = r.mix(w, weight);
        }
    }

    fn add(
        &self,
        r: &mut Pose,
        c: Option<&BotClip>,
        t: f32,
        repeats: bool,
        body: usize,
        weight: f32,
        upper_only: bool,
    ) {
        let Some(c) = c.filter(|c| c.additive != Additive::No && weight > 0.0) else {
            return;
        };
        if c.additive == Additive::InBone {
            for (i, q) in self.read(c, t, repeats, body) {
                if upper_only && !self.upper[i] {
                    continue;
                }
                let b = &mut r[i];
                b.r = (Quat::default().mix(q.r, weight) * b.r).normal();
                b.t = b.t + q.t * weight;
            }
            return;
        }
        let mut before = vec![Quat::default(); r.len()];
        let mut after = before.clone();
        let mut moved = self.read(c, t, repeats, body).peekable();
        for i in 0..r.len() {
            let p = self.s.parents[i];
            before[i] = if p < 0 {
                r[i].r
            } else {
                before[p as usize] * r[i].r
            };
            after[i] = before[i];
            if let Some((_, d)) = moved.next_if(|&(bone, _)| bone == i)
                && (!upper_only || self.upper[i])
            {
                after[i] = (Quat::default().mix(d.r, weight) * before[i]).normal();
                r[i].t = r[i].t + d.t * weight;
            }
            r[i].r = if p < 0 {
                after[i]
            } else {
                (after[p as usize].inverse() * after[i]).normal()
            };
        }
    }

    /// The nine clips form a square of yaw and pitch; the one in the middle nearly always changes nothing. Their turns are blended
    /// before being added.
    fn aim(
        &self,
        r: &mut Pose,
        yaw: f32,
        pitch: f32,
        crouch: f32,
        body: usize,
        held: &[(&Grip, f32)],
        own: &Legs,
    ) {
        let x = (yaw / AIM_LIMIT).clamp(-1.0, 1.0);
        let y = (pitch / AIM_LIMIT).clamp(-1.0, 1.0);
        let (ax, ay) = (x.abs(), y.abs());
        let e = if x < 0.0 { 6 } else { 2 };
        let n = if y < 0.0 { 4 } else { 0 };
        let corner = match (y < 0.0, x < 0.0) {
            (true, true) => 5,
            (true, false) => 3,
            (false, true) => 7,
            (false, false) => 1,
        };
        let parts = [
            (e, ax * (1.0 - ay)),
            (n, ay * (1.0 - ax)),
            (corner, ax * ay),
            (8, (1.0 - ax) * (1.0 - ay)),
        ];
        let mut sum = vec![
            Bone {
                r: quat(0.0, 0.0, 0.0, 0.0),
                ..Default::default()
            };
            r.len()
        ];
        let mut used = vec![0.0f32; r.len()];
        let mut part = |a: Clip, w: f32, up: bool| {
            let Some(a) = self
                .clip(a)
                .filter(|a| a.additive == Additive::InModel && w > 0.0)
            else {
                return;
            };
            for (i, q) in self.read(a, 0.0, false, body) {
                if self.upper[i] != up {
                    continue;
                }
                let s = if q.r.w < 0.0 { -w } else { w };
                let b = &mut sum[i];
                b.r = quat(
                    b.r.x + q.r.x * s,
                    b.r.y + q.r.y * s,
                    b.r.z + q.r.z * s,
                    b.r.w + q.r.w * s,
                );
                b.t = b.t + q.t * w;
                used[i] += w;
            }
        };
        for c in 0..2 {
            for (way, share) in parts {
                let w = share * if c == 1 { crouch } else { 1.0 - crouch };
                if way < 8 {
                    part(own.aim[c][way], w, false);
                }
                for (grip, share) in held {
                    part(grip.aim[c][way], w * share, true);
                }
            }
        }
        let mut before = vec![Quat::default(); r.len()];
        let mut after = before.clone();
        for i in 0..r.len() {
            let p = self.s.parents[i];
            before[i] = if p < 0 {
                r[i].r
            } else {
                before[p as usize] * r[i].r
            };
            sum[i].r.w += 1.0 - used[i];
            after[i] = (sum[i].r.normal() * before[i]).normal();
            r[i].t = r[i].t + sum[i].t;
            r[i].r = if p < 0 {
                after[i]
            } else {
                (after[p as usize].inverse() * after[i]).normal()
            };
        }
    }

    /// TwoBoneIK of the game: the hand takes the place and the turn of its target, and the elbow bends to the side of the pole. An arm
    /// nearly straight grows up to a tenth.
    fn reach(&self, r: &mut Pose, arm: &Arm) {
        let place = |r: &Pose, i: usize| {
            let mut b = r[i];
            let mut p = self.s.parents[i];
            while p >= 0 {
                b = b.inside(&r[p as usize]);
                p = self.s.parents[p as usize];
            }
            b
        };
        let above = place(r, self.s.parents[arm.shoulder] as usize);
        let target = place(r, arm.target);
        let a = r[arm.shoulder].inside(&above);
        let b = r[arm.elbow].inside(&a);
        let c = r[arm.hand].inside(&b);
        let (mut upper, mut lower) = (length(b.t - a.t), length(c.t - b.t));
        let way = target.t - a.t;
        let far = length(way);
        if far < 0.01 || upper < 0.01 || lower < 0.01 {
            return;
        }
        const STARTS: f32 = 0.98;
        const MOST: f32 = 1.1;
        let grows = 1.0
            + (MOST - 1.0) * ((far / (upper + lower) - STARTS) / (MOST - STARTS)).clamp(0.0, 1.0);
        upper *= grows;
        lower *= grows;
        let dir = way * (1.0 / far);
        let pole = place(r, arm.pole).t - a.t;
        let bend = pole - dir * dot(pole, dir);
        let across = length(bend);
        let reached = far.min(upper + lower);
        let bend = if across > 0.01 {
            bend * (1.0 / across)
        } else {
            vec3(0.0, 0.0, -1.0)
        };
        let along = ((upper * upper + reached * reached - lower * lower) / (2.0 * reached))
            .clamp(-upper, upper);
        let out = (upper * upper - along * along).max(0.0).sqrt();
        let elbow = a.t + dir * along + bend * out;
        let hand = a.t + dir * reached;
        let a1 = (between(b.t - a.t, elbow - a.t) * a.r).normal();
        let b1 = (between(c.t - b.t, hand - elbow) * b.r).normal();
        r[arm.shoulder].r = (above.r.inverse() * a1).normal();
        r[arm.elbow].r = (a1.inverse() * b1).normal();
        r[arm.elbow].t = turned(a1.inverse(), elbow - a.t);
        r[arm.hand].r = (b1.inverse() * target.r).normal();
        r[arm.hand].t = turned(b1.inverse(), hand - elbow);
    }

    fn twist(&self, r: &mut Pose, body: usize) {
        let base = &self.s.base[body];
        for k in &self.twists {
            let d = base[k.of].r.inverse() * r[k.of].r;
            let half = remainder(2.0 * d.x.atan2(d.w), 2.0 * PI) / 2.0 * k.share;
            r[k.bone].r = (base[k.bone].r * quat(half.sin(), 0.0, 0.0, half.cos())).normal();
        }
    }

    /// Bones inside their parents, facing +X. `velocity`: of the world. `crouch`: 0 standing, 1 crouched.
    pub fn of(
        &self,
        m: &BotMotion,
        velocity: Vec3,
        crouch: f32,
        alive: bool,
        body: usize,
    ) -> Vec<Bone> {
        let (cs, sn) = (m.feet.cos(), m.feet.sin());
        let forward = velocity.x * cs + velocity.y * sn;
        let side = -velocity.x * sn + velocity.y * cs;
        let speed = (forward * forward + side * side).sqrt();
        // Speeds at which the game places each clip: walking 371, running 590.
        let moving = (speed / 200.0).min(1.0);
        let running = ((speed - 371.0) / 170.0).clamp(0.0, 1.0);
        let turn = (side.atan2(forward) / (PI / 4.0) + 8.0) % 8.0;
        let part = turn - turn.floor();
        let w0 = turn as usize % 8;
        let w1 = (w0 + 1) % 8;
        // the clips of a pace share the cycle: the same foot is on the ground at the same fraction
        let paces = |each: &mut dyn FnMut(usize, usize, f32, f32)| {
            let share = [
                (1.0 - crouch) * (1.0 - running),
                (1.0 - crouch) * running,
                crouch,
            ];
            let mut before = 0.0;
            for (k, share) in share.into_iter().enumerate() {
                for (w, f) in [(w0, 1.0 - part), (w1, part)] {
                    let s = share * f;
                    if s > 1e-3 {
                        before += s;
                        each(k, w, s, before);
                    }
                }
            }
        };
        let at = |c: Option<&BotClip>| c.map_or(0.0, |c| (m.stride - m.stride.floor()) * c.dur);

        let in_hand = self.guns.get(m.gun).unwrap_or(&self.guns[VANDAL]);
        let own = &in_hand.legs;
        let base = &self.s.base[body];
        let mut legs = base.clone();
        self.join(&mut legs, self.clip(own.idle[0]), m.time, true, body, 1.0);
        self.join(
            &mut legs,
            self.clip(own.idle[1]),
            m.time,
            true,
            body,
            crouch,
        );
        if let Some(c) = self
            .clip(own.turn[(crouch > 0.5) as usize][(m.turn_side < 0.0) as usize])
            .filter(|c| m.turn < c.dur)
        {
            let weight = 1.0f32.min(m.turn / 0.1).min((c.dur - m.turn) / 0.2);
            self.join(&mut legs, Some(c), m.turn, false, body, weight);
        }
        if moving > 0.0 {
            let mut steps = legs.clone();
            paces(&mut |k, w, s, sum| {
                let c = self.clip(own.steps[k][w]);
                self.join(&mut steps, c, at(c), true, body, s / sum);
            });
            for (l, s) in legs.iter_mut().zip(&steps) {
                *l = l.mix(s, moving);
            }
        }
        let defuse = |r: &mut Pose, up: usize| {
            let (Some(start), Some(repeat)) = (
                self.clip(self.defusal[up][0]),
                self.clip(self.defusal[up][1]),
            ) else {
                return;
            };
            if m.defuse <= 0.0 {
                return;
            }
            let first = m.defuse < start.dur;
            let (c, t) = if first {
                (start, m.defuse)
            } else {
                (repeat, m.defuse - start.dur)
            };
            let weight = (m.defuse / 0.2).min(1.0) * (1.0 - m.lets_go / BotMotion::LETS_GO);
            self.join(r, Some(c), t, !first, body, weight);
        };
        defuse(&mut legs, 0);
        if m.air > 0.1 {
            self.join(
                &mut legs,
                self.clip(self.jump),
                m.air,
                false,
                body,
                ((m.air - 0.1) / 0.15).min(1.0),
            );
        }

        let held = [
            (&in_hand.grips[0], 1.0 - m.zoom),
            (&in_hand.grips[1], m.zoom),
        ];
        let mut chest = base.clone();
        for (k, &(grip, share)) in held.iter().enumerate() {
            if share <= 0.0 {
                continue;
            }
            let mut way = base.clone();
            self.join(&mut way, self.clip(grip.hold[0]), 0.0, false, body, 1.0);
            self.join(&mut way, self.clip(grip.hold[1]), 0.0, false, body, crouch);
            if k == 0 {
                chest = way;
            } else {
                for (c, w) in chest.iter_mut().zip(&way) {
                    *c = c.mix(w, share);
                }
            }
        }
        let steady = chest.clone();
        self.add(
            &mut chest,
            self.clip(self.breathe),
            m.time,
            true,
            body,
            1.0 - moving,
            false,
        );
        if moving > 0.0 {
            paces(&mut |k, w, s, _| {
                let c = self.clip(own.steps_add[k][w]);
                self.add(&mut chest, c, at(c), true, body, s * moving, false);
            });
        }
        for (i, c) in chest.iter_mut().enumerate() {
            if self.grip[i] {
                *c = steady[i];
            }
        }
        let over = |chest: &mut Pose, c: Option<&BotClip>, t: f32| {
            if let Some(c) = c.filter(|c| t < c.dur) {
                self.join(
                    chest,
                    Some(c),
                    t,
                    false,
                    body,
                    1.0f32.min(t / 0.15).min((c.dur - t) / 0.25),
                );
            }
        };
        over(&mut chest, self.clip(in_hand.reload), m.reload);
        defuse(&mut chest, 1);
        if let Some(shot) = self.clip(held[(m.zoom > 0.5) as usize].0.shot) {
            if shot.additive == Additive::No {
                over(&mut chest, Some(shot), m.shot);
            }
            // The shot also brings the legs of the pose it was made on, half crouched: only the chest and the weapon take it.
            if m.shot < shot.dur {
                self.add(&mut chest, Some(shot), m.shot, false, body, 1.0, true);
            }
        }

        // The chest goes over the legs with the turn it has in the whole model, not over the bone below it.
        let mut below = vec![Quat::default(); legs.len()];
        let mut above = below.clone();
        for i in 0..legs.len() {
            let p = self.s.parents[i];
            below[i] = if p < 0 {
                legs[i].r
            } else {
                below[p as usize] * legs[i].r
            };
            above[i] = if p < 0 {
                chest[i].r
            } else {
                above[p as usize] * chest[i].r
            };
            if !self.upper[i] {
                continue;
            }
            legs[i] = chest[i];
            if p >= 0 && !self.upper[p as usize] {
                legs[i].r = (below[p as usize].inverse() * above[i]).normal();
            }
        }
        if let Some(c) = self.clip(self.land).filter(|c| m.landed < c.dur) {
            self.add(&mut legs, Some(c), m.landed, false, body, 1.0, false);
        }
        if let Some(c) = self.s.clip(m.hit_clip).filter(|c| m.hit < c.dur) {
            let before = legs.clone();
            self.add(&mut legs, Some(c), m.hit, false, body, 1.0, false);
            for (i, l) in legs.iter_mut().enumerate() {
                if self.hands[i] {
                    *l = before[i];
                }
            }
        }
        self.aim(
            &mut legs,
            remainder(m.look - m.feet, 2.0 * PI),
            m.pitch,
            crouch,
            body,
            &held,
            own,
        );
        for arm in &self.arms {
            self.reach(&mut legs, arm);
        }
        if !alive {
            self.join(
                &mut legs,
                self.s.clip(m.death_clip),
                m.death,
                false,
                body,
                (m.death / 0.1).min(1.0),
            );
        }
        self.twist(&mut legs, body);
        legs
    }

    pub fn place(&self, pose: &[Bone], world: &Matrix) -> Vec<Matrix> {
        let mut r: Vec<Matrix> = Vec::with_capacity(pose.len());
        for (bone, &p) in pose.iter().zip(&self.s.parents) {
            let m = times(&bone.matrix(), if p < 0 { world } else { &r[p as usize] });
            r.push(m);
        }
        r
    }
}

fn turned(q: Quat, v: Vec3) -> Vec3 {
    let u = vec3(q.x, q.y, q.z);
    let c = cross(u, v) * 2.0;
    v + c * q.w + cross(u, c)
}

fn between(a: Vec3, b: Vec3) -> Quat {
    let a = a * (1.0 / length(a).max(1e-6));
    let b = b * (1.0 / length(b).max(1e-6));
    let c = cross(a, b);
    quat(c.x, c.y, c.z, 1.0 + dot(a, b)).normal()
}

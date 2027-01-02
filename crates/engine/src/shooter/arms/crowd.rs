//! Our own bots: the crew of `foes.rs` with a skeleton that all of them share. How they walk, hold a weapon, aim and load is worked out
//! here from where hands and feet have to be, and how they fall comes from our own physics.

use super::*;
use crate::assets::Library;
use crate::rig::Rig;
use crate::scene::{Object, Scene};
use crate::world::World;
use std::rc::Rc;
use valengine::bots::pose::{Additive, BotClip, Hitbox, Region};
use valengine::make::bot::{BotFile, Held as InHands, write_agent, write_bots};

/// How many pictures a second their movements have.
const POSES: f32 = 30.0;
/// Triangles of a weapon in somebody else's hands may be off by this many metres.
const OFF: f32 = 0.0012;
const WAYS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

/// The names that the shooter asks for, and ours.
const NAMES: [(&str, &str); 23] = [
    ("Hips", "Pelvis"),
    ("Spine", "Spine1"),
    ("Chest", "Chest"),
    ("Neck", "Neck"),
    ("Head", "Head"),
    ("LeftShoulder", "L_Clavicle"),
    ("LeftUpperArm", "L_Shoulder"),
    ("LeftLowerArm", "L_Elbow"),
    ("LeftHand", "L_Hand"),
    ("LeftFingers", "L_Fingers"),
    ("LeftGrip", "L_Grip"),
    ("LeftUpperLeg", "L_Hip"),
    ("LeftLowerLeg", "L_Knee"),
    ("LeftFoot", "L_Foot"),
    ("LeftToes", "L_Toes"),
    ("RightShoulder", "R_Clavicle"),
    ("RightUpperArm", "R_Shoulder"),
    ("RightLowerArm", "R_Elbow"),
    ("RightHand", "R_Hand"),
    ("RightFingers", "R_Fingers"),
    ("RightGrip", "R_Grip"),
    ("RightUpperLeg", "R_Hip"),
    ("RightLowerLeg", "R_Knee"),
];
const FEET: [(&str, &str); 2] = [("RightFoot", "R_Foot"), ("RightToes", "R_Toes")];
/// What only the shooter needs: the weapon turns around the neck, and the hands and elbows follow it.
const MORE: [(&str, &str); 6] = [
    ("Aim", "Chest"),
    ("R_WeaponPoint", "Aim"),
    ("R_Weapon_HandTarget", "R_WeaponPoint"),
    ("L_Weapon_HandOffset", "R_WeaponPoint"),
    ("L_Hand_IKpv_IUE", "Chest"),
    ("R_Hand_IKpv_IUE", "Chest"),
];

fn theirs(name: &str) -> &str {
    NAMES
        .iter()
        .chain(&FEET)
        .find(|n| n.0 == name)
        .map_or(name, |n| n.1)
}

/// Around an axis of the shooter, in degrees: up, to the right, and over to the right side.
fn up(d: f32) -> Quat {
    Quat::from_rotation_y(-d.to_radians())
}
fn right(d: f32) -> Quat {
    Quat::from_rotation_z(d.to_radians())
}
fn over(d: f32) -> Quat {
    Quat::from_rotation_x(-d.to_radians())
}

/// Everybody is as tall as the rules of the shooter expect, which aim and look over cover by it.
fn big(m: &Model) -> f32 {
    const TALL: f32 = 178.0;
    TALL / m.size.y
}

/// Somebody at rest: every bone looks ahead.
struct Body {
    names: Vec<String>,
    parents: Vec<i32>,
    /// Where each bone is, in the shooter's measure.
    at: Vec<Vec3>,
}

/// Turns are those in the whole body, not over the bone below. Without one a bone goes along with the one below.
#[derive(Clone)]
struct Stand<'a> {
    b: &'a Body,
    turns: Vec<Option<Quat>>,
    /// From the bone below, as turned there. Most stay as they are at rest.
    places: Vec<Vec3>,
}

impl Body {
    /// `big`: how many units a metre is, see `big`.
    fn of(rig: &Rig, centre: Vec3, big: f32) -> Self {
        let rest = rig.globals(&rig.rest);
        let mut b = Self {
            names: vec!["Root".into()],
            parents: vec![-1],
            at: vec![Vec3::ZERO],
        };
        for (ours, name) in NAMES.iter().chain(&FEET) {
            let Some(k) = rig.bones.iter().position(|q| q.name == *ours) else {
                continue;
            };
            let on = rig.bones[k]
                .parent
                .map_or(0, |p| b.find(theirs(&rig.bones[p as usize].name)));
            b.names.push((*name).into());
            b.parents.push(on as i32);
            b.at.push(AXES * (rest[k].w_axis.truncate() + centre) * big);
        }
        for (name, on) in MORE {
            let on = b.find(on);
            b.names.push(name.into());
            b.parents.push(on as i32);
            b.at.push(b.at[on]);
        }
        let neck = b.at[b.find("Neck")];
        let aim = b.find("Aim");
        b.at[aim..].iter_mut().for_each(|p| *p = neck);
        b
    }
    fn find(&self, name: &str) -> usize {
        self.names.iter().position(|n| n == name).unwrap_or(0)
    }
    fn place(&self, name: &str) -> Vec3 {
        self.at[self.find(name)]
    }
    fn stand(&self) -> Stand<'_> {
        let from = |(k, p): (usize, &i32)| {
            usize::try_from(*p).map_or(Vec3::ZERO, |p| self.at[k] - self.at[p])
        };
        Stand {
            b: self,
            turns: vec![None; self.at.len()],
            places: self.parents.iter().enumerate().map(from).collect(),
        }
    }
}

impl Stand<'_> {
    fn turn(&mut self, name: &str, q: Quat) {
        self.turns[self.b.find(name)] = Some(q);
    }
    fn shift(&mut self, name: &str, by: Vec3) {
        self.places[self.b.find(name)] += by;
    }
    fn all(&self) -> Vec<At> {
        let mut all: Vec<At> = vec![];
        for (k, p) in self.b.parents.iter().enumerate() {
            let on = usize::try_from(*p).map_or(At::HERE, |p| all[p]);
            all.push(At(on.of(self.places[k]), self.turns[k].unwrap_or(on.1)));
        }
        all
    }
    fn at(&self, name: &str) -> At {
        self.all()[self.b.find(name)]
    }
    fn bones(&self) -> Vec<Bone> {
        inside(&self.all(), &self.b.parents)
    }
    /// Put a bone at a place of the body, turned like that.
    fn put(&mut self, name: &str, at: Vec3, turn: Quat) {
        let k = self.b.find(name);
        let on = self.all()[self.b.parents[k].max(0) as usize];
        self.places[k] = on.back().of(at);
        self.turns[k] = Some(turn);
    }
    /// Two bones reach for a place. `bend`: to where the joint between them points.
    fn reach(&mut self, names: [&str; 3], to: Vec3, bend: Vec3, turn: Quat) {
        let rest = names.map(|n| self.b.place(n));
        let (one, two) = (rest[0].distance(rest[1]), rest[1].distance(rest[2]));
        let from = self.at(names[0]).0;
        let way = to - from;
        let far = way
            .length()
            .clamp((one - two).abs() + 0.5, one + two - 0.05);
        let dir = way.normalize_or(Vec3::NEG_Z);
        let out = bend.reject_from_normalized(dir).normalize_or(Vec3::X);
        let along = (one * one + far * far - two * two) / (2.0 * far);
        let mid = from + dir * along + out * (one * one - along * along).max(0.0).sqrt();
        // The side that the joint bends to stays the same side of the limb.
        let frame = |along: Vec3, side: Vec3| {
            let a = along.normalize_or(Vec3::X);
            let s = side
                .reject_from_normalized(a)
                .normalize_or(a.any_orthonormal_vector());
            Mat3::from_cols(a, s, a.cross(s))
        };
        let side = if names[0].ends_with("Hip") {
            Vec3::X
        } else {
            Vec3::NEG_X
        };
        for (k, (a, b)) in [(from, mid), (mid, from + dir * far)]
            .into_iter()
            .enumerate()
        {
            let q = Quat::from_mat3(
                &(frame(b - a, if k == 0 { out } else { out + dir * 0.01 })
                    * frame(rest[k + 1] - rest[k], side).transpose()),
            );
            self.turn(names[k], q);
        }
        self.turn(names[2], turn);
    }
    fn leg(&mut self, left: bool, foot: Vec3, heel: f32, out: f32, knee: Vec3) {
        let s = if left { "L" } else { "R" };
        let names = ["Hip", "Knee", "Foot"].map(|n| format!("{s}_{n}"));
        self.reach(
            [&names[0], &names[1], &names[2]],
            foot,
            knee,
            right(out) * up(-heel),
        );
        // The toes stay flat as the heel comes up.
        self.turn(&format!("{s}_Toes"), right(out) * up(-heel * 0.35));
    }
}

fn inside(all: &[At], parents: &[i32]) -> Vec<Bone> {
    all.iter()
        .zip(parents)
        .map(|(a, p)| {
            usize::try_from(*p)
                .map_or(*a, |p| all[p].back().then(*a))
                .bone(1.0)
        })
        .collect()
}

/// All movements, with every name they are asked for.
type Clips = Vec<(Vec<String>, BotClip)>;

fn clip(
    names: Vec<String>,
    dur: f32,
    additive: Additive,
    bones: Vec<u32>,
    frames: Vec<Vec<Bone>>,
) -> (Vec<String>, BotClip) {
    (
        names,
        BotClip {
            additive,
            dur,
            bones,
            frames: [frames, vec![]],
        },
    )
}
/// Of the whole body.
fn whole(names: Vec<String>, dur: f32, frames: Vec<Vec<Bone>>) -> (Vec<String>, BotClip) {
    let n = frames[0].len() as u32;
    clip(names, dur, Additive::No, (0..n).collect(), frames)
}
fn moments(dur: f32) -> impl Iterator<Item = f32> {
    let n = (dur * POSES).round().max(1.0) as usize;
    (0..=n).map(move |k| k as f32 / n as f32)
}

/// Standing and crouched: how far the hips go down, the knees apart.
fn still(b: &Body, crouched: bool, t: f32) -> Stand<'_> {
    let mut s = b.stand();
    let breath = (t * TAU).sin() * 0.25;
    let (l, r) = (b.place("L_Foot"), b.place("R_Foot"));
    if crouched {
        s.shift("Pelvis", vec3(-5.0, 0.0, -40.0 + breath));
        s.turn("Pelvis", right(18.0) * up(-10.0));
        s.leg(
            true,
            l + vec3(17.0, -5.0, 0.0),
            0.0,
            -12.0,
            vec3(1.0, -0.35, 0.3),
        );
        s.leg(
            false,
            r + vec3(-23.0, 5.0, 9.0),
            42.0,
            22.0,
            vec3(0.8, 0.6, -0.3),
        );
    } else {
        s.shift("Pelvis", vec3(0.0, 0.0, -4.5 + breath));
        s.turn("Pelvis", right(22.0) * up(-3.0));
        s.leg(
            true,
            l + vec3(13.0, -4.0, 0.0),
            0.0,
            -6.0,
            vec3(1.0, -0.2, 0.0),
        );
        s.leg(
            false,
            r + vec3(-15.0, 5.0, 1.5),
            8.0,
            34.0,
            vec3(1.0, 0.5, 0.0),
        );
    }
    s
}

/// How somebody goes, at a part of the round of both steps.
struct Pace {
    name: &'static str,
    /// From where a foot comes down to where it leaves the ground, in cm, and the part of the round it stays there.
    long: f32,
    down: f32,
    lifts: f32,
    low: f32,
    bounce: f32,
    lean: f32,
}
const PACES: [Pace; 3] = [
    Pace {
        name: "Walk",
        long: 74.0,
        down: 0.44,
        lifts: 13.0,
        low: 6.5,
        bounce: 1.8,
        lean: 4.0,
    },
    Pace {
        name: "Run",
        long: 88.0,
        down: 0.34,
        lifts: 27.0,
        low: 8.5,
        bounce: 3.2,
        lean: 9.0,
    },
    Pace {
        name: "CrouchWalk",
        long: 60.0,
        down: 0.5,
        lifts: 10.0,
        low: 36.0,
        bounce: 1.2,
        lean: 10.0,
    },
];

fn step<'a>(b: &'a Body, p: &Pace, way: f32, t: f32) -> Stand<'a> {
    let mut s = b.stand();
    let go = right(way) * Vec3::X;
    // The hips turn to where it goes, or away from it when it goes back.
    let hips = if way.abs() > 100.0 {
        way - 180.0 * way.signum()
    } else {
        way
    } * 0.45;
    let side = (t * TAU).sin();
    s.shift(
        "Pelvis",
        vec3(
            0.0,
            side * 1.2,
            -p.low + p.bounce * (t * TAU * 2.0 + 0.6).cos(),
        ) + go * p.lean * 0.3,
    );
    s.turn(
        "Pelvis",
        right(hips + side * 5.0) * up(-p.lean * go.x.max(-0.4)) * over(go.y * p.lean * 0.5),
    );
    for (left, off) in [(true, 0.0), (false, 0.5)] {
        let u = (t + off).fract();
        let rest = b.place(if left { "L_Foot" } else { "R_Foot" });
        // Sideways one foot would go through the other, so it passes in front or behind.
        let room = vec3(if left { 7.0 } else { -7.0 } * go.y.abs(), 0.0, 0.0);
        let (at, lift, heel) = if u < p.down {
            let k = u / p.down;
            (
                0.5 - k,
                0.0,
                soft((k - 0.6) / 0.4) * 32.0 - soft(1.0 - k / 0.2) * 14.0 * go.x.max(0.0),
            )
        } else {
            let k = (u - p.down) / (1.0 - p.down);
            (
                -0.5 + soft(k) * 1.04 - 0.04 * k,
                (k * PI).sin().powf(0.8) * p.lifts * (1.0 - 0.35 * k),
                32.0 + 34.0 * (k * PI).sin() - 46.0 * soft(k),
            )
        };
        let knee = right(hips) * vec3(1.0, if left { -0.12 } else { 0.12 }, 0.0);
        s.leg(
            left,
            rest + go * at * p.long + room + Vec3::Z * (lift + heel.max(0.0) * 0.16),
            heel * if go.x < -0.3 { 0.6 } else { 1.0 },
            hips,
            knee,
        );
    }
    s
}

/// The fingers of a hand close around something.
fn close(s: &mut Stand, side: &str, hand: Quat, axis: Vec3, by: [f32; 2]) {
    let turn = |d: f32| Quat::from_axis_angle(axis, d.to_radians());
    s.turn(&format!("{side}_Fingers"), hand * turn(by[0]));
    s.turn(&format!("{side}_Grip"), hand * turn(by[0] + by[1]));
}

/// What a moment of holding a weapon differs in.
#[derive(Clone, Copy, Default)]
struct Moved {
    /// 1: looked along.
    raised: bool,
    crouched: bool,
    /// From 0 to 1 while loading.
    loads: Option<f32>,
}

/// The chest, the arms and the weapon.
fn hold<'a>(b: &'a Body, held: &Held, m: Moved) -> Stand<'a> {
    let mut s = b.stand();
    let lean = if m.crouched { 12.0 } else { 5.0 };
    s.turn("Spine1", right(16.0) * up(-lean * 0.6));
    s.turn("Chest", right(30.0) * up(-lean));
    s.turn("Neck", right(8.0) * up(-lean * 0.7));
    s.turn(
        "Head",
        right(2.0)
            * up(if m.raised { -7.0 } else { -3.0 })
            * over(if m.raised { 9.0 } else { 3.0 }),
    );
    s.turn("L_Clavicle", right(36.0) * up(-lean));
    let point = |n: &str| AXES * held.point(n).unwrap_or_default() * UNITS;
    let (long, grip, sight) = (held.long() > 0.35, point("grip"), point("sight"));
    let support = if held.point("support").is_some() {
        point("support")
    } else {
        grip
    };
    let d = m
        .loads
        .map_or(0.0, |t| soft(t / 0.14) * (1.0 - soft((t - 0.86) / 0.14)));
    let eye = s.at("Head").0 + vec3(0.0, 0.0, 9.0);
    // The sight lies below the eye, and the grip as far ahead as both arms allow.
    let ahead = if long { 25.0 } else { 37.0 };
    let low = match (m.raised, long) {
        (true, _) => 1.0,
        (_, true) => 9.0,
        _ => 6.0,
    };
    let aside = if m.raised {
        1.5
    } else if long {
        8.0
    } else {
        3.0
    };
    let weapon = vec3(eye.x + ahead - grip.x, eye.y + aside, eye.z - low - sight.z)
        + vec3(-3.0, 0.0, -6.0) * d;
    let turn = right(-14.0 * d) * up(16.0 * d) * over(-18.0 * d);
    let aim = s.at("Aim").0;
    s.put("Aim", aim, Quat::IDENTITY);
    s.put("R_WeaponPoint", weapon, turn);
    let gun = At(weapon, turn);
    // How a hand lies: its fingers along `a`, its palm to `n`. At rest they hang along the arm with the palm to the body.
    let hand = |side: &str, a: Vec3, n: Vec3| {
        let f = (b.place(&format!("{side}_Fingers")) - b.place(&format!("{side}_Hand")))
            .normalize_or(Vec3::NEG_Z);
        let inner = if side == "L" { Vec3::Y } else { Vec3::NEG_Y };
        let frame = |a: Vec3, n: Vec3| {
            let (a, n) = (
                a.normalize(),
                n.reject_from_normalized(a.normalize()).normalize(),
            );
            Mat3::from_cols(a, n, a.cross(n))
        };
        (
            Quat::from_mat3(&(frame(a, n) * frame(f, inner).transpose())),
            f.cross(inner.reject_from_normalized(f)).normalize(),
        )
    };
    // The right one around the grip.
    let (ra, rn) = (vec3(0.93, -0.16, -0.34), vec3(0.0, -1.0, 0.0));
    let (rq, raxis) = hand("R", ra, rn);
    s.put(
        "R_Weapon_HandTarget",
        gun.of(grip + vec3(0.0, 0.0, 0.5) - ra.normalize() * 7.4 - rn * 2.6),
        gun.1 * rq,
    );
    // The left one under the fore-end, or around the other hand. While loading it fetches the magazine.
    let (la, ln) = if long {
        (vec3(0.62, 0.66, 0.1), vec3(0.0, 0.1, 1.0))
    } else {
        (vec3(0.9, 0.32, -0.2), vec3(0.0, 1.0, 0.15))
    };
    let (lq, laxis) = hand("L", la, ln);
    let wrist = |p: Vec3| p - la.normalize() * 7.0 - ln * 3.0;
    let shoulder = s.at("L_Shoulder").0;
    let arm = b.place("L_Shoulder").distance(b.place("L_Elbow"))
        + b.place("L_Elbow").distance(b.place("L_Hand"));
    let mut spot = support;
    if long {
        // Short arms hold it nearer to the middle.
        for _ in 0..40 {
            if gun.of(wrist(spot)).distance(shoulder) < arm * 0.97 || spot.x < grip.x + 8.0 {
                break;
            }
            spot.x -= 1.0;
        }
    } else {
        spot = grip + vec3(1.0, -2.0, -1.5);
    }
    if let Some(t) = m.loads {
        let magazine = if held.point("magazine").is_some() {
            point("magazine")
        } else {
            spot
        };
        let gone = soft(t / 0.14) * (1.0 - soft((t - 0.66) / 0.12));
        let out = soft((t - 0.18) / 0.16) * (1.0 - soft((t - 0.44) / 0.18));
        // Down to the belt for another one.
        spot = spot.lerp(magazine + vec3(0.0, -1.0, -7.0), gone) + vec3(-14.0, -8.0, -24.0) * out;
    }
    s.put("L_Weapon_HandOffset", gun.of(wrist(spot)), gun.1 * lq);
    let (l, r) = (s.at("L_Shoulder").0, s.at("R_Shoulder").0);
    s.put(
        "L_Hand_IKpv_IUE",
        l + vec3(-4.0, -22.0, -60.0),
        Quat::IDENTITY,
    );
    s.put(
        "R_Hand_IKpv_IUE",
        r + vec3(-20.0, 34.0, -50.0),
        Quat::IDENTITY,
    );
    for (side, target) in [("L", "L_Weapon_HandOffset"), ("R", "R_Weapon_HandTarget")] {
        let (to, pole) = (s.at(target), s.at(&format!("{side}_Hand_IKpv_IUE")).0);
        let names = ["Shoulder", "Elbow", "Hand"].map(|n| format!("{side}_{n}"));
        let from = s.at(&names[0]).0;
        s.reach([&names[0], &names[1], &names[2]], to.0, pole - from, to.1);
    }
    let (lh, rh) = (s.at("L_Hand").1, s.at("R_Hand").1);
    close(
        &mut s,
        "L",
        lh,
        laxis,
        if long { [38.0, 52.0] } else { [55.0, 50.0] },
    );
    close(&mut s, "R", rh, raxis, [58.0, 62.0]);
    s
}

/// The legs while a weapon is aimed and somebody goes, turns, jumps or gets hit.
fn legs(b: &Body) -> Clips {
    let mut all: Clips = vec![];
    for (pre, crouched) in [("", false), ("Crouch", true)] {
        all.push(whole(
            vec![format!("{pre}Idle_LB")],
            3.2,
            moments(3.2)
                .map(|t| still(b, crouched, t).bones())
                .collect(),
        ));
        for (side, name) in [(1.0, "TurnE90_LB"), (-1.0, "TurnW90_LB")] {
            // Two small steps in place.
            let frames = moments(0.5).map(|t| {
                let mut s = still(b, crouched, 0.0);
                for (left, when) in [(side < 0.0, 0.0), (side > 0.0, 0.45)] {
                    let k = ((t - when) / 0.5).clamp(0.0, 1.0);
                    let at = s.at(if left { "L_Foot" } else { "R_Foot" }).0;
                    s.leg(
                        left,
                        at + Vec3::Z * 7.0 * (k * PI).sin(),
                        12.0 * (k * PI).sin(),
                        side * 10.0 * (k * PI).sin(),
                        vec3(1.0, if left { -0.3 } else { 0.3 }, 0.0),
                    );
                }
                s.bones()
            });
            all.push(whole(vec![format!("{pre}{name}")], 0.5, frames.collect()));
        }
    }
    for p in &PACES {
        for (k, way) in WAYS.iter().enumerate() {
            let turn = if k > 4 {
                k as f32 * 45.0 - 360.0
            } else {
                k as f32 * 45.0
            };
            all.push(whole(
                vec![format!("{}{way}_LB", p.name)],
                1.0,
                moments(1.0).map(|t| step(b, p, turn, t).bones()).collect(),
            ));
        }
    }
    // The feet come up below it.
    let jump = moments(0.5).map(|t| {
        let mut s = b.stand();
        let k = soft(t);
        s.turn("Pelvis", right(14.0) * up(-6.0 * k));
        s.leg(
            true,
            b.place("L_Foot") + vec3(10.0, -3.0, 24.0 * k),
            22.0 * k,
            0.0,
            Vec3::X,
        );
        s.leg(
            false,
            b.place("R_Foot") + vec3(-16.0, 3.0, 17.0 * k),
            38.0 * k,
            12.0,
            Vec3::X,
        );
        s.bones()
    });
    all.push(whole(vec!["Jump_LB".into()], 0.5, jump.collect()));
    all
}

/// Turned on top of everything else, each bone in its own space.
fn added(
    b: &Body,
    names: Vec<String>,
    dur: f32,
    of: &[&str],
    way: impl Fn(f32, usize) -> (Vec3, Quat),
) -> (Vec<String>, BotClip) {
    let mut bones: Vec<(usize, usize)> =
        of.iter().enumerate().map(|(k, n)| (b.find(n), k)).collect();
    bones.sort_unstable();
    let frames = moments(dur)
        .map(|t| {
            bones
                .iter()
                .map(|(_, k)| {
                    let (p, r) = way(t, *k);
                    At(p, r).bone(1.0)
                })
                .collect()
        })
        .collect();
    clip(
        names,
        dur,
        Additive::InBone,
        bones.iter().map(|b| b.0 as u32).collect(),
        frames,
    )
}

/// What lies over the chest: breathing, steps, hits and the aim.
fn extras(b: &Body) -> Clips {
    let mut all: Clips = vec![];
    let wave = |t: f32| (t * TAU).sin();
    all.push(added(
        b,
        vec!["Idle_UB".into()],
        3.2,
        &["Spine1", "Chest"],
        move |t, k| (Vec3::ZERO, up(if k == 0 { 0.7 } else { -0.9 } * wave(t))),
    ));
    for (p, much) in PACES.iter().zip([0.8, 1.5, 0.7]) {
        let names = WAYS
            .iter()
            .map(|w| format!("{}Add{w}_UB", p.name))
            .collect();
        all.push(added(b, names, 1.0, &["Spine1", "Chest"], move |t, k| {
            (
                Vec3::ZERO,
                if k == 0 {
                    right(2.2 * much * wave(t)) * over(1.2 * much * wave(t))
                } else {
                    right(-2.6 * much * wave(t)) * up(0.8 * much * wave(t * 2.0))
                },
            )
        }));
    }
    all.push(added(
        b,
        vec!["JumpLandAdd".into()],
        0.35,
        &["Pelvis", "Spine1", "Chest"],
        |t, k| {
            let d = (t * PI).sin() * (1.0 - t * 0.4);
            if k == 0 {
                (Vec3::Z * -5.0 * d, Quat::IDENTITY)
            } else {
                (Vec3::ZERO, up(-5.0 * d))
            }
        },
    ));
    for (part, much) in [("Body", 1.0), ("Head", 1.5), ("Leg", 0.8)] {
        for (side, turn) in [
            ("Front", up(1.0)),
            ("Right", over(-1.0)),
            ("Back", up(-1.0)),
            ("Left", over(1.0)),
        ] {
            let (axis, one) = turn.to_axis_angle();
            all.push(added(
                b,
                vec![format!("HitReact_{part}_{side}")],
                0.32,
                &["Spine1", "Chest", "Head"],
                move |t, k| {
                    let d = (-t * 5.0).exp()
                        * soft(t / 0.12)
                        * much
                        * if k == 2 {
                            if part == "Head" { 14.0 } else { 5.0 }
                        } else {
                            6.0
                        };
                    (Vec3::ZERO, Quat::from_axis_angle(axis, one * d))
                },
            ));
        }
    }
    all
}

/// The chest and the head follow the aim a part of the way, and the weapon all of it. Of the whole body, so every bone that goes along is named.
fn aims(b: &Body) -> Clips {
    const PARTS: [(&str, f32); 20] = [
        ("Spine1", 0.4),
        ("Chest", 0.75),
        ("Neck", 0.88),
        ("Head", 1.0),
        ("L_Clavicle", 0.75),
        ("L_Shoulder", 1.0),
        ("L_Elbow", 1.0),
        ("L_Hand", 1.0),
        ("L_Fingers", 1.0),
        ("L_Grip", 1.0),
        ("R_Clavicle", 0.75),
        ("R_Shoulder", 1.0),
        ("R_Elbow", 1.0),
        ("R_Hand", 1.0),
        ("R_Fingers", 1.0),
        ("R_Grip", 1.0),
        ("Aim", 1.0),
        ("R_WeaponPoint", 1.0),
        ("R_Weapon_HandTarget", 1.0),
        ("L_Weapon_HandOffset", 1.0),
    ];
    const MOST: f32 = 89.0;
    let mut parts: Vec<(u32, f32)> = PARTS.iter().map(|(n, k)| (b.find(n) as u32, *k)).collect();
    parts.extend(["L_Hand_IKpv_IUE", "R_Hand_IKpv_IUE"].map(|n| (b.find(n) as u32, 0.75)));
    parts.sort_by_key(|p| p.0);
    let one = |(k, way): (usize, &&str)| {
        let (s, c) = (k as f32 * PI / 4.0).sin_cos();
        let sign = |v: f32| {
            if v.abs() < 0.1 {
                0.0
            } else {
                v.signum() * MOST
            }
        };
        let (yaw, pitch) = (sign(s), sign(c));
        let pose = parts
            .iter()
            .map(|(_, k)| At(Vec3::ZERO, right(yaw * k) * up(pitch * k)).bone(1.0))
            .collect();
        clip(
            vec![(*way).into()],
            1.0 / POSES,
            Additive::InModel,
            parts.iter().map(|p| p.0).collect(),
            vec![pose],
        )
    };
    WAYS.iter().enumerate().map(one).collect()
}

/// Everything of one weapon.
fn of_gun(b: &Body, g: &Gun) -> Clips {
    let held = Held {
        at: points(g.arm),
        blade: false,
    };
    let mut all: Clips = vec![];
    let long = held.long() > 0.35;
    for raised in [false, true] {
        if raised && !long {
            continue;
        }
        let its = format!("{}{}", g.name, if raised { "Zoomed" } else { "" });
        for (name, crouched) in [("IdlePose_UB", false), ("CrouchPose_UB", true)] {
            all.push(whole(
                vec![format!("{its}{name}")],
                1.0 / POSES,
                vec![
                    hold(
                        b,
                        &held,
                        Moved {
                            raised,
                            crouched,
                            loads: None,
                        },
                    )
                    .bones(),
                ],
            ));
        }
        let kick = g.kick.min(3.0);
        all.push(added(
            b,
            vec![format!("{its}FireAdd")],
            0.2,
            &["Spine1", "Chest", "R_WeaponPoint"],
            move |t, k| {
                let d = (-t * 6.0).exp() * soft(t / 0.08);
                if k == 2 {
                    (vec3(-2.0 - kick, 0.0, 0.3) * d, up((0.8 + kick * 0.8) * d))
                } else {
                    (Vec3::ZERO, up(0.8 * kick * d))
                }
            },
        ));
    }
    let frames = moments(g.reload).map(|t| {
        hold(
            b,
            &held,
            Moved {
                loads: Some(t),
                ..Default::default()
            },
        )
        .bones()
    });
    all.push(whole(
        vec![format!("{}Reload_UB", g.name)],
        g.reload,
        frames.collect(),
    ));
    all
}

/// People fall by our physics, once for every side they can be hit from.
fn falls(b: &Body, someone: &Model) -> Result<Clips, String> {
    const LASTS: f32 = 2.6;
    const SIDES: [(&str, Vec3); 4] = [
        ("Front", Vec3::NEG_Z),
        ("Right", Vec3::X),
        ("Back", Vec3::Z),
        ("Left", Vec3::NEG_X),
    ];
    let (size, big) = (someone.size, big(someone));
    let mut library = Library::default();
    library.models.push(("someone".into(), someone.clone()));
    let floor = Object {
        id: 100,
        position: [0.0, -0.5, 0.0],
        size: [90.0, 1.0, 30.0],
        ..Default::default()
    };
    let who = |k: u32| Object {
        id: k + 1,
        shape: crate::scene::Shape::Model,
        model: Some("someone".into()),
        position: [k as f32 * 4.0 - 24.0, size.y * 0.5, 0.0],
        size: size.to_array(),
        ..Default::default()
    };
    let mut w = World::new(
        &Scene {
            objects: (0..12).map(who).chain([floor]).collect(),
            ..Default::default()
        },
        Rc::new(library),
    );
    let step = |w: &mut World| {
        w.begin_step();
        w.physics_step();
        w.animate(
            (Vec3::ZERO, true),
            (Vec3::Y * 1000.0, Quat::IDENTITY),
            Vec3::ZERO,
        );
    };
    (0..5).for_each(|_| step(&mut w));
    for k in 0..12u32 {
        // A hit of the head throws the top of the body, one of the legs takes them away.
        let much = [2.4, 3.6, 1.3][k as usize / 4];
        w.fall(k + 1, SIDES[k as usize % 4].1 * much + Vec3::Y * 0.3)?;
    }
    let mut frames = vec![vec![]; 12];
    let steps = (LASTS * 120.0) as usize;
    let hand = b.place("R_Fingers") - b.place("R_Hand");
    for n in 0..=steps {
        if n % 4 == 0 {
            for (k, frames) in frames.iter_mut().enumerate() {
                let t = &w.things[w.at(k as u32 + 1).ok_or("nobody is there")?];
                let m = t.mover.as_ref().ok_or("nobody moves")?;
                let pose = m.motion.standing(&m.rig, 1.0);
                let start = Vec3::from(who(k as u32).position) - Vec3::Y * size.y * 0.5;
                let mut all = vec![At::HERE; b.at.len()];
                for (i, bone) in m.rig.bones.iter().enumerate() {
                    let at = b.find(theirs(&bone.name));
                    if at > 0 {
                        let (_, r, p) = m.rig.at(&pose, i).to_scale_rotation_translation();
                        all[at] = At((t.new.0 + t.new.1 * p - start) * big / UNITS, t.new.1 * r)
                            .on_weapon();
                    }
                }
                // The weapon stays in the hand that held it, and everything else of it where it was.
                let (neck, right) = (all[b.find("Neck")], all[b.find("R_Hand")]);
                for (name, _) in MORE {
                    all[b.find(name)] = neck;
                }
                all[b.find("R_WeaponPoint")] = At(
                    right.of(hand * 0.9),
                    right.1 * Quat::from_rotation_arc(Vec3::X, hand.normalize_or(Vec3::NEG_Z)),
                );
                frames.push(inside(&all, &b.parents));
            }
        }
        step(&mut w);
    }
    Ok(frames
        .into_iter()
        .enumerate()
        .map(|(k, f)| {
            let name = format!(
                "Death_{}_{}",
                ["Body", "Head", "Leg"][k / 4],
                SIDES[k % 4].0
            );
            whole(vec![format!("{name}_Small"), name], LASTS, f)
        })
        .collect())
}

fn boxes(b: &Body) -> Vec<Hitbox> {
    let between = |bone: &str, to: &str, region, radius: f32| Hitbox {
        bone: b.find(bone),
        region,
        a: v(Vec3::ZERO),
        b: v(b.place(to) - b.place(bone)),
        radius,
    };
    let mut all = vec![
        Hitbox {
            bone: b.find("Pelvis"),
            region: Region::Body,
            a: v(vec3(0.0, -6.0, 2.0)),
            b: v(vec3(0.0, 6.0, 2.0)),
            radius: 13.0,
        },
        between("Spine1", "Chest", Region::Body, 13.0),
        Hitbox {
            bone: b.find("Chest"),
            region: Region::Body,
            a: v(vec3(0.0, -6.0, 9.0)),
            b: v(vec3(0.0, 6.0, 9.0)),
            radius: 13.5,
        },
        between("Neck", "Head", Region::Body, 6.0),
    ];
    for s in ["L", "R"] {
        let n = |k: &str| format!("{s}_{k}");
        all.push(between(&n("Shoulder"), &n("Elbow"), Region::Body, 5.5));
        all.push(between(&n("Elbow"), &n("Hand"), Region::Body, 5.0));
        all.push(between(&n("Hip"), &n("Knee"), Region::Leg, 8.5));
        all.push(between(&n("Knee"), &n("Foot"), Region::Leg, 6.5));
        all.push(between(&n("Foot"), &n("Toes"), Region::Leg, 5.0));
    }
    all.push(Hitbox {
        bone: b.find("Head"),
        region: Region::Head,
        a: v(vec3(0.5, 0.0, 8.0)),
        b: v(vec3(0.5, 0.0, 12.0)),
        radius: 10.5,
    });
    all
}

/// The paints and the shape of one of the crew.
fn look(m: &Model) -> Result<(Vec<val::Texture>, Vec<val::Material>, Shape), String> {
    const WIDEST: u32 = 1024;
    let (rig, big) = (m.rig.as_deref().ok_or("somebody without bones")?, big(m));
    let (mut textures, mut materials) = (vec![], vec![]);
    for s in &m.surfaces {
        let mut a = val::Material {
            name: s.info.about.clone(),
            mode: if s.info.cutout { 2 } else { 1 },
            color: -1,
            normal: -1,
            mra: -1,
            tint: [1.0; 3],
            color2: -1,
            normal2: -1,
            mra2: -1,
            options: 0,
            tint2: [1.0; 3],
            ao: [0.0; 3],
            power: 1.0,
            glow: 0.0,
            x: val::USUAL_X,
        };
        match &s.color {
            Some(p) => {
                // Of several faces in one picture the one that looks ready for a fight.
                let faces = s.info.toon.as_ref().map_or(&[][..], |t| &t.faces[..]);
                let one;
                let p: &image::RgbaImage = if faces.len() > 1 {
                    let side = ((faces.len() as f32).sqrt().ceil() as u32).max(2);
                    let k = faces.iter().position(|f| f == "angry").unwrap_or(0) as u32;
                    let (w, h) = (p.width() / side, p.height() / side);
                    one = image::imageops::crop_imm(&**p, k % side * w, k / side * h, w, h)
                        .to_image();
                    &one
                } else {
                    p
                };
                let (w, h) = p.dimensions();
                let most = w.max(h);
                let p = if most > WIDEST {
                    &image::imageops::resize(
                        p,
                        w * WIDEST / most,
                        h * WIDEST / most,
                        image::imageops::FilterType::Triangle,
                    )
                } else {
                    p
                };
                textures.push(packed(picture(p.width(), p.height(), true, p)));
                a.color = textures.len() as i32 - 1;
            }
            None => a.tint = s.info.color,
        }
        materials.push(a);
    }
    let mut sorted = Sorted::default();
    for (range, k) in &m.mesh.groups {
        let all = sorted.0.entry(*k as i32).or_default();
        let faces = m
            .surfaces
            .get(*k as usize)
            .is_some_and(|s| s.info.toon.as_ref().is_some_and(|t| t.faces.len() > 1));
        for i in &m.mesh.indices[range.start as usize..range.end as usize] {
            let (c, share) = (&m.mesh.vertices[*i as usize], &rig.shares[*i as usize]);
            let n = (Vec3::from(c.normal) / m.size).normalize_or(Vec3::Y);
            let sum = share
                .parts
                .iter()
                .map(|p| f32::from(*p))
                .sum::<f32>()
                .max(1.0);
            all.push(Corner {
                p: v(AXES * (Vec3::from(c.pos) * m.size + m.centre) * big),
                n: v(AXES * n),
                uv: if faces {
                    c.uv.map(|x| x.clamp(0.002, 0.998))
                } else {
                    c.uv
                },
                bones: share.joints.map(|j| j as u8),
                parts: share.parts.map(|p| f32::from(p) / sum),
            });
        }
    }
    // Their own bones, as they are at rest.
    let rest: Vec<At> = rig
        .globals(&rig.rest)
        .iter()
        .map(|g| {
            At(
                AXES * (g.w_axis.truncate() + m.centre) * big,
                Quat::IDENTITY,
            )
        })
        .collect();
    let parents: Vec<i32> = rig
        .bones
        .iter()
        .map(|b| b.parent.map_or(-1, i32::from))
        .collect();
    let names: Vec<(&str, i32)> = rig
        .bones
        .iter()
        .zip(&parents)
        .map(|(b, p)| (theirs(&b.name), *p))
        .collect();
    let shape = sorted.shape(&names, inside(&rest, &parents));
    Ok((textures, materials, shape))
}

/// A weapon as others see it: fewer triangles and plain paint.
fn plain(coat: &mut Coat, g: &Gun) -> (Shape, BotClip) {
    let held = Held {
        at: points(g.arm),
        blade: false,
    };
    let mut to = Sorted::default();
    for (k, p) in ["body", "magazine", "action"].into_iter().enumerate() {
        let Ok(m) = crate::arms::make(&format!("arms/{}-{p}/1", g.arm), std::path::Path::new(""))
        else {
            continue;
        };
        let faces: Vec<_> = m
            .mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let t = t.map(|i| &m.mesh.vertices[i as usize]);
                (
                    t.map(|c| Vec3::from(c.pos) * m.size + m.centre),
                    t.map(|c| {
                        (Vec3::from(c.normal) / m.size.max(Vec3::splat(1e-4))).normalize_or(Vec3::Y)
                    }),
                    t[0].part,
                )
            })
            .collect();
        for (p, n, code) in crate::levels::thin(&faces, OFF) {
            let paint = coat.flat(
                material_of(code),
                [(code >> 16) as u8, (code >> 8) as u8, code as u8],
            );
            let all = to.0.entry(paint).or_default();
            all.extend(p.iter().zip(&n).map(|(p, n)| Corner {
                p: v(AXES * *p * UNITS),
                n: v(AXES * *n),
                uv: [0.0; 2],
                bones: [k as u8 + 1, 0, 0, 0],
                parts: WHOLE,
            }));
        }
    }
    let shape = to.shape(&ON_WEAPON, weapon_of(&held.pose(&Now::default()), &held));
    // The magazine goes out and in, and the action moves.
    let frames = moments(g.reload)
        .map(|t| {
            weapon_of(
                &held.pose(&Now {
                    loads: Some(t),
                    ..Default::default()
                }),
                &held,
            )[2..4]
                .to_vec()
        })
        .collect();
    (
        shape,
        BotClip {
            additive: Additive::No,
            dur: g.reload,
            bones: vec![2, 3],
            frames: [frames, vec![]],
        },
    )
}

impl Coat<'_> {
    /// Only a colour, for what is seen from far away.
    fn flat(&mut self, material: Material, color: [u8; 3]) -> i32 {
        let k = self.paint(Material::Plain, color);
        if material != Material::Glowing {
            return k;
        }
        self.paint(material, color)
    }
}

/// The names of everybody, with the file of each.
pub const CREW: [(&str, &str); 5] = [
    ("Trooper", "trooper"),
    ("Breacher", "breacher"),
    ("Recon", "recon"),
    ("Medic", "medic"),
    ("Engineer", "engineer"),
];

fn someone(name: &str) -> Result<Model, String> {
    let look = crate::foes::look(&format!("{}crew-{name}", crate::character::PREFIX))
        .ok_or("there is nobody of that name")?;
    serde_json::from_str::<crate::character::Character>(look)
        .map_err(|e| e.to_string())?
        .make()
}

/// One of the crew, as a body for bots.
pub fn agent(file: &str) -> Result<Vec<u8>, String> {
    let (textures, materials, body) = look(&someone(file)?)?;
    Ok(write_agent(&textures, &materials, &body))
}

/// Everything that all bots share.
pub fn bots(painter: Painter, heard: Listener) -> Result<Vec<u8>, String> {
    let first = someone(CREW[0].1)?;
    let rig = first.rig.clone().ok_or("somebody without bones")?;
    let b = Body::of(&rig, first.centre, big(&first));
    let (textures, materials, body) = look(&first)?;
    let mut coat = Coat {
        painter,
        file: WeaponFile {
            textures,
            materials,
            ..Default::default()
        },
        known: HashMap::new(),
        pictures: HashMap::new(),
    };
    let (mut guns, mut clips) = (vec![], [legs(&b), extras(&b), falls(&b, &first)?].concat());
    let aims = aims(&b);
    for g in &GUNS {
        let (shape, reload) = plain(&mut coat, g);
        // Loud nearby, and still to be heard far away.
        let far = std::array::from_fn(|k| (-(k as f32) * 0.11).exp());
        let sound = valengine::make::weapon::Heard {
            name: g.sound.into(),
            gain: 0.8,
            versions: heard(g.sound, 3)?,
        };
        guns.push(InHands {
            name: g.name.into(),
            shape,
            reload: Some(reload),
            shot: None,
            sound,
            far,
        });
        clips.extend(of_gun(&b, g));
    }
    // All weapons are aimed alike.
    for (mut names, clip) in aims {
        let way = names.remove(0);
        for g in &GUNS {
            for zoomed in ["", "Zoomed"] {
                names.extend(["", "Crouch"].map(|c| format!("{}{zoomed}{c}Aim{way}_UB", g.name)));
            }
        }
        clips.push((names, clip));
    }
    // One name has to be there in every file.
    if let Some(c) = clips.iter_mut().find(|c| c.0[0] == "RifleIdlePose_UB") {
        c.0.push("VandalIdlePose_UB".into());
    }
    let sounds = [("hit-mark", 0.5), ("head-hit", 0.6), ("knock-out", 0.6)].map(
        |(n, gain)| -> Result<_, String> {
            Ok(valengine::make::weapon::Heard {
                name: n.into(),
                gain,
                versions: heard(n, 1)?,
            })
        },
    );
    let sounds = sounds.into_iter().collect::<Result<_, _>>()?;
    let base = b.stand().bones();
    let bones = b
        .names
        .iter()
        .zip(&b.parents)
        .zip(base)
        .map(|((n, p), q)| (n.clone(), *p, q))
        .collect();
    let f = BotFile {
        textures: coat.file.textures,
        materials: coat.file.materials,
        body,
        guns,
        bones,
        boxes: boxes(&b),
        clips,
        sounds,
    };
    Ok(write_bots(&f))
}

//! Our own weapons for the tactical shooter: their shapes from `arms`, and every movement that `ready/gun.luau` gives them, worked out
//! once and written down as poses. So they look and move the same in both kinds of game.

pub mod crowd;
pub mod hits;

use super::own::{Painter, material_of, painted};
use crate::arms::skin::{Key, Moment};
use crate::assets::Model;
use crate::mesh::tangent_for;
use crate::render::MATERIALS;
use crate::scene::{Material, Rgb};
use glam::{EulerRot, Mat3, Quat, Vec3, vec3};
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use valengine::assets::materials as val;
use valengine::assets::names;
use valengine::make::map::picture;
use valengine::make::pack::packed;
use valengine::make::weapon::{Clip, Corner, STILL, Shape, Sight, WHOLE, WeaponFile, write_weapon};
use valengine::maps::file::Section;
use valengine::math::Vec3 as V;
use valengine::skeleton::{Bone, Quat as Q, quat};

/// Its units in one of our metres.
const UNITS: f32 = 100.0;
/// Where the eye is in the space of the arms.
const EYE: f32 = 167.35;
/// Poses a second.
const RATE: f32 = 60.0;
/// The view of the hands is narrower there, so everything is held a little further away.
const AWAY: Vec3 = vec3(0.0, -0.02, 0.12);
pub const PICTURE: u32 = 256;
/// Materials with a picture of their own. The others are only a colour.
pub fn is_painted(m: Material) -> bool {
    m != Material::Glowing && MATERIALS[m as usize][3] > 0.0
}

/// A weapon of ours and its name in the shooter, with how it fires.
pub struct Gun {
    pub name: &'static str,
    pub arm: &'static str,
    pub damage: f32,
    /// What hits of the head and the legs count.
    pub parts: [f32; 2],
    /// From how many metres on it does less, and how much less.
    pub fades: [f32; 2],
    pub rate: f32,
    pub auto: bool,
    pub rounds: u16,
    pub reload: f32,
    /// How far a stream climbs in the end, and how far it goes to the sides, in degrees.
    pub climbs: f32,
    pub wanders: f32,
    /// Of the first bullet and at the end of a stream, in degrees.
    pub spread: [f32; 2],
    pub pellets: u16,
    pub draw: f32,
    /// Of the speed with a knife.
    pub speed: f32,
    /// How much closer the sight shows things. More than one for scopes with steps.
    pub zoom: &'static [f32],
    pub scope: bool,
    /// The bolt or the fore-end is worked by hand after every shot.
    pub pump: bool,
    /// How hard one shot shakes it.
    pub kick: f32,
    pub sound: &'static str,
}

const USUAL: Gun = Gun {
    name: "",
    arm: "",
    damage: 30.0,
    parts: [3.5, 0.8],
    fades: [25.0, 0.85],
    rate: 9.0,
    auto: true,
    rounds: 30,
    reload: 2.3,
    climbs: 6.0,
    wanders: 1.4,
    spread: [0.25, 1.1],
    pellets: 1,
    draw: 0.9,
    speed: 0.82,
    zoom: &[1.25],
    scope: false,
    pump: false,
    kick: 0.85,
    sound: "shot-rifle",
};

#[rustfmt::skip]
pub const GUNS: [Gun; 10] = [
    Gun { name: "Pistol", arm: "pistol", damage: 24.0, fades: [20.0, 0.8], rate: 7.0, auto: false, rounds: 14, reload: 1.5, climbs: 3.0, wanders: 0.6, spread: [0.4, 1.6], draw: 0.6, speed: 0.9, zoom: &[1.15], kick: 0.9, sound: "shot-pistol", ..USUAL },
    Gun { name: "Autopistol", arm: "machine-pistol", damage: 20.0, fades: [15.0, 0.75], rate: 14.0, rounds: 24, reload: 1.6, climbs: 7.0, wanders: 2.0, spread: [0.6, 2.2], draw: 0.6, speed: 0.9, zoom: &[1.15], kick: 0.7, sound: "shot-smg", ..USUAL },
    Gun { name: "Revolver", arm: "heavy-pistol", damage: 58.0, parts: [2.8, 0.8], fades: [30.0, 0.85], rate: 2.8, auto: false, rounds: 6, reload: 2.2, climbs: 5.0, wanders: 0.5, spread: [0.25, 2.2], draw: 0.8, speed: 0.87, zoom: &[1.25], kick: 2.6, sound: "shot-heavy", ..USUAL },
    Gun { name: "SMG", arm: "smg", damage: 24.0, parts: [3.0, 0.8], fades: [18.0, 0.78], rate: 12.5, rounds: 32, reload: 1.9, climbs: 5.5, wanders: 1.8, spread: [0.45, 1.6], draw: 0.7, speed: 0.88, zoom: &[1.2], kick: 0.55, sound: "shot-smg", ..USUAL },
    Gun { name: "Shotgun", arm: "shotgun", damage: 14.0, parts: [1.8, 0.8], fades: [9.0, 0.55], rate: 1.25, auto: false, rounds: 7, reload: 2.8, climbs: 4.5, wanders: 0.0, spread: [2.7, 2.7], pellets: 12, draw: 0.9, speed: 0.84, zoom: &[1.1], pump: true, kick: 3.6, sound: "shot-shotgun", ..USUAL },
    Gun { name: "Carbine", arm: "carbine", damage: 29.0, rate: 10.5, rounds: 28, reload: 2.0, climbs: 5.0, wanders: 1.2, draw: 0.8, speed: 0.85, kick: 0.65, ..USUAL },
    Gun { name: "Rifle", arm: "rifle", damage: 36.0, parts: [4.0, 0.8], fades: [60.0, 1.0], kick: 0.85, ..USUAL },
    Gun { name: "Marksman", arm: "marksman-rifle", damage: 68.0, parts: [2.4, 0.85], fades: [60.0, 1.0], rate: 3.6, auto: false, rounds: 12, reload: 2.5, climbs: 5.0, wanders: 0.8, spread: [0.12, 2.5], draw: 1.1, speed: 0.78, zoom: &[3.0], scope: true, kick: 1.9, sound: "shot-marksman", ..USUAL },
    Gun { name: "Sniper", arm: "sniper-rifle", damage: 140.0, parts: [2.0, 0.85], fades: [90.0, 1.0], rate: 0.75, auto: false, rounds: 5, reload: 3.2, climbs: 2.0, wanders: 0.0, spread: [0.0, 0.0], draw: 1.3, speed: 0.74, zoom: &[2.5, 5.0], scope: true, pump: true, kick: 4.2, sound: "shot-sniper", ..USUAL },
    Gun { name: "Machinegun", arm: "machine-gun", damage: 32.0, parts: [3.0, 0.85], fades: [40.0, 0.9], rate: 11.0, rounds: 90, reload: 4.2, climbs: 6.5, wanders: 2.0, spread: [0.7, 1.3], draw: 1.2, speed: 0.74, zoom: &[1.2], kick: 0.8, sound: "shot-machine", ..USUAL },
];
/// What is in the hand when there is no gun.
pub const KNIFE: &str = "Knife";

// What everybody can do with every weapon, as in `gun.luau`.
const LOOK: &str = r#"{"seconds": 3.4, "weapon": [{"at": 0}, {"at": 0.55, "move": [-5, 5, 1], "turn": [14, 52, 22]}, {"at": 1.35, "move": [-5, 6, 1], "turn": [9, 58, 30]},
    {"at": 1.95, "move": [-7, 5, 2], "turn": [18, 20, -14]}, {"at": 2.75, "move": [-7, 5, 2], "turn": [24, 14, -22]}, {"at": 3.4}]}"#;
const BLADE_LOOK: &str = r#"{"seconds": 2.6, "around": "ring", "weapon": [{"at": 0}, {"at": 0.4, "move": [-9, 9, -8], "turn": [20, 40, 12]}, {"at": 2.1, "move": [-9, 9, -8], "turn": [16, 46, 16]}, {"at": 2.6}],
    "body": [{"at": 0.5}, {"at": 0.95, "turn": [360, 0, 0]}, {"at": 1.3, "turn": [360, 0, 0]}, {"at": 1.9, "turn": [1080, 0, 0]}]}"#;

/// Ours has X to the left, Y up and Z ahead. Theirs has X ahead, Y to the right and Z up.
const AXES: Mat3 = Mat3::from_cols(
    vec3(0.0, -1.0, 0.0),
    vec3(0.0, 0.0, 1.0),
    vec3(1.0, 0.0, 0.0),
);
/// The same from the view: X to the right, Y up, and Z behind.
const VIEW: Mat3 = Mat3::from_cols(
    vec3(0.0, 1.0, 0.0),
    vec3(0.0, 0.0, 1.0),
    vec3(-1.0, 0.0, 0.0),
);

fn v(p: Vec3) -> V {
    V {
        x: p.x,
        y: p.y,
        z: p.z,
    }
}
fn q(r: Quat) -> Q {
    let r = r.normalize();
    quat(r.x, r.y, r.z, r.w)
}
/// Turned by pitch, yaw and roll in degrees.
fn turned(t: Vec3) -> Quat {
    let t = t * (PI / 180.0);
    Quat::from_euler(EulerRot::YXZ, t.y, t.x, t.z)
}
fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A place and how something is turned there: first turned, then moved.
#[derive(Clone, Copy)]
struct At(Vec3, Quat);

impl At {
    const HERE: Self = Self(Vec3::ZERO, Quat::IDENTITY);
    fn of(self, p: Vec3) -> Vec3 {
        self.0 + self.1 * p
    }
    /// `next` is measured from here.
    fn then(self, next: At) -> At {
        At(self.of(next.0), self.1 * next.1)
    }
    fn back(self) -> At {
        let r = self.1.inverse();
        At(r * -self.0, r)
    }
    /// Turning around a point that moves along.
    fn around(point: Vec3, by: Vec3, turn: Quat) -> At {
        At(point + by - turn * point, turn)
    }
    fn bone(self, size: f32) -> Bone {
        Bone {
            r: q(self.1),
            t: v(self.0),
            s: V {
                x: size,
                y: size,
                z: size,
            },
        }
    }
    /// Of the weapon's measure, in that of the shooter.
    fn on_weapon(self) -> At {
        At(
            AXES * self.0 * UNITS,
            Quat::from_mat3(&(AXES * Mat3::from_quat(self.1) * AXES.transpose())),
        )
    }
    /// Of the view, as the arms see it.
    fn in_arms(self) -> At {
        At(
            VIEW * self.0 * UNITS + Vec3::Z * EYE,
            Quat::from_mat3(&(VIEW * Mat3::from_quat(self.1) * AXES.transpose())),
        )
    }
}

/// Where a list of keys is at a time: moved by, turned by, and how large. The same curve as in `gun.luau`.
fn sample(keys: &[Key], t: f32) -> (Vec3, Vec3, f32) {
    let Some(first) = keys.first() else {
        return (Vec3::ZERO, Vec3::ZERO, 1.0);
    };
    let i = keys.iter().rposition(|k| k.at <= t).unwrap_or(0);
    let (a, b) = (
        keys.get(i).unwrap_or(first),
        &keys[(i + 1).min(keys.len() - 1)],
    );
    let span = b.at - a.at;
    let u = if span > 0.0 {
        ((t - a.at) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let lean = |from: Vec3, mid: Vec3, to: Vec3, long: f32| {
        Vec3::from_array([0, 1, 2].map(|k| {
            if (mid[k] - from[k]) * (to[k] - mid[k]) <= 0.0 {
                0.0
            } else {
                (to[k] - from[k]) / long * span
            }
        }))
    };
    let one = |get: fn(&Key) -> Vec3| {
        let (p, n) = (get(a), get(b));
        if u <= 0.0 || p == n {
            return p;
        }
        let m0 = i
            .checked_sub(1)
            .map_or(Vec3::ZERO, |k| lean(get(&keys[k]), p, n, b.at - keys[k].at));
        let m1 = keys
            .get(i + 2)
            .map_or(Vec3::ZERO, |k| lean(p, n, get(k), k.at - a.at));
        let (u2, u3) = (u * u, u * u * u);
        p * (2.0 * u3 - 3.0 * u2 + 1.0)
            + m0 * (u3 - 2.0 * u2 + u)
            + n * (3.0 * u2 - 2.0 * u3)
            + m1 * (u3 - u2)
    };
    let (from, to) = (a.size.unwrap_or(1.0), b.size.unwrap_or(1.0));
    (
        one(|k| k.shift.into()),
        one(|k| k.turn.into()),
        from + (to - from) * soft(u),
    )
}

/// Where everything of a weapon is, in metres and our axes.
struct Pose {
    /// The weapon with the hands, in the view.
    whole: At,
    /// On the weapon: its body, its magazine and its action.
    body: At,
    magazine: (At, f32),
    action: At,
    /// Of the left hand, as it holds the weapon.
    left: At,
}

/// One moment of what somebody does with it.
#[derive(Clone, Default)]
struct Now<'a> {
    /// 0 at the hip, 1 at the eye.
    aim: f32,
    kick: f32,
    /// How far the action is drawn back by the shot or by hand.
    back: f32,
    /// From 0 to 1 while loading, and while coming up.
    loads: Option<f32>,
    comes: Option<f32>,
    /// A swing of a blade, from 0 to 1, and to which side.
    swing: Option<(f32, f32)>,
    plays: Option<(&'a Moment, f32)>,
}

/// A weapon with the points on it.
struct Held<'a> {
    at: &'a Value,
    blade: bool,
}

impl Held<'_> {
    fn point(&self, name: &str) -> Option<Vec3> {
        let p = self.at[name].as_array()?;
        Some(Vec3::from_array([0, 1, 2].map(|k| {
            p.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32
        })))
    }
    fn long(&self) -> f32 {
        self.point("muzzle").map_or(0.2, |m| m.z)
    }
    /// From the eye to what is looked along. Short weapons are held further out.
    fn eye(&self) -> Vec3 {
        self.point("eye").unwrap_or(vec3(0.0, 0.1, -0.2))
    }

    /// `pose` in `gun.luau`, for somebody who stands still.
    fn pose(&self, n: &Now) -> Pose {
        let hip = match (self.blade, self.long() > 0.35) {
            (true, _) => vec3(0.145, -0.155, 0.37),
            (_, true) => vec3(0.13, -0.205, 0.33),
            _ => vec3(0.11, -0.16, 0.42),
        } + AWAY;
        let a = soft(n.aim);
        let free = 1.0 - n.aim * 0.9;
        let mut place = hip + (-self.eye() + Vec3::Z * 0.06 - hip) * a;
        place += vec3(
            0.0,
            0.004 * n.kick * free,
            -0.028 * n.kick * (1.0 - 0.45 * a),
        );
        let mut tilt = vec3(1.7 * n.kick * (1.0 - 0.75 * a), 2.2 * (1.0 - a), 0.0);
        let (mut by, mut spin, mut around) = ([Vec3::ZERO; 4], [Vec3::ZERO; 4], Vec3::ZERO);
        let mut size = 1.0;
        const BODY: usize = 0;
        const MAGAZINE: usize = 1;
        const ACTION: usize = 2;
        const LEFT: usize = 3;
        if let Some(t) = n.comes {
            let d = 1.0 - soft(t);
            place += vec3(0.02, -0.22, -0.05) * d;
            tilt += vec3(-38.0, 14.0, -12.0) * d;
        }
        let (mut out, mut back) = (0.0, n.back);
        if let Some(t) = n.loads {
            let d = soft(t / 0.14) * (1.0 - soft((t - 0.86) / 0.14));
            let own = n.plays.map(|p| p.0);
            if own.is_none_or(|m| m.weapon.is_empty()) {
                place += vec3(-0.05, 0.06, 0.0) * d;
                tilt += vec3(17.0, 26.0, -24.0) * d;
            }
            if own.is_none_or(|m| m.magazine.is_empty()) {
                out = soft((t - 0.16) / 0.16) * (1.0 - soft((t - 0.44) / 0.18));
            }
            if let (Some(support), Some(magazine)) = (self.point("support"), self.point("magazine"))
                && own.is_none_or(|m| m.left.is_empty() && m.magazine.is_empty())
            {
                let gone = soft(t / 0.14) * (1.0 - soft((t - 0.64) / 0.14));
                let to = magazine + vec3(0.0, -0.075, 0.01) - support
                    + self.point("magazine_way").unwrap_or_default() * out;
                by[LEFT] += vec3(-to.x, to.y, to.z) * 100.0 * gone
                    + vec3(-3.0, -1.0, 0.0) * (4.0 * gone * (1.0 - gone));
                spin[LEFT] += vec3(-16.0, -8.0, 0.0) * gone;
            }
            back = f32::max(
                back,
                soft((t - 0.72) / 0.06) * (1.0 - soft((t - 0.82) / 0.05)),
            );
        }
        if let Some((t, side)) = n.swing {
            let d = (t.clamp(0.0, 1.0) * PI).sin();
            place += vec3(-0.16 * side * d - 0.05 * d, 0.05 * d, 0.13 * d);
            tilt += vec3(-10.0, 42.0 * side, 35.0 * side) * d;
        }
        if let Some((m, t)) = n.plays {
            let calm = 1.0 - a * 0.85;
            let (b, r, _) = sample(&m.weapon, t);
            place += b * 0.01 * calm;
            tilt += r * calm;
            for (k, keys) in [
                (BODY, &m.body),
                (MAGAZINE, &m.magazine),
                (ACTION, &m.action),
                (LEFT, &m.left),
            ] {
                let (b, r, s) = sample(keys, t);
                by[k] += b;
                spin[k] += r;
                if k == MAGAZINE {
                    size *= s;
                }
            }
            if !m.body.is_empty() {
                around = self
                    .point(if m.around.is_empty() {
                        "grip"
                    } else {
                        &m.around
                    })
                    .unwrap_or_default();
            }
        }
        // Keys count to the right, and our weapons have that on their other side.
        let moved = |k: usize| vec3(-by[k].x, by[k].y, by[k].z) * 0.01;
        let part = |k: usize, centre: Vec3| At::around(centre, moved(k), turned(spin[k]));
        let out = At(
            self.point("magazine_way").unwrap_or_default() * out,
            Quat::IDENTITY,
        );
        let drawn = At(
            self.point("action_way").unwrap_or_default() * back,
            Quat::IDENTITY,
        );
        let mut magazine = out.then(part(MAGAZINE, self.point("magazine").unwrap_or_default()));
        // Smaller towards its own middle.
        magazine.0 += magazine.1 * self.point("magazine").unwrap_or_default() * (1.0 - size);
        Pose {
            // The view looks along -Z, and our models along +Z.
            whole: At(
                vec3(place.x, place.y, -place.z),
                turned(tilt) * Quat::from_rotation_y(PI),
            ),
            body: part(BODY, around),
            magazine: (magazine, size.max(0.01)),
            action: drawn.then(part(
                ACTION,
                self.point("hinge")
                    .or(self.point("eject"))
                    .unwrap_or_default(),
            )),
            left: part(LEFT, self.point("support").unwrap_or_default()),
        }
    }
}

// The bones, in the order of their lists.
const ARMS: [(&str, i32); 13] = [
    ("Root", -1),
    ("Camera", 0),
    ("Spine", 0),
    ("L_Shoulder", 2),
    ("L_Elbow", 3),
    ("L_Hand", 4),
    ("R_Shoulder", 2),
    ("R_Elbow", 6),
    ("R_Hand", 7),
    ("R_WeaponPoint", 8),
    ("R_Weapon_HandTarget", 8),
    ("WeaponGameOverride", 2),
    ("R_WeaponMaster", 11),
];
const SPINE: usize = 2;
const L_HAND: u8 = 5;
const R_HAND: u8 = 8;
const ON_WEAPON: [(&str, i32); 7] = [
    ("Root", -1),
    ("Body", 0),
    ("Magazine", 1),
    ("Action", 1),
    ("Muzzle", 1),
    ("Eject", 1),
    ("Sight", 1),
];

/// A point to bend at on the way to a hand.
fn elbow(shoulder: Vec3, hand: Vec3, side: f32) -> Vec3 {
    const LONG: f32 = 46.0;
    let d = hand - shoulder;
    let half = (d.length() / 2.0).min(LONG * 0.99);
    let out = (vec3(-0.2, side * 0.6, -0.8))
        .reject_from_normalized(d.normalize_or(Vec3::X))
        .normalize_or(Vec3::NEG_Z);
    shoulder + d * 0.5 + out * (LONG * LONG - half * half).sqrt()
}

fn arms_of(p: &Pose, held: &Held) -> Vec<Bone> {
    let whole = p.whole.in_arms();
    let left = whole.then(p.left.on_weapon());
    // The hand turns around the place where it holds the weapon, and its own corners are measured from there.
    let palm = AXES * held.point("support").unwrap_or_default() * UNITS;
    let left = At(left.of(palm), left.1);
    let spine = At(Vec3::Z * EYE, Quat::IDENTITY);
    let limb = |hand: At, side: f32| {
        let from = vec3(-6.0, side * 17.0, EYE - 24.0);
        let mid = elbow(from, hand.0, side);
        // Each bone looks at the next one, so that the wrist never turns alone.
        let look =
            |a: Vec3, b: Vec3| Quat::from_rotation_arc(Vec3::X, (b - a).normalize_or(Vec3::X));
        [At(from, look(from, mid)), At(mid, look(mid, hand.0)), hand]
    };
    let [ls, le, lh] = limb(left, -1.0);
    let [rs, re, rh] = limb(whole, 1.0);
    // How the socket of a hand is turned for every weapon there.
    let socket = At(
        whole.0,
        whole.1 * Quat::from_xyzw(0.5, -0.5, 0.5, 0.5).inverse(),
    );
    let all = [
        At::HERE,
        spine,
        spine,
        ls,
        le,
        lh,
        rs,
        re,
        rh,
        socket,
        rh,
        whole,
        socket,
    ];
    ARMS.iter()
        .zip(&all)
        .map(|((_, parent), at)| {
            usize::try_from(*parent)
                .map_or(*at, |k| all[k].back().then(*at))
                .bone(1.0)
        })
        .collect()
}

fn weapon_of(p: &Pose, held: &Held) -> Vec<Bone> {
    let point = |n: &str| {
        At(
            AXES * held.point(n).unwrap_or_default() * UNITS,
            Quat::IDENTITY,
        )
        .bone(1.0)
    };
    let muzzle = if held.blade { "tip" } else { "muzzle" };
    vec![
        STILL,
        p.body.on_weapon().bone(1.0),
        p.magazine.0.on_weapon().bone(p.magazine.1),
        p.action.on_weapon().bone(1.0),
        point(muzzle),
        point("eject"),
        point("sight"),
    ]
}

/// The paints of one file.
struct Coat<'a> {
    painter: Painter<'a>,
    file: WeaponFile,
    known: HashMap<(Material, [u8; 3]), i32>,
    /// Colour, bumps, and how rough and metallic.
    pictures: HashMap<Material, [i32; 3]>,
}

impl Coat<'_> {
    fn add(&mut self, p: &image::RgbaImage, color: bool) -> i32 {
        self.file
            .textures
            .push(packed(picture(p.width(), p.height(), color, p)));
        self.file.textures.len() as i32 - 1
    }
    fn paint(&mut self, material: Material, color: [u8; 3]) -> i32 {
        if let Some(k) = self.known.get(&(material, color)) {
            return *k;
        }
        let tint = Rgb(color).linear();
        let mut m = val::Material {
            name: format!("{material:?}"),
            mode: 1,
            color: -1,
            normal: -1,
            mra: -1,
            tint: tint.to_array(),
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
        if material == Material::Glowing {
            // Its tint shines.
            (m.options, m.tint) = (64, (tint * 1.6).to_array());
        } else if is_painted(material) {
            let [c, n, mra] = match self.pictures.get(&material) {
                Some(p) => *p,
                None => {
                    let [color, fine] = (self.painter)(material, PICTURE);
                    let mut mra = fine.clone();
                    for p in mra.pixels_mut() {
                        // Nothing on a weapon is as smooth as a mirror.
                        let rough = f32::from(p[2]) / 255.0;
                        p.0 = [
                            (MATERIALS[material as usize][1] * 217.0) as u8,
                            (rough.clamp(0.28, 0.9) * 255.0) as u8,
                            128,
                            255,
                        ];
                    }
                    let made = [
                        self.add(&painted(material, &color), true),
                        self.add(&fine, false),
                        self.add(&mra, false),
                    ];
                    self.pictures.insert(material, made);
                    made
                }
            };
            (m.color, m.normal, m.mra) = (c, n, mra);
            m.tint = (tint * super::own::PEAK).to_array();
        }
        self.file.materials.push(m);
        let k = self.file.materials.len() as i32 - 1;
        self.known.insert((material, color), k);
        k
    }

    /// One part of a weapon goes into a shape, on one of its bones. `from`: where that bone stands on the weapon.
    fn part(&mut self, to: &mut Sorted, m: &Model, bone: u8, rest: At, from: Vec3) {
        for t in m.mesh.indices.as_chunks::<3>().0 {
            let code = m.mesh.vertices[t[0] as usize].part;
            let material = material_of(code);
            let paint = self.paint(
                material,
                [(code >> 16) as u8, (code >> 8) as u8, code as u8],
            );
            let all = to.0.entry(paint).or_default();
            for i in t {
                let c = &m.mesh.vertices[*i as usize];
                let n = Vec3::from(c.normal);
                let t = if c.tangent == [0.0; 3] {
                    tangent_for(n)
                } else {
                    c.tangent.into()
                };
                let tile = MATERIALS[material as usize][0];
                let p = Vec3::from(c.pos) * m.size + m.centre - from;
                let at = rest.of(AXES * p * UNITS);
                let n = rest.1 * (AXES * (n / m.size.max(Vec3::splat(1e-4))).normalize_or(Vec3::Y));
                all.push(Corner {
                    p: v(at),
                    n: v(n),
                    uv: [
                        c.uv[0] * (t * m.size).length() / tile,
                        -c.uv[1] * (Vec3::from(c.normal).cross(t) * m.size).length() / tile,
                    ],
                    bones: [bone, 0, 0, 0],
                    parts: WHOLE,
                });
            }
        }
    }
}

/// Corners by the paint they have.
#[derive(Default)]
struct Sorted(std::collections::BTreeMap<i32, Vec<Corner>>);

impl Sorted {
    fn shape(self, bones: &[(&str, i32)], rest: Vec<Bone>) -> Shape {
        let mut s = Shape {
            bones: bones
                .iter()
                .zip(rest)
                .map(|((n, p), b)| ((*n).into(), *p, b))
                .collect(),
            ..Default::default()
        };
        let mut known: HashMap<[u32; 16], u32> = HashMap::new();
        for (material, all) in self.0 {
            s.sections.push(Section {
                material,
                start: s.indices.len() as i32,
                total: all.len() as i32,
            });
            for c in all {
                let key = [
                    c.p.x,
                    c.p.y,
                    c.p.z,
                    c.n.x,
                    c.n.y,
                    c.n.z,
                    c.uv[0],
                    c.uv[1],
                    f32::from(c.bones[0]),
                    f32::from(c.bones[1]),
                    f32::from(c.bones[2]),
                    f32::from(c.bones[3]),
                    c.parts[0],
                    c.parts[1],
                    c.parts[2],
                    c.parts[3],
                ]
                .map(f32::to_bits);
                let at = *known.entry(key).or_insert_with(|| {
                    s.corners.push(c);
                    s.corners.len() as u32 - 1
                });
                s.indices.push(at);
            }
        }
        s
    }
}

/// Makes the clips of one weapon.
struct Player<'a> {
    held: Held<'a>,
    clips: Vec<Clip>,
}

impl Player<'_> {
    /// An action for the arms and for the weapon.
    fn act<'m>(
        &mut self,
        name: &str,
        seconds: f32,
        blend: [f32; 2],
        sounds: &[(f32, usize)],
        now: impl Fn(f32) -> Now<'m>,
    ) {
        let steps = (seconds * RATE).round().max(1.0);
        let seconds = steps / RATE;
        let all: Vec<Pose> = (0..=steps as usize)
            .map(|k| self.held.pose(&now(k as f32 / RATE)))
            .collect();
        for of in 0..2 {
            let frames = all
                .iter()
                .map(|p| {
                    if of == 0 {
                        arms_of(p, &self.held)
                    } else {
                        weapon_of(p, &self.held)
                    }
                })
                .collect();
            let sounds = if of == 0 { sounds.to_vec() } else { vec![] };
            self.clips.push(Clip {
                name: name.into(),
                of,
                enters: blend[0],
                exits: blend[1],
                sounds,
                casings: vec![],
                added: false,
                seconds,
                frames,
            });
        }
    }
    /// Everything moves a little around the eye, on top of the rest: `way` gives centimetres ahead, to the right and up, and degrees.
    fn sway(&mut self, name: &str, seconds: f32, frames: usize, way: impl Fn(f32) -> (Vec3, Vec3)) {
        let one = |k: usize| {
            let (by, turn) = way(k as f32 / (frames - 1).max(1) as f32);
            let turn = turn * (PI / 180.0);
            let mut all = vec![STILL; ARMS.len()];
            all[SPINE] = At(by, Quat::from_euler(EulerRot::ZYX, turn.z, turn.y, turn.x)).bone(1.0);
            all
        };
        self.clips.push(Clip {
            name: name.into(),
            of: 0,
            enters: 0.0,
            exits: 0.0,
            sounds: vec![],
            casings: vec![],
            added: true,
            seconds,
            frames: (0..frames).map(one).collect(),
        });
    }

    fn sways(&mut self, heavy: f32) {
        let wave = |t: f32| (t * TAU).sin();
        self.sway(names::BREATHE, 3.6, 25, |t| {
            (
                vec3(0.0, 0.0, 0.22 * wave(t)),
                vec3(0.0, 0.12 * wave(t + 0.2), 0.0),
            )
        });
        // Two steps in one round.
        let step = move |t: f32, much: f32| {
            (
                vec3(
                    -0.25 * wave(t * 2.0),
                    0.9 * wave(t),
                    -0.7 * wave(t).abs() + 0.35,
                ) * much,
                vec3(0.5 * wave(t), 0.25 * wave(t * 2.0), 0.4 * wave(t)) * much,
            )
        };
        self.sway(names::WALK, 0.9, 37, |t| step(t, 0.45));
        self.sway(names::RUN, 0.68, 33, |t| step(t, 0.8));
        self.sway(names::AIM_RUNNING, 0.68, 33, |t| step(t, 0.12));
        self.sway(names::JUMP, 0.35, 15, |t| {
            (
                vec3(0.0, 0.0, -1.6 * soft(t)),
                vec3(0.0, 1.6 * soft(t), 0.0),
            )
        });
        self.sway(names::LAND, 0.4, 21, |t| {
            (
                vec3(0.0, 0.0, -2.2 * (t * PI).sin() * (1.0 - t * 0.5)),
                vec3(0.0, -1.2 * (t * PI).sin(), 0.0),
            )
        });
        // Behind the view when it turns: east, west, up and down.
        let sides = [
            (names::LOOK1_E, [1.0, 0.0]),
            (names::LOOK1_W, [-1.0, 0.0]),
            (names::LOOK1_N, [0.0, 1.0]),
            (names::LOOK1_S, [0.0, -1.0]),
        ];
        for (name, [x, y]) in sides {
            self.sway(name, 0.1, 1, |_| {
                (
                    vec3(0.0, -2.2 * x, -1.6 * y) * heavy,
                    vec3(3.0 * x, 1.8 * y, -2.0 * x) * heavy,
                )
            });
        }
    }
}

fn curve(points: &[[f32; 2]]) -> Vec<f32> {
    // From one to the next in a straight line.
    points
        .iter()
        .flat_map(|[t, v]| [0.0, *t, *v, 0.0, 0.0])
        .collect()
}
/// Each value until the next one.
fn stairs(points: &[[f32; 2]]) -> Vec<f32> {
    points
        .iter()
        .flat_map(|[t, v]| [1.0, *t, *v, 0.0, 0.0])
        .collect()
}

/// The numbers of a gun, as the shooter wants them. Only what is meant to differ from its usual ones is there.
pub fn numbers(g: &Gun) -> Vec<(String, Vec<f32>)> {
    let mut all: Vec<(String, Vec<f32>)> = vec![];
    let mut put = |name: &str, v: Vec<f32>| all.push((name.into(), v));
    let long = f32::from(g.rounds);
    put(names::STAT_FIRE_RATE, vec![g.rate]);
    put(names::STAT_PELLETS, vec![f32::from(g.pellets)]);
    put(names::STAT_AMMO_PER_SHOT, vec![1.0]);
    put(names::STAT_RANGE, vec![100_000.0]);
    let less = (g.damage * g.fades[1]).round();
    put(
        names::STAT_DAMAGE,
        if g.fades[1] < 1.0 {
            stairs(&[[0.0, g.damage], [g.fades[0] * UNITS, less]])
        } else {
            stairs(&[[0.0, g.damage]])
        },
    );
    put(names::STAT_REGIONS, vec![1.0, g.parts[0], g.parts[1]]);
    put(names::STAT_AUTOMATIC, vec![f32::from(u8::from(g.auto))]);
    put(names::STAT_MAGAZINE, vec![long]);
    put(names::STAT_RESERVE, vec![long * 3.0]);
    // When the magazine is in, it may fire again.
    put(
        names::STAT_RELOAD,
        vec![g.reload, g.reload * 0.86, 0.0, 0.0],
    );
    put(names::EQUIP, vec![g.draw]);
    put(names::STAT_INSTANT_EQUIP, vec![0.2]);
    put(names::STAT_QUICK_EQUIP, vec![g.draw * 0.6, 1.5]);
    put(names::STAT_SPEED, vec![g.speed]);
    put(names::STAT_SPRING1, vec![420.0, 0.72]);
    put(names::STAT_SPRING2, vec![650.0, 0.55]);
    put(names::LOOK1, vec![4.0, 60.0, 1.0]);
    // The first shots climb quickly, then the stream stays at its height and wanders to the sides.
    let top = (long * 0.3).clamp(3.0, 9.0);
    let climb = curve(&[
        [0.0, 0.0],
        [1.0, g.climbs * 0.08],
        [top * 0.5, g.climbs * 0.5],
        [top, g.climbs],
        [long.max(top + 1.0), g.climbs * 1.06],
    ]);
    let sides = curve(&[
        [0.0, 0.0],
        [top * 0.5, 0.0],
        [top, g.wanders * 0.5],
        [top + 5.0, g.wanders],
        [top + 10.0, g.wanders * 0.35],
        [top + 16.0, g.wanders],
    ]);
    for aims in [false, true] {
        let n = |name: &str| format!("{}{name}", if aims { names::STAT_AIM_PREFIX } else { "" });
        let mut put = |name: &str, v: Vec<f32>| put(&n(name), v);
        let [first, last] = g.spread.map(|s| match (aims, g.scope) {
            (true, true) => s * 0.1,
            (true, false) => s * 0.8,
            // Scopes are there to be looked through.
            (false, true) => s.max(2.0) + 2.0,
            _ => s,
        });
        put(
            names::STAT_ERROR,
            curve(&[[0.0, first], [2.0, first], [7.0, last]]),
        );
        put("vertical", climb.clone());
        put("lateral", sides.clone());
        put(names::STAT_RETURN, curve(&[[0.0, 0.1], [top, 0.38]]));
        put(names::STAT_FIXED_RETURN, vec![0.38]);
        put(names::STAT_TAP, vec![5.0]);
        put(names::STAT_POWER, vec![0.6, 0.55, 0.55, 0.7]);
        put(
            &format!("{}{}", names::STAT_ERROR, names::STAT_STATE_SUFFIX),
            vec![1.0, 1.0, 1.0, 0.8],
        );
        for axis in ["vertical", "lateral"] {
            put(
                &format!("{axis}{}", names::STAT_STATE_SUFFIX),
                vec![1.0, 1.5, 1.5, 0.85],
            );
            put(&format!("{axis}{}", names::STAT_AIM_SUFFIX), vec![0.8; 4]);
        }
        put(names::STAT_SWITCH_CHANCE, vec![0.12]);
        put(names::STAT_SWITCH_BULLETS, vec![top]);
        put(names::STAT_SWITCH_TIME, vec![0.5]);
        // What moving costs, by the part of the full speed: nothing while slowing down, then a lot.
        let moves =
            if g.scope { 8.0 } else { 3.6 } * (1.0 - 0.4 * f32::from(u8::from(g.rate > 11.0)));
        put(
            &format!("{}0", names::STAT_MOVEMENT),
            stairs(&[[0.0, 0.0], [0.28, moves * 0.5], [0.62, moves]]),
        );
        put(
            &format!("{}1", names::STAT_MOVEMENT),
            stairs(&[[0.62, moves * 1.2]]),
        );
        put(
            &format!("{}2", names::STAT_MOVEMENT),
            stairs(&[[0.0, moves * 2.2]]),
        );
        put(
            &format!("{}3", names::STAT_MOVEMENT),
            stairs(&[[0.0, 0.0], [0.25, moves * 0.25]]),
        );
        put(
            names::STAT_MOVEMENT_DESCENT,
            stairs(&[[0.0, 40.0], [2.0, 4.0]]),
        );
        put(names::STAT_MOVEMENT_DESCENT_SUM, vec![4.0]);
        put(names::STAT_FALLOFF, curve(&[[0.0, 0.7], [0.22, 0.0]]));
    }
    let soon = curve(&[[0.0, 0.0], [0.08, 0.16], [1.0, 0.0]]);
    put(names::STAT_KICK_VERTICAL, soon.clone());
    put(names::STAT_KICK_LATERAL, soon);
    put(
        names::STAT_KICK,
        vec![1.5 + g.kick * 2.0, 2.5 + g.kick * 3.0, 0.0, 1.5, 0.8, 0.8],
    );
    put(names::STAT_FOLLOW, vec![0.5, 0.5]);
    put(names::STAT_SIGHT_KICK, vec![-1.0 - g.kick.min(3.0)]);
    put(
        names::STAT_SIGHT_KICK_CURVE,
        curve(&[[0.0, 0.0], [0.12, 1.0], [1.0, 0.0]]),
    );
    put(names::STAT_OPACITY, curve(&[[0.0, 1.0], [6.0, 0.15]]));
    put(
        "zoom",
        g.zoom
            .iter()
            .flat_map(|z| [*z, if g.scope { 50.0 } else { 58.0 }])
            .collect(),
    );
    let takes = if g.scope { 0.26 } else { 0.17 };
    put(names::STAT_ZOOM_TIME, vec![takes, takes * 0.8]);
    for (name, takes) in [
        (names::STAT_ZOOM_IN_CURVE, takes),
        (names::STAT_ZOOM_OUT_CURVE, takes * 0.8),
    ] {
        put(
            name,
            vec![2.0, 0.0, 0.0, 0.0, 0.0, 2.0, takes, 1.0, 0.0, 0.0],
        );
    }
    put(
        names::STAT_ZOOM_SPEED,
        vec![if g.scope { 0.72 } else { 0.78 }],
    );
    put(
        names::STAT_ZOOM_FIRE_RATE,
        vec![if g.auto { 0.92 } else { 1.0 }],
    );
    put(names::STAT_ZOOM_DISTANCE, vec![distance(g)]);
    all
}

fn points(arm: &str) -> &'static Value {
    &crate::arms::points()[arm]
}
/// From the eye to the point that is looked at, in centimetres.
fn distance(g: &Gun) -> f32 {
    let held = Held {
        at: points(g.arm),
        blade: false,
    };
    if g.scope {
        20.0
    } else {
        ((held.point("sight").unwrap_or_default().z - held.eye().z) * 100.0 + 6.0).max(20.0)
    }
}

/// Numbers of the knife: two quick swings that take turns, and a heavy one.
fn knife_numbers() -> Vec<(String, Vec<f32>)> {
    let swing = |damage: f32, when: f32, lasts: f32| {
        vec![when, lasts, 190.0, 25.0, damage, damage * 2.0, 60.0]
    };
    vec![
        (names::STAT_KNIFE.into(), vec![0.3]),
        (names::STAT_KNIFE1.into(), swing(50.0, 0.12, 0.45)),
        (names::STAT_KNIFE2.into(), swing(50.0, 0.12, 0.45)),
        (names::STAT_KNIFE3.into(), swing(50.0, 0.12, 0.45)),
        (names::STAT_KNIFE_ALT.into(), swing(75.0, 0.3, 0.9)),
        (names::EQUIP.into(), vec![0.5]),
        (names::STAT_SPEED.into(), vec![1.0]),
        (names::LOOK1.into(), vec![4.0, 60.0, 1.0]),
    ]
}

/// What a scope shows: a black ring, and thin lines that cross in its middle.
fn scope(paint: i32) -> Shape {
    let mut s = Sorted::default();
    let all = s.0.entry(paint).or_default();
    let corner = |y: f32, z: f32| Corner {
        p: V { x: 0.0, y, z },
        n: V {
            x: -1.0,
            y: 0.0,
            z: 0.0,
        },
        uv: [0.0; 2],
        bones: [0; 4],
        parts: WHOLE,
    };
    let mut four = |a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]| {
        all.extend([a, b, c, a, c, d].map(|[y, z]| corner(y, z)))
    };
    const ROUND: usize = 96;
    // As high as the picture, a little less.
    const HOLE: f32 = 3.95;
    for k in 0..ROUND {
        let [a, b] = [k, k + 1].map(|k| (k as f32 / ROUND as f32 * TAU).sin_cos());
        four(
            [a.1 * HOLE, a.0 * HOLE],
            [a.1 * 60.0, a.0 * 60.0],
            [b.1 * 60.0, b.0 * 60.0],
            [b.1 * HOLE, b.0 * HOLE],
        );
    }
    let mut bar = |y0: f32, y1: f32, z0: f32, z1: f32| four([y0, z0], [y1, z0], [y1, z1], [y0, z1]);
    const THIN: f32 = 0.01;
    const THICK: f32 = 0.035;
    bar(-HOLE, HOLE, -THIN, THIN);
    bar(-THIN, THIN, -HOLE, HOLE);
    for side in [-1.0f32, 1.0] {
        let (near, far) = ((side * 2.4).min(side * HOLE), (side * 2.4).max(side * HOLE));
        bar(near, far, -THICK, THICK);
        if side < 0.0 {
            bar(-THICK, THICK, near, far);
        }
    }
    s.shape(&[("Root", -1)], vec![STILL])
}

/// A small case of brass.
fn casing(paint: i32, size: f32) -> Shape {
    let mut s = Sorted::default();
    let all = s.0.entry(paint).or_default();
    const ROUND: usize = 8;
    let (r, half) = (0.45 * size, 1.3 * size);
    for k in 0..ROUND {
        let [a, b] = [k, k + 1].map(|k| (k as f32 / ROUND as f32 * TAU).sin_cos());
        let at = |(s, c): (f32, f32), x: f32| Corner {
            p: V {
                x,
                y: c * r,
                z: s * r,
            },
            n: V { x: 0.0, y: c, z: s },
            uv: [0.0; 2],
            bones: [0; 4],
            parts: WHOLE,
        };
        all.extend([
            at(a, -half),
            at(a, half),
            at(b, half),
            at(a, -half),
            at(b, half),
            at(b, -half),
        ]);
        let end = |(s, c): (f32, f32)| Corner {
            p: V {
                x: -half,
                y: c * r,
                z: s * r,
            },
            n: V {
                x: -1.0,
                y: 0.0,
                z: 0.0,
            },
            uv: [0.0; 2],
            bones: [0; 4],
            parts: WHOLE,
        };
        all.extend([end((0.0, 0.0)), end(a), end(b)]);
    }
    s.shape(&[("Root", -1)], vec![STILL])
}

/// Which sounds a file has, by their places in its list.
#[derive(Clone, Copy)]
struct Sounds {
    out: usize,
    into: usize,
    bolt: usize,
    swing: usize,
}

fn moment(text: &str) -> Moment {
    serde_json::from_str(text).unwrap_or_default()
}

/// Works out a sound by its name, in some versions: the samples of both ears, 48,000 a second.
pub type Listener<'a> = &'a dyn Fn(&str, u32) -> Result<Vec<Vec<i16>>, String>;

/// The file of one weapon. `heard` works out a sound by its name, in some versions.
pub fn weapon(name: &str, painter: Painter, heard: Listener) -> Result<Vec<u8>, String> {
    let gun = GUNS.iter().find(|g| g.name == name);
    let arm = match gun {
        Some(g) => g.arm,
        None if name == KNIFE => "knife",
        None => return Err(format!("there is no weapon '{name}'")),
    };
    let blade = gun.is_none();
    let held = Held {
        at: points(arm),
        blade,
    };
    let rest = held.pose(&Now::default());
    let mut coat = Coat {
        painter,
        file: WeaponFile::default(),
        known: HashMap::new(),
        pictures: HashMap::new(),
    };
    // Without a project: these are the plain ones, which are made in code.
    let part =
        |p: &str| crate::arms::make(&format!("arms/{arm}-{p}/1"), std::path::Path::new("")).ok();

    let (mut body, mut hands) = (Sorted::default(), Sorted::default());
    for (k, p) in ["body", "magazine", "action"].into_iter().enumerate() {
        if let Some(m) = part(p) {
            coat.part(&mut body, &m, k as u8 + 1, At::HERE, Vec3::ZERO);
        }
    }
    let whole = rest.whole.in_arms();
    for (p, bone) in [("hands", R_HAND), ("left", L_HAND)] {
        if let Some(m) = part(p) {
            coat.part(&mut hands, &m, bone, whole, Vec3::ZERO);
        }
    }
    let arms = hands.shape(&ARMS, arms_of(&rest, &held));
    let shape = body.shape(&ON_WEAPON, weapon_of(&rest, &held));

    let mut f = std::mem::take(&mut coat.file);
    let mut add = |name: &str, gain: f32, versions: u32| -> Result<usize, String> {
        f.sounds.push(valengine::make::weapon::Heard {
            name: name.into(),
            gain,
            versions: heard(name, versions)?,
        });
        Ok(f.sounds.len() - 1)
    };
    let s = Sounds {
        out: add("reload-out", 0.6, 1)?,
        into: add("reload-in", 0.6, 1)?,
        bolt: add("reload-bolt", 0.6, 1)?,
        swing: add("knife-swing", 0.7, 2)?,
    };
    let shot = gun.map(|g| add(g.sound, 0.85, 3)).transpose()?;
    coat.file = f;

    let mut p = Player {
        held,
        clips: vec![],
    };
    p.act(names::IDLE, 1.0 / RATE, [0.0; 2], &[], |_| Now::default());
    let draw = gun.map_or(0.5, |g| g.draw);
    for (name, lasts) in [(names::EQUIP, draw), (names::FAST_EQUIP, draw * 0.6)] {
        p.act(name, lasts, [0.0, 0.1], &[(0.02, s.out)], |t| Now {
            comes: Some(t / lasts.min(0.45)),
            ..Default::default()
        });
    }
    let look = moment(if blade { BLADE_LOOK } else { LOOK });
    p.act(names::INSPECT, look.seconds, [0.15, 0.2], &[], |t| Now {
        plays: Some((&look, t)),
        ..Default::default()
    });
    if let Some(g) = gun {
        p.act(names::AIM, 1.0 / RATE, [0.0; 2], &[], |_| Now {
            aim: 1.0,
            ..Default::default()
        });
        let (out, into, bolt) = (
            (g.reload * 0.16, s.out),
            (g.reload * 0.62, s.into),
            (g.reload * 0.84, s.bolt),
        );
        p.act(
            names::RELOAD,
            g.reload,
            [0.08, 0.12],
            &[out, into, bolt],
            |t| Now {
                loads: Some(t / g.reload),
                ..Default::default()
            },
        );
        let lasts = if g.pump {
            (0.95 / g.rate).min(0.85)
        } else {
            0.28
        };
        let worked = [(0.32, s.bolt)];
        for (name, aim) in [(names::SHOOT, 0.0), (names::SHOOT_AIMING, 1.0)] {
            p.act(
                name,
                lasts,
                [0.0, 0.08],
                if g.pump { &worked } else { &[] },
                |t| {
                    let by_hand = if g.pump && (0.25..0.75).contains(&t) {
                        ((t - 0.25) / 0.5 * PI).sin()
                    } else {
                        0.0
                    };
                    // The blow comes at once, and the action goes back within one picture.
                    let blow =
                        (0.35 + g.kick * 0.28).min(2.2) * (-11.0 * t).exp() * soft(t / 0.025);
                    Now {
                        aim,
                        kick: blow,
                        back: if g.pump {
                            by_hand
                        } else {
                            (1.0 - t * 14.0).clamp(0.0, 1.0)
                        },
                        ..Default::default()
                    }
                },
            );
        }
        p.sways((p.held.long() / 0.5).clamp(0.6, 1.2));
        let dark = coat.paint(Material::Plain, [0, 0, 0]);
        coat.file.sights.push(Sight {
            bone: "Sight".into(),
            scope: g.scope.then(|| scope(dark)),
        });
        let brass = coat.paint(Material::Gold, [0xc8, 0x8f, 0x3c]);
        if g.arm != "heavy-pistol" {
            let size = if g.scope {
                1.3
            } else if p.held.long() > 0.35 {
                1.0
            } else {
                0.7
            };
            coat.file.casing = Some((
                "Eject".into(),
                V {
                    x: -0.25,
                    y: 1.0,
                    z: 0.45,
                },
                casing(brass, size),
            ));
        }
        if g.pump {
            // It flies out when the action is drawn back.
            p.clips
                .iter_mut()
                .filter(|c| c.of == 1 && (c.name == names::SHOOT || c.name == names::SHOOT_AIMING))
                .for_each(|c| c.casings = vec![0.42]);
        }
        coat.file.numbers = numbers(g);
    } else {
        for (name, side) in [
            (names::ATTACK1, 1.0),
            (names::ATTACK2, -1.0),
            (names::ATTACK3, 1.0),
        ] {
            p.act(name, 0.45, [0.0, 0.1], &[(0.01, s.swing)], |t| Now {
                swing: Some((t / 0.4, side)),
                ..Default::default()
            });
        }
        p.act(
            names::ATTACK_ALT,
            0.9,
            [0.0, 0.12],
            &[(0.2, s.swing)],
            |t| Now {
                swing: Some(((t - 0.15) / 0.55, 1.0)),
                ..Default::default()
            },
        );
        p.sways(0.7);
        coat.file.numbers = knife_numbers();
    }
    let mut f = coat.file;
    (f.arms, f.weapon, f.clips, f.shot) = (Some(arms), shape, p.clips, shot);
    Ok(write_weapon(&f))
}

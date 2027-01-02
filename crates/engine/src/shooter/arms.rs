//! Our own weapons for the tactical shooter: their shapes from `arms`, and every movement that `ready/gun.luau` gives them, worked out
//! once and written down as poses. So they look and move the same in both kinds of game.

pub mod crowd;
pub mod hits;
mod moves;
pub mod worn;

use super::own::{Painter, material_of, painted};
use crate::arms::skin::Moment;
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
use valengine::make::weapon::{Clip, Corner, Lives, STILL, Shape, WHOLE, Sight, WeaponFile, Worn, write_weapon};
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

/// Ours has X to the left, Y up and Z ahead. Theirs has X ahead, Y to the right and Z up.
const AXES: Mat3 = Mat3::from_cols(vec3(0.0, -1.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0));
/// The same from the view: X to the right, Y up, and Z behind.
const VIEW: Mat3 = Mat3::from_cols(vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(-1.0, 0.0, 0.0));

fn v(p: Vec3) -> V {
    V { x: p.x, y: p.y, z: p.z }
}
fn q(r: Quat) -> Q {
    let r = r.normalize();
    quat(r.x, r.y, r.z, r.w)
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
    fn bone(self, size: f32) -> Bone {
        Bone { r: q(self.1), t: v(self.0), s: V { x: size, y: size, z: size } }
    }
    /// Of the weapon's measure, in that of the shooter.
    fn on_weapon(self) -> At {
        At(AXES * self.0 * UNITS, Quat::from_mat3(&(AXES * Mat3::from_quat(self.1) * AXES.transpose())))
    }
    /// Of the view, as the arms see it.
    fn in_arms(self) -> At {
        At(VIEW * self.0 * UNITS + Vec3::Z * EYE, Quat::from_mat3(&(VIEW * Mat3::from_quat(self.1) * AXES.transpose())))
    }
}

/// A weapon with the points on it.
struct Held<'a> {
    at: &'a Value,
    blade: bool,
    /// How much higher one looks along it, in metres, where something would be in the way.
    lift: f32,
}

impl Held<'_> {
    fn point(&self, name: &str) -> Option<Vec3> {
        let p = self.at[name].as_array()?;
        Some(Vec3::from_array([0, 1, 2].map(|k| p.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32)))
    }
    fn long(&self) -> f32 {
        self.point("muzzle").map_or(0.2, |m| m.z)
    }
    /// From the eye to what is looked along. Short weapons are held further out.
    fn eye(&self) -> Vec3 {
        self.point("eye").unwrap_or(vec3(0.0, 0.1, -0.2)) + Vec3::Y * self.lift
    }

    /// The bones of a weapon with its parts in their places, and the points on it.
    fn bones(&self, body: Bone, magazine: Bone, action: Bone) -> Vec<Bone> {
        let point = |n: &str| At(AXES * self.point(n).unwrap_or_default() * UNITS, Quat::IDENTITY).bone(1.0);
        // The program puts this place onto the middle of the picture when somebody aims.
        let sight = At(AXES * (self.point("sight").unwrap_or_default() + Vec3::Y * self.lift) * UNITS, Quat::IDENTITY).bone(1.0);
        vec![STILL, body, magazine, action, point(if self.blade { "tip" } else { "muzzle" }), point("eject"), sight]
    }
    /// The same while somebody far away loads it: the magazine goes out and in, and the action moves. From 0 to 1.
    fn loads(&self, t: Option<f32>) -> Vec<Bone> {
        let gone = |n: &str, much: f32| At(self.point(n).unwrap_or_default() * much, Quat::IDENTITY).on_weapon().bone(1.0);
        let up = |from: f32, long: f32| t.map_or(0.0, |t| soft((t - from) / long));
        let out = up(0.16, 0.16) * (1.0 - up(0.44, 0.18));
        let back = up(0.72, 0.06) * (1.0 - up(0.82, 0.05));
        self.bones(STILL, gone("magazine_way", out), gone("action_way", back))
    }

    /// Where the eye is when it aims.
    fn from(&self) -> Vec3 {
        self.eye() - Vec3::Z * 0.06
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
const ON_WEAPON: [(&str, i32); 7] = [("Root", -1), ("Body", 0), ("Magazine", 1), ("Action", 1), ("Muzzle", 1), ("Eject", 1), ("Sight", 1)];

/// The paints of one file.
struct Coat<'a> {
    painter: Painter<'a>,
    file: WeaponFile,
    known: HashMap<(Material, [u8; 3]), i32>,
    /// Colour, bumps, and how rough and metallic.
    pictures: HashMap<Material, [i32; 3]>,
    /// Of skins: surfaces that live, and which of the paints have them.
    lives: Lives,
    living: HashMap<(i32, usize), i32>,
}

impl<'a> Coat<'a> {
    fn new(painter: Painter<'a>, file: WeaponFile) -> Self {
        Self { painter, file, known: HashMap::new(), pictures: HashMap::new(), lives: Lives::default(), living: HashMap::new() }
    }
}

impl Coat<'_> {
    fn add(&mut self, p: &image::RgbaImage, color: bool) -> i32 {
        self.file.textures.push(packed(picture(p.width(), p.height(), color, p)));
        self.file.textures.len() as i32 - 1
    }
    fn paint(&mut self, material: Material, color: [u8; 3]) -> i32 {
        if let Some(k) = self.known.get(&(material, color)) {
            return *k;
        }
        let tint = Rgb(color).linear();
        let mut m = val::Material { name: format!("{material:?}"), mode: 1, color: -1, normal: -1, mra: -1, tint: tint.to_array(), color2: -1, normal2: -1, mra2: -1, options: 0, tint2: [1.0; 3], ao: [0.0; 3], power: 1.0, glow: 0.0, x: val::USUAL_X };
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
                        p.0 = [(MATERIALS[material as usize][1] * 217.0) as u8, (rough.clamp(0.28, 0.9) * 255.0) as u8, 128, 255];
                    }
                    let made = [self.add(&painted(material, &color), true), self.add(&fine, false), self.add(&mra, false)];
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

    /// One part of a weapon goes into a shape. `bones`: on which each of its corners hangs, and how much.
    fn part(&mut self, to: &mut Sorted, m: &Model, bones: &dyn Fn(u32) -> ([u8; 4], [f32; 4]), rest: At) {
        for t in m.mesh.indices.as_chunks::<3>().0 {
            let code = m.mesh.vertices[t[0] as usize].part;
            let material = material_of(code);
            let paint = self.paint(material, [(code >> 16) as u8, (code >> 8) as u8, code as u8]);
            let all = to.0.entry(paint).or_default();
            for i in t {
                let c = &m.mesh.vertices[*i as usize];
                let n = Vec3::from(c.normal);
                let t = if c.tangent == [0.0; 3] { tangent_for(n) } else { c.tangent.into() };
                let tile = MATERIALS[material as usize][0];
                let p = Vec3::from(c.pos) * m.size + m.centre;
                let at = rest.of(AXES * p * UNITS);
                let (bones, parts) = bones(*i);
                let n = rest.1 * (AXES * (n / m.size.max(Vec3::splat(1e-4))).normalize_or(Vec3::Y));
                all.push(Corner { p: v(at), n: v(n), uv: [c.uv[0] * (t * m.size).length() / tile, -c.uv[1] * (Vec3::from(c.normal).cross(t) * m.size).length() / tile], bones, parts });
            }
        }
    }
}

/// Corners by the paint they have.
#[derive(Default)]
struct Sorted(std::collections::BTreeMap<i32, Vec<Corner>>, std::collections::BTreeMap<i32, Vec<Worn>>);

impl Sorted {
    fn shape(self, bones: &[(&str, i32)], rest: Vec<Bone>) -> Shape {
        let mut s = Shape { bones: bones.iter().zip(rest).map(|((n, p), b)| ((*n).into(), *p, b)).collect(), ..Default::default() };
        let mut known: HashMap<[u32; 17], u32> = HashMap::new();
        let wears = !self.1.is_empty();
        for (material, all) in self.0 {
            s.sections.push(Section { material, start: s.indices.len() as i32, total: all.len() as i32 });
            let worn = self.1.get(&material);
            for (i, c) in all.into_iter().enumerate() {
                let w = worn.map_or(Worn::default(), |w| w[i]);
                let key = [c.p.x, c.p.y, c.p.z, c.n.x, c.n.y, c.n.z, c.uv[0], c.uv[1], f32::from(c.bones[0]), f32::from(c.bones[1]), f32::from(c.bones[2]), f32::from(c.bones[3]), c.parts[0], c.parts[1], c.parts[2], c.parts[3], f32::from_bits(w.code)].map(f32::to_bits);
                let at = *known.entry(key).or_insert_with(|| {
                    s.corners.push(c);
                    if wears {
                        s.worn.push(w);
                    }
                    s.corners.len() as u32 - 1
                });
                s.indices.push(at);
            }
        }
        s
    }
}

fn curve(points: &[[f32; 2]]) -> Vec<f32> {
    // From one to the next in a straight line.
    points.iter().flat_map(|[t, v]| [0.0, *t, *v, 0.0, 0.0]).collect()
}
/// Each value until the next one.
fn stairs(points: &[[f32; 2]]) -> Vec<f32> {
    points.iter().flat_map(|[t, v]| [1.0, *t, *v, 0.0, 0.0]).collect()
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
    put(names::STAT_DAMAGE, if g.fades[1] < 1.0 { stairs(&[[0.0, g.damage], [g.fades[0] * UNITS, less]]) } else { stairs(&[[0.0, g.damage]]) });
    put(names::STAT_REGIONS, vec![1.0, g.parts[0], g.parts[1]]);
    put(names::STAT_AUTOMATIC, vec![f32::from(u8::from(g.auto))]);
    put(names::STAT_MAGAZINE, vec![long]);
    put(names::STAT_RESERVE, vec![long * 3.0]);
    // When the magazine is in, it may fire again.
    put(names::STAT_RELOAD, vec![g.reload, g.reload * 0.86, 0.0, 0.0]);
    put(names::EQUIP, vec![g.draw]);
    put(names::STAT_INSTANT_EQUIP, vec![0.2]);
    put(names::STAT_QUICK_EQUIP, vec![g.draw * 0.6, 1.5]);
    put(names::STAT_SPEED, vec![g.speed]);
    put(names::STAT_SPRING1, vec![420.0, 0.72]);
    put(names::STAT_SPRING2, vec![650.0, 0.55]);
    put(names::LOOK1, vec![4.0, 60.0, 1.0]);
    // The first shots climb quickly, then the stream stays at its height and wanders to the sides.
    let top = (long * 0.3).clamp(3.0, 9.0);
    let climb = curve(&[[0.0, 0.0], [1.0, g.climbs * 0.08], [top * 0.5, g.climbs * 0.5], [top, g.climbs], [long.max(top + 1.0), g.climbs * 1.06]]);
    let sides = curve(&[[0.0, 0.0], [top * 0.5, 0.0], [top, g.wanders * 0.5], [top + 5.0, g.wanders], [top + 10.0, g.wanders * 0.35], [top + 16.0, g.wanders]]);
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
        put(names::STAT_ERROR, curve(&[[0.0, first], [2.0, first], [7.0, last]]));
        put("vertical", climb.clone());
        put("lateral", sides.clone());
        put(names::STAT_RETURN, curve(&[[0.0, 0.1], [top, 0.38]]));
        put(names::STAT_FIXED_RETURN, vec![0.38]);
        put(names::STAT_TAP, vec![5.0]);
        put(names::STAT_POWER, vec![0.6, 0.55, 0.55, 0.7]);
        put(&format!("{}{}", names::STAT_ERROR, names::STAT_STATE_SUFFIX), vec![1.0, 1.0, 1.0, 0.8]);
        for axis in ["vertical", "lateral"] {
            put(&format!("{axis}{}", names::STAT_STATE_SUFFIX), vec![1.0, 1.5, 1.5, 0.85]);
            put(&format!("{axis}{}", names::STAT_AIM_SUFFIX), vec![0.8; 4]);
        }
        put(names::STAT_SWITCH_CHANCE, vec![0.12]);
        put(names::STAT_SWITCH_BULLETS, vec![top]);
        put(names::STAT_SWITCH_TIME, vec![0.5]);
        // What moving costs, by the part of the full speed: nothing while slowing down, then a lot.
        let moves = if g.scope { 8.0 } else { 3.6 } * (1.0 - 0.4 * f32::from(u8::from(g.rate > 11.0)));
        put(&format!("{}0", names::STAT_MOVEMENT), stairs(&[[0.0, 0.0], [0.28, moves * 0.5], [0.62, moves]]));
        put(&format!("{}1", names::STAT_MOVEMENT), stairs(&[[0.62, moves * 1.2]]));
        put(&format!("{}2", names::STAT_MOVEMENT), stairs(&[[0.0, moves * 2.2]]));
        put(&format!("{}3", names::STAT_MOVEMENT), stairs(&[[0.0, 0.0], [0.25, moves * 0.25]]));
        put(names::STAT_MOVEMENT_DESCENT, stairs(&[[0.0, 40.0], [2.0, 4.0]]));
        put(names::STAT_MOVEMENT_DESCENT_SUM, vec![4.0]);
        put(names::STAT_FALLOFF, curve(&[[0.0, 0.7], [0.22, 0.0]]));
    }
    let soon = curve(&[[0.0, 0.0], [0.08, 0.16], [1.0, 0.0]]);
    put(names::STAT_KICK_VERTICAL, soon.clone());
    put(names::STAT_KICK_LATERAL, soon);
    put(names::STAT_KICK, vec![1.5 + g.kick * 2.0, 2.5 + g.kick * 3.0, 0.0, 1.5, 0.8, 0.8]);
    put(names::STAT_FOLLOW, vec![0.5, 0.5]);
    put(names::STAT_SIGHT_KICK, vec![-1.0 - g.kick.min(3.0)]);
    put(names::STAT_SIGHT_KICK_CURVE, curve(&[[0.0, 0.0], [0.12, 1.0], [1.0, 0.0]]));
    put(names::STAT_OPACITY, curve(&[[0.0, 1.0], [6.0, 0.15]]));
    put("zoom", g.zoom.iter().flat_map(|z| [*z, if g.scope { 50.0 } else { 58.0 }]).collect());
    let takes = if g.scope { 0.26 } else { 0.17 };
    put(names::STAT_ZOOM_TIME, vec![takes, takes * 0.8]);
    for (name, takes) in [(names::STAT_ZOOM_IN_CURVE, takes), (names::STAT_ZOOM_OUT_CURVE, takes * 0.8)] {
        put(name, vec![2.0, 0.0, 0.0, 0.0, 0.0, 2.0, takes, 1.0, 0.0, 0.0]);
    }
    put(names::STAT_ZOOM_SPEED, vec![if g.scope { 0.72 } else { 0.78 }]);
    put(names::STAT_ZOOM_FIRE_RATE, vec![if g.auto { 0.92 } else { 1.0 }]);
    put(names::STAT_ZOOM_DISTANCE, vec![distance(g)]);
    all
}

fn points(arm: &str) -> &'static Value {
    &crate::arms::points()[arm]
}
/// From the eye to the point that is looked at, in centimetres.
fn distance(g: &Gun) -> f32 {
    let held = Held { at: points(g.arm), blade: false, lift: 0.0 };
    if g.scope { 20.0 } else { ((held.point("sight").unwrap_or_default().z - held.eye().z) * 100.0 + 6.0).max(20.0) }
}

/// Numbers of the knife: two quick swings that take turns, and a heavy one.
fn knife_numbers() -> Vec<(String, Vec<f32>)> {
    let swing = |damage: f32, when: f32, lasts: f32| vec![when, lasts, 190.0, 25.0, damage, damage * 2.0, 60.0];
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
    let corner = |y: f32, z: f32| Corner { p: V { x: 0.0, y, z }, n: V { x: -1.0, y: 0.0, z: 0.0 }, uv: [0.0; 2], bones: [0; 4], parts: WHOLE };
    let mut four = |a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]| all.extend([a, b, c, a, c, d].map(|[y, z]| corner(y, z)));
    const ROUND: usize = 96;
    // As high as the picture, a little less.
    const HOLE: f32 = 3.95;
    for k in 0..ROUND {
        let [a, b] = [k, k + 1].map(|k| (k as f32 / ROUND as f32 * TAU).sin_cos());
        four([a.1 * HOLE, a.0 * HOLE], [a.1 * 60.0, a.0 * 60.0], [b.1 * 60.0, b.0 * 60.0], [b.1 * HOLE, b.0 * HOLE]);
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
        let at = |(s, c): (f32, f32), x: f32| Corner { p: V { x, y: c * r, z: s * r }, n: V { x: 0.0, y: c, z: s }, uv: [0.0; 2], bones: [0; 4], parts: WHOLE };
        all.extend([at(a, -half), at(a, half), at(b, half), at(a, -half), at(b, half), at(b, -half)]);
        let end = |(s, c): (f32, f32)| Corner { p: V { x: -half, y: c * r, z: s * r }, n: V { x: -1.0, y: 0.0, z: 0.0 }, uv: [0.0; 2], bones: [0; 4], parts: WHOLE };
        all.extend([end((0.0, 0.0)), end(a), end(b)]);
    }
    s.shape(&[("Root", -1)], vec![STILL])
}

/// What flies out of a gun with every shot.
fn falls_out(g: &Gun, held: &Held, paint: i32) -> Option<(String, V, Shape)> {
    let size = if g.scope { 1.3 } else if held.long() > 0.35 { 1.0 } else { 0.7 };
    (g.arm != "heavy-pistol").then(|| ("Eject".into(), V { x: -0.25, y: 1.0, z: 0.45 }, casing(paint, size)))
}

/// Which sounds a file has, by their places in its list.
#[derive(Clone, Copy)]
struct Sounds {
    out: usize,
    into: usize,
    bolt: usize,
    swing: usize,
}

/// Works out a sound by its name, in some versions: the samples of both ears, 48,000 a second.
pub type Listener<'a> = &'a dyn Fn(&str, u32) -> Result<Vec<Vec<i16>>, String>;

/// A gun, or nothing for the knife, and the name of its shape.
fn find(name: &str) -> Result<(Option<&'static Gun>, &'static str), String> {
    match GUNS.iter().find(|g| g.name == name) {
        Some(g) => Ok((Some(g), g.arm)),
        None if name == KNIFE => Ok((None, "knife")),
        None => Err(format!("there is no weapon '{name}'")),
    }
}

/// The file of one weapon. `heard` works out a sound by its name, in some versions.
pub fn weapon(name: &str, painter: Painter, heard: Listener) -> Result<Vec<u8>, String> {
    let (gun, arm) = find(name)?;
    let blade = gun.is_none();
    let mut held = Held { at: points(arm), blade, lift: 0.0 };
    let mut coat = Coat::new(painter, WeaponFile::default());
    // Without a project: these are the plain ones, which are made in code.
    let part = |p: &str| crate::arms::make(&format!("arms/{arm}-{p}/1"), std::path::Path::new("")).ok();

    let (mut body, mut all) = (Sorted::default(), vec![]);
    for (k, p) in ["body", "magazine", "action"].into_iter().enumerate() {
        if let Some(m) = part(p) {
            // What was sculpted has pictures of its own, as skins do.
            if m.mesh.groups.is_empty() {
                coat.part(&mut body, &m, &|_| ([k as u8 + 1, 0, 0, 0], WHOLE), At::HERE);
            } else {
                coat.worn(&mut body, &m, k as u8 + 1, 1.0);
            }
            all.extend(worn::faces(&m));
        }
    }
    if gun.is_some_and(|g| !g.scope) {
        held.lift = worn::lifted(&all, held.from());
    }
    let mut moves = moves::Moves::of(arm, "1", std::path::Path::new(""), &held)?;
    moves.lifted(held.lift);
    let arms = moves.shape(&mut coat);
    let shape = body.shape(&ON_WEAPON, moves.weapon(&moves.idle, false, &held));

    let mut f = std::mem::take(&mut coat.file);
    let mut add = |name: &str, gain: f32, versions: u32| -> Result<usize, String> {
        f.sounds.push(valengine::make::weapon::Heard { name: name.into(), gain, versions: heard(name, versions)? });
        Ok(f.sounds.len() - 1)
    };
    let s = Sounds { out: add("reload-out", 0.6, 1)?, into: add("reload-in", 0.6, 1)?, bolt: add("reload-bolt", 0.6, 1)?, swing: add("knife-swing", 0.7, 2)? };
    let shot = gun.map(|g| add(g.sound, 0.85, 3)).transpose()?;
    coat.file = f;

    let mut p = moves::Player { held, moves, clips: vec![] };
    p.play_all(gun, &s, &worn::Style::default());
    if let Some(g) = gun {
        p.sways((p.held.long() / 0.5).clamp(0.6, 1.2));
        let dark = coat.paint(Material::Plain, [0, 0, 0]);
        coat.file.sights.push(Sight { bone: "Sight".into(), scope: g.scope.then(|| scope(dark)) });
        let brass = coat.paint(Material::Gold, [0xc8, 0x8f, 0x3c]);
        coat.file.casing = falls_out(g, &p.held, brass);
        coat.file.numbers = numbers(g);
    } else {
        p.sways(0.7);
        coat.file.numbers = knife_numbers();
    }
    let mut lives = coat.lives;
    lives.of.resize(coat.file.materials.len(), [-1, 0]);
    let mut f = coat.file;
    f.lives = (!lives.numbers.is_empty()).then_some(lives);
    (f.arms, f.weapon, f.clips, f.shot) = (Some(arms), shape, p.clips, shot);
    Ok(write_weapon(&f))
}

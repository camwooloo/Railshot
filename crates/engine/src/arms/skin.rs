//! Skins of weapons: colours and patterns that move, parts that are added and move by themselves, and what happens when the weapon is
//! taken out, looked at, loaded and fired, and when somebody is knocked out. One is a file `skins/NAME.json` and fits every weapon.
//!
//! The patterns are in `living.rs`, and `ready/gun.luau` plays the movements. Lengths are centimetres, and directions are those of the player
//! who holds it: to the right, up and ahead. All ready ones are designs of our own. Never copy those of a game.

use super::{Bench, Finish, turn};
use crate::assets::Model;
use crate::kept::Kept;
use crate::kit::slab::rounded;
use crate::kit::{Maker, brush::curve, finish};
use crate::living::{Coat, PAINTS, repaint, wear};
use crate::scene::Rgb;
use glam::{EulerRot, Quat, Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// So many parts can be added, copies counted.
pub const MAX_PIECES: usize = 24;

/// What can be added, each about 1 cm high, and made larger by `size`.
pub const SHAPES: [(&str, &str); 22] = [
    ("shard", "a long six-sided crystal"),
    ("blade", "a curved fin with an edge"),
    ("wing", "a fan of five narrow blades"),
    ("ring", "a strong ring with notches, lying flat"),
    ("halo", "a thin ring with small marks, lying flat"),
    ("arc", "a third of a strong ring, lying flat"),
    ("orb", "a ball"),
    ("planet", "a ball with a ring around it"),
    ("gem", "a cut stone"),
    ("horn", "a bent horn"),
    ("plate", "a long plate with cut corners"),
    ("star", "a star with five points"),
    ("heart", "a heart"),
    ("moon", "a crescent"),
    ("bolt", "a stroke of lightning"),
    ("leaf", "a leaf with a fold"),
    ("petal", "a hollow petal"),
    ("flame", "a flame"),
    ("box", "a box with soft edges"),
    ("cone", "a cone with a round tip"),
    ("tube", "a round bar"),
    ("drop", "a drop"),
];
/// Where a part sits.
pub const SPOTS: [(&str, &str); 6] = [
    ("top", "on top of the weapon, pointing up"),
    ("bottom", "below it, pointing down"),
    ("side", "on both sides, pointing out"),
    (
        "around",
        "around the barrel. Several copies make a circle that turns as one",
    ),
    ("muzzle", "ahead of the muzzle, pointing ahead"),
    ("back", "behind the weapon, pointing back"),
];
/// What a movement or an effect can belong to.
pub const MOMENTS: [(&str, &str); 9] = [
    (
        "draw",
        "taking it out. reveal goes from 0 to 1 while the skin appears from the grip to the muzzle",
    ),
    (
        "look",
        "looking at it, with the key f or a click on the left stick",
    ),
    (
        "reload",
        "loading. The time is stretched to how long the weapon takes",
    ),
    ("fire", "every shot, and every swing of a knife"),
    (
        "fire-2",
        "the second shot or swing in a row, when it should differ",
    ),
    ("fire-3", "the third one. Then it begins again"),
    ("hit", "every hit on somebody"),
    ("down", "somebody is knocked out"),
    ("last", "the last one is knocked out"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Piece {
    pub shape: String,
    pub paint: String,
    pub on: String,
    /// From 0 at the grip to 1 at the muzzle.
    pub along: f32,
    /// Centimetres away from the surface.
    pub lift: f32,
    /// Long as in the direction of the barrel, high as it points away, and thick.
    pub size: [f32; 3],
    /// Leaning back towards the player, in degrees.
    pub lean: f32,
    /// Turned around the way it points.
    pub turn: f32,
    pub copies: u32,
    /// Centimetres from one copy to the next, towards the muzzle. Around the barrel it is how far they are from its middle.
    pub gap: f32,
    /// How much smaller each copy is than the one before.
    pub shrink: f32,
    /// Degrees a second around the way it points, all the time.
    pub spin: f32,
    /// Floats up and down by so many centimetres.
    pub hover: f32,
    /// Jumps out by so many centimetres with every shot.
    pub kick: f32,
}
impl Default for Piece {
    fn default() -> Self {
        Self {
            shape: "shard".into(),
            paint: "accent".into(),
            on: "top".into(),
            along: 0.5,
            lift: 0.0,
            size: [1.2, 3.0, 1.2],
            lean: 0.0,
            turn: 0.0,
            copies: 1,
            gap: 2.0,
            shrink: 0.0,
            spin: 0.0,
            hover: 0.0,
            kick: 0.0,
        }
    }
}

/// One moment of a movement. In between, everything moves smoothly.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Key {
    pub at: f32,
    #[serde(rename = "move", skip_serializing_if = "nothing")]
    pub shift: [f32; 3],
    #[serde(skip_serializing_if = "nothing")]
    pub turn: [f32; 3],
    /// 1 is the usual size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
}
fn nothing(v: &[f32; 3]) -> bool {
    *v == [0.0; 3]
}

/// An effect or a sound at a moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cue {
    pub at: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effect: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sound: String,
    /// "muzzle", "magazine", "sight", "grip", "eject", or "there" for whoever was hit.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moment {
    pub seconds: f32,
    /// The weapon with the hands.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weapon: Vec<Key>,
    /// The weapon without the hands, turning around the grip or `around`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub body: Vec<Key>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub around: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub magazine: Vec<Key>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub action: Vec<Key>,
    /// The left hand, from where it holds the weapon.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Key>,
    /// The parts that the skin adds, by their number from 0, or "all".
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pieces: BTreeMap<String, Vec<Key>>,
    /// Seconds that each copy of a part begins after the one before.
    #[serde(skip_serializing_if = "zero")]
    pub stagger: f32,
    /// How much brighter the patterns shine, as [seconds, strength], from 0 to 4.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub light: Vec<[f32; 2]>,
    /// How much of the skin has appeared, as [seconds, 0 to 1].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reveal: Vec<[f32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<Cue>,
}
fn zero(v: &f32) -> bool {
    *v == 0.0
}
impl Default for Moment {
    fn default() -> Self {
        Self {
            seconds: 1.0,
            weapon: vec![],
            body: vec![],
            around: String::new(),
            magazine: vec![],
            action: vec![],
            left: vec![],
            pieces: BTreeMap::new(),
            stagger: 0.0,
            light: vec![],
            reveal: vec![],
            cues: vec![],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Skin {
    pub about: String,
    pub paints: BTreeMap<String, crate::living::Paint>,
    pub layers: Vec<crate::living::Layer>,
    /// Plates over the weapon, which give it another shape.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shells: Vec<super::shell::Shell>,
    /// A shape of its own for some weapons.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bodies: Vec<super::body::Body>,
    /// Without the screws, seams and marks of the weapon.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub calm: bool,
    pub pieces: Vec<Piece>,
    pub moments: BTreeMap<String, Moment>,
    /// Instead of the usual ones: muzzle, tracer and impact.
    pub effects: BTreeMap<String, String>,
    /// Instead of the usual sound of a shot.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shot: String,
    /// What is shown when somebody is knocked out: the badges NAME-1 to NAME-5 for that many in a row, NAME-head and NAME-last, or a single badge NAME.
    pub banner: String,
}

const READY: [(&str, &str); 9] = [
    ("night-orrery", include_str!("skins/night-orrery.json")),
    ("ember-vein", include_str!("skins/ember-vein.json")),
    ("paper-crane", include_str!("skins/paper-crane.json")),
    ("storm-coil", include_str!("skins/storm-coil.json")),
    ("jade-serpent", include_str!("skins/jade-serpent.json")),
    ("frost-bloom", include_str!("skins/frost-bloom.json")),
    ("gilded-marble", include_str!("skins/gilded-marble.json")),
    ("pixel-pop", include_str!("skins/pixel-pop.json")),
    ("field-leaf", include_str!("skins/field-leaf.json")),
];

impl Kept for Skin {
    const FOLDER: &'static str = "skins";
    const ONE: &'static str = "skin";
    fn ready() -> &'static [(&'static str, &'static str)] {
        &READY
    }
    fn check(&self) -> Result<(), String> {
        self.coat().check()?;
        let one_of = |what: &str, v: &str, all: &[(&str, &str)]| {
            all.iter().any(|a| a.0 == v).then_some(()).ok_or_else(|| {
                format!(
                    "{what}: there is no '{v}'. There are: {}",
                    all.iter().map(|a| a.0).collect::<Vec<_>>().join(", ")
                )
            })
        };
        for (i, p) in self.pieces.iter().enumerate() {
            let here = format!("piece {i}");
            one_of(&here, &p.shape, &SHAPES)?;
            one_of(&here, &p.paint, &PAINTS)?;
            one_of(&here, &p.on, &SPOTS)?;
            if p.size.iter().any(|v| !(0.05..=40.0).contains(v)) || !(1..=12).contains(&p.copies) {
                return Err(format!(
                    "{here}: size goes from 0.05 to 40 cm, and copies from 1 to 12"
                ));
            }
            if [
                p.along, p.lift, p.lean, p.turn, p.gap, p.spin, p.hover, p.kick,
            ]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 2000.0)
                || !(-1.0..=2.0).contains(&p.along)
                || !(0.0..0.9).contains(&p.shrink)
            {
                return Err(format!(
                    "{here}: along goes from -1 to 2, shrink from 0 to 0.9, and the others can't be that large"
                ));
            }
        }
        for (i, s) in self.shells.iter().enumerate() {
            s.check().map_err(|e| format!("shell {i}: {e}"))?;
        }
        if self.shells.len() > super::shell::MAX_SHELLS {
            return Err(format!(
                "these are {} shells, and {} are the most",
                self.shells.len(),
                super::shell::MAX_SHELLS
            ));
        }
        for (i, b) in self.bodies.iter().enumerate() {
            b.check().map_err(|e| format!("body {i}: {e}"))?;
        }
        if self.bodies.len() > super::body::MAX_BODIES {
            return Err(format!("{} bodies are the most", super::body::MAX_BODIES));
        }
        let count = self.places(1.0).len();
        if count > MAX_PIECES {
            return Err(format!(
                "these are {count} added parts, and {MAX_PIECES} are the most"
            ));
        }
        for (name, m) in &self.moments {
            one_of("moments", name, &MOMENTS)?;
            if !(0.05..=15.0).contains(&m.seconds) {
                return Err(format!("{name}: seconds goes from 0.05 to 15"));
            }
            let lists = [
                ("weapon", &m.weapon),
                ("body", &m.body),
                ("magazine", &m.magazine),
                ("action", &m.action),
                ("left", &m.left),
            ];
            for (what, list) in lists
                .into_iter()
                .chain(m.pieces.iter().map(|(k, v)| (k.as_str(), v)))
            {
                let sizes = list.iter().filter_map(|k| k.size);
                if list.windows(2).any(|w| w[0].at >= w[1].at)
                    || list
                        .iter()
                        .any(|k| !(0.0..=m.seconds + 0.001).contains(&k.at))
                {
                    return Err(format!(
                        "{name}, {what}: the times have to go up, from 0 to {}",
                        m.seconds
                    ));
                }
                if list
                    .iter()
                    .flat_map(|k| k.shift.iter().chain(&k.turn))
                    .any(|v| !v.is_finite() || v.abs() > 20000.0)
                    || sizes.into_iter().any(|s| !(0.0..=5.0).contains(&s))
                {
                    return Err(format!(
                        "{name}, {what}: size goes from 0 to 5, and turns up to 20000 degrees"
                    ));
                }
            }
            for k in m.pieces.keys() {
                if k != "all"
                    && k.parse::<usize>()
                        .ok()
                        .is_none_or(|i| i >= self.pieces.len())
                {
                    return Err(format!(
                        "{name}: there is no piece '{k}'. They are numbered from 0, and \"all\" means every one"
                    ));
                }
            }
            for (what, list, high) in [("light", &m.light, 4.0), ("reveal", &m.reveal, 1.0)] {
                if list.windows(2).any(|w| w[0][0] >= w[1][0])
                    || list
                        .iter()
                        .any(|v| !(0.0..=15.0).contains(&v[0]) || !(0.0..=high).contains(&v[1]))
                {
                    return Err(format!(
                        "{name}, {what}: pairs of seconds, going up, and a strength from 0 to {high}"
                    ));
                }
            }
        }
        if let Some(k) = self
            .effects
            .keys()
            .find(|k| !["muzzle", "tracer", "impact"].contains(&k.as_str()))
        {
            return Err(format!(
                "effects: there is no '{k}'. There are: muzzle, tracer, impact. Everything else is a cue of a moment"
            ));
        }
        Ok(())
    }
}

/// One added part: which piece it is, which copy, on which side, and its size.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub piece: usize,
    pub copy: u32,
    pub mirrored: bool,
    pub grown: f32,
}

impl Skin {
    /// Is it the same to look at, so that no model has to be made again?
    pub fn same_look(&self, other: &Skin) -> bool {
        self.coat() == other.coat()
            && self.pieces == other.pieces
            && self.shells == other.shells
            && self.bodies == other.bodies
            && self.calm == other.calm
    }
    pub fn coat(&self) -> Coat {
        Coat {
            paints: self.paints.clone(),
            layers: self.layers.clone(),
        }
    }
    /// Every added part. Those around the barrel are one each, however many copies they have.
    pub fn places(&self, fit: f32) -> Vec<Place> {
        self.pieces
            .iter()
            .enumerate()
            .flat_map(|(piece, p)| {
                let (copies, sides) = match p.on.as_str() {
                    "around" | "muzzle" => (1, 1),
                    "side" => (p.copies, 2),
                    _ => (p.copies, 1),
                };
                (0..copies).flat_map(move |copy| {
                    (0..sides).map(move |s| Place {
                        piece,
                        copy,
                        mirrored: s == 1,
                        grown: fit * (1.0 - p.shrink).powi(copy as i32),
                    })
                })
            })
            .collect()
    }
    /// The model of one piece, whose foot is at the origin and which points up, in metres.
    pub fn piece(&self, i: usize) -> Result<Model, String> {
        let p = self.pieces.get(i).ok_or("there is no such piece")?;
        let coat = Arc::new(self.coat());
        let mut m = Maker::new(i as u32 + 11, 1);
        let size = Vec3::from(p.size);
        m.turned(Vec3::ZERO, turn(), |m| {
            m.scaled(Vec3::ZERO, Vec3::splat(0.01), |m| {
                m.wears = true;
                let circle = matches!(p.on.as_str(), "around" | "muzzle") && p.copies > 1;
                for c in 0..if circle { p.copies } else { 1 } {
                    let a = c as f32 / p.copies as f32 * TAU;
                    m.turned(Vec3::ZERO, Quat::from_rotation_y(a), |m| {
                        // In a circle they stand on the outside, leaning to the front.
                        let (at, rot) = if circle {
                            (
                                Vec3::Z * p.gap,
                                Quat::from_rotation_x(FRAC_PI_2 - p.lean.to_radians()),
                            )
                        } else {
                            (Vec3::ZERO, Quat::IDENTITY)
                        };
                        m.turned(
                            at,
                            rot * Quat::from_rotation_y(if circle {
                                p.turn.to_radians()
                            } else {
                                0.0
                            }),
                            |m| shape(m, &p.shape, size),
                        );
                    });
                }
            })
        });
        let slot = PAINTS.iter().position(|s| s.0 == p.paint).unwrap_or(0);
        m.tris
            .iter_mut()
            .for_each(|t| t.part = coat.code(slot) | t.part & crate::assets::WORN);
        let mut model = finish(m, &p.shape)?;
        let h = model.size * 0.5;
        let c = model.centre;
        wear(
            &mut model,
            &coat,
            [c.z - h.z, c.z + h.z, c.y - h.y, c.y + h.y],
        );
        Ok(model)
    }
    pub fn facts(&self) -> Value {
        let mut v = json!({
            "about": self.about, "shells": self.shells.len(), "own_shape_for": self.bodies.iter().flat_map(|b| b.fits.clone()).collect::<Vec<_>>(), "added_parts": self.places(1.0).len(),
            "moments": self.moments.iter().map(|(n, m)| (n.clone(), json!(m.seconds))).collect::<serde_json::Map<_, _>>(),
        });
        if let (Value::Object(a), Value::Object(b)) = (&mut v, self.coat().facts()) {
            a.extend(b);
        }
        v
    }
}

/// The colours that a weapon is made in before a skin is put over it. Each only stands for its paint.
pub const PLAIN: [u32; 6] = [
    0x40_4040, 0x41_4040, 0x40_4140, 0x40_4041, 0x41_4140, 0x40_4141,
];
pub const BARE: Finish = Finish {
    main: PLAIN[0],
    second: PLAIN[1],
    metal: PLAIN[2],
    dark: PLAIN[3],
    accent: PLAIN[4],
    glow: PLAIN[5],
};

/// Finish a weapon that was made in the colours of `BARE`.
pub fn dress(
    b: Bench,
    name: &str,
    skin: &Skin,
    whole: [f32; 4],
    hands: bool,
) -> Result<Model, String> {
    let (mut m, coat) = (b.m, Arc::new(skin.coat()));
    for t in &mut m.tris {
        t.part = if hands {
            // Gloves only take the accents.
            match PLAIN.iter().position(|c| *c == t.part & 0xff_ffff) {
                Some(s) => {
                    crate::assets::part_code(crate::scene::Material::Polymer, Some(coat.color(s)))
                        | t.part & crate::assets::WORN
                }
                None => t.part,
            }
        } else {
            repaint(t.part, &PLAIN, &coat)
        };
    }
    let mut model = finish(m, name)?;
    if hands {
        super::glove::fine(&mut model);
    } else {
        for v in &mut model.mesh.vertices {
            // The same bits as in `mark`.
            let k = coat.fine((v.part & 1 | v.part >> 7 & 2 | v.part >> 14 & 4) as usize % 6);
            v.uv = v.uv.map(|x| x * k);
        }
        wear(&mut model, &coat, whole);
    }
    Ok(model)
}

/// The outside of a weapon, for finding where parts can sit on it. On the bench, in metres: ahead, up and to the right.
pub struct Hull(Vec<[Vec3; 3]>);

impl Hull {
    pub fn of(model: &Model) -> Self {
        let at = |i: &u32| {
            let p = Vec3::from(model.mesh.vertices[*i as usize].pos) * model.size + model.centre;
            vec3(p.z, p.y, -p.x)
        };
        Self(
            model
                .mesh
                .indices
                .chunks_exact(3)
                .map(|t| [at(&t[0]), at(&t[1]), at(&t[2])])
                .collect(),
        )
    }
    /// Where the outline lies in a slice through x, as (up, right).
    fn slice(&self, x: f32) -> Vec<Vec2> {
        let mut all = vec![];
        for t in &self.0 {
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                if (a.x - x) * (b.x - x) <= 0.0 && a.x != b.x {
                    let p = a.lerp(b, (x - a.x) / (b.x - a.x));
                    all.push(vec2(p.y, p.z));
                }
            }
        }
        all
    }
    /// The place where a part sits, and the way it points.
    pub fn spot(&self, on: &str, x: f32, axis: f32, right: bool) -> (Vec3, Vec3) {
        let s = self.slice(if on == "back" { x + 0.004 } else { x });
        // What is bent doesn't lie around the line to its tip.
        let (low, high) = s
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), p| {
                (l.min(p.x), h.max(p.x))
            });
        let axis = if low <= high && !(low..=high).contains(&axis) {
            (low + high) * 0.5
        } else {
            axis
        };
        let most = |f: &dyn Fn(&Vec2) -> f32| s.iter().map(f).fold(f32::NEG_INFINITY, f32::max);
        let near = |p: &&Vec2| p.y.abs() < 0.02;
        match on {
            "bottom" => {
                let low = s
                    .iter()
                    .filter(near)
                    .map(|p| p.x)
                    .fold(f32::INFINITY, f32::min);
                (
                    vec3(x, if low.is_finite() { low } else { axis }, 0.0),
                    Vec3::NEG_Y,
                )
            }
            "side" => {
                let wide = most(&|p| p.y.abs());
                let wide = if wide.is_finite() { wide } else { 0.0 };
                // Halfway up where it is that wide.
                let all: Vec<f32> = s
                    .iter()
                    .filter(|p| p.y.abs() > wide - 0.002)
                    .map(|p| p.x)
                    .collect();
                let up = if all.is_empty() {
                    axis
                } else {
                    (all.iter().copied().fold(f32::INFINITY, f32::min)
                        + all.iter().copied().fold(f32::NEG_INFINITY, f32::max))
                        * 0.5
                };
                let way = if right { 1.0 } else { -1.0 };
                (vec3(x, up, way * wide), Vec3::Z * way)
            }
            "around" | "muzzle" => (vec3(x, axis, 0.0), Vec3::X),
            "back" => (vec3(x, axis, 0.0), Vec3::NEG_X),
            _ => {
                let high = s
                    .iter()
                    .filter(near)
                    .map(|p| p.x)
                    .fold(f32::NEG_INFINITY, f32::max);
                (
                    vec3(x, if high.is_finite() { high } else { axis }, 0.0),
                    Vec3::Y,
                )
            }
        }
    }
}

fn from_bench(p: Vec3) -> Vec3 {
    vec3(-p.z, p.y, p.x)
}
fn short(v: Vec3) -> [f64; 3] {
    v.to_array().map(super::neat)
}

/// What the script `gun` needs to know about one added part: where its foot is, how it is turned, and where the middle of its model is from there.
pub fn seat(
    skin: &Skin,
    place: &Place,
    hull: &Hull,
    model: &Model,
    muzzle: Vec3,
    back: f32,
) -> Value {
    let p = &skin.pieces[place.piece];
    let fit = place.grown;
    let front = muzzle.z;
    let x = match p.on.as_str() {
        "muzzle" => front + p.lift * 0.01 * fit,
        "back" => back - p.lift * 0.01 * fit,
        _ => front * p.along + place.copy as f32 * p.gap * 0.01 * fit,
    };
    let (mut at, way) = hull.spot(&p.on, x, muzzle.y, place.mirrored);
    if matches!(p.on.as_str(), "top" | "bottom" | "side") {
        at += way * p.lift * 0.01 * fit;
    }
    let lean = if matches!(p.on.as_str(), "around" | "muzzle" | "back") {
        0.0
    } else {
        p.lean.to_radians()
    };
    // Up becomes the way it points. Then it leans back along the barrel, and turns around itself.
    let stand = if way == Vec3::NEG_X {
        Quat::from_rotation_z(FRAC_PI_2)
    } else if way == Vec3::X {
        Quat::from_rotation_z(-FRAC_PI_2)
    } else {
        Quat::from_rotation_arc(Vec3::Y, way)
    };
    let stand = Quat::from_axis_angle(way.cross(Vec3::X).normalize_or_zero(), -lean) * stand;
    let circle = matches!(p.on.as_str(), "around" | "muzzle") && p.copies > 1;
    let rot = stand
        * Quat::from_rotation_y(if circle {
            0.0
        } else {
            p.turn.to_radians() * if place.mirrored { -1.0 } else { 1.0 }
        });
    let rot = turn() * rot * turn().inverse();
    let (y, x, z) = rot.to_euler(EulerRot::YXZ);
    json!({
        "piece": place.piece, "copy": place.copy, "way": if place.mirrored { -1 } else { 1 }, "at": short(from_bench(at)), "turn": short(vec3(x, y, z) * 180.0 / PI), "middle": short(model.centre * fit),
        "folds": matches!(p.on.as_str(), "around" | "muzzle"), "spin": p.spin, "hover": p.hover * 0.01, "kick": p.kick * 0.01,
    })
}

/// Draw a shape so large, from its foot at the origin: long is x, high y and thick z, in centimetres.
pub fn shape(m: &mut Maker, name: &str, size: Vec3) {
    m.scaled(Vec3::ZERO, size, |m| match name {
        "shard" => {
            let ring = |y: f32, r: f32| -> Vec<Vec3> {
                (0..6)
                    .map(|i| {
                        let a = -(i as f32) / 6.0 * TAU;
                        vec3(
                            a.cos() * r * (1.0 + 0.12 * (i % 2) as f32),
                            y + 0.06 * (i % 3) as f32 * (y > 0.3) as u32 as f32,
                            a.sin() * r,
                        )
                    })
                    .collect()
            };
            m.skin(
                &[
                    ring(0.0, 0.22),
                    ring(0.16, 0.48),
                    ring(0.62, 0.40),
                    ring(0.995, 0.03),
                ],
                5.0,
                true,
            );
        }
        "blade" => {
            let n = 18;
            let rows: Vec<Vec<Vec3>> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let (lead, tail) = (
                        0.5 - 0.95 * t.powf(1.7),
                        -0.5 - 0.05 * t + 0.02 * (t * PI).sin(),
                    );
                    let (lead, tail, z) = (
                        lead.max(tail + 0.02),
                        tail,
                        0.5 * (1.0 - t).powf(0.6) + 0.02,
                    );
                    let x = |k: f32| lead + (tail - lead) * k;
                    vec![
                        vec3(x(0.0), t, 0.0),
                        vec3(x(0.45), t, -z),
                        vec3(x(0.85), t, -z * 0.7),
                        vec3(x(1.0), t, 0.0),
                        vec3(x(0.85), t, z * 0.7),
                        vec3(x(0.45), t, z),
                    ]
                })
                .collect();
            m.skin(&rows, 12.0, true);
        }
        "wing" => {
            for i in 0..5 {
                let t = i as f32 / 4.0;
                m.turned(
                    vec3(0.34 - 0.5 * t, 0.0, 0.0),
                    Quat::from_rotation_z(0.12 + t * 0.85),
                    |m| shape(m, "blade", vec3(0.24, 0.98 - 0.42 * t, 0.9 - 0.3 * t)),
                );
            }
        }
        "ring" => {
            m.lathe(
                &[
                    (0.40, 0.0),
                    (0.47, 0.0),
                    (0.5, 0.18),
                    (0.5, 0.82),
                    (0.47, 1.0),
                    (0.40, 1.0),
                    (0.37, 0.8),
                    (0.37, 0.2),
                    (0.40, 0.0),
                ],
                48,
            );
            for i in 0..8 {
                m.turned(
                    Vec3::ZERO,
                    Quat::from_rotation_y(i as f32 / 8.0 * TAU),
                    |m| m.block(vec3(0.0, 0.5, 0.5), vec3(0.085, 0.66, 0.05), 0.012),
                );
            }
        }
        "halo" => {
            m.lathe(
                &[
                    (0.465, 0.0),
                    (0.495, 0.0),
                    (0.5, 0.5),
                    (0.495, 1.0),
                    (0.465, 1.0),
                    (0.46, 0.5),
                    (0.465, 0.0),
                ],
                72,
            );
            for i in 0..24 {
                let long = if i % 6 == 0 {
                    0.075
                } else if i % 2 == 0 {
                    0.04
                } else {
                    0.022
                };
                m.turned(
                    Vec3::ZERO,
                    Quat::from_rotation_y(i as f32 / 24.0 * TAU),
                    |m| {
                        m.block(
                            vec3(0.0, 0.5, 0.462 - long * 0.5),
                            vec3(0.012, 0.7, long),
                            0.002,
                        )
                    },
                );
            }
        }
        "arc" => {
            let rows: Vec<Vec<Vec3>> = (0..=20)
                .map(|i| {
                    let a = (i as f32 / 20.0 - 0.5) * TAU * 0.31;
                    let at = |r: f32, y: f32| vec3(a.sin() * r, y, a.cos() * r);
                    let e = 0.06 * (((i as f32 / 20.0 - 0.5).abs() - 0.42) / 0.08).max(0.0);
                    vec![
                        at(0.5 - e, 0.2),
                        at(0.5 - e, 0.8),
                        at(0.47 - e, 1.0),
                        at(0.40 + e, 1.0),
                        at(0.37 + e, 0.8),
                        at(0.37 + e, 0.2),
                        at(0.40 + e, 0.0),
                        at(0.47 - e, 0.0),
                    ]
                })
                .collect();
            m.skin(&rows, 30.0, true);
        }
        "orb" => m.lump(Vec3::Y * 0.5, Vec3::splat(0.5), 3, 0.0, false),
        "planet" => {
            m.lump(Vec3::Y * 0.5, Vec3::splat(0.3), 3, 0.0, false);
            m.turned(Vec3::Y * 0.5, Quat::from_rotation_z(0.42), |m| {
                m.lathe(
                    &[
                        (0.38, 0.0),
                        (0.4, -0.012),
                        (0.5, 0.0),
                        (0.4, 0.012),
                        (0.38, 0.0),
                    ],
                    40,
                )
            });
        }
        "gem" => {
            let ring = |y: f32, r: f32, shift: f32| -> Vec<Vec3> {
                (0..8)
                    .map(|i| {
                        let a = -(i as f32 + shift) / 8.0 * TAU;
                        vec3(a.cos() * r, y, a.sin() * r)
                    })
                    .collect()
            };
            m.skin(
                &[
                    ring(0.0, 0.02, 0.0),
                    ring(0.55, 0.5, 0.0),
                    ring(0.66, 0.5, 0.0),
                    ring(0.88, 0.36, 0.5),
                    ring(1.0, 0.22, 0.0),
                ],
                4.0,
                true,
            );
        }
        "horn" => {
            let path: Vec<(Vec3, f32)> = (0..=18)
                .map(|i| {
                    let t = i as f32 / 18.0;
                    (
                        vec3(0.28 - 0.75 * t * t, t, 0.0),
                        0.22 * (1.0 - t).powf(0.75) * (1.0 + 0.07 * (t * 60.0).sin()) + 0.004,
                    )
                })
                .collect();
            m.tube(&path, 14);
        }
        "plate" => m.turned(Vec3::ZERO, Quat::IDENTITY, |m| {
            m.carved(
                &rounded(&[
                    (-0.5, 0.0, 0.04),
                    (0.32, 0.0, 0.04),
                    (0.5, 0.35, 0.04),
                    (0.5, 0.8, 0.04),
                    (0.38, 1.0, 0.04),
                    (-0.3, 1.0, 0.04),
                    (-0.5, 0.7, 0.04),
                ]),
                &[],
                Vec3::ZERO,
                1.0,
                0.08,
                2,
            )
        }),
        "star" => {
            let p: Vec<Vec2> = (0..10)
                .map(|i| {
                    let a = FRAC_PI_2 + i as f32 / 10.0 * TAU;
                    vec2(a.cos(), a.sin()) * if i % 2 == 0 { 0.5 } else { 0.235 } + Vec2::Y * 0.5
                })
                .collect();
            m.carved(
                &rounded(&p.iter().map(|p| (p.x, p.y, 0.05)).collect::<Vec<_>>()),
                &[],
                Vec3::ZERO,
                1.0,
                0.09,
                4,
            );
        }
        "heart" => {
            let p: Vec<Vec2> = (0..44)
                .map(|i| {
                    let a = i as f32 / 44.0 * TAU;
                    vec2(
                        -(a.sin().powi(3)) * 0.5,
                        (13.0 * a.cos()
                            - 5.0 * (2.0 * a).cos()
                            - 2.0 * (3.0 * a).cos()
                            - (4.0 * a).cos()
                            + 17.0)
                            / 29.5,
                    )
                })
                .collect();
            m.carved(&p, &[], Vec3::ZERO, 1.0, 0.1, 4);
        }
        "moon" => {
            let out = (0..=24).map(|i| {
                let a = 0.9 + i as f32 / 24.0 * (TAU - 1.8);
                vec2(a.cos(), a.sin()) * 0.5
            });
            let inner = (0..=20).rev().map(|i| {
                let a = 1.35 + i as f32 / 20.0 * (TAU - 2.7);
                vec2(0.19, 0.0) + vec2(a.cos(), a.sin()) * 0.40
            });
            let p: Vec<Vec2> = out.chain(inner).map(|p| p + Vec2::Y * 0.5).collect();
            m.carved(&p, &[], Vec3::ZERO, 1.0, 0.05, 3);
        }
        "bolt" => m.carved(
            &rounded(&[
                (-0.12, 0.0, 0.01),
                (0.42, 0.56, 0.02),
                (0.08, 0.56, 0.02),
                (0.34, 1.0, 0.02),
                (-0.18, 1.0, 0.02),
                (-0.42, 0.42, 0.02),
                (-0.06, 0.42, 0.02),
            ]),
            &[],
            Vec3::ZERO,
            1.0,
            0.05,
            2,
        ),
        "leaf" | "petal" => {
            let hollow = if name == "leaf" { -0.35 } else { 0.9 };
            let n = 16;
            let rows: Vec<Vec<Vec3>> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let wide = 0.5
                        * if name == "leaf" {
                            (t * PI).sin().powf(0.75) * (1.0 - 0.25 * t) + 0.02
                        } else {
                            curve(
                                &[
                                    (0.0, 0.14),
                                    (0.35, 0.72),
                                    (0.7, 1.0),
                                    (0.9, 0.8),
                                    (1.0, 0.1),
                                ],
                                t,
                            )
                        };
                    let bend = 0.5 * (t * 1.9).sin();
                    let at =
                        |k: f32, out: f32| vec3(wide * k, t, bend + hollow * k * k * wide + out);
                    vec![
                        at(-1.0, 0.0),
                        at(-0.5, -0.05),
                        at(0.0, -0.07),
                        at(0.5, -0.05),
                        at(1.0, 0.0),
                        at(0.5, 0.05),
                        at(0.0, 0.07),
                        at(-0.5, 0.05),
                    ]
                    .into_iter()
                    .rev()
                    .collect()
                })
                .collect();
            m.skin(&rows, 50.0, true);
        }
        "flame" => {
            let path: Vec<(Vec3, f32)> = (0..=22)
                .map(|i| {
                    let t = i as f32 / 22.0;
                    (
                        vec3(0.16 * (t * 7.0).sin() * t, t, 0.0),
                        0.42 * curve(
                            &[
                                (0.0, 0.3),
                                (0.12, 0.8),
                                (0.28, 1.0),
                                (0.55, 0.62),
                                (0.8, 0.26),
                                (1.0, 0.01),
                            ],
                            t,
                        ),
                    )
                })
                .collect();
            m.tube(&path, 16);
        }
        "cone" => m.lathe(
            &[
                (0.0, 0.0),
                (0.44, 0.0),
                (0.5, 0.05),
                (0.48, 0.12),
                (0.07, 0.95),
                (0.0, 1.0),
            ],
            32,
        ),
        "tube" => m.lathe(
            &[
                (0.0, 0.0),
                (0.44, 0.0),
                (0.5, 0.06),
                (0.5, 0.94),
                (0.44, 1.0),
                (0.0, 1.0),
            ],
            32,
        ),
        "drop" => {
            let p: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (
                        0.5 * curve(
                            &[
                                (0.0, 0.0),
                                (0.06, 0.52),
                                (0.2, 0.9),
                                (0.36, 1.0),
                                (0.6, 0.66),
                                (0.85, 0.22),
                                (1.0, 0.0),
                            ],
                            t,
                        ),
                        t,
                    )
                })
                .collect();
            m.lathe(&p, 28);
        }
        _ => m.block(Vec3::Y * 0.5, Vec3::ONE, 0.1),
    });
}

/// How large added parts are on a weapon, compared with a rifle.
pub fn fit(muzzle: f32) -> f32 {
    (muzzle / 0.56).clamp(0.2, 1.4).powf(0.6)
}

/// What the script gets of a skin.
pub fn for_script(skin: &Skin) -> Value {
    json!({ "moments": skin.moments, "effects": skin.effects, "shot": skin.shot, "banner": skin.banner, "stamp": stamp(skin) })
}
/// A number that stands for its shape, to see whether a scene was made with other ones.
fn stamp(skin: &Skin) -> u64 {
    serde_json::to_string(&(&skin.pieces, &skin.shells, &skin.bodies, skin.calm))
        .unwrap_or_default()
        .bytes()
        .fold(0xcbf2_9ce4, |h: u64, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0193) & 0xffff_ffff
        })
}

/// How long a moment lasts, also when the skin leaves it as it usually is.
pub fn length(skin: &Skin, moment: &str) -> f32 {
    let usual = match moment {
        "draw" => 0.8,
        "look" => 3.4,
        "reload" => 2.3,
        _ => 0.6,
    };
    let all = &skin.moments;
    all.get(moment)
        .or(all.get("down").filter(|_| moment == "last"))
        .map_or(usual, |m| m.seconds)
}

pub fn guide() -> String {
    let list = |all: &[(&str, &str)]| {
        all.iter()
            .map(|(n, a)| format!("    {n:<8} {a}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "A skin is a file skins/NAME.json and fits every weapon: colours and patterns that move, parts that are added and move by themselves, and its own movement,
effects and sounds for everything that the player does. write_skin makes one, change_skin changes parts of it, and preview_skin shows several moments of it in the
player's hands. Look at that after every change. Start from the closest one in list_skins: read_skin shows how it is made, and change_skin with save_as makes a new one of it.
To give it to the player: {{\"op\": \"weapons\", \"list\": [\"rifle\", {{\"name\": \"knife\", \"skin\": \"paper-crane\"}}], \"skin\": \"night-orrery\", \"charm\": \"little-ghost\"}}.
A weapon to look at or pick up has the model arms/rifle/SKIN. A scene that uses a skin follows its changes by itself.

  {{\"about\": \"..\", \"paints\": {{..}}, \"layers\": [..], \"bodies\": [..], \"shells\": [..], \"calm\": true, \"pieces\": [..], \"moments\": {{..}}, \"effects\": {{\"muzzle\": \"..\", \"tracer\": \"..\", \"impact\": \"..\"}}, \"shot\": \"\", \"banner\": \"tally\"}}
{}

{}
{}
  pieces       added parts, up to {MAX_PIECES} with all copies, and those on the side count twice:
    {{\"shape\": \"shard\", \"paint\": \"accent\", \"on\": \"top\", \"along\": 0.5, \"size\": [1.2, 3, 1.2], \"lean\": 30, \"copies\": 4, \"gap\": 2}}
    along    0 at the grip, 1 at the muzzle
    size     in centimetres: along the barrel, away from the weapon, and thick
    lift     centimetres away from the surface. lean: degrees back towards the player. turn: around the way it points
    copies   1 to 12, with gap from one to the next, each smaller by shrink. Around the barrel gap is how far they are from its middle
    spin     degrees a second all the time. hover: floats up and down. kick: jumps out with every shot
  where a part sits (on)
{}
  shapes
{}
  moments      {{\"look\": {{\"seconds\": 4, \"weapon\": [KEYS], \"body\": [KEYS], \"magazine\": [KEYS], \"action\": [KEYS], \"left\": [KEYS], \"pieces\": {{\"0\": [KEYS], \"all\": [KEYS]}},
                 \"stagger\": 0.05, \"light\": [[0, 0], [1, 3], [4, 0]], \"reveal\": [[0, 0], [1, 1]], \"cues\": [..]}}}}
{}
    KEYS     [{{\"at\": 0}}, {{\"at\": 0.6, \"move\": [-9, 7, 3], \"turn\": [10, 62, 14], \"size\": 1}}, {{\"at\": 4}}]: seconds, centimetres to the right, up and ahead, degrees, and
             size from 0 to 5. In between it moves smoothly. What isn't named is 0, and size 1. Begin and end at rest, so that nothing jumps
    weapon   the weapon with the hands. turn is up, to the left and tilted. body is the weapon without the hands, for spins, around \"grip\", \"ring\" or another point
    left     the left hand, away from where it holds the weapon, turning in its palm. In reload let it take the magazine along: same times, same ways
    pieces   by their number in `pieces` from 0, or all. move goes along the way each points, turn [0, 360, 0] spins it once around that, and stagger lets each copy begin later
    light    how much brighter the patterns shine, 0 to 4. reveal lets the skin appear from the grip to the muzzle, 0 to 1
    cues     {{\"at\": 1.2, \"effect\": \"ember-vein-burst\", \"place\": \"muzzle\", \"size\": 0.3}} or {{\"at\": 0.3, \"sound\": \"reload-out\", \"volume\": 0.6, \"pitch\": 1}}.
             place: muzzle, magazine, sight, grip, eject, or there for whoever was hit
    A moment that is left out is as with every weapon. With cues in reload the usual sounds of loading are left out, so name them
  banner       what is shown for a knock-out: the badges NAME-1 to NAME-5 for that many in a row, NAME-head and NAME-last, or one badge NAME. badge_guide tells how to make them

ADVICE
  One clear idea, told by everything: the patterns, the parts, how they move, the effects and the banner. Calm at rest, rich in the moments.
  Good lengths: taking out 1 to 1.6 s, looking 3 to 6 s, loading as long as it takes, last 2.5 to 4 s. Something should happen about every half second.
  Dark surfaces with bright thin patterns read best. Keep glow below about 8, and parts out of the line of sight: on top they stay below 4 cm.
  The look moment should show the side of the weapon: turn around [10, 62, 14]. Check that the ends of the arms stay out of the picture.
  Effects at the weapon are seen from 40 cm away, so size 0.2 to 0.6 is enough. The one for the last knock-out may be 2 to 4.
  Design something of your own. Never copy a skin of a game.",
        Coat::explain(), super::body::guide(), super::shell::guide(), list(&SPOTS), list(&SHAPES), list(&MOMENTS)
    )
}

/// A colour that stands for a skin in lists.
pub fn colors(skin: &Skin) -> [Rgb; 3] {
    let c = skin.coat();
    let bright = skin
        .layers
        .iter()
        .max_by(|a, b| a.glow.total_cmp(&b.glow))
        .map_or(c.color(5), |l| l.color);
    [c.color(0), bright, c.color(4)]
}

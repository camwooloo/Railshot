//! Weapons and gadgets for games that want them, made in code as original designs. They are models named `arms/NAME/FINISH`
//! and stand apart from the building blocks, so that no other kind of game ever meets them.
//!
//! Metres, Y up, and the muzzle looks towards +Z, like the front of a block. The origin is in the palm of the hand that holds the grip.
//! What moves is also there alone, in the same place: `arms/NAME-body`, `-magazine`, `-action`, `-hands` and `-left`, the left hand.
//! `arms/points.json` tells where the muzzle, the sights and the hands are. They only look like something: none has real measures or an inside.

pub mod body;
pub mod carve;
pub mod charm;
mod forge;
mod glove;
mod guns;
mod parts;
pub mod shell;
pub mod show;
pub mod skin;
mod things;
pub mod tools;

use crate::assets::Model;
use crate::kit::slab::{band, rounded};
use crate::kit::{Maker, finish};
use crate::scene::{Material, Object, Scene, Shape};
use glam::{Quat, Vec2, Vec3, vec3};
use serde_json::{Value, json};
use std::f32::consts::FRAC_PI_2;

pub const PREFIX: &str = "arms/";
/// Every point by name, for games and other loaders. Made by `table`, and a test compares them.
pub const POINTS: &str = include_str!("arms/points.json");

pub struct Arm {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    make: fn(&mut Bench),
}

const fn arm(
    name: &'static str,
    group: &'static str,
    about: &'static str,
    make: fn(&mut Bench),
) -> Arm {
    Arm {
        name,
        group,
        about,
        make,
    }
}

impl Arm {
    /// Is it swung, and never loaded?
    pub fn blade(&self) -> bool {
        matches!(
            self.name,
            "knife" | "claw-knife" | "fold-knife" | "short-sword" | "hatchet"
        )
    }
}

impl PartialEq for Arm {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}
impl Arm {
    pub fn model(&self) -> String {
        format!("{PREFIX}{}/1", self.name)
    }
    /// Gadgets lie in the world instead.
    pub fn can_be_held(&self) -> bool {
        self.group != "gadget"
    }
}

pub const ALL: &[Arm] = &[
    arm(
        "pistol",
        "sidearm",
        "Small pistol that everyone starts with",
        guns::pistol,
    ),
    arm(
        "heavy-pistol",
        "sidearm",
        "Large revolver with a slow, strong shot",
        guns::heavy_pistol,
    ),
    arm(
        "machine-pistol",
        "sidearm",
        "Pistol that fires in a stream, with a long magazine and a folding stock",
        guns::machine_pistol,
    ),
    arm(
        "smg",
        "close",
        "Compact submachine gun with a round barrel cover",
        guns::smg,
    ),
    arm(
        "shotgun",
        "close",
        "Pump shotgun with a wooden fore-end",
        guns::shotgun,
    ),
    arm(
        "carbine",
        "rifle",
        "Light rifle with a skeleton stock, quick in the hand",
        guns::carbine,
    ),
    arm(
        "rifle",
        "rifle",
        "Full rifle with a red dot sight, the one for everything",
        guns::rifle,
    ),
    arm(
        "marksman-rifle",
        "precision",
        "Long rifle for single shots, with a small scope",
        guns::marksman_rifle,
    ),
    arm(
        "sniper-rifle",
        "precision",
        "Heavy bolt-action rifle with a large scope",
        guns::sniper_rifle,
    ),
    arm(
        "machine-gun",
        "heavy",
        "Machine gun with a drum, a carrying handle and a folded stand",
        guns::machine_gun,
    ),
    arm(
        "knife",
        "close",
        "Curved knife with a ring at the end of its handle",
        things::knife,
    ),
    arm(
        "claw-knife",
        "close",
        "Short blade, bent like a claw, with its edge on the inside",
        things::claw_knife,
    ),
    arm(
        "fold-knife",
        "close",
        "Knife with a handle in two halves that swing around the blade",
        things::fold_knife,
    ),
    arm(
        "short-sword",
        "close",
        "Long straight blade with a round guard and a wrapped handle",
        things::short_sword,
    ),
    arm(
        "hatchet",
        "close",
        "Light axe with a broad edge and a point behind it",
        things::hatchet,
    ),
    arm(
        "smoke",
        "gadget",
        "Canister that makes a wall of smoke",
        things::smoke,
    ),
    arm(
        "flash",
        "gadget",
        "Small ball with a bright core that blinds",
        things::flash,
    ),
    arm(
        "charge",
        "gadget",
        "The device that one side plants and the other one stops. Stands on the ground, 0.6 m high",
        things::charge,
    ),
];

/// Finishes in order. Higher numbers begin again.
pub const FINISHES: [&str; 5] = ["Field", "Ivory", "Forest", "Night", "Ember"];

/// What of a weapon is made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    Body,
    Magazine,
    Action,
    Hands,
    /// The left one, which also takes the magazine.
    Left,
}
const PARTS: [(&str, Part); 5] = [
    ("-body", Part::Body),
    ("-magazine", Part::Magazine),
    ("-action", Part::Action),
    ("-hands", Part::Hands),
    ("-left", Part::Left),
];

pub fn is(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// The weapon with this short name, and the part that is meant when it ends in one.
fn find(short: &str) -> Option<(&'static Arm, Option<Part>)> {
    if let Some(a) = ALL.iter().find(|a| a.name == short) {
        return Some((a, None));
    }
    PARTS.iter().find_map(|(end, part)| {
        ALL.iter()
            .find(|a| Some(a.name) == short.strip_suffix(end))
            .map(|a| (a, Some(*part)))
    })
}

/// The full name of what `arms/smg` or `arms/smg/2` means, so that the finish can be left out.
pub fn full_name(name: &str, finish: u64) -> String {
    if name.matches('/').count() == 1 {
        format!("{name}/{finish}")
    } else {
        name.into()
    }
}

/// `arms/rifle/2` in one of the finishes, or `arms/rifle/night-orrery` in a skin.
pub fn make(name: &str, root: &std::path::Path) -> Result<Model, String> {
    let (short, number) = split(name)?;
    if let Some(i) = short.strip_prefix(PIECE) {
        return crate::kept::load::<skin::Skin>(root, number)?.piece(
            i.parse()
                .map_err(|_| format!("'{name}' is no part of a skin"))?,
        );
    }
    if short == charm::MODEL {
        return crate::kept::load::<charm::Charm>(root, number)?.make();
    }
    let (arm, part) = find(short).ok_or_else(|| {
        format!(
            "there is no weapon called '{short}'. There are: {}",
            ALL.iter().map(|a| a.name).collect::<Vec<_>>().join(", ")
        )
    })?;
    let skin = match number.parse::<u32>() {
        Ok(1..=999) => None,
        Ok(_) => {
            return Err(format!(
                "'{name}': the finish must be a number from 1 to 999, or the name of a skin"
            ));
        }
        Err(_) => Some(crate::kept::load::<skin::Skin>(root, number)?),
    };
    let own = skin.as_ref().and_then(|s| {
        s.bodies
            .iter()
            .find(|b| b.fits.iter().any(|n| n == arm.name))
    });
    let at = &points()[arm.name];
    let of = |name: &str, i: usize| at[name][i].as_f64().map(|v| v as f32);
    let (front, high) = (
        of("muzzle", 2).or(of("tip", 2)).unwrap_or(0.2),
        of("muzzle", 1).or(of("tip", 1)).unwrap_or(0.0),
    );
    let gone = own.map(|o| body::Gone {
        areas: o.without.clone(),
        magazine: of("magazine", 2).unwrap_or(0.0) * 100.0,
        muzzle: front * 100.0,
        axis: high * 100.0,
        blade: arm.blade(),
    });
    let mut b = build(
        arm,
        part,
        number.parse().unwrap_or(1),
        skin.as_ref().map(|s| s.calm),
        gone,
    );
    if let Some(own) = own {
        b.gone = None;
        // A part alone doesn't know how far back the whole reaches.
        let back = if part.is_none_or(|p| p == Part::Body) {
            b.back
        } else {
            build(arm, Some(Part::Body), 1, None, None).back
        };
        body::add(
            &mut b,
            own,
            body::Fit::new(
                &own.like,
                [
                    back,
                    of("magazine", 2).unwrap_or(0.0) * 100.0,
                    front * 100.0,
                    high * 100.0,
                ],
            ),
        );
    }
    if b.m.tris.is_empty() {
        return Err(format!("'{}' has no part of its own called that", arm.name));
    }
    match &skin {
        Some(s) => {
            if part.is_none_or(|p| p == Part::Body) {
                let shells = own.map_or(&s.shells, |o| &o.shells);
                shell::cover(
                    &mut b,
                    shells,
                    glam::vec2(front, high) * 100.0,
                    arm.blade(),
                    skin::fit(front),
                );
            }
            skin::dress(
                b,
                short,
                s,
                [
                    -0.12 * (front / 0.2).min(2.0),
                    front,
                    -0.1,
                    of("eye", 1).unwrap_or(0.08),
                ],
                matches!(part, Some(Part::Hands | Part::Left)),
            )
        }
        None if matches!(part, Some(Part::Hands | Part::Left)) => {
            let mut model = finish(b.m, short)?;
            glove::fine(&mut model);
            Ok(model)
        }
        None => finish(b.m, short),
    }
}

const PIECE: &str = "piece-";

/// A weapon and its finish or skin.
fn split(name: &str) -> Result<(&str, &str), String> {
    let rest = name.strip_prefix(PREFIX).ok_or("not a weapon")?;
    Ok(rest.split_once('/').unwrap_or((rest, "1")))
}
/// The skin that a model wears.
pub fn skin_of(name: &str) -> Option<&str> {
    split(name)
        .ok()
        .filter(|s| s.0 != charm::MODEL)
        .map(|s| s.1)
        .filter(|s| s.parse::<u32>().is_err())
}

fn build(
    arm: &Arm,
    part: Option<Part>,
    number: u32,
    bare: Option<bool>,
    gone: Option<body::Gone>,
) -> Bench {
    let mut b = Bench {
        m: Maker::new(
            arm.name
                .bytes()
                .fold(7, |h: u32, c| h.wrapping_mul(31) ^ c as u32),
            number,
        ),
        calm: bare == Some(true),
        gone,
        back: f32::INFINITY,
        f: if bare.is_some() {
            skin::BARE
        } else {
            Finish::of(number)
        },
        want: part,
        now: Part::Body,
        points: vec![],
    };
    (arm.make)(&mut b);
    b
}

/// Where things are on every weapon, as `arms/points.json` has it.
#[cfg(test)]
pub fn table() -> Value {
    let all = ALL.iter().map(|a| {
        let b = build(a, None, 1, None, None);
        let parts: Vec<&str> = PARTS
            .iter()
            .filter(|(_, p)| !build(a, Some(*p), 1, None, None).m.tris.is_empty())
            .map(|(n, _)| &n[1..])
            .collect();
        let mut one = json!({ "group": a.group, "about": a.about, "parts": parts });
        for (name, v) in b.points {
            one[name] = v;
        }
        (a.name.to_string(), one)
    });
    Value::Object(all.collect())
}

/// Every weapon and its points, for AI tools and scripts.
pub fn list() -> Value {
    json!({
        "weapons": points(),
        "what": ALL.iter().map(|a| json!(format!("{}: {}", a.name, a.about))).collect::<Vec<_>>(),
        "finishes": FINISHES,
        "how": "Place one with {\"op\": \"place\", \"block\": \"arms/rifle\", \"variant\": 2, \"at\": [0, 1, 0]}, or give an object the model arms/rifle/2. \
            The variant is the finish. arms/rifle-body, -magazine, -action, -hands and -left (the left hand) are its parts alone. Points are metres from the origin, with the muzzle towards +Z. \
            To let the player hold and fire them in first person: {\"op\": \"weapons\", \"list\": [\"rifle\", \"pistol\", \"knife\"], \"finish\": 1}. An entry may also be \
            {\"name\": \"rifle\", \"finish\": 3, \"damage\": 40} with the settings of the ready-made script gun. An empty list takes them away again. \
            \
            A skin gives it moving patterns, parts and its own movement and effects: \"skin\": \"night-orrery\", for all or in one entry. list_skins names them. \
            \"charm\": \"little-ghost\" hangs something on it (list_skins with kind charm), \"banner\": \"tally\" shows badges for knock-outs (or none), and \"voice\": \"pocket-robot\" speaks (kind voice). \
            For something to shoot at, give the block tac-target or tac-target-round the script target, or add enemies",
    })
}

/// The script that lets the player hold them.
pub const SCRIPT: &str = "gun";

pub(crate) fn points() -> &'static Value {
    static ALL: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(|| serde_json::from_str(POINTS).unwrap_or_default());
    &ALL
}

/// What the change `weapons` asks for: each name with its finish and settings.
fn wanted(op: &Value) -> Result<Vec<(&'static Arm, String, Value)>, String> {
    let list = op["list"]
        .as_array()
        .ok_or("'list' must be a list of weapons, such as [\"rifle\", \"pistol\"]")?;
    if list.len() > 9 {
        return Err("the player can carry 9 weapons at most".into());
    }
    list.iter()
        .map(|w| {
            let name = w
                .as_str()
                .or(w["name"].as_str())
                .ok_or("every weapon in 'list' needs a name")?;
            let name = name.strip_prefix(PREFIX).unwrap_or(name);
            let arm = ALL
                .iter()
                .find(|a| a.name == name && a.group != "gadget")
                .ok_or_else(|| {
                    format!(
                        "there is no weapon called '{name}' to hold. There are: {}",
                        ALL.iter()
                            .filter(|a| a.group != "gadget")
                            .map(|a| a.name)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })?;
            let number = w["finish"]
                .as_u64()
                .or(op["finish"].as_u64())
                .unwrap_or(1)
                .clamp(1, 999)
                .to_string();
            let skin = if w["finish"].is_null() || w["skin"].is_string() {
                w.get("skin").unwrap_or(&op["skin"]).as_str()
            } else {
                None
            };
            Ok((
                arm,
                skin.filter(|s| !s.is_empty())
                    .map_or(number, str::to_string),
                if w.is_object() { w.clone() } else { json!({}) },
            ))
        })
        .collect()
}

fn parts_of(arm: &Arm) -> impl Iterator<Item = &'static str> {
    points()[arm.name]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// The models that the change `weapons` needs.
pub fn models_of(op: &Value) -> Vec<String> {
    let charms = wanted(op)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(_, _, w)| charm_of(op, &w));
    let charms: Vec<String> = charms.map(|c| charm::model_name(&c)).collect();
    wanted(op)
        .unwrap_or_default()
        .iter()
        .flat_map(|(a, f, _)| parts_of(a).map(move |p| format!("{PREFIX}{}-{p}/{f}", a.name)))
        .chain(charms)
        .collect()
}

/// The charm that a weapon in the list carries, its own or the one for all.
fn charm_of(op: &Value, weapon: &Value) -> Option<String> {
    weapon
        .get("charm")
        .unwrap_or(&op["charm"])
        .as_str()
        .filter(|c| !c.is_empty())
        .map(str::to_string)
}

fn carried(scene: &Scene) -> impl Iterator<Item = &Value> {
    scene
        .objects
        .iter()
        .filter(|o| o.script.as_deref() == Some(SCRIPT))
        .filter_map(|o| o.data.get("weapons")?.as_array())
        .flatten()
}

/// The names of what the player carries in this scene.
pub fn held(scene: &Scene) -> Vec<String> {
    carried(scene)
        .filter_map(|w| Some(w["name"].as_str()?.to_string()))
        .collect()
}

/// What the change `weapons` adds to each.
const MADE: [&str; 5] = ["parts", "points", "pieces", "show", "hanging"];

/// The change `weapons` for what the player carries now with one more, or without one. All keep their settings.
pub fn with(scene: &Scene, arm: &Arm, on: bool) -> Value {
    let mut op = again(scene);
    if let Some(list) = op["list"].as_array_mut() {
        list.retain(|w| w["name"] != arm.name);
        if on {
            list.push(json!({ "name": arm.name }));
        }
    }
    op
}

/// The change `weapons` that gives the player what is carried now, with all settings.
pub fn again(scene: &Scene) -> Value {
    let mut list: Vec<Value> = carried(scene).cloned().collect();
    for w in list.iter_mut().filter_map(Value::as_object_mut) {
        MADE.iter().for_each(|made| drop(w.remove(*made)));
    }
    let mut op = json!({ "op": "weapons", "list": list });
    for o in scene
        .objects
        .iter()
        .filter(|o| o.script.as_deref() == Some(SCRIPT))
    {
        for (k, v) in o.data.iter().filter(|(k, _)| *k != "weapons") {
            op[k] = v.clone();
        }
    }
    op
}

/// Something carried was made with an older version of its skin.
pub fn is_old(scene: &Scene, library: &crate::assets::Library) -> bool {
    carried(scene).any(|w| {
        library
            .skins
            .iter()
            .find(|s| w["skin"] == s.0)
            .is_some_and(|s| w["show"] != skin::for_script(&s.1))
    })
}

/// The change `weapons`: what the player holds. It takes the place of what was there before.
pub fn change(
    scene: &mut Scene,
    op: &Value,
    library: &crate::assets::Library,
) -> Result<Value, String> {
    let wanted = wanted(op)?;
    let old: Vec<u32> = scene
        .objects
        .iter()
        .filter(|o| o.script.as_deref() == Some(SCRIPT))
        .flat_map(|o| {
            let parts = o
                .data
                .get("weapons")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .flat_map(|w| {
                    w["parts"]
                        .as_object()
                        .into_iter()
                        .flat_map(|p| p.values())
                        .chain(w["pieces"].as_array().into_iter().flatten())
                        .chain([&w["hanging"]])
                });
            parts
                .filter_map(|p| p["id"].as_u64())
                .map(|i| i as u32)
                .chain([o.id])
                .collect::<Vec<_>>()
        })
        .collect();
    scene.objects.retain(|o| !old.contains(&o.id));
    if wanted.is_empty() {
        return Ok(json!({ "weapons": [] }));
    }
    // They wait unseen where the player starts.
    let at = Vec3::from(scene.spawn) + Vec3::Y;
    let mut all = vec![];
    for (arm, finish, settings) in &wanted {
        let mut parts = serde_json::Map::new();
        for p in parts_of(arm) {
            let model = format!("{PREFIX}{}-{p}/{finish}", arm.name);
            let m = &library.models[library
                .find(&model)
                .ok_or_else(|| format!("'{model}' could not be made"))?]
            .1;
            let id = scene.add(Object {
                name: format!("{} {p}", arm.name),
                shape: Shape::Model,
                model: Some(model),
                size: m.size.to_array(),
                position: at.to_array(),
                solid: false,
                visible: false,
                locked: true,
                ..Default::default()
            });
            parts.insert(
                p.into(),
                json!({ "id": id, "centre": m.centre.to_array().map(neat) }),
            );
        }
        let mut one = settings.clone();
        one["name"] = json!(arm.name);
        let skin = library.skins.iter().find(|s| s.0 == *finish).map(|s| &s.1);
        one["finish"] = finish.parse::<u32>().map_or(Value::Null, |f| json!(f));
        one["skin"] = skin.map_or(Value::Null, |_| json!(finish));
        one.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        one["parts"] = json!(parts);
        let places: serde_json::Map<String, Value> = points()[arm.name]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| {
                v.as_array()
                    .is_some_and(|l| l.len() == 3 && l[0].is_number())
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let of = |n: &str| {
            places
                .get(n)
                .map(|v| Vec3::from([0, 1, 2].map(|i| v[i].as_f64().unwrap_or(0.0) as f32)))
        };
        let front = of("muzzle").or(of("tip")).unwrap_or(Vec3::Z * 0.2);
        if let Some(s) = skin {
            let m = &library.models[library
                .find(&format!("{PREFIX}{}-body/{finish}", arm.name))
                .ok_or("the weapon could not be made")?]
            .1;
            let (hull, back) = (skin::Hull::of(m), m.centre.z - m.size.z * 0.5);
            let mut pieces = vec![];
            for p in s.places(skin::fit(front.z)) {
                let model = format!("{PREFIX}{PIECE}{}/{finish}", p.piece);
                let m = &library.models[library
                    .find(&model)
                    .ok_or_else(|| format!("'{model}' could not be made"))?]
                .1;
                let id = scene.add(Object {
                    name: format!("{} part", arm.name),
                    shape: Shape::Model,
                    model: Some(model),
                    size: (m.size * p.grown).max(Vec3::splat(0.005)).to_array(),
                    position: at.to_array(),
                    solid: false,
                    visible: false,
                    locked: true,
                    glow: 1.0,
                    ..Default::default()
                });
                let mut seat = skin::seat(s, &p, &hull, m, front, back);
                seat["id"] = json!(id);
                pieces.push(seat);
            }
            one["pieces"] = json!(pieces);
            one["show"] = skin::for_script(s);
        }
        if let Some(c) = charm_of(op, settings) {
            let model = charm::model_name(&c);
            let m = &library.models[library
                .find(&model)
                .ok_or_else(|| format!("'{model}' could not be made"))?]
            .1;
            let body = &library.models[library
                .find(&format!("{PREFIX}{}-body/{finish}", arm.name))
                .ok_or("the weapon could not be made")?]
            .1;
            // On the left side, which the player sees, a little behind the front of the grip.
            let (spot, _) = skin::Hull::of(body).spot(
                "side",
                if arm.blade() {
                    -0.045
                } else {
                    0.03 + front.z * 0.08
                },
                0.05,
                false,
            );
            let id = scene.add(Object {
                name: format!("{} charm", arm.name),
                shape: Shape::Model,
                model: Some(model),
                size: m.size.to_array(),
                position: at.to_array(),
                solid: false,
                visible: false,
                locked: true,
                ..Default::default()
            });
            one["charm"] = json!(c);
            one["hanging"] = json!({ "id": id, "at": [neat(-spot.z + 0.002), neat(spot.y), neat(spot.x)], "middle": m.centre.to_array().map(neat), "long": neat(m.size.y * 0.55) });
        }
        one["points"] = json!(places);
        all.push(one);
    }
    let mut data: std::collections::BTreeMap<String, Value> =
        [("weapons".to_string(), json!(all))].into();
    for k in [
        "endless",
        "spare",
        "reload_key",
        "next_key",
        "look_key",
        "banner",
        "voice",
    ] {
        if !op[k].is_null() {
            data.insert(k.into(), op[k].clone());
        }
    }
    let id = scene.add(Object {
        name: "Weapons".into(),
        shape: Shape::None,
        position: at.to_array(),
        size: [0.2; 3],
        solid: false,
        script: Some(SCRIPT.into()),
        data,
        ..Default::default()
    });
    // Both would answer to the same button.
    let hero = scene.scripts.iter().any(|s| s == "hero");
    scene.scripts.retain(|s| s != "hero");
    let mut out =
        json!({ "weapons": wanted.iter().map(|w| w.0.name).collect::<Vec<_>>(), "id": id });
    if hero {
        out["removed"] = json!("the script hero, because both use the main action");
    }
    if scene.player.kind != crate::scene::PlayerKind::FirstPerson {
        out["note"] =
            json!("they are held in front of the camera, so set the player's kind to first_person");
    }
    Ok(out)
}

/// The colours of a weapon.
#[derive(Clone, Copy)]
pub(crate) struct Finish {
    /// The large shells.
    main: u32,
    second: u32,
    /// Metal that carries the rest.
    metal: u32,
    dark: u32,
    accent: u32,
    glow: u32,
}

impl Finish {
    fn of(number: u32) -> Self {
        let f = |main, second, metal, accent, glow| Finish {
            main,
            second,
            metal,
            dark: 0x1b1e25,
            accent,
            glow,
        };
        match (number - 1) % FINISHES.len() as u32 {
            0 => f(0x414853, 0x9a8d76, 0x59616d, 0x2fb5a6, 0x58ffe2),
            1 => f(0xe6dfd0, 0x2f3c5c, 0x78808c, 0xee6352, 0xff8a6a),
            2 => f(0x4c6650, 0x8a5c38, 0x555c5e, 0xe0ad4a, 0xffd070),
            3 => f(0x2d2a48, 0x6b5ca8, 0x4a4d60, 0xa98cff, 0xb892ff),
            _ => f(0x8e2b2e, 0x2a2b31, 0x5a5558, 0xffa03c, 0xff9a40),
        }
    }
}

/// Where a weapon is put together. Everything here is in centimetres: x runs to the muzzle, y is up and z is its right side.
pub(crate) struct Bench {
    m: Maker,
    pub f: Finish,
    /// Without screws, seams and marks.
    calm: bool,
    /// What a skin leaves out of the plain weapon.
    gone: Option<body::Gone>,
    /// How far back it reaches.
    back: f32,
    want: Option<Part>,
    now: Part,
    points: Vec<(&'static str, Value)>,
}

/// From the bench to the model.
fn turn() -> Quat {
    Quat::from_rotation_y(-FRAC_PI_2)
}
fn neat(v: f32) -> f64 {
    ((v as f64) * 10_000.0).round() / 10_000.0 + 0.0
}

impl Bench {
    /// What is made inside belongs to this part.
    pub fn part(&mut self, p: Part, f: impl FnOnce(&mut Self)) {
        let old = self.now;
        self.now = p;
        f(self);
        self.now = old;
    }
    /// A whole weapon comes without the hands.
    fn wanted(&self) -> bool {
        self.want
            .map_or(!matches!(self.now, Part::Hands | Part::Left), |w| {
                w == self.now
            })
    }
    /// Work with the maker, in centimetres.
    pub fn on(&mut self, f: impl FnOnce(&mut Maker)) {
        if self.wanted() {
            let first = self.m.tris.len();
            self.m.turned(Vec3::ZERO, turn(), |m| {
                m.scaled(Vec3::ZERO, Vec3::splat(0.01), f)
            });
            // Back on the bench: models look along z, with the right side at -x.
            let (low, high) = self.m.tris[first..]
                .iter()
                .flat_map(|t| t.pos)
                .map(|p| vec3(p.z, p.y, -p.x) * 100.0)
                .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(l, h), p| {
                    (l.min(p), h.max(p))
                });
            self.back = self.back.min(low.x);
            if self
                .gone
                .as_ref()
                .is_some_and(|g| g.has(self.now, low, high))
            {
                self.m.tris.truncate(first);
            }
        }
    }
    /// A place on the bench, written down in metres of the model.
    pub fn point(&mut self, name: &'static str, x: f32, y: f32, z: f32) {
        let p = turn() * vec3(x, y, z) * 0.01;
        self.points
            .push((name, json!([neat(p.x), neat(p.y), neat(p.z)])));
    }
    /// A way that something moves, in metres of the model.
    pub fn way(&mut self, name: &'static str, x: f32, y: f32, z: f32) {
        self.point(name, x, y, z);
    }

    pub fn cut(
        &mut self,
        material: Material,
        color: u32,
        z: f32,
        wide: f32,
        bevel: f32,
        corners: &[(f32, f32, f32)],
    ) {
        self.on(|m| {
            m.paint(material, color);
            m.carved(&rounded(corners), &[], Vec3::Z * z, wide, bevel, 2);
        });
    }
    /// The same thin piece on both sides, `out` from the middle.
    pub fn sides(&mut self, color: u32, out: f32, thick: f32, corners: &[(f32, f32, f32)]) {
        for s in [-1.0, 1.0] {
            self.cut(
                Material::Polymer,
                color,
                s * out,
                thick,
                thick * 0.35,
                corners,
            );
        }
    }
    /// A straight piece on both sides, from one point to another.
    pub fn strips(
        &mut self,
        color: u32,
        out: f32,
        thick: f32,
        wide: f32,
        a: (f32, f32),
        b: (f32, f32),
    ) {
        if self.calm {
            return;
        }
        let line = band(&[a.into(), b.into()], wide);
        let p: Vec<(f32, f32, f32)> = line.iter().map(|p| (p.x, p.y, wide * 0.3)).collect();
        self.sides(color, out, thick, &p);
    }
    pub fn shine(&mut self, out: f32, thick: f32, wide: f32, a: (f32, f32), b: (f32, f32)) {
        let c = self.f.glow;
        let line = band(&[a.into(), b.into()], wide);
        for s in [-1.0, 1.0] {
            self.on(|m| {
                m.paint(Material::Glowing, c);
                m.slab(&line, Vec3::Z * s * out, thick, 0.0);
            });
        }
    }
    /// A round body along x: (radius, x) from back to front.
    pub fn round(&mut self, color: u32, y: f32, z: f32, outline: &[(f32, f32)], sides: usize) {
        self.round_of(Material::Polymer, color, y, z, outline, sides);
    }
    pub fn round_of(
        &mut self,
        material: Material,
        color: u32,
        y: f32,
        z: f32,
        outline: &[(f32, f32)],
        sides: usize,
    ) {
        self.on(|m| {
            m.paint(material, color);
            m.turned(vec3(0.0, y, z), Quat::from_rotation_z(-FRAC_PI_2), |m| {
                m.lathe(outline, sides)
            });
        });
    }
    /// A round piece across the weapon, such as a pin or a screw: on both sides, or through it.
    pub fn pin(&mut self, color: u32, x: f32, y: f32, r: f32, wide: f32) {
        let h = wide * 0.5;
        let e = (r * 0.25).min(0.08);
        self.on(|m| {
            m.paint(Material::Polymer, color);
            m.turned(vec3(x, y, 0.0), Quat::from_rotation_x(FRAC_PI_2), |m| {
                m.lathe(
                    &[
                        (0.0, -h),
                        (r - e, -h),
                        (r, e - h),
                        (r, h - e),
                        (r - e, h),
                        (0.0, h),
                    ],
                    16,
                );
            });
        });
    }

    /// How far the slide or bolt goes back with each shot.
    pub fn travel(&mut self, x: f32, y: f32, z: f32) {
        self.way("action_way", x, y, z);
    }

    /// A gloved hand that holds something: the palm at a place on the bench, its fingers around along z. `side` is 1 for the right hand.
    pub fn hand(&mut self, at: Vec3, rot: Quat, side: f32, thick: f32, finger: bool, sleeve: Vec3) {
        let c = glove::Colors {
            glove: 0x3a3f4a,
            guard: 0x6a7180,
            accent: self.f.accent,
            dark: 0x22252d,
            cloth: 0x39404d,
        };
        self.part(if side > 0.0 { Part::Hands } else { Part::Left }, |b| {
            b.on(|m| {
                m.turned(at, rot, |m| {
                    let w = thick * 0.5;
                    // Fingers go from the back of the hand around the front to the other side.
                    let fingers = std::array::from_fn(|i| {
                        let y = 2.5 - i as f32 * 1.95;
                        if i == 0 && finger {
                            vec![
                                vec3(0.5, y, side * (w + 0.9)),
                                vec3(3.2, y + 0.1, side * (w + 0.75)),
                                vec3(5.0, y - 0.4, side * 0.95),
                                vec3(5.25, y - 0.55, 0.0),
                            ]
                        } else {
                            vec![
                                vec3(0.3, y, side * (w + 0.9)),
                                vec3(2.5, y, side * (w + 0.62)),
                                vec3(3.4, y - 0.1, side * w * 0.2),
                                vec3(2.8, y - 0.2, -side * (w + 0.2)),
                                vec3(1.2, y - 0.25, -side * (w + 0.75)),
                            ]
                        }
                    });
                    let thumb = if at.x > 15.0 {
                        [
                            vec3(-3.6, 2.4, side * 0.6),
                            vec3(-3.5, 3.9, 0.0),
                            vec3(-3.25, 5.6, -side * w * 0.5),
                            vec3(-3.1, 7.2, -side * w * 0.7),
                        ]
                    } else {
                        [
                            vec3(-3.4, 2.6, side * 0.6),
                            vec3(-2.6, 3.4, -side * (w * 0.6)),
                            vec3(-0.6, 3.5, -side * (w + 0.65)),
                            vec3(1.6, 3.2, -side * (w + 0.7)),
                        ]
                    };
                    let wrist = vec3(-5.0, -1.2, side * (w * 0.4 + 0.3));
                    let to = (rot.inverse() * sleeve).normalize();
                    glove::hand(m, side, w, &fingers, &thumb, wrist, to, &c);
                    glove::sleeve(m, wrist, to, rot.inverse() * vec3(0.0, 1.0, side * 0.5), &c);
                })
            })
        });
    }
    /// Both hands: the right one on the grip, the left one below the fore-end at this place.
    pub fn hands(&mut self, top: f32, grip_wide: f32, left: (f32, f32), wide: f32) {
        self.hand(
            vec3(0.0, top - 3.6, 0.0),
            Quat::from_rotation_z(-0.18),
            1.0,
            grip_wide,
            true,
            vec3(-1.0, -0.42, 0.34),
        );
        // The left palm looks up and holds from below: its fingers climb the right side, and the thumb lies along the left one.
        let under = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y));
        self.hand(
            vec3(left.0, left.1 + 2.3, wide * 0.08),
            Quat::from_rotation_y(-0.22) * under,
            -1.0,
            3.0,
            false,
            vec3(-1.0, -0.42, -0.62),
        );
        self.point("support", left.0, left.1, 0.0);
    }
    /// Both hands, with the left one around an upright handle at the front.
    pub fn hands_upright(&mut self, top: f32, grip_wide: f32, left: (f32, f32), wide: f32) {
        self.hand(
            vec3(0.0, top - 3.6, 0.0),
            Quat::from_rotation_z(-0.18),
            1.0,
            grip_wide,
            true,
            vec3(-1.0, -0.42, 0.34),
        );
        self.hand(
            vec3(left.0, left.1, 0.0),
            Quat::from_rotation_y(-0.3) * Quat::from_rotation_z(0.1),
            -1.0,
            wide,
            false,
            vec3(-1.0, -0.42, -0.7),
        );
        self.point("support", left.0, left.1, 0.0);
    }
    /// For small ones: the left hand closes around the right one.
    pub fn both_on_grip(&mut self, top: f32, grip_wide: f32) {
        self.hand(
            vec3(0.0, top - 3.6, 0.0),
            Quat::from_rotation_z(-0.18),
            1.0,
            grip_wide,
            true,
            vec3(-1.0, -0.38, 0.36),
        );
        self.hand(
            vec3(0.6, top - 5.0, 0.0),
            Quat::from_rotation_z(-0.1),
            -1.0,
            grip_wide + 2.4,
            false,
            vec3(-1.0, -0.42, -0.7),
        );
        self.point("support", 1.5, top - 5.0, -1.8);
    }
}

pub(crate) fn corners(line: &[(f32, f32, f32)]) -> Vec<Vec2> {
    rounded(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_weapon_and_its_parts_can_be_made() {
        for a in ALL {
            let mut whole = 0;
            for n in 1..=5 {
                let m = make(&format!("arms/{}/{n}", a.name), Path::new("none")).unwrap();
                whole = m.mesh.indices.len() / 3;
                assert!(
                    (200..60_000).contains(&whole),
                    "{} has {whole} triangles",
                    a.name
                );
                assert!(m.size.max_element() < 1.45, "{} is {}", a.name, m.size);
            }
            let count = |end: &str| {
                make(&format!("arms/{}{end}/1", a.name), Path::new("none"))
                    .map_or(0, |m| m.mesh.indices.len() / 3)
            };
            assert_eq!(
                count("-body") + count("-magazine") + count("-action"),
                whole,
                "{}",
                a.name
            );
            if a.group != "gadget" {
                assert!(
                    count("-hands") > 500 && count("-hands") + count("-left") < 60_000,
                    "{} has {} and {}",
                    a.name,
                    count("-hands"),
                    count("-left")
                );
            }
        }
        assert!(
            make("arms/nothing/1", Path::new("none")).is_err()
                && make("arms/rifle/0", Path::new("none")).is_err()
                && make("arms/knife-magazine/1", Path::new("none")).is_err()
        );
    }

    #[test]
    fn the_table_of_points_is_up_to_date() {
        let (now, path) = (
            table(),
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/arms/points.json"),
        );
        if std::env::var("WRITE_POINTS").is_ok() {
            std::fs::write(&path, serde_json::to_string_pretty(&now).unwrap() + "\n").unwrap();
            return;
        }
        assert!(
            serde_json::from_str::<Value>(POINTS).unwrap() == now,
            "run this test once with WRITE_POINTS=1"
        );
        for a in ALL.iter().filter(|a| a.group != "gadget" && !a.blade()) {
            let at = |name: &str| {
                let v = &now[a.name][name];
                v[2].as_f64()
                    .unwrap_or_else(|| panic!("{} has no {name}", a.name))
            };
            assert!(
                at("muzzle") > at("trigger") && at("eye") < at("sight") && at("grip") == 0.0,
                "{}",
                a.name
            );
            assert!(
                now[a.name]["action_way"].is_array()
                    && now[a.name]["magazine_way"].is_array()
                    && now[a.name]["eject"].is_array(),
                "{}",
                a.name
            );
        }
    }

    use crate::{assets::Library, player::Input, scene::Scene};

    /// A flat place with the player in the middle looking towards -Z, these weapons and targets.
    fn range(list: Value, targets: &[([f32; 3], Value)]) -> crate::play::Play {
        let (mut scene, mut library) = (Scene::default(), Library::default());
        let mut ops = vec![
            json!({ "op": "scene", "clear": true, "name": "range", "spawn": [0.0, 0.1, 0.0], "spawn_yaw": 0.0, "player": { "kind": "first_person" }, "scripts": ["rules", "hero"] }),
            json!({ "op": "add", "object": { "name": "Floor", "shape": "box", "size": [60, 1, 120], "position": [0, -0.5, 0] } }),
            json!({ "op": "weapons", "list": ["pistol"] }),
            json!({ "op": "weapons", "list": list }),
        ];
        ops.extend(targets.iter().map(|(at, data)| json!({ "op": "place", "block": "tac-target", "at": at, "object": { "name": "Target", "script": "target", "data": data } })));
        for op in ops {
            for m in crate::doc::models_of(&op) {
                library.need(std::path::Path::new("none"), &m).unwrap();
            }
            crate::doc::apply(&mut scene, &op, &library).unwrap();
        }
        assert!(
            !scene.scripts.iter().any(|s| s == "hero"),
            "the hero's own way to fight would answer the same button"
        );
        assert_eq!(
            scene
                .objects
                .iter()
                .filter(|o| o.script.as_deref() == Some(SCRIPT))
                .count(),
            1,
            "the ones before are replaced"
        );
        let p = crate::play::Play::new(
            &scene,
            std::rc::Rc::new(library),
            std::path::Path::new("no-scripts"),
        );
        for o in &scene.objects {
            o.script
                .as_deref()
                .inspect(|s| assert!(crate::ready::find(s).is_some(), "{s}"));
        }
        p
    }
    fn wait(p: &mut crate::play::Play, seconds: f32) {
        for _ in 0..(seconds * 120.0) as usize {
            p.update(1.0 / 120.0, Input::default());
        }
        assert_eq!(p.game().log.errors, 0, "{:?}", p.game().log.lines);
    }
    fn press(p: &mut crate::play::Play, name: &str, seconds: f32) {
        p.game_mut().world.input.press(name, true);
        wait(p, seconds);
        p.game_mut().world.input.press(name, false);
        wait(p, 0.02);
    }
    fn shown(p: &crate::play::Play, name: &str) -> Value {
        p.game().world.menus.get(name).unwrap_or_default()
    }

    #[test]
    fn a_weapon_is_held_fired_and_loaded() {
        let mut p = range(
            json!(["rifle", { "name": "marksman-rifle", "finish": 2 }, "knife"]),
            &[
                ([0.0, 0.0, -9.0], json!({ "health": 60 })),
                ([6.0, 0.0, -9.0], json!({})),
            ],
        );
        wait(&mut p, 1.0);
        assert_eq!(shown(&p, "rounds"), json!(30));
        assert!(p.game().world.held.len() >= 3, "its parts are in the view");
        press(&mut p, "mouse1", 0.5);
        let left = shown(&p, "rounds").as_f64().unwrap();
        assert!(
            (24.0..28.0).contains(&left),
            "{left} left after half a second"
        );
        assert!(p.run("local n = 0 for _, o in find_all('Target') do if o.rotation.x ~= 0 then n += 1 end end return n").unwrap() == json!(1), "only the one in front falls");
        press(&mut p, "r", 2.6);
        assert_eq!(shown(&p, "rounds"), json!(30), "loaded again");
        // Aiming looks closer, and the scope hides the weapon.
        press(&mut p, "2", 0.6);
        assert_eq!(shown(&p, "rounds"), json!(12));
        p.game_mut().world.input.press("mouse2", true);
        wait(&mut p, 0.5);
        assert_eq!(shown(&p, "scope"), json!(true));
        let near = p.run("return camera.fov").unwrap().as_f64().unwrap();
        p.game_mut().world.input.press("mouse2", false);
        wait(&mut p, 0.5);
        assert!(p.run("return camera.fov").unwrap().as_f64().unwrap() > near * 2.0);
        press(&mut p, "3", 0.6);
        assert_eq!(shown(&p, "rounds"), json!(-1), "a knife needs none");
        press(&mut p, "mouse1", 0.3);
    }

    #[test]
    fn every_weapon_fires() {
        for a in ALL.iter().filter(|a| a.group != "gadget") {
            let mut p = range(
                json!([a.name]),
                &[([0.0, 0.0, -1.6], json!({ "health": 5 }))],
            );
            wait(&mut p, 0.8);
            press(&mut p, "mouse1", 0.6);
            assert!(
                p.run("return find('Target').rotation.x").unwrap() != json!(0.0),
                "{} hits nothing",
                a.name
            );
        }
    }

    #[test]
    fn one_can_be_given_and_taken_away() {
        let (mut scene, mut library) = (Scene::default(), Library::default());
        let find = |n: &str| ALL.iter().find(|a| a.name == n).unwrap();
        let mut turn = |scene: &mut Scene, op: Value| {
            for m in models_of(&op) {
                library.need(std::path::Path::new("none"), &m).unwrap();
            }
            change(scene, &op, &library).unwrap();
        };
        turn(
            &mut scene,
            json!({ "op": "weapons", "list": [{ "name": "rifle", "finish": 3, "damage": 50 }], "endless": true }),
        );
        let op = with(&scene, find("knife"), true);
        turn(&mut scene, op);
        assert_eq!(held(&scene), ["rifle", "knife"]);
        let rifle = carried(&scene).next().unwrap();
        assert!(rifle["damage"] == 50 && rifle["finish"] == 3, "{rifle}");
        assert!(
            scene
                .objects
                .iter()
                .any(|o| o.data.get("endless") == Some(&json!(true)))
        );
        for n in ["rifle", "knife"] {
            let op = with(&scene, find(n), false);
            turn(&mut scene, op);
        }
        assert!(scene.objects.is_empty(), "nothing stays behind");
    }

    #[test]
    fn wrong_weapons_are_explained() {
        let (mut scene, library) = (Scene::default(), Library::default());
        for list in [json!(["banana"]), json!("rifle"), json!(vec!["rifle"; 10])] {
            assert!(
                crate::doc::apply(
                    &mut scene,
                    &json!({ "op": "weapons", "list": list }),
                    &library
                )
                .is_err()
            );
        }
    }
}

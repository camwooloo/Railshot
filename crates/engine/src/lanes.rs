//! Games with lanes: the change `lanes` makes a whole map for two sides, with streets, towers, bases, creatures, shops and champions.
//! What happens in the game is in the scripts `lanes`, `tower`, `champion`, `market`, `camp` and `boon` in `ready/`.

pub mod above;
pub mod change;
pub mod rules;

use crate::assets::Library;
use crate::doc::{apply, merge};
use crate::scene::{Material, Object, Scene};
use serde_json::{Map, Value, json};

/// Those who play when nobody else is named: their abilities, and how they look.
const HEROES: &str = include_str!("lanes/heroes.json");
const LOOKS: [(&str, &str); 6] = [
    ("tallow", include_str!("lanes/tallow.json")),
    ("juniper", include_str!("lanes/juniper.json")),
    ("brandt", include_str!("lanes/brandt.json")),
    ("vesper", include_str!("lanes/vesper.json")),
    ("moth", include_str!("lanes/moth.json")),
    ("calder", include_str!("lanes/calder.json")),
];
const TROOPS: [(&str, &str); 3] = [("runner", "coat-runner"), ("bruiser", "coat-bruiser"), ("mender", "coat-mender")];
const SIDES: [&str; 2] = ["player", "enemy"];
/// The names and colours of lanes, in the order of the variants of the street.
const LANES: [(&str, &str); 4] = [("Amber street", "#ffb648"), ("Violet street", "#b07aff"), ("Blue street", "#5aa8ff"), ("Green street", "#7ade6a")];

/// What people find on the shelf under Lanes: whole maps, and single pieces that already do their work in a match.
pub struct Piece {
    pub name: &'static str,
    pub about: &'static str,
    /// The block or character, or nothing for a whole map.
    pub model: &'static str,
    /// The fields script and data of the object, or those of the change `lanes`.
    settings: &'static str,
}
const fn piece(name: &'static str, about: &'static str, model: &'static str, settings: &'static str) -> Piece {
    Piece { name, about, model, settings }
}
pub const PIECES: [Piece; 25] = [
    piece("Map from above, green vale", "A traditional map for the mouse: three lanes, woods with creatures, a river and five champions on each side. Best in an empty scene", "", r#"{"layout": "classic"}"#),
    piece("Map from above, frozen pass", "The same map between pines and snow", "", r#"{"layout": "classic", "scenery": "frost"}"#),
    piece("Map from above, blossom garden", "The same map among cherry trees, in anime colours", "", r#"{"layout": "classic", "scenery": "blossom"}"#),
    piece("Map, 3 lanes", "A whole map for two sides with three lanes: streets, towers, bases, creatures, shops, troops and six champions. You play one of them, the computer the others", "", r#"{"lanes": 3}"#),
    piece("Map, 1 lane", "A short map with one lane and two champions for each side, for quick matches", "", r#"{"lanes": 1, "heroes": 2, "length": 170}"#),
    piece("Map, 2 lanes", "A whole map with two lanes and three champions for each side", "", r#"{"lanes": 2}"#),
    piece("Map, 4 lanes", "A large map with four lanes and four champions for each side", "", r#"{"lanes": 4, "heroes": 4, "length": 230}"#),
    piece("Cherry blossom map", "Two lanes between shrines, timber houses and cherry trees, in anime colours", "", r#"{"lanes": 2, "scenery": "blossom"}"#),
    piece("Fallen castle map", "Two lanes through a ruined castle in the evening sun", "", r#"{"lanes": 2, "scenery": "ruins"}"#),
    piece("Neon city map", "Three lanes through a wet city full of neon signs", "", r#"{"lanes": 3, "scenery": "neon"}"#),
    piece("Winter village map", "Two lanes between cottages and pines in the snow", "", r#"{"lanes": 2, "scenery": "winter"}"#),
    piece("Rules only, 3 lanes", "Everything that a match needs on empty ground, to build a place of your own around it", "", r#"{"lanes": 3, "scenery": "none"}"#),
    piece("Champion, friend", "Fights for your side. In its data stand its abilities, its attack and its lane", "character/lane-juniper", r#"{"script": "champion", "data": {"team": "player", "name": "Juniper"}}"#),
    piece("Champion, enemy", "Fights for the other side. In its data stand its abilities, its attack and its lane", "character/lane-vesper", r#"{"script": "champion", "data": {"team": "enemy", "name": "Vesper"}}"#),
    piece("Watch lamp, yours", "A tower that guards a lane for your side. Its data says which lane, and order 1 falls first", "kit/watch-lamp/1", r#"{"script": "tower", "data": {"team": "player", "lane": 1, "order": 1}}"#),
    piece("Watch lamp, theirs", "A tower that guards a lane for the other side", "kit/watch-lamp/2", r#"{"script": "tower", "data": {"team": "enemy", "lane": 1, "order": 1}}"#),
    piece("Lamp keeper, yours", "A great tower of stone in front of your base", "kit/lamp-keeper/1", r#"{"script": "tower", "data": {"team": "player", "lane": 1, "order": 2, "health": 2000, "damage": 42, "shots_from": 6.5}}"#),
    piece("Lamp keeper, theirs", "A great tower of stone in front of the other base", "kit/lamp-keeper/2", r#"{"script": "tower", "data": {"team": "enemy", "lane": 1, "order": 2, "health": 2000, "damage": 42, "shots_from": 6.5}}"#),
    piece("Rune tower, yours", "An old round tower with a crystal, for your side", "kit/rune-tower/1", r#"{"script": "tower", "data": {"team": "player", "lane": 1, "order": 1}}"#),
    piece("Rune tower, theirs", "An old round tower with a crystal, for the other side", "kit/rune-tower/2", r#"{"script": "tower", "data": {"team": "enemy", "lane": 1, "order": 1}}"#),
    piece("Moss golem", "Belongs to nobody, lives in the woods and is worth money", "kit/moss-golem/1", r#"{"script": "camp", "data": {}}"#),
    piece("Golem", "Belongs to nobody, fights back and is worth money", "kit/gutter-golem/1", r#"{"script": "camp", "data": {}}"#),
    piece("Boiler giant", "Whoever beats it makes the troops of their side stronger for a while", "kit/boiler-giant/1", r#"{"script": "camp", "data": {"giant": true}}"#),
    piece("Boon", "Gives speed, strength or health for a while to whoever steps on it", "kit/boon-ring/1", r#"{"script": "boon", "solid": false, "data": {}}"#),
    piece("Shop", "Champions buy things here that make them stronger", "kit/curio-shop/1", r#"{"script": "market", "data": {}}"#),
];
impl Piece {
    /// The change that makes the whole map, if it is one.
    pub fn map(&self) -> Option<Value> {
        let mut op: Value = serde_json::from_str(self.settings).ok()?;
        op["op"] = json!("lanes");
        self.model.is_empty().then_some(op)
    }
    /// Turn an object with its model into the piece.
    pub fn make(&self, o: &mut Object) {
        let settings: Value = serde_json::from_str(self.settings).unwrap_or_default();
        o.name = settings["data"]["name"].as_str().unwrap_or(self.name).split(',').next().unwrap_or_default().into();
        o.script = settings["script"].as_str().map(String::from);
        o.solid = settings["solid"] != false;
        o.data = settings["data"].as_object().cloned().unwrap_or_default().into_iter().collect();
    }
}

/// Metres from one lane to the next, and the length of a house and of a piece of street.
const APART: f32 = 48.0;
const TILE: f32 = 12.0;

/// The settings of the character with this full name, if it is one of those that come with the engine.
pub fn look(full: &str) -> Option<&'static str> {
    let name = full.strip_prefix(crate::character::PREFIX)?.strip_prefix("lane-")?;
    LOOKS.iter().chain(&above::LOOKS).find(|l| l.0 == name).map(|l| l.1)
}

/// The full name of the look of a champion that comes with the engine.
fn model(name: &str) -> String {
    format!("{}lane-{}", crate::character::PREFIX, name.to_lowercase())
}

/// The change that an object Match was made with, and who of its map is still there: everything that it has put down and nobody has replaced since.
fn made(scene: &Scene, o: &Object) -> Option<(Map<String, Value>, Vec<u32>)> {
    let m = o.data.get("made")?;
    let (from, first) = (m["from"].as_object()?.clone(), m["first"].as_u64()? as u32);
    let mut op = from.clone();
    op.insert("heroes".into(), m["heroes"].as_array()?.iter().map(|t| json!({ "team": t, "own": true })).collect());
    // Every step of it makes one object, in this order.
    let steps: Vec<Value> = ops(&json!(op)).ok()?.into_iter().filter(|s| s["op"] != "scene" && s["op"] != "land").collect();
    let ids = scene.objects.iter().filter(|o| {
        let Some(s) = o.id.checked_sub(first).and_then(|i| steps.get(i as usize)) else { return false };
        let name = s["name"].as_str().or(s["object"]["name"].as_str()).or(s["block"].as_str());
        name == Some(&o.name) || o.model.as_ref().is_some_and(|m| crate::doc::models_of(s).contains(m)) || o.script.is_some() && o.script.as_deref() == s["object"]["script"].as_str()
    }).map(|o| o.id).collect();
    Some((from, ids))
}

pub fn heroes() -> Vec<Value> {
    serde_json::from_str(HEROES).expect("the heroes of the engine can be read")
}

/// The places that a map can be, by name: which blocks stand for its pieces, what the ground is made of, and the graphics style.
pub fn sceneries() -> Vec<Value> {
    serde_json::from_str(include_str!("lanes/scenery.json")).expect("the sceneries of the engine can be read")
}
/// The graphics style that belongs to the scenery a change asks for, with what differs from it, if the change doesn't choose one itself.
pub fn style(op: &Value) -> Option<(Value, Value)> {
    let name = op["scenery"].as_str().or(classic(op).then_some("vale")).filter(|_| op["op"] == "lanes" && op["style"].is_null() && op["environment"].is_null())?;
    let all = if classic(op) { above::places() } else { sceneries() };
    all.into_iter().find(|s| s["name"] == name).map(|s| (s["style"].clone(), s["environment"].clone()))
}

/// Whether the change asks for the map that is seen from above.
fn classic(op: &Value) -> bool {
    op["layout"] == "classic"
}

/// What the change says, checked.
struct Plan {
    lanes: i32,
    /// Houses along a lane on each side of its middle.
    half: i32,
    heroes: Vec<Value>,
    skill: f64,
    city: bool,
    /// What the ground, the bases and the ways are made of. Streets cover the ground where there is no path.
    ground: Material,
    square: Material,
    path: Option<Material>,
    seed: u64,
    /// What stands in for a piece of the map. Nothing leaves it out.
    blocks: std::collections::BTreeMap<String, Vec<String>>,
    settings: Map<String, Value>,
    /// The scenery as it was written down, for the map seen from above.
    place: Value,
}

/// What goes on into the settings of the match as it is.
const SETTINGS: [&str; 16] = ["boldness", "view", "rewards", "sight", "wave", "first", "size", "limit", "crumble", "teams", "troops", "grows", "income", "wide", "map", "display"];
/// The pieces of the map that `blocks` can replace.
const PARTS: [&str; 42] = [
    "tenement", "lane-street", "side-street", "walkway", "gas-lamp", "town-garden", "saloon-car", "news-stand", "steam-pipes", "picture-house", "deco-tower", "iron-viaduct", "viaduct-stairs", "tram-wires",
    "hearth", "watch-lamp", "lamp-keeper", "curio-shop", "gutter-golem", "boiler-giant", "boon-ring", "coat-runner", "coat-bruiser", "coat-mender",
    // Only on the map seen from above.
    "tree", "bush", "boulder", "high-grass", "light", "sprig", "pebble", "ruin", "ledge", "kerb", "paving", "seal", "brazier", "guardian", "shore", "lilies", "log", "nest",
];
const FIELDS: [&str; 30] = ["boldness", "op", "layout", "view", "rewards", "sight", "lanes", "length", "heroes", "skill", "scenery", "seed", "blocks", "ground", "square", "path", "style", "environment", "troops", "grows", "income", "wide", "map", "display", "wave", "first", "size", "limit", "crumble", "teams"];

fn plan(op: &Value) -> Result<Plan, String> {
    let fields = op.as_object().ok_or("a change must be a set of fields")?;
    if let Some(k) = fields.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(format!("lanes has no field '{k}'. It has: {}", FIELDS[1..].join(", ")));
    }
    let number = |k: &str, usual: f64, low: f64, high: f64| match &op[k] {
        Value::Null => Ok(usual),
        v => v.as_f64().filter(|n| (low..=high).contains(n)).ok_or(format!("'{k}' must be a number from {low} to {high}")),
    };
    let skill = number("skill", 0.5, 0.0, 1.0)?;
    let classic = match op["layout"].as_str() {
        None if op["layout"].is_null() => false,
        Some("street") => false,
        Some("classic") => true,
        _ => return Err("'layout' must be street (straight lanes to walk along, from behind a champion) or classic (three lanes around woods, seen from above and played with the mouse)".into()),
    };
    if classic && let Some(k) = ["lanes", "length", "ground", "square", "path"].iter().find(|k| !op[**k].is_null()) {
        return Err(format!("'{k}' doesn't go with the layout classic, which has three lanes and a size of its own. Its ground comes from the scenery"));
    }
    let usual = if classic { above::heroes() } else { heroes() };
    let team = |h: &Value, t: &str| h["team"] == t;
    let heroes = match &op["heroes"] {
        Value::Array(own) => {
            if own.len() > 12 {
                return Err("there can be at most 12 champions".into());
            }
            let mut used = [0; 2];
            own.iter().map(|h| {
                let side = if h["team"] == "enemy" { 1 } else { 0 };
                // What isn't said comes from one of the usual ones.
                let all: Vec<&Value> = usual.iter().filter(|u| team(u, SIDES[side])).collect();
                let mut one = all[used[side] % all.len()].as_object().cloned().unwrap_or_default();
                one.insert("model".into(), json!(model(one["name"].as_str().unwrap_or_default())));
                used[side] += 1;
                let given = h.as_object().ok_or("each of 'heroes' must be a set of fields, such as {\"name\", \"team\", \"model\", \"abilities\"}")?;
                // Those who were there before the map was made anew have all of it already.
                if given.contains_key("own") {
                    one = given.clone();
                    one.remove("own");
                } else {
                    merge(&mut one, given);
                }
                let model = one.remove("model").unwrap_or_default();
                let mut one = rules::champion(&one, &[])?;
                one.insert("model".into(), model);
                Ok(Value::Object(one))
            }).collect::<Result<Vec<_>, String>>()?
        }
        _ => {
            let n = number("heroes", if classic { 5.0 } else { 3.0 }, 0.0, 6.0)? as usize;
            SIDES.iter().flat_map(|t| {
                let all: Vec<&Value> = usual.iter().filter(|u| team(u, t)).collect();
                (0..n).map(|i| {
                    let mut h = all[i % all.len()].clone();
                    h["model"] = json!(model(h["name"].as_str().unwrap_or_default()));
                    if i >= all.len() {
                        h["name"] = json!(format!("{} {}", h["name"].as_str().unwrap_or_default(), i / all.len() + 1));
                    }
                    h
                }).collect::<Vec<_>>()
            }).collect()
        }
    };
    let all = if classic { above::places() } else { sceneries() };
    let scenery = match op["scenery"].as_str().unwrap_or(if classic { "vale" } else { "gaslight" }) {
        "none" if classic => return Err("the layout classic needs one of its sceneries: vale, frost or blossom".into()),
        "none" => None,
        name => Some(all.iter().find(|s| s["name"] == name).ok_or_else(|| {
            format!("there is no scenery '{name}'. There are: {}, none", all.iter().filter_map(|s| s["name"].as_str()).collect::<Vec<_>>().join(", "))
        })?),
    };
    let of = |k: &str| match &op[k] {
        Value::Null => scenery.map_or(Value::Null, |s| s[k].clone()),
        v => v.clone(),
    };
    let material = |k: &str| match of(k) {
        Value::Null => Ok(None),
        v => serde_json::from_value::<Material>(v).map(Some).map_err(|_| format!("'{k}' must be a material, such as grass, cobblestone, flagstone, stone or plain")),
    };
    let (ground, square, path) = (material("ground")?, material("square")?, material("path")?);
    // Single pieces can be changed in every scenery.
    let mut blocks = scenery.and_then(|s| s["blocks"].as_object().cloned()).unwrap_or_default();
    match &op["blocks"] {
        Value::Null => {}
        v => blocks.extend(v.as_object().ok_or("'blocks' must be a set of pieces and what stands in for them")?.clone()),
    }
    let blocks = blocks.iter().map(|(k, v)| {
        if !PARTS.contains(&k.as_str()) {
            return Err(format!("'blocks' has no piece '{k}'. The pieces of the map are: {}", PARTS.join(", ")));
        }
        let all = match v {
            Value::Null => vec![],
            Value::String(s) => vec![s.clone()],
            v => serde_json::from_value::<Vec<String>>(v.clone()).map_err(|_| format!("'{k}' in 'blocks' must be the name of a block or model, a list of them, or null"))?,
        };
        Ok((k.clone(), all))
    }).collect::<Result<_, String>>()?;
    let settings: Map<String, Value> = SETTINGS.iter().filter(|k| !op[**k].is_null()).map(|k| (k.to_string(), op[*k].clone())).collect();
    rules::check(rules::MATCH, &settings, "lanes", &["teams", "troops"])?;
    let length = number("length", 200.0, 150.0, 360.0)? as f32;
    Ok(Plan {
        lanes: number("lanes", 3.0, 1.0, 4.0)? as i32,
        // A base needs 36 m at each end, and the houses stand in twos between the crossings.
        half: (((length * 0.5 - 42.0) / TILE).round() as i32).clamp(4, 11),
        heroes,
        skill,
        city: scenery.is_some(),
        ground: ground.unwrap_or(Material::Cobblestone),
        square: square.unwrap_or(Material::Flagstone),
        path,
        seed: number("seed", 1.0, 0.0, 1e9)? as u64,
        blocks,
        settings,
        place: if classic { scenery.cloned().unwrap_or_default() } else { Value::Null },
    })
}

/// Every third place along a lane is open to both sides.
fn crossing(k: i32) -> bool {
    k % 3 == 0
}

struct Map2 {
    ops: Vec<Value>,
    blocks: std::collections::BTreeMap<String, Vec<String>>,
    dice: u64,
}

impl Map2 {
    fn roll(&mut self, n: u32) -> u32 {
        // Numbers that look random and are the same each time.
        self.dice = self.dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.dice >> 33) % n.max(1) as u64) as u32
    }
    /// The block or model that is used for a piece of the map.
    fn stands_in(&self, block: &str, variant: u32) -> Option<(String, u32, f32)> {
        let Some(all) = self.blocks.get(block) else { return Some((block.into(), variant, 1.0)) };
        let one = all.get((self.ops.len() + variant as usize) % all.len().max(1))?;
        // As in kit/NAME/3*1.5, or a name alone. What stands behind the star is how large it is.
        let (one, scale) = one.rsplit_once('*').and_then(|(one, s)| Some((one, s.trim().parse::<f32>().ok()?.clamp(0.05, 20.0)))).unwrap_or((one, 1.0));
        let short = one.trim().strip_prefix(crate::kit::PREFIX).unwrap_or(one.trim());
        match short.rsplit_once('/').and_then(|(name, v)| Some((name, v.parse().ok()?))) {
            Some((name, v)) => Some((name.into(), v, scale)),
            None => Some((short.into(), variant, scale)),
        }
    }
    fn put(&mut self, block: &str, variant: u32, at: [f32; 3], yaw: f32) {
        if let Some((block, variant, scale)) = self.stands_in(block, variant) {
            self.ops.push(json!({ "op": "place", "block": block, "variant": variant, "scale": scale, "at": at, "yaw": yaw, "object": { "locked": true } }));
        }
    }
    fn with(&mut self, block: &str, variant: u32, at: [f32; 3], yaw: f32, name: &str, object: Value) {
        if let Some((block, variant, scale)) = self.stands_in(block, variant) {
            self.ops.push(json!({ "op": "place", "block": block, "variant": variant, "scale": scale, "at": at, "yaw": yaw, "name": name, "object": object }));
        }
    }
    fn slab(&mut self, name: &str, material: Material, size: [f32; 3], position: [f32; 3], visible: bool) {
        self.ops.push(json!({ "op": "add", "object": { "name": name, "shape": "box", "material": material, "size": size, "position": position, "locked": true, "visible": visible } }));
    }
    fn house(&mut self, x: f32, z: f32, yaw: f32) {
        let v = 1 + self.roll(6);
        self.put("tenement", v, [x, 0.0, z], yaw);
    }
}

/// The simple changes that this one stands for.
pub fn ops(op: &Value) -> Result<Vec<Value>, String> {
    let p = plan(op)?;
    let mut m = Map2 { ops: vec![], blocks: p.blocks.clone(), dice: p.seed.wrapping_add(7).wrapping_mul(0x9E3779B97F4A7C15) };
    if classic(op) {
        above::ops(&p, &mut m);
        return Ok(m.ops);
    }
    let half = p.half as f32 * TILE + TILE * 0.5;
    // Where the heart of each base stands, and where its champions come back.
    let (core, spawn) = (half + 32.0, half + 43.0);
    let lane_x = |i: i32| (i as f32 - (p.lanes - 1) as f32 * 0.5) * APART;
    let side = lane_x(p.lanes - 1) + APART;
    // One can walk on the roofs, but not down behind the last houses.
    let (wide, long) = (side - 8.0, core + 29.0);

    // THE MATCH. Lanes run from the own base, at +Z, to the other one.
    let mut lanes = vec![];
    for i in 0..p.lanes {
        let x = lane_x(i);
        let mut way = vec![[0.0, 0.0, core - 7.0], [x * 0.55, 0.0, half + 17.0], [x, 0.0, half + 1.0]];
        if x == 0.0 {
            way.truncate(1);
        }
        let back: Vec<[f32; 3]> = way.iter().rev().map(|[a, y, z]| [*a, *y, -z]).collect();
        way.extend(back);
        lanes.push(json!({ "name": LANES[i as usize].0, "color": LANES[i as usize].1, "points": way }));
    }
    let mut data = p.settings.clone();
    data.insert("lanes".into(), json!(lanes));
    m.ops.push(json!({ "op": "add", "object": { "name": "Match", "shape": "none", "solid": false, "position": [0.0, 1.0, 0.0], "script": "lanes", "data": data } }));
    for (t, team) in SIDES.iter().enumerate() {
        for (i, (kind, block)) in TROOPS.iter().enumerate() {
            m.with(block, t as u32 + 1, [i as f32 * 2.0, 0.0, (core + 9.0) * [1.0, -1.0][t]], 0.0, &format!("Troop {kind} {team}"), json!({ "visible": false, "solid": false, "locked": true }));
        }
    }

    // THE GROUND, and walls that can't be seen around it all.
    // Streets lie on it and are a little thick, paths are flat.
    let (more, deep) = if p.path.is_some() { (1200.0, -0.52) } else { (160.0, -0.62) };
    m.slab("Ground", p.ground, [wide * 2.0 + more, 1.0, long * 2.0 + more], [0.0, deep, 0.0], true);
    let high = p.city && !m.blocks.contains_key("iron-viaduct");
    for s in [-1.0, 1.0] {
        m.slab("Edge", Material::Plain, [2.0, 70.0, long * 2.0], [s * (wide + 1.0), 35.0, 0.0], false);
        m.slab("Edge", Material::Plain, [wide * 2.0, 70.0, 2.0], [0.0, 35.0, s * (long + 1.0)], false);
    }

    // BOTH SIDES are the same, turned around the middle.
    for (t, team) in SIDES.iter().enumerate() {
        let (dir, v, turn) = ([1.0, -1.0][t], t as u32 + 1, [180.0, 0.0][t]);
        let solid = |data: Value| json!({ "script": "tower", "locked": true, "data": data });
        m.with("hearth", v, [0.0, 0.0, core * dir], turn, if t == 0 { "Copper hearth" } else { "Mint hearth" }, solid(json!({ "team": team, "core": true, "name": "the hearth", "range": 15, "damage": 40 })));
        for i in 0..p.lanes {
            let (x, street) = (lane_x(i) * dir, LANES[if t == 0 { i } else { p.lanes - 1 - i } as usize].0);
            let lane = if t == 0 { i + 1 } else { p.lanes - i };
            m.with("watch-lamp", v, [x + 8.6 * dir, 0.0, TILE * 3.0 * dir], turn, &format!("Watch lamp {lane} {team}"), solid(json!({ "team": team, "lane": lane, "order": 1, "name": format!("the lamp of {street}") })));
            let out = if x == 0.0 { dir } else { x.signum() };
            m.with("lamp-keeper", v, [x + 9.0 * out, 0.0, (half + 5.0) * dir], turn, &format!("Lamp keeper {lane} {team}"), solid(json!({ "team": team, "lane": lane, "order": 2, "name": format!("the keeper of {street}"), "health": 2000, "damage": 42, "range": 18, "worth": 150, "shots_from": 6.5 })));
        }
        for s in [-1.0, 1.0] {
            m.with("curio-shop", v, [s * 15.0, 0.0, (core + 8.0) * dir], turn + 180.0 - s * dir * 35.0, "Curio shop", json!({ "script": "market", "locked": true, "data": { "team": team, "near": 5.5 } }));
        }
        let mine: Vec<&Value> = p.heroes.iter().filter(|h| h["team"] == **team || t == 0 && h["team"].is_null()).collect();
        for (i, h) in mine.iter().enumerate() {
            let mut data = h.as_object().cloned().unwrap_or_default();
            let model = data.remove("model").unwrap_or_default();
            for (k, usual) in [("team", json!(team)), ("skill", json!(p.skill)), ("lane", json!((i as i32 + if t == 0 { p.lanes / 2 } else { 0 }) % p.lanes + 1))] {
                if data.get(k).is_none_or(Value::is_null) {
                    data.insert(k.into(), usual);
                }
            }
            // The first in the middle, the others left and right of it.
            let x = i.div_ceil(2) as f32 * if i % 2 == 0 { -2.6 } else { 2.6 };
            let name = data.get("name").and_then(Value::as_str).unwrap_or("Champion").to_string();
            m.ops.push(json!({ "op": "place", "block": model, "name": name, "at": [x, 0.0, spawn * dir], "yaw": turn, "object": { "solid": !(t == 0 && i == 0), "script": "champion", "data": data } }));
        }
    }

    // BETWEEN THE LANES: creatures, gifts, and the great one that both sides want.
    let gap = |g: i32| lane_x(0) - APART * 0.5 + g as f32 * APART;
    let great = p.lanes / 2;
    for g in 0..=p.lanes {
        let x = gap(g);
        for s in [-1.0, 1.0] {
            let z = s * TILE * if (g + p.lanes) % 2 == 0 { 1.6 } else { 4.4 };
            for (k, dx) in [-1.3, 1.3].into_iter().enumerate() {
                m.with("gutter-golem", 1 + k as u32, [x + dx, 0.0, z + dx * 0.5], if s > 0.0 { 180.0 } else { 0.0 }, "Gutter golem", json!({ "script": "camp", "data": { "first": 25 } }));
            }
        }
        if g == great && p.lanes > 1 || g == 0 && p.lanes == 1 {
            m.with("boiler-giant", 1, [x, 0.0, 0.0], 90.0, "Boiler giant", json!({ "script": "camp", "data": { "giant": true, "first": 120 } }));
        } else {
            m.with("boon-ring", 1, [x, if high { 6.05 } else { 0.0 }, 0.0], 0.0, "Boon", json!({ "script": "boon", "solid": false }));
        }
    }
    if !p.heroes.is_empty() {
        m.ops.push(json!({ "op": "scene", "spawn": [0.0, 0.1, spawn], "spawn_yaw": 0.0 }));
    }
    if p.city {
        city(&mut m, &p, half, core, side);
    }
    Ok(m.ops)
}

/// Streets, houses, the railway and everything else that makes it a place.
fn city(m: &mut Map2, p: &Plan, half: f32, core: f32, side: f32) {
    let lane_x = |i: i32| (i as f32 - (p.lanes - 1) as f32 * 0.5) * APART;
    let front = 9.0 + 4.8;
    for i in 0..p.lanes {
        let x = lane_x(i);
        for k in -p.half..=p.half {
            let z = k as f32 * TILE;
            m.put("lane-street", i as u32 + 1, [x, 0.0, z], 0.0);
            for s in [-1.0, 1.0] {
                if crossing(k) {
                    // As far as the next lane, or to the end of the last court.
                    let tiles = if s < 0.0 { if i == 0 { 2 } else { 0 } } else if i == p.lanes - 1 { 2 } else { 3 };
                    for n in 1..=tiles {
                        m.put("side-street", n, [x + s * n as f32 * TILE, 0.0, z], 90.0);
                    }
                    continue;
                }
                m.put("walkway", 1 + m.ops.len() as u32 % 3, [x + s * 7.5, 0.0, z], s * 90.0);
                m.house(x + s * front, z, -s * 90.0);
                if (k + i) % 2 != 0 && k.abs() != 4 {
                    m.put("town-garden", 3 + (k.rem_euclid(2)) as u32, [x + s * 6.9, 0.12, z + if s > 0.0 { -4.0 } else { 4.0 }], k as f32 * 70.0);
                }
                if (k + i) % 2 == 0 {
                    m.put("gas-lamp", 1, [x + s * 6.7, 0.1, z + if s > 0.0 { 5.0 } else { -5.0 }], 90.0);
                }
            }
        }
        if let Some(path) = p.path {
            // The way of the troops with a line in the colour of the lane, and ways across to the next lane.
            m.slab("Path", path, [9.0, 0.4, half * 2.0], [x, -0.18, 0.0], true);
            m.ops.push(json!({ "op": "add", "object": { "name": "Lane line", "shape": "box", "material": "plain", "tint": LANES[i as usize].1, "glow": 0.5, "solid": false, "size": [0.16, 0.04, half * 2.0], "position": [x, 0.012, 0.0], "locked": true } }));
            for k in (-p.half..=p.half).filter(|k| crossing(*k)) {
                let (from, to) = (if i == 0 { x - APART * 0.5 } else { x + 4.5 }, if i == p.lanes - 1 { x + APART * 0.5 } else { x + APART - 4.5 });
                let mut across = |a: f32, b: f32| m.slab("Path", path, [b - a, 0.4, 5.0], [(a + b) * 0.5, -0.18, k as f32 * TILE], true);
                across(from, if i == 0 { x - 4.5 } else { to });
                if i == 0 {
                    across(x + 4.5, to);
                }
            }
        }
        // Ways along each lane high up, from both bases to where the first tower stands.
        for s in [-1.0, 1.0].into_iter().filter(|_| !m.blocks.contains_key("tram-wires")) {
            let (from, to) = ([x - s * 5.7, 7.6, s * (half + 9.0)], [x - s * 5.7, 5.4, s * TILE * 1.2]);
            for [px, py, pz] in [from, to] {
                m.ops.push(json!({ "op": "add", "object": { "name": "Mast", "shape": "cylinder", "material": "iron", "tint": "#3a3f45", "position": [px, py * 0.5 + 0.1, pz], "size": [0.2, py + 0.2, 0.2], "locked": true } }));
            }
            m.ops.push(json!({ "op": "add", "object": { "name": "Cable", "shape": "none", "solid": false, "position": from, "script": "zipline",
                "data": { "to": [0.0, to[1] - from[1], to[2] - from[2]], "speed": 19, "both": true, "color": LANES[i as usize].1 } } }));
        }
    }
    // The railway crosses all lanes in the middle, with stairs up from every court but that of the giant.
    let ends = ((side + 6.0) / TILE).round() as i32;
    for k in -ends..=ends {
        m.put("iron-viaduct", 1 + (k + ends) as u32 % 3, [k as f32 * TILE, 0.0, 0.0], 0.0);
    }
    for g in 0..=p.lanes {
        let x = lane_x(0) - APART * 0.5 + g as f32 * APART;
        let great = g == p.lanes / 2 && p.lanes > 1 || g == 0 && p.lanes == 1;
        for s in [-1.0, 1.0] {
            if !great {
                m.put("viaduct-stairs", 1, [x + s * 3.0, 0.0, s * 7.4], if s > 0.0 { 0.0 } else { 180.0 });
            }
            for (k, z) in [(1, 2.9), (2, 3.9)] {
                let z = s * z * TILE;
                if z.abs() < half - 4.0 {
                    m.put("steam-pipes", k, [x + if k == 1 { -2.2 } else { 2.4 } * s, 0.0, z], if s > 0.0 { 20.0 } else { 200.0 });
                }
            }
        }
        // The houses on the far side of the two outer courts close the map.
        if g == 0 || g == p.lanes {
            let s = if g == 0 { -1.0 } else { 1.0 };
            let x = side - front;
            for k in -p.half..=p.half {
                m.house(s * x, k as f32 * TILE, s * 90.0);
            }
        }
    }
    // Where something may stand at the side: cars, kiosks.
    for i in 0..p.lanes {
        for k in (-p.half..=p.half).filter(|k| crossing(*k) && *k != 0) {
            let (x, z) = (lane_x(i), k as f32 * TILE);
            let s = if k > 0 { 1.0 } else { -1.0 };
            m.put("saloon-car", 1 + m.ops.len() as u32 % 4, [x - s * 11.5, 0.0, z + s * 3.6], 84.0);
            if (k / 3 + i) % 2 == 0 {
                m.put("news-stand", 1, [x - s * 10.0, 0.0, z - s * 4.4], if s > 0.0 { 20.0 } else { 200.0 });
            }
        }
    }
    // The bases: squares with houses all around and the picture house behind the hearth.
    let inner = lane_x(p.lanes - 1) + APART * 0.5;
    for s in [-1.0, 1.0] {
        let turn = if s > 0.0 { 180.0 } else { 0.0 };
        for n in 0..5 {
            let z = s * (half + TILE * 0.5 + n as f32 * TILE);
            for e in [-1.0, 1.0] {
                m.house(e * inner, z, -e * 90.0);
            }
        }
        let back = core + 11.0 + 14.0;
        m.put("picture-house", if s > 0.0 { 1 } else { 2 }, [0.0, 0.0, s * (back + 1.0)], turn);
        let count = ((inner - 14.0) / TILE).ceil() as i32;
        for n in 0..count {
            for e in [-1.0, 1.0] {
                m.house(e * (14.0 + n as f32 * TILE), s * back, turn);
            }
        }
        for e in [-1.0, 1.0] {
            // Gardens, in two rows that leave the ways of the lanes free.
            let mut x = 32.0;
            let mut n = 0;
            while x < inner - 11.0 {
                m.put("town-garden", 1 + n % 2, [e * x, 0.0, s * (half + if n % 2 == 0 { 34.0 } else { 20.0 })], n as f32 * 30.0);
                x += 15.0;
                n += 1;
            }
            m.put("gas-lamp", 1, [e * 8.0, 0.0, s * (core - 8.0)], 0.0);
            m.put("gas-lamp", 1, [e * 9.0, 0.0, s * (core + 14.0)], 0.0);
            m.put("gas-lamp", 1, [e * (inner - 7.0), 0.0, s * (half + 22.0)], 90.0);
        }
        m.slab("Square", p.square, [inner * 2.0, 0.6, 54.0], [0.0, -0.3, s * (half + 27.1)], true);
    }
    // The city goes on behind it.
    let (rx, rz) = (side + 62.0, core + 84.0);
    for n in 0..18 {
        let a = n as f32 / 18.0 * std::f32::consts::TAU + 0.13;
        let more = 1.0 + m.roll(30) as f32 / 100.0;
        let v = 1 + m.roll(4);
        m.put("deco-tower", v, [a.sin() * rx * more, -2.0, a.cos() * rz * more], (n * 90 % 360) as f32);
    }
}

/// The change `lanes`.
pub fn change(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    if scene.objects.iter().any(|o| o.script.as_deref() == Some("lanes")) {
        return Err("this scene already has lanes. Start a new one with {\"op\": \"scene\", \"clear\": true, \"name\": \"...\"}, or change this one with {\"op\": \"match\"}, see lanes_guide".into());
    }
    let (mut champions, mut first, mut body) = (vec![], None, None);
    if op["environment"].is_object() {
        apply(scene, &json!({ "op": "environment", "environment": op["environment"] }), library)?;
    }
    for one in ops(op)? {
        let done = apply(scene, &one, library)?;
        first = first.or(done["added"].as_u64());
        if one["object"]["script"] == "lanes" {
            body = done["added"].as_u64().map(|i| i as u32);
        }
        if one["object"]["script"] == "champion" {
            champions.push(json!({ "id": done["added"], "name": one["name"], "team": one["object"]["data"]["team"] }));
        }
    }
    // The first of the own side is the one that the player plays.
    let you = champions.iter().find(|c| c["team"] == "player").and_then(|c| c["id"].as_u64()).map(|i| i as u32);
    if let Some(id) = you {
        scene.player.body = Some(id);
    }
    // So that it can be made anew with other settings.
    if let Some(o) = body.and_then(|id| scene.get_mut(id)) {
        let from: Map<String, Value> = op.as_object().into_iter().flatten().filter(|(k, _)| ["layout", "lanes", "length", "scenery", "seed", "blocks", "ground", "square", "path"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        o.data.insert("made".into(), json!({ "first": first, "from": from, "heroes": champions.iter().map(|c| c["team"].clone()).collect::<Vec<_>>() }));
    }
    Ok(json!({ "objects": scene.objects.len(), "champions": champions, "played_by_the_player": you, "match": "the object Match holds the settings of the script lanes" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Play;
    use crate::player::Input;
    use std::path::Path;
    use std::rc::Rc;

    fn made(op: Value) -> (Scene, Rc<Library>) {
        let (mut scene, mut library) = (Scene::default(), Library::default());
        for op in [json!({ "op": "scene", "clear": true, "name": "lanes", "player": { "kind": "third_person", "agile": true } }), op] {
            for m in crate::doc::models_of(&op) {
                library.need(Path::new("none"), &m).unwrap();
            }
            apply(&mut scene, &op, &library).unwrap_or_else(|e| panic!("{e} in {op}"));
        }
        scene.check().unwrap();
        (scene, Rc::new(library))
    }

    #[test]
    fn the_usual_looks_can_be_read() {
        for (name, text) in LOOKS {
            serde_json::from_str::<crate::character::Character>(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        for (name, text) in above::LOOKS {
            serde_json::from_str::<crate::character::Character>(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        for h in heroes().into_iter().chain(above::heroes()) {
            assert!(look(&format!("{}lane-{}", crate::character::PREFIX, h["name"].as_str().unwrap().to_lowercase())).is_some(), "{h}");
        }
    }

    /// Every scenery has only blocks and materials that exist, brings its light, and a match can be played in it.
    #[test]
    fn every_scenery_can_be_played() {
        let mut doc = crate::doc::Doc::open(&std::env::temp_dir().join(format!("railshot-sceneries-{}", std::process::id())), None).unwrap();
        let mut looks = vec![];
        let ask = |doc: &mut crate::doc::Doc, op: Value| {
            let op = doc.resolve(&op).unwrap();
            doc.load_for(std::slice::from_ref(&op)).unwrap();
            doc.edit(|s, l| apply(s, &op, l)).unwrap_or_else(|e| panic!("{e} in {op}"));
        };
        ask(&mut doc, json!({ "op": "scene", "clear": true, "name": "places", "player": { "kind": "third_person", "agile": true } }));
        ask(&mut doc, json!({ "op": "lanes", "lanes": 1, "length": 150, "heroes": 1 }));
        for s in sceneries().iter().rev() {
            // The same match moves from place to place.
            ask(&mut doc, json!({ "op": "match", "map": { "scenery": s["name"] } }));
            for (piece, _) in s["blocks"].as_object().into_iter().flatten() {
                assert!(PARTS.contains(&piece.as_str()), "{piece}");
            }
            let map = &doc.scene;
            assert!(!looks.contains(&map.environment), "{} has no light of its own", s["name"]);
            looks.push(map.environment.clone());
            assert_eq!(map.objects.iter().filter(|o| o.name == "Ground").count(), 1);
            assert_eq!(map.objects.iter().any(|o| o.name == "Path"), !s["path"].is_null());
            let mut p = Play::new(map, doc.library.clone(), Path::new("no-scripts"));
            for _ in 0..120 * 40 {
                p.update(1.0 / 120.0, Input::default());
            }
            p.run("local n = 0 for _, t in player.data.lanes.troops do if math.abs(t.at.z) < 30 then n += 1 end end menu.set('n', n)").unwrap();
            let g = p.game();
            assert_eq!(g.log.errors, 0, "{}: {:?}", s["name"], g.log.lines);
            assert!(g.world.menus.get("n").and_then(|n| n.as_f64()).unwrap_or(0.0) > 0.0, "{}: no troops in the middle", s["name"]);
        }
    }

    /// The map seen from above can be every place it has, changed like the others, and goes on after it was saved.
    #[test]
    fn the_map_from_above_can_be_played() {
        let mut doc = crate::doc::Doc::open(&std::env::temp_dir().join(format!("railshot-above-{}", std::process::id())), None).unwrap();
        let ask = |doc: &mut crate::doc::Doc, op: Value| {
            let op = doc.resolve(&op).unwrap();
            doc.load_for(std::slice::from_ref(&op)).unwrap();
            doc.edit(|s, l| apply(s, &op, l)).unwrap_or_else(|e| panic!("{e} in {op}"));
        };
        ask(&mut doc, json!({ "op": "scene", "clear": true, "name": "above" }));
        ask(&mut doc, json!({ "op": "lanes", "layout": "classic", "heroes": 3 }));
        ask(&mut doc, json!({ "op": "match", "hero": { "who": "Toll", "name": "Ember", "health": 700, "mana": 500 }, "play_as": "Ember", "ability": { "who": "Ember", "slot": 2, "like": "Frost ring", "cost": 30 },
            "rules": { "wave": 20 }, "creatures": { "which": "giant", "health": 5000 }, "shops": { "good": { "name": "Cold iron", "price": 700, "gives": { "damage": 0.2 } } } }));
        let mut looks = vec![];
        for s in above::places().iter().rev() {
            ask(&mut doc, json!({ "op": "match", "map": { "scenery": s["name"] } }));
            for (piece, _) in s["blocks"].as_object().into_iter().flatten() {
                assert!(PARTS.contains(&piece.as_str()), "{piece}");
            }
            let map = doc.scene.clone();
            map.check().unwrap();
            assert!(!looks.contains(&map.environment), "{} has no light of its own", s["name"]);
            looks.push(map.environment.clone());
            let count = |k: &str| map.objects.iter().filter(|o| o.script.as_deref() == Some(k)).count();
            assert_eq!((count("champion"), count("lanes"), count("above"), count("mind"), map.land.is_some()), (6, 1, 1, 1, true), "{}", s["name"]);
            let you = map.objects.iter().find(|o| Some(o.id) == map.player.body).unwrap();
            assert_eq!((you.name.as_str(), &you.data["health"], you.solid), ("Ember", &json!(700), true));
            let mut p = Play::new(&map, doc.library.clone(), Path::new("no-scripts"));
            (0..120 * 40).for_each(|_| p.update(1.0 / 120.0, Input::default()));
            let look = "local n = 0 for _, t in player.data.lanes.troops do if vector.magnitude(t.at) < 30 then n += 1 end end menu.set('n', n) menu.set('time', player.data.lanes.time)";
            p.run(look).unwrap();
            let get = |p: &Play, k: &str| p.game().world.menus.get(k).and_then(|n| n.as_f64()).unwrap_or(0.0);
            assert_eq!(p.game().log.errors, 0, "{}: {:?}", s["name"], p.game().log.lines);
            assert!(get(&p, "n") > 0.0, "{}: no troops in the middle", s["name"]);
            if looks.len() == 1 {
                let state = p.snapshot(&map);
                let mut p = Play::new(&map, doc.library.clone(), Path::new("no-scripts"));
                p.restore(&state, &map, None);
                (0..120 * 10).for_each(|_| p.update(1.0 / 120.0, Input::default()));
                p.run(look).unwrap();
                assert_eq!(p.game().log.errors, 0, "{:?}", p.game().log.lines);
                assert!(get(&p, "time") > 48.0, "{}", get(&p, "time"));
            }
        }
        let other = json!({ "op": "match", "map": { "layout": "street" } });
        assert!(apply(&mut doc.scene.clone(), &other, &doc.library).unwrap_err().contains("new scene"));
    }

    /// Every number of lanes gives a map that loads and where nobody makes mistakes. Champions and troops reach the middle.
    #[test]
    fn every_size_can_be_played() {
        for (lanes, scenery) in [(1, "none"), (2, "gaslight"), (4, "none")] {
            let (scene, library) = made(json!({ "op": "lanes", "lanes": lanes, "scenery": scenery, "heroes": 2 }));
            let mut p = Play::new(&scene, library, Path::new("no-scripts"));
            for _ in 0..120 * 45 {
                p.update(1.0 / 120.0, Input::default());
            }
            p.run("local n = 0 for _, t in player.data.lanes.troops do if math.abs(t.at.z) < 30 then n += 1 end end menu.set('n', n)").unwrap();
            let g = p.game();
            assert_eq!(g.log.errors, 0, "{lanes} lanes: {:?}", g.log.lines);
            assert!(g.world.menus.get("n").and_then(|n| n.as_f64()).unwrap_or(0.0) > 0.0, "{lanes} lanes: no troops in the middle");
        }
    }

    #[test]
    fn the_pieces_of_the_shelf_work() {
        for p in &PIECES {
            match p.map() {
                Some(op) => assert!(ops(&op).is_ok(), "{}", p.name),
                None => {
                    Library::default().need(Path::new("none"), p.model).unwrap();
                    let mut o = Object::default();
                    p.make(&mut o);
                    assert!(o.script.is_some_and(|s| crate::ready::find(&s).is_some()), "{}", p.name);
                }
            }
        }
    }

    /// A match that is saved in the middle goes on where it was: the same money, health and troops.
    #[test]
    fn a_saved_match_goes_on() {
        let (scene, library) = made(json!({ "op": "lanes", "lanes": 1, "heroes": 2, "scenery": "none" }));
        let run = |p: &mut Play, seconds: usize| (0..seconds * 120).for_each(|_| p.update(1.0 / 120.0, Input::default()));
        let look = "local M, s = player.data.lanes, '' for _, u in player.data.field.all do if u.kind ~= 'troop' then s ..= string.format('%s %d %d;', u.name, u.health, u.total or 0) end end
            local parts = string.split(s, ';') table.sort(parts) menu.set('look', table.concat(parts, ';') .. ' ' .. #M.troops .. ' ' .. math.floor(M.time))";
        let mut p = Play::new(&scene, library.clone(), Path::new("no-scripts"));
        run(&mut p, 50);
        p.run(look).unwrap();
        let before = p.game().world.menus.get("look");
        let state = p.snapshot(&scene);
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        p.restore(&state, &scene, None);
        p.run(look).unwrap();
        assert_eq!(p.game().world.menus.get("look"), before);
        run(&mut p, 40);
        p.run("local n = 0 for id, u in player.data.field.all do if u.kind == 'troop' and u.health > 0 and not u.who.visible then n += 1 end end menu.set('hidden', n) menu.set('time', player.data.lanes.time)").unwrap();
        let g = p.game();
        assert_eq!(g.log.errors, 0, "{:?}", g.log.lines);
        assert_eq!(g.world.menus.get("hidden").and_then(|v| v.as_f64()), Some(0.0));
        assert!(g.world.menus.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0) > 88.0);
    }

    /// The change `match` can do all that its guide says, and what it makes plays without mistakes.
    #[test]
    fn a_match_can_be_changed() {
        let (mut scene, _) = made(json!({ "op": "lanes", "lanes": 3, "heroes": 2 }));
        let mut library = Library::default();
        for o in &scene.objects {
            o.model.iter().for_each(|m| drop(library.need(Path::new("none"), m)));
        }
        let own = scene.add(Object { name: "My statue".into(), ..Default::default() });
        for op in [
            json!({ "hero": { "who": "Tallow", "name": "Ember", "model": "character/lane-vesper", "health": 620, "attack": { "damage": 18, "rest": 0.2 } }, "play_as": "Ember" }),
            json!({ "ability": { "who": "Ember", "slot": 2, "like": "Frost ring", "damage": 120 } }),
            json!({ "ability": { "who": "Ember", "slot": 1, "cooldown": 3 } }),
            json!({ "add_hero": { "team": "enemy", "like": "Moth", "name": "Nightjar", "abilities": ["Net", "Long shot", { "name": "Mud", "does": "zone", "slow": 0.5 }] } }),
            json!({ "ability": { "who": "Nightjar", "slot": 4, "like": "Meteor" }, "remove_hero": "Juniper" }),
            json!({ "rules": { "wave": 20, "limit": 15, "income": 1.6 }, "sides": { "enemy": { "name": "Frost", "color": "#8fd0ff" } }, "troops": { "runner": { "health": 140 } } }),
            json!({ "towers": { "which": "enemy", "damage": 20 }, "creatures": { "which": "giant", "health": 4000 }, "boons": { "gives": "haste" } }),
            json!({ "shops": { "good": { "name": "Cold iron", "price": 700, "icon": "snow", "about": "Shots hurt more", "gives": { "damage": 0.2 } }, "remove": "Warm broth" } }),
            json!({ "map": { "lanes": 2, "length": 170, "blocks": { "deco-tower": null, "gas-lamp": ["kit/news-stand/1"] } } }),
        ] {
            let mut op = op;
            op["op"] = json!("match");
            for m in crate::doc::models_of(&op) {
                library.need(Path::new("none"), &m).unwrap();
            }
            apply(&mut scene, &op, &library).unwrap_or_else(|e| panic!("{e} in {op}"));
        }
        scene.check().unwrap();
        let all = |s: &str| scene.objects.iter().filter(|o| o.script.as_deref() == Some(s)).collect::<Vec<_>>();
        let hero = |n: &str| *all("champion").iter().find(|o| o.name == n).unwrap();
        // All of it is still there after the map was made anew, and nothing is there twice.
        let ember = hero("Ember");
        assert_eq!((scene.player.body, ember.model.as_deref()), (Some(ember.id), Some("character/lane-vesper")));
        assert_eq!((&ember.data["health"], &ember.data["attack"]), (&json!(620), &json!({ "damage": 18 })), "what is usual isn't written down");
        let abilities = change::abilities(ember);
        assert_eq!((&abilities[0]["name"], &abilities[0]["cooldown"], &abilities[1]["name"], &abilities[1]["damage"]), (&json!("Lamp oil"), &json!(3), &json!("Frost ring"), &json!(120)));
        assert_eq!((all("champion").len(), all("lanes").len(), change::abilities(hero("Nightjar")).len()), (4 - 1 + 1, 1, 4));
        let m = &all("lanes")[0].data;
        assert_eq!((&m["wave"], m.get("income"), m["lanes"].as_array().unwrap().len()), (&json!(20), None, 2));
        assert_eq!((&m["teams"]["enemy"]["name"], &m["troops"]["runner"]["health"]), (&json!("Frost"), &json!(140)));
        let goods = all("market")[0].data["goods"].as_array().unwrap();
        assert!(goods.iter().any(|g| g["name"] == "Cold iron") && !goods.iter().any(|g| g["name"] == "Warm broth"));
        assert!(scene.get(own).is_some_and(|o| o.name == "My statue"));
        let models = |s: &str| scene.objects.iter().filter(|o| o.model.as_deref().is_some_and(|m| m.contains(s))).count();
        assert_eq!((models("deco-tower"), models("gas-lamp"), models("hearth")), (0, 0, 2));
        assert!(models("news-stand") > 10);

        let mut p = Play::new(&scene, Rc::new(library), Path::new("no-scripts"));
        for _ in 0..120 * 30 {
            p.update(1.0 / 120.0, Input::default());
        }
        // Whoever is beaten doesn't stay: the figure is used again.
        let lie = "local M = player.data.lanes menu.set('lie', #(M.beaten or {}))";
        p.run("player.position = player.data.lanes.troops[1].at + vec(0, 0.2, 0)").unwrap();
        p.update(1.0 / 120.0, Input::default());
        p.run("for _, t in player.data.lanes.troops do send('hit', { object = t.id, damage = 9999, by = 'test' }) end").unwrap();
        for (seconds, some) in [(0.3, true), (2.5, false)] {
            for _ in 0..(120.0 * seconds) as usize {
                p.update(1.0 / 120.0, Input::default());
            }
            p.run(lie).unwrap();
            assert_eq!(p.game().world.menus.get("lie").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0, some, "after {seconds} s");
        }
        assert_eq!(p.game().log.errors, 0, "{:?}", p.game().log.lines);

        // Mistakes say what would be right, and a change that fails is not half done: `Doc` gives the old scene back.
        let library = Library::default();
        for (op, word) in [
            (json!({ "hero": { "who": "Nobody" } }), "Ember"), (json!({ "hero": { "who": "Ember", "healt": 1 } }), "health"), (json!({ "ability": { "who": "Ember", "slot": 1, "like": "Rocket" } }), "Frost ring"),
            (json!({ "ability": { "who": "Ember", "slot": 1, "does": "explode" } }), "bolt"), (json!({ "ability": { "who": "Ember", "slot": 9 } }), "1 to 4"), (json!({ "rules": { "wave": 0 } }), "4 to 300"),
            (json!({ "towers": { "which": "nowhere" } }), "nothing"), (json!({ "weather": 1 }), "lanes_guide"), (json!({ "play_as": "Nightjar" }), "other side"), (json!({ "map": { "lanes": 9 } }), "1 to 4"),
            (json!({ "shops": { "good": { "name": "X", "gives": { "luck": 1 } } } }), "armor"), (json!({ "map": { "blocks": { "roof": "x" } } }), "tenement"),
        ] {
            let mut op = op;
            op["op"] = json!("match");
            let e = apply(&mut scene.clone(), &op, &library).unwrap_err();
            assert!(e.contains(word), "{e}");
        }
    }

    /// The tables say the same as the scripts.
    #[test]
    fn the_usual_settings_are_those_of_the_scripts() {
        let script = |n: &str| crate::ready::find(n).unwrap().source;
        let (lanes, market) = (script("lanes"), script("market"));
        for (name, _, v) in rules::TROOPS {
            let line = lanes.lines().find(|l| l.trim().starts_with(&format!("{name} = {{ health"))).unwrap();
            for (k, v) in rules::TROOP.iter().zip(v) {
                assert!(v == 0.0 || line.contains(&format!("{} = {v}", k.name)), "{name} {}: {line}", k.name);
            }
        }
        for g in change::goods() {
            assert!(market.contains(&format!("name = \"{}\", icon = \"{}\", price = {}", g["name"].as_str().unwrap(), g["icon"].as_str().unwrap(), g["price"])), "{g}");
        }
        assert_eq!(market.matches("gives = {").count(), change::goods().len());
        rules::goods(&json!(change::goods())).unwrap();
        for s in ["lanes", "tower", "camp", "boon", "market", "champion"] {
            for f in rules::of(s).unwrap() {
                let usual = f.usual(s, &|_| None);
                if let Some(at) = script(s).find(&format!("set.{} or ", f.name)).filter(|_| usual.is_number()) {
                    let word: String = script(s)[at..].split(" or ").nth(1).unwrap().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                    assert!(word.is_empty() || word.parse::<f64>().unwrap() == usual.as_f64().unwrap(), "{s} {}: {word} and {usual}", f.name);
                }
                // What people can set has to be something that the script reads.
                assert!(script(s).contains(&format!("set.{}", f.name)), "{s} doesn't read {}", f.name);
            }
        }
        // All that is ready is without mistakes, with effects that exist.
        let effects: Vec<_> = crate::vfx::ready::names().collect();
        for a in rules::ready() {
            rules::ability(&a, "a test").unwrap();
            assert!(a["effect"].as_str().is_none_or(|e| effects.iter().any(|n| *n == e)), "{a}");
        }
        rules::goods(&json!(above::goods())).unwrap();
        for h in heroes().into_iter().chain(above::heroes()) {
            rules::champion(h.as_object().unwrap(), &[]).unwrap();
        }
        assert!(rules::guide().len() < 20_000, "{}", rules::guide().len());
    }

    #[test]
    fn mistakes_are_explained() {
        for (op, word) in [(json!({ "op": "lanes", "lanes": 9 }), "1 to 4"), (json!({ "op": "lanes", "way": 1 }), "no field 'way'"), (json!({ "op": "lanes", "scenery": "moon" }), "gaslight")] {
            assert!(ops(&op).unwrap_err().contains(word));
        }
    }

    /// What a whole match of the computer against itself looks like: `LANES_MINUTES=12 cargo test --profile fast -p railshot a_match -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_match_to_look_at() {
        let minutes: f32 = std::env::var("LANES_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(12.0);
        let above = std::env::var("LANES_ABOVE").is_ok();
        let (mut scene, library) = made(if above { json!({ "op": "lanes", "layout": "classic" }) } else { json!({ "op": "lanes", "lanes": 3, "heroes": 3 }) });
        // Without a player the computer plays all six. A folder with scripts replaces the ready ones, so nothing has to be built to try a number.
        if std::env::var("LANES_BOTS").is_ok() {
            scene.player.body = None;
            if let Some(o) = scene.objects.iter_mut().find(|o| o.script.as_deref() == Some("mind")) {
                o.data.insert("everybody".into(), json!(true));
            }
        }
        let scripts = std::env::var("LANES_SCRIPTS").unwrap_or("no-scripts".into());
        let mut p = Play::new(&scene, library, Path::new(&scripts));
        let begun = std::time::Instant::now();
        for i in 0..(minutes * 60.0 * 120.0) as usize {
            p.update(1.0 / 120.0, Input::default());
            if i % 3600 == 3599 {
                p.run(
                    "local M, all = player.data.lanes, player.data.field.all
                    local s = string.format('%d:%02d troops %d shots %d', M.time // 60, M.time % 60, #M.troops, #M.shots)
                    for _, u in all do if u.kind == 'champion' then local f = u.at or u.who.feet s ..= string.format(' | %s %d/%d $%d %d-%d (%d,%d,%d)', u.name, u.health or 0, u.max or 0, u.total or 0, u.kills or 0, u.deaths or 0, f.x, f.y, f.z) end end
                    for _, u in all do if u.kind == 'tower' or u.kind == 'core' then s ..= string.format(' %s%d', u.team:sub(1,1), (u.health or 0) / (u.max or 1) * 100) end end
                    if M.over then s ..= ' OVER ' .. M.over end
                    menu.set('sum', s)",
                ).unwrap();
                let over = p.game().world.menus.get("sum").is_some_and(|v| v.to_string().contains("OVER"));
                println!("{:.0} s: {}", begun.elapsed().as_secs_f32(), p.game().world.menus.get("sum").map(|v| v.to_string()).unwrap_or_default());
                // Anything else that one wants to know: code that sets the display value "more".
                if let Ok(code) = std::env::var("LANES_ASK") {
                    p.run(&code).unwrap();
                    println!("    {}", p.game().world.menus.get("more").map(|v| v.to_string()).unwrap_or_default());
                }
                if p.game().log.errors > 0 {
                    println!("{:?}", p.game().log.lines);
                }
                if over {
                    break;
                }
            }
        }
    }
}

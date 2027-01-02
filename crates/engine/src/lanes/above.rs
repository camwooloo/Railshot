//! The map that matches seen from above are played on: three lanes, woods with creatures between them, a river across, and a base in two corners.
//! It is made of one shape for the land and lists of places, so that everything stands the same for both sides.
//! How it is played is in the scripts `above` (camera and mouse), `mind` (the computer) and `champion`.

use super::{Map2, Plan, SIDES, TROOPS};
use glam::{Vec2, vec2};
use serde_json::{Value, json};

/// From the middle to the edge of the map, in metres.
pub const HALF: f32 = 70.0;
/// The land goes on behind the edge, as far as the camera sees.
const LAND: f32 = 192.0;
const STEP: f32 = 0.5;
const HEARTH: Vec2 = vec2(-54.0, 54.0);
/// From above champions are larger and troops smaller than they are, so that nobody gets lost in a crowd.
pub const CHAMPIONS: f32 = 1.2;
const TROOPS_SIZE: f64 = 0.8;
const SPAWN: Vec2 = vec2(-62.5, 62.5);
const RIVER: [[f32; 2]; 5] = [[-52.0, -52.0], [-26.0, -20.0], [0.0, 0.0], [26.0, 20.0], [52.0, 52.0]];
/// Camps on the own side of the river, left of the middle lane. The others are the same, mirrored.
const CAMPS: [[f32; 2]; 3] = [[-42.0, 18.0], [-40.0, -14.0], [-24.0, 4.0]];
/// Ways through the woods, left of the middle lane.
const WAYS: [&[[f32; 2]]; 6] = [
    &[[-46.0, 42.0], [-42.0, 18.0], [-39.0, 2.0], [-40.0, -14.0], [-36.0, -28.0]],
    &[[-42.0, 18.0], [-24.0, 4.0], [-13.0, -9.0]],
    &[[-24.0, 4.0], [-31.0, -6.0], [-40.0, -14.0]],
    &[[-24.0, 4.0], [-13.0, 13.0]],
    &[[-40.0, -14.0], [-58.0, -12.0]],
    &[[-42.0, 18.0], [-32.0, 29.0]],
];
/// Where the great ones live, each beside the river.
const PIT: Vec2 = vec2(-22.0, -32.0);
/// High grass to hide in: where and how large. The other half is the same, turned around the middle.
const BUSHES: [[f32; 3]; 8] = [[-55.6, -2.0, 2.0], [-55.6, -32.0, 2.0], [-37.0, -33.0, 2.2], [-9.0, -14.0, 2.0], [-33.0, 10.5, 1.8], [-40.0, 6.0, 1.7], [-10.5, 33.0, 1.8], [-6.0, 41.0, 1.7]];

/// Where the shops of the own side stand, and which way they look.
const SHOPS: [(f32, f32, f32); 2] = [(-67.0, 54.0, 90.0), (-54.0, 67.0, 180.0)];

/// Towers of the own side, for each lane: far out, half way, and at the gate of the base.
const TOWERS: [[[f32; 2]; 3]; 3] = [
    [[-64.3, -20.0], [-55.8, 10.0], [-64.3, 34.0]],
    [[-12.5, 19.5], [-31.0, 24.5], [-37.5, 43.5]],
    [[20.0, 64.3], [-10.0, 55.8], [-34.0, 64.3]],
];

fn across(p: Vec2) -> Vec2 {
    // To the other side of the middle lane.
    vec2(-p.y, -p.x)
}

/// The places that such a map can be.
pub fn places() -> Vec<Value> {
    serde_json::from_str(include_str!("places.json")).expect("the places of the engine can be read")
}
pub fn heroes() -> Vec<Value> {
    serde_json::from_str(include_str!("classic.json")).expect("the heroes of the engine can be read")
}
pub fn goods() -> Vec<Value> {
    serde_json::from_str(include_str!("wares.json")).expect("the goods can be read")
}
/// How its heroes look: painted ones in mixes and colours of their own.
pub const LOOKS: [(&str, &str); 10] = [
    ("marlow", r##"{"look": "hero", "height": 1.95, "hero": {"name": "lamplighter"}}"##),
    ("hazel", r##"{"look": "hero", "height": 1.85, "hero": {"name": "beekeeper", "colors": {"main": "#d8b25a", "second": "#5a3b1c", "scarf": "#e8d9a8"}}}"##),
    ("toll", r##"{"look": "hero", "height": 2.5, "hero": {"name": "bellfounder"}}"##),
    ("burdock", r##"{"look": "hero", "height": 1.65, "hero": {"name": "ratcatcher", "colors": {"main": "#5c7a3e", "second": "#3a2c20", "scarf": "#d0a040"}}}"##),
    ("pleat", r##"{"look": "hero", "height": 2.1, "hero": {"name": "tailor", "colors": {"main": "#2f6f8f", "lining": "#e8c070"}}}"##),
    ("sparrow", r##"{"look": "hero", "height": 1.75, "hero": {"name": "kite-flyer"}}"##),
    ("nettle", r##"{"look": "hero", "height": 1.85, "hero": {"name": "lamplighter", "head": "beekeeper", "hat": "beekeeper", "back": "none", "colors": {"main": "#7a2f5a", "second": "#2a1f30", "scarf": "#c8e05a", "flame": "#9be04a"}}}"##),
    ("ashlar", r##"{"look": "hero", "height": 2.45, "hero": {"name": "bellfounder", "back": "none", "colors": {"main": "#5d6a86", "second": "#2b3244", "leather": "#8a5a3a", "brass": "#b8c4d8", "skin": "#8f6a58"}}}"##),
    ("quill", r##"{"look": "hero", "height": 2.0, "hero": {"name": "tailor", "hat": "lamplighter", "back": "kite-flyer", "colors": {"main": "#8f2f3a", "second": "#241a24", "lining": "#e0d0b0"}}}"##),
    ("sedge", r##"{"look": "hero", "height": 1.7, "hero": {"name": "ratcatcher", "hat": "beekeeper", "colors": {"main": "#3f4f9a", "second": "#1f2440", "scarf": "#ff8a5a"}}}"##),
];

fn to_line(p: Vec2, line: &[[f32; 2]]) -> f32 {
    line.windows(2).map(|w| {
        let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
        p.distance(a.lerp(b, t))
    }).fold(f32::MAX, f32::min)
}
/// The three lanes from the own base to the other one: left and up, the middle, down and right.
fn lanes() -> [Vec<[f32; 2]>; 3] {
    let first = vec![[-57.0, 46.0], [-60.0, 34.0], [-60.0, -42.0], [-57.5, -52.0], [-52.0, -57.5], [-42.0, -60.0], [34.0, -60.0], [46.0, -57.0]];
    let last = first.iter().rev().map(|p| [-p[0], -p[1]]).collect();
    [first, vec![[-48.0, 48.0], [48.0, -48.0]], last]
}
/// The four parts of the woods: a place left of the middle lane on the own side, and the same one in the others.
fn four(p: Vec2) -> [Vec2; 4] {
    [p, across(p), -p, -across(p)]
}

/// Random but always the same, between 0 and 1, smooth over about `wide` metres, and the same for both sides.
fn rough(p: Vec2, wide: f32) -> f32 {
    let dot = |x: f32, y: f32| {
        let n = (x as i32).wrapping_mul(374761393).wrapping_add((y as i32).wrapping_mul(668265263));
        let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) as u32 % 1024) as f32 / 1023.0
    };
    let one = |p: Vec2| {
        let p = p / wide;
        let c = p.floor();
        let f = (p - c) * (p - c) * (Vec2::splat(3.0) - 2.0 * (p - c));
        let side = |y: f32| dot(c.x, c.y + y) + (dot(c.x + 1.0, c.y + y) - dot(c.x, c.y + y)) * f.x;
        side(0.0) + (side(1.0) - side(0.0)) * f.y
    };
    (one(p) + one(-p)) * 0.5
}
fn smooth(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The shape of the land.
struct Ground {
    lanes: [Vec<[f32; 2]>; 3],
}
impl Ground {
    /// How far it is from here to where one can walk. Below 0 one is there.
    fn off(&self, p: Vec2) -> f32 {
        let mut d = self.lanes.iter().map(|l| to_line(p, l)).fold(f32::MAX, f32::min) - 5.6;
        d = d.min(to_line(p, &RIVER) - 5.6);
        for p in [p, -p] {
            d = d.min(p.distance(HEARTH) - 16.0).min(p.distance(SPAWN) - 7.5).min(p.distance(PIT) - 6.6);
        }
        for p in four(p) {
            d = CAMPS.iter().map(|c| p.distance(Vec2::from(*c)) - 4.6).fold(d, f32::min);
            d = WAYS.iter().map(|w| to_line(p, w) - 2.3).fold(d, f32::min);
        }
        d + (rough(p, 3.0) - 0.5) * 1.1
    }
    fn height(&self, p: Vec2) -> f32 {
        let d = self.off(p);
        let wall = smooth(-0.1, 1.75, d) * (2.3 + rough(p, 5.0) * 1.1) + smooth(2.0, 7.0, d) * rough(p, 9.0) * 1.3;
        // Behind the edge it rises into hills.
        let out = (p.abs().max_element() - HALF).max(0.0);
        let hills = smooth(0.0, 22.0, out) * (4.0 + rough(p, 17.0) * 7.0);
        // The bed of the river, which the lanes ford.
        let bed = to_line(p, &RIVER);
        let ford = self.lanes.iter().map(|l| to_line(p, l)).fold(f32::MAX, f32::min);
        wall + hills - smooth(5.4, 3.0, bed) * (0.5 + 0.3 * smooth(3.0, 6.5, ford))
    }
    /// Whether something so tall can stand here without hiding a place to walk on, which the camera sees from the south.
    fn hides(&self, p: Vec2, tall: f32, wide: f32) -> bool {
        let long = (self.height(p) + tall) * 0.7;
        (0..=(long.ceil() as i32)).any(|i| [-wide, 0.0, wide].iter().any(|x| self.off(p + vec2(*x, -(i as f32).min(long))) < 0.3))
    }
}

pub(super) fn ops(p: &Plan, m: &mut Map2) {
    let g = Ground { lanes: lanes() };
    let at = |p: Vec2| [p.x, p.y];

    // THE LAND.
    let place = &p.place;
    m.ops.push(json!({ "op": "land", "do": "make", "shape": "flat", "size": LAND, "step": STEP, "steep": 44, "layers": place["layers"] }));
    let n = (LAND / STEP) as i32;
    let rows: Vec<Vec<f32>> = (0..=n).map(|z| (0..=n).map(|x| {
        let h = g.height(vec2(x as f32, z as f32) * STEP - LAND * 0.5);
        (h * 100.0).round() * 0.01
    }).collect()).collect();
    m.ops.push(json!({ "op": "land", "do": "grid", "heights": rows }));
    let mut wear = vec![];
    let mut paint = |along: Value, radius: f32, layer: &str, amount: f32, soft: f32| {
        let one = along[0].is_number();
        m.ops.push(json!({ "op": "land", "do": "paint", if one { "at" } else { "along" }: along, "radius": radius, "layer": layer, "amount": amount, "soft": soft }));
    };
    paint(json!(RIVER), 7.4, "sand", 1.0, 0.35);
    for p in [PIT, -PIT] {
        paint(json!(at(p)), 7.5, "earth", 0.8, 0.7);
    }
    for (i, w) in WAYS.iter().enumerate() {
        for k in 0..4 {
            let way: Vec<[f32; 2]> = w.iter().map(|q| at(four(Vec2::from(*q))[k])).collect();
            paint(json!(way), if i == 0 { 2.0 } else { 1.7 }, "earth", 0.55, 0.9);
        }
    }
    for c in CAMPS {
        for q in four(Vec2::from(c)) {
            paint(json!(at(q)), 4.6, "earth", 0.7, 0.8);
        }
    }
    for l in &g.lanes {
        paint(json!(l), 4.3, "path", 1.0, 0.45);
    }
    // Trodden, mossy and bare places, so that no ground is all the same.
    for k in 0..520 {
        let q = vec2(m.roll(1400) as f32, m.roll(1400) as f32) * 0.1 - HALF;
        let lane = g.lanes.iter().map(|l| to_line(q, l)).fold(f32::MAX, f32::min);
        let size = 0.9 + m.roll(18) as f32 * 0.1;
        let (layer, amount) = if lane < 3.6 { ([1, 0, 1][k % 3], 0.34) } else if lane < 5.4 { (0, 0.6) } else { ([1, 3, 1][k % 3], 0.26) };
        wear.push(json!({ "op": "land", "do": "paint", "at": at(q), "radius": size, "layer": layer, "amount": amount, "soft": 1.0 }));
    }
    m.ops.append(&mut wear);
    let mut paint = |along: Value, radius: f32, layer: &str, amount: f32, soft: f32| {
        m.ops.push(json!({ "op": "land", "do": "paint", "at": along, "radius": radius, "layer": layer, "amount": amount, "soft": soft }));
    };
    for s in [1.0, -1.0] {
        paint(json!(at(HEARTH * s)), 15.0, "path", 1.0, 0.3);
        paint(json!(at(SPAWN * s)), 7.0, "path", 1.0, 0.4);
    }
    if !place["water"].is_null() {
        // One plane below everything. It only shows where the bed of the river is lower.
        m.ops.push(json!({ "op": "add", "object": { "name": "Water", "shape": "box", "material": "plain", "surface": "water", "tint": place["water"], "size": [2.0 * HALF, 0.1, 2.0 * HALF], "position": [0.0, -0.37, 0.0], "solid": false, "locked": true } }));
    }

    // THE MATCH.
    let way = |l: &[[f32; 2]]| l.iter().map(|p| [p[0], 0.0, p[1]]).collect::<Vec<_>>();
    let mut data = p.settings.clone();
    for (k, v) in [("view", json!("above")), ("rewards", json!("last_hit")), ("sight", json!(14)), ("wide", json!(2.4)), ("wave", json!(26)), ("first", json!(12)), ("income", json!(1.1)), ("crumble", json!(12))] {
        data.entry(k).or_insert(v);
    }
    if !data.contains_key("troops") {
        data.insert("troops".into(), json!({
            "runner": { "health": 120, "damage": 9, "rest": 1.3, "reach": 5.5, "speed": 3.4, "worth": 21 },
            "bruiser": { "health": 210, "damage": 9, "rest": 1.1, "reach": 1.9, "speed": 3.4, "worth": 27 },
            "mender": { "health": 105, "damage": 6, "rest": 1.6, "reach": 5.5, "speed": 3.4, "worth": 30, "heals": 9 },
        }));
    }
    if !data.contains_key("teams") {
        data.insert("teams".into(), json!({ "player": { "name": "Sunward", "color": "#4aa8ff" }, "enemy": { "name": "Duskward", "color": "#ff5a4a" } }));
    }
    let names = [("Upper lane", "#e8c05a"), ("Middle lane", "#b0d070"), ("Lower lane", "#e09058")];
    data.insert("lanes".into(), g.lanes.iter().zip(names).map(|(l, (name, color))| json!({ "name": name, "color": color, "points": way(l) })).collect());
    data.insert("corners".into(), json!([-HALF, -HALF, 2.0 * HALF]));
    data.insert("river".into(), json!(RIVER));
    data.insert("ways".into(), WAYS.iter().flat_map(|w| (0..4).map(|k| json!(w.iter().map(|q| at(four(Vec2::from(*q))[k])).collect::<Vec<_>>()))).collect());
    data.insert("bushes".into(), BUSHES.iter().flat_map(|b| [json!(b), json!([-b[0], -b[1], b[2]])]).collect());
    m.ops.push(json!({ "op": "add", "object": { "name": "Match", "shape": "none", "solid": false, "position": [0.0, 1.0, 0.0], "script": "lanes", "data": data } }));
    for (name, script) in [("Camera and mouse", "above"), ("Computer players", "mind")] {
        m.ops.push(json!({ "op": "add", "object": { "name": name, "shape": "none", "solid": false, "position": [0.0, 2.0, 0.0], "script": script } }));
    }
    for (t, team) in SIDES.iter().enumerate() {
        for (i, (kind, block)) in TROOPS.iter().enumerate() {
            let q = (SPAWN + vec2(i as f32 * 1.5, 3.0)) * [1.0, -1.0][t];
            m.with(block, t as u32 + 3, [q.x, 0.0, q.y], 0.0, &format!("Troop {kind} {team}"), json!({ "visible": false, "solid": false, "locked": true }));
            if let Some(o) = m.ops.last_mut() {
                o["scale"] = json!(o["scale"].as_f64().unwrap_or(1.0) * TROOPS_SIZE);
            }
        }
    }

    // BOTH SIDES, turned around the middle.
    for (t, team) in SIDES.iter().enumerate() {
        let (s, v) = ([1.0, -1.0][t], t as u32 + 1);
        // Towards the other base.
        let turn = [135.0, -45.0][t];
        let to = |x: f32, z: f32| [x * s, 0.0, z * s];
        let tower = |data: Value| json!({ "script": "tower", "locked": true, "data": data });
        // Nobody walks up its steps, where the stones would hold them.
        let [x, y, z] = to(HEARTH.x, HEARTH.y);
        m.ops.push(json!({ "op": "add", "object": { "name": "Edge of the heart", "shape": "cylinder", "size": [9.2, 3.0, 9.2], "position": [x, y + 1.5, z], "visible": false, "locked": true } }));
        m.with("hearth", v, to(HEARTH.x, HEARTH.y), turn, &format!("Heart {team}"), tower(json!({ "team": team, "core": true, "name": "the heart", "range": 9, "damage": 60, "health": 3200 })));
        // Each lane has three: far out, half way, and at the gate of the base.
        let spots = TOWERS;
        for (i, all) in spots.iter().enumerate() {
            // Seen from the other base, its upper lane is the lower one.
            let lane = if t == 0 { i } else { 2 - i };
            for (k, q) in all.iter().enumerate() {
                let (health, damage, worth) = [(1500, 62, 90), (1900, 74, 110), (2300, 86, 130)][k];
                let name = format!("the {} tower of the {}", ["outer", "inner", "gate"][k], names[lane].0.to_lowercase());
                m.with(if k == 2 { "lamp-keeper" } else { "watch-lamp" }, v, to(q[0], q[1]), turn, &format!("Tower {} {} {team}", lane + 1, k + 1), tower(json!({ "team": team, "lane": lane + 1, "order": k + 1, "name": name, "health": health, "damage": damage, "range": 8.5, "worth": worth })));
            }
        }
        for (x, z, yaw) in SHOPS {
            m.with("curio-shop", v, to(x, z), yaw + 180.0 * t as f32, "Shop", json!({ "script": "market", "locked": true, "data": { "team": team, "near": 15, "title": "The travelling shop", "goods": goods() } }));
        }
        let mine: Vec<&Value> = p.heroes.iter().filter(|h| h["team"] == **team || t == 0 && h["team"].is_null()).collect();
        for (i, h) in mine.iter().enumerate() {
            let mut data = h.as_object().cloned().unwrap_or_default();
            let model = data.remove("model").unwrap_or_default();
            // Middle, upper, the woods, and two below.
            let lane = [2, 1, 1, 3, 3][i % 5];
            for (k, usual) in [("team", json!(team)), ("skill", json!(p.skill)), ("lane", json!(if t == 0 { lane } else { 4 - lane })), ("role", json!(if i % 5 == 2 && mine.len() > 3 { "jungle" } else { "lane" }))] {
                if data.get(k).is_none_or(Value::is_null) {
                    data.insert(k.into(), usual);
                }
            }
            let q = SPAWN + Vec2::from_angle(i as f32 * 1.2566 - 0.8) * if mine.len() > 1 { 2.6 } else { 0.0 };
            let name = data.get("name").and_then(Value::as_str).unwrap_or("Champion").to_string();
            let [x, _, z] = to(q.x, q.y);
            m.ops.push(json!({ "op": "place", "block": model, "scale": CHAMPIONS, "name": name, "at": [x, z], "yaw": turn, "object": { "script": "champion", "data": data } }));
        }
    }

    // THE WOODS.
    for (i, c) in CAMPS.iter().enumerate() {
        for (k, q) in four(Vec2::from(*c)).into_iter().enumerate() {
            let pair: &[f32] = if i == 1 { &[0.0] } else { &[-1.1, 1.1] };
            for (n, d) in pair.iter().enumerate() {
                let data = if i == 1 { json!({ "first": 20, "health": 620, "damage": 30, "worth": 74, "again": 75 }) } else { json!({ "first": 20, "health": 300, "damage": 17, "worth": 36, "again": 60 }) };
                m.with("gutter-golem", 1 + ((i + n) % 2) as u32, [q.x + d, 0.0, q.y - d * 0.6], k as f32 * 90.0, "Golem", json!({ "script": "camp", "data": data }));
            }
        }
    }
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        m.with("boiler-giant", 1 + i as u32, [PIT.x * s, 0.0, PIT.y * s], if i == 0 { 45.0 } else { -135.0 }, "Great golem", json!({ "script": "camp", "data": { "giant": true, "name": "the elder golem", "first": 180 + i * 90, "health": 3600, "damage": 70, "again": 240 } }));
        m.with("boon-ring", 1, [-13.0 * s, 0.0, -10.0 * s], 0.0, "Boon", json!({ "script": "boon", "solid": false, "data": { "first": 60, "again": 90 } }));
    }

    dress(p, m, &g);

    // WHAT GROWS AND LIES AROUND. Nothing of it hides where somebody can walk.
    let loose = json!({ "solid": false, "locked": true });
    let put = |m: &mut Map2, piece: &str, v: u32, q: Vec2, yaw: f32, size: f32| {
        if let Some((block, v, scale)) = m.stands_in(piece, v) {
            m.ops.push(json!({ "op": "place", "block": block, "variant": v, "scale": scale * size, "at": at(q), "yaw": yaw, "object": loose }));
        }
    };
    let tall = place["tall"].as_f64().unwrap_or(4.5) as f32;
    let mut stands: Vec<(Vec2, f32)> = vec![];
    // How many tries, how tall, how wide, how far apart, and how far from where one walks.
    for (piece, count, tall, wide, apart, from) in [("tree", 5200, tall, 0.9, 2.2f32, 1.5), ("ruin", 420, 1.9, 0.4, 9.0, 1.5), ("boulder", 900, 0.9, 0.6, 3.4, 1.3), ("bush", 6500, 0.9, 0.4, 1.25, 1.25)] {
        let mut same: Vec<Vec2> = vec![];
        for _ in 0..count {
            let q = vec2(m.roll(1800) as f32, m.roll(1800) as f32) * 0.1 - 90.0;
            let size = 0.75 + m.roll(50) as f32 * 0.01;
            let d = g.off(q);
            // Behind the edge the woods end after a while.
            if d < from || q.abs().max_element() > HALF + 12.0 && m.roll(3) > 0 || g.hides(q, tall * size, wide) || same.iter().any(|o| o.distance(q) < apart) || stands.iter().any(|(o, r)| o.distance(q) < *r) {
                continue;
            }
            same.push(q);
            let (v, yaw) = (1 + m.roll(5), m.roll(360) as f32);
            put(m, piece, v, q, yaw, size);
        }
        let room = [1.0, 0.9, 0.9, 0.0][["tree", "ruin", "boulder", "bush"].iter().position(|p| *p == piece).unwrap_or(0)];
        stands.extend(same.into_iter().map(|q| (q, room)));
    }
    // Small things at the foot of the walls and beside the ways, low enough to walk over.
    for (piece, count, near, far) in [("sprig", 3800, -2.6, 0.0), ("pebble", 420, -1.3, 0.1)] {
        for _ in 0..count {
            let q = vec2(m.roll(1400) as f32, m.roll(1400) as f32) * 0.1 - HALF;
            let size = 0.7 + m.roll(60) as f32 * 0.01;
            let d = g.off(q);
            if d > near && d < far && to_line(q, &RIVER) > 4.5 {
                let (v, yaw) = (1 + m.roll(5), m.roll(360) as f32);
                put(m, piece, v, q, yaw, size);
            }
        }
    }
    for b in BUSHES {
        for s in [1.0, -1.0] {
            for i in 0..14 {
                let q = (vec2(b[0], b[1]) + Vec2::from_angle(i as f32 * 2.4) * b[2] * ((i as f32 + 0.5) / 14.0).sqrt()) * s;
                put(m, "high-grass", 1 + i % 3, q, i as f32 * 77.0, 1.0);
            }
        }
    }
    // Lights along the lanes, where the edge is.
    for (x, z) in [(-65.3, -6.0), (-65.3, 20.0), (-65.3, -36.0), (-22.0, 13.5), (-45.5, 37.0), (4.0, 65.3), (30.0, 65.3), (-22.0, 65.3)] {
        for s in [1.0, -1.0] {
            // Out of the rock, to where the ground is flat.
            let mut q = vec2(x, z) * s;
            for _ in 0..40 {
                if g.off(q) < -0.55 {
                    break;
                }
                q -= uphill(&g, q) * 0.15;
            }
            put(m, "light", 1, q, 0.0, 1.0);
        }
    }
    let spawn = vec2(SPAWN.x, SPAWN.y);
    m.ops.push(json!({ "op": "scene", "spawn": [spawn.x, 0.1, spawn.y], "spawn_yaw": 0.0, "player": { "kind": "none", "fov": 40.0 } }));
}

/// The direction away from where one can walk.
fn uphill(g: &Ground, q: Vec2) -> Vec2 {
    let d = |v: Vec2| g.off(q + v) - g.off(q - v);
    vec2(d(vec2(0.3, 0.0)), d(vec2(0.0, 0.3))).normalize_or_zero()
}

/// What makes the map look lived in, and is only looked at: rock in front of the steep ground, stones along the lanes, the shore, the bases and the homes of creatures.
fn dress(p: &Plan, m: &mut Map2, g: &Ground) {
    let at = |p: Vec2| [p.x, p.y];
    // Flat things leave no shadow that anybody could see.
    let mut put = |m: &mut Map2, piece: &str, v: u32, q: [f32; 3], yaw: f32, size: f32, shadow: bool| {
        let own = m.blocks.contains_key(piece);
        if let Some((block, v, scale)) = if own { m.stands_in(piece, v) } else { Some((format!("vale-{piece}"), v, 1.0)) } {
            m.ops.push(json!({ "op": "place", "block": block, "variant": v, "scale": scale * size, "at": q, "yaw": yaw, "object": { "solid": false, "locked": true, "shadow": shadow } }));
        }
    };
    // Snow and ice are the variants from 5 on.
    let more = if p.place["cold"] == true { 4 } else { 0 };
    let way = |q: Vec2| uphill(g, q);

    // ROCK along every wall that the camera can see.
    let n = (2.0 * HALF / 0.4) as i32;
    let mut stood: Vec<Vec2> = vec![];
    for z in -4..n + 4 {
        for x in -4..n + 4 {
            let q = vec2(x as f32, z as f32) * 0.4 - HALF;
            let d = g.off(q);
            if !(0.3..0.75).contains(&d) {
                continue;
            }
            // On to where the wall begins, looking away from it.
            let up = way(q);
            let q = q - up * (d - 0.35);
            if up.y > 0.82 || up == Vec2::ZERO || stood.iter().rev().take(900).any(|o| o.distance_squared(q) < 1.45 * 1.45) {
                continue;
            }
            stood.push(q);
            let (v, size) = (1 + m.roll(4) + more, (g.height(q + up * 1.6) + 0.15).clamp(1.5, 3.3) / 2.6);
            put(m, "ledge", v, [q.x, g.height(q - up * 0.5), q.y], (-up.x).atan2(-up.y).to_degrees(), size, true);
        }
    }

    // THE LANES: stones at their edges, and old slabs in them.
    let clear = |q: Vec2| to_line(q, &RIVER) > 7.5 && [q, -q].iter().all(|q| q.distance(HEARTH) > 15.5 && q.distance(SPAWN) > 7.5);
    for (i, l) in g.lanes.iter().enumerate() {
        for w in l.windows(2) {
            let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
            let along = (b - a).normalize();
            let mut s = 0.95;
            while s < a.distance(b) {
                for side in [-1.0, 1.0] {
                    let q = a + along * s + along.perp() * side * 3.75;
                    let crossed = four(q).iter().any(|q| WAYS.iter().any(|w| to_line(*q, w) < 2.0));
                    let inside = g.lanes.iter().enumerate().any(|(k, o)| k != i && to_line(q, o) < 4.3) || to_line(q, l) < 3.5;
                    if clear(q) && !crossed && !inside && m.roll(9) > 0 {
                        let (v, turn) = (1 + m.roll(4) + more, m.roll(7) as f32 - 3.0);
                        put(m, "kerb", v, [q.x, 0.0, q.y], (-along.y).atan2(along.x).to_degrees() + if side > 0.0 { 180.0 } else { 0.0 } + turn, 1.0, false);
                    }
                }
                s += 1.9;
            }
        }
    }
    let mut laid: Vec<Vec2> = vec![];
    for _ in 0..1400 {
        let q = vec2(m.roll(1400) as f32, m.roll(1400) as f32) * 0.1 - HALF;
        if g.lanes.iter().any(|l| to_line(q, l) < 2.7) && clear(q) && laid.iter().all(|o| o.distance(q) > 3.9) {
            laid.push(q);
            let (v, yaw) = (1 + m.roll(6), m.roll(360) as f32);
            put(m, "paving", v, [q.x, 0.0, q.y], yaw, 1.0, false);
        }
    }

    // THE RIVER.
    let ford = |q: Vec2| g.lanes.iter().any(|l| to_line(q, l) < 6.5);
    for w in RIVER.windows(2) {
        let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let along = (b - a).normalize();
        let mut s = 0.6;
        while s < a.distance(b) {
            for side in [-1.0, 1.0] {
                let q = a + along * s + along.perp() * side * (4.5 + m.roll(8) as f32 * 0.1);
                let pit = [q, -q].iter().any(|q| q.distance(PIT) < 7.0);
                let crossed = four(q).iter().any(|q| WAYS.iter().any(|w| to_line(*q, w) < 2.2));
                if !ford(q) && !pit && !crossed && m.roll(5) > 0 {
                    let (v, size) = (1 + m.roll(4) + more, 0.75 + m.roll(50) as f32 * 0.01);
                    put(m, "shore", v, [q.x, g.height(q), q.y], (-along.y).atan2(along.x).to_degrees(), size, true);
                }
                if m.roll(3) == 0 {
                    let q = a + along * s + along.perp() * side * (1.8 + m.roll(16) as f32 * 0.1);
                    if !ford(q) {
                        let (v, yaw) = (1 + m.roll(4), m.roll(360) as f32);
                        put(m, "lilies", v, [q.x, -0.325, q.y], yaw, 1.0, false);
                    }
                }
            }
            s += 2.5;
        }
    }

    // THE BASES, each in the colour of its side.
    for (t, s) in [1.0, -1.0].into_iter().enumerate() {
        let v = t as u32 + 1;
        let to = |q: Vec2| [q.x * s, 0.0, q.y * s];
        put(m, "seal", v, to(HEARTH), 0.0, 1.0, false);
        put(m, "seal", v, to(SPAWN), 0.0, 0.62, false);
        for k in 0..9 {
            let q = HEARTH + Vec2::from_angle(k as f32 / 9.0 * std::f32::consts::TAU + 0.35) * 11.4;
            if g.lanes.iter().all(|l| to_line(q, l) > 3.2) && q.distance(SPAWN) > 7.5 && SHOPS.iter().all(|o| vec2(o.0, o.1).distance(q) > 4.5) {
                put(m, "brazier", v, to(q), 0.0, 1.0, true);
            }
        }
        // Two watch over each way out.
        for l in &g.lanes {
            let l: Vec<Vec2> = l.iter().map(|q| Vec2::from(*q) * s).collect();
            let (a, b) = if t == 0 { (l[0], l[1]) } else { (l[l.len() - 1], l[l.len() - 2]) };
            let along = (b - a).normalize();
            let gate = (0..60).map(|k| a + along * k as f32 * 0.5).find(|q| q.distance(HEARTH) > 16.5).unwrap_or(b);
            for side in [-1.0, 1.0] {
                let q = gate + along.perp() * side * 4.9;
                // Not where a tower stands already.
                if TOWERS.iter().flatten().any(|o| Vec2::from(*o).distance(q) < 4.2) {
                    continue;
                }
                put(m, "guardian", v, to(q), (along.x * s).atan2(along.y * s).to_degrees(), 0.95, true);
            }
        }
    }

    // THE WOODS: homes of the creatures, and trunks at the foot of the walls.
    for (i, c) in CAMPS.iter().enumerate() {
        for (k, q) in four(Vec2::from(*c)).into_iter().enumerate() {
            put(m, "nest", 1 + (i as u32) % 3, [q.x, g.height(q), q.y], k as f32 * 90.0, 1.0, false);
        }
    }
    for s in [1.0, -1.0] {
        put(m, "nest", 2, [PIT.x * s, g.height(PIT), PIT.y * s], 20.0, 1.55, false);
    }
    let mut lie: Vec<Vec2> = vec![];
    for _ in 0..2600 {
        let q = vec2(m.roll(1300) as f32, m.roll(1300) as f32) * 0.1 - 65.0;
        let d = g.off(q);
        if (-1.15..-0.75).contains(&d) && g.lanes.iter().all(|l| to_line(q, l) > 8.0) && to_line(q, &RIVER) > 8.5 && lie.iter().all(|o| o.distance(q) > 8.5) && [q, -q].iter().all(|q| q.distance(HEARTH) > 19.0) {
            lie.push(q);
            let up = way(q);
            let (v, yaw) = (1 + m.roll(4) + more, up.y.atan2(-up.x).to_degrees() + 90.0 + m.roll(30) as f32 - 15.0);
            put(m, "log", v, [q.x, g.height(q), q.y], yaw, 0.9, true);
        }
    }

    // WHAT MOVES in the air.
    if let Some(all) = p.place["air"].as_object() {
        for (effect, spots) in all {
            for q in spots.as_array().into_iter().flatten().filter_map(|q| Some(vec2(q[0].as_f64()? as f32, q[1].as_f64()? as f32))) {
                for s in [1.0, -1.0] {
                    m.ops.push(json!({ "op": "add", "object": { "name": effect, "shape": "none", "solid": false, "locked": true, "effect": effect, "position": [at(q)[0] * s, g.height(q).max(0.0) + 0.6, at(q)[1] * s] } }));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything that matters lies where one can walk, for both sides, and the walls between are high enough.
    #[test]
    fn the_map_is_open_where_it_should_be() {
        let g = Ground { lanes: lanes() };
        for p in CAMPS.iter().map(|c| Vec2::from(*c)).chain([PIT, HEARTH, SPAWN]).chain(BUSHES.iter().map(|b| vec2(b[0], b[1]))) {
            for p in [p, -p] {
                assert!(g.off(p) < -0.3, "{p} {}", g.off(p));
                assert!(g.height(p).abs() < 0.9, "{p}");
            }
        }
        let (mut open, mut all) = (0, 0);
        for x in -69..70 {
            for z in -69..70 {
                let p = vec2(x as f32, z as f32);
                assert!((g.height(p) - g.height(-p)).abs() < 0.01, "both sides are the same");
                all += 1;
                open += (g.off(p) < 0.0) as i32;
            }
        }
        // Enough room to walk, and enough woods.
        let part = open as f32 / all as f32;
        assert!((0.35..0.65).contains(&part), "{part}");
    }
}

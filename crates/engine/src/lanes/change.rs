//! The change `match`: heroes, abilities, rules, towers, creatures, shops and the map of a game with lanes, all checked.

use super::rules::{self, Field};
use crate::assets::Library;
use crate::scene::{Object, Scene};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const PARTS: [&str; 14] = ["op", "hero", "add_hero", "remove_hero", "play_as", "ability", "rules", "sides", "troops", "towers", "creatures", "boons", "shops", "map"];

type Data = BTreeMap<String, Value>;

/// Write settings down, but only those that differ from what counts anyway.
pub fn write(data: &mut Data, script: &str, fields: &[Field], given: &Map<String, Value>) {
    for (k, v) in given {
        let usual = fields.iter().find(|f| f.name == k).map(|f| f.usual(script, &|k| given.get(k).or(data.get(k)).cloned()));
        let same = usual.is_some_and(|u| u == *v || u.as_f64().zip(v.as_f64()).is_some_and(|(a, b)| (a - b).abs() < 1e-6));
        // A name always stays, so that everybody finds it there.
        if v.is_null() || same && k != "name" && k != "team" { data.remove(k) } else { data.insert(k.clone(), v.clone()) };
    }
}

pub fn has(scene: &Scene) -> Option<u32> {
    scene.objects.iter().find(|o| o.script.as_deref() == Some("lanes")).map(|o| o.id)
}
fn is(o: &Object, script: &str) -> bool {
    o.script.as_deref() == Some(script)
}
fn called(o: &Object, who: &Value) -> bool {
    match who {
        Value::String(n) => o.data.get("name").and_then(Value::as_str).unwrap_or(&o.name).eq_ignore_ascii_case(n) || o.name.eq_ignore_ascii_case(n),
        v => v.as_u64() == Some(o.id as u64),
    }
}
/// The champion that is meant.
fn hero<'a>(scene: &'a mut Scene, who: &Value) -> Result<&'a mut Object, String> {
    let all: Vec<String> = scene.objects.iter().filter(|o| is(o, "champion")).map(|o| format!("{} ({})", o.name, o.id)).collect();
    scene.objects.iter_mut().find(|o| is(o, "champion") && called(o, who)).ok_or_else(|| format!("'who' must be the name or id of a champion. There are: {}", if all.is_empty() { "none yet".into() } else { all.join(", ") }))
}
fn fields<'a>(v: &'a Value, part: &str) -> Result<&'a Map<String, Value>, String> {
    v.as_object().ok_or_else(|| format!("'{part}' must be a set of fields"))
}
fn without(all: &Map<String, Value>, names: &[&str]) -> Map<String, Value> {
    all.iter().filter(|(k, _)| !names.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// Settings of a champion, over those it has.
fn settle(o: &mut Object, given: &Map<String, Value>) -> Result<(), String> {
    let given = rules::champion(given, &[])?;
    if let Some(n) = given.get("name").and_then(Value::as_str) {
        o.name = n.into();
    }
    write(&mut o.data, "champion", rules::CHAMPION, &without(&given, &["attack", "abilities"]));
    if let Some(a) = given.get("attack") {
        let mut now: Data = o.data.get("attack").and_then(Value::as_object).cloned().unwrap_or_default().into_iter().collect();
        if let Some(a) = a.as_object() { write(&mut now, "attack", rules::ATTACK, a) } else { now.clear() }
        if now.is_empty() { o.data.remove("attack") } else { o.data.insert("attack".into(), json!(now)) };
    }
    match given.get("abilities") {
        Some(Value::Null) => drop(o.data.remove("abilities")),
        Some(v) => drop(o.data.insert("abilities".into(), v.clone())),
        None => {}
    }
    Ok(())
}

/// The four abilities of a champion, also when it has the usual ones.
pub fn abilities(o: &Object) -> Vec<Value> {
    o.data.get("abilities").and_then(Value::as_array).cloned().unwrap_or_else(|| super::heroes()[0]["abilities"].as_array().cloned().unwrap_or_default())
}

/// Every object of a kind that is meant gets the same settings. Returns how many.
fn each(scene: &mut Scene, script: &str, given: &Value, part: &str, which: impl Fn(&Object, &str) -> Option<bool>) -> Result<usize, String> {
    let given = fields(given, part)?;
    let all = rules::of(script).unwrap_or_default();
    let more = ["which", "goods", "good", "remove"];
    rules::check(all, given, &format!("'{part}'"), if script == "market" { &more } else { &more[..1] })?;
    let who = given.get("which").cloned().unwrap_or(json!("all"));
    let set = without(given, &more);
    let meant = |o: &Object| match &who {
        Value::String(w) if w == "all" => true,
        Value::String(w) => which(o, w).unwrap_or_else(|| called(o, &who)),
        _ => called(o, &who),
    };
    let mut n = 0;
    for o in scene.objects.iter_mut().filter(|o| is(o, script)) {
        if meant(o) {
            write(&mut o.data, script, all, &set);
            n += 1;
        }
    }
    if n == 0 { Err(format!("'which' of '{part}' fits nothing in this scene: {who}")) } else { Ok(n) }
}

fn sell(o: &mut Object, given: &Map<String, Value>) -> Result<(), String> {
    let mut list = o.data.get("goods").and_then(Value::as_array).cloned().unwrap_or_else(goods);
    if let Some(all) = given.get("goods") {
        if all.is_null() {
            o.data.remove("goods");
            return Ok(());
        }
        list = all.as_array().cloned().ok_or("'goods' must be a list")?;
    }
    if let Some(name) = given.get("remove") {
        let n = list.len();
        list.retain(|g| !g["name"].as_str().zip(name.as_str()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)));
        if n == list.len() {
            return Err(format!("the shop doesn't sell {name}"));
        }
    }
    if let Some(one) = given.get("good") {
        match list.iter_mut().find(|g| g["name"].is_string() && g["name"] == one["name"]).and_then(Value::as_object_mut) {
            Some(old) => crate::doc::merge(old, fields(one, "good")?),
            None => list.push(one.clone()),
        }
    }
    rules::goods(&json!(list))?;
    o.data.insert("goods".into(), json!(list));
    Ok(())
}
/// What a shop sells when nothing else is said, as at the top of `ready/market.luau`.
pub fn goods() -> Vec<Value> {
    serde_json::from_str(include_str!("goods.json")).expect("the goods can be read")
}

/// Models that a change needs which are not in the scene yet.
pub fn models(op: &Value) -> Vec<String> {
    let mut all: Vec<String> = ["hero", "add_hero"].iter().filter_map(|p| op[p]["model"].as_str()).map(String::from).collect();
    if let Ok(h) = newcomer(&op["add_hero"]) {
        all.extend(h["model"].as_str().map(String::from));
    }
    if let Some(m) = op["map"].as_object() {
        let mut m = without(m, &[]);
        m.insert("op".into(), json!("lanes"));
        m.entry("heroes").or_insert(json!(0));
        all.extend(crate::doc::models_of(&json!(m)));
    }
    all
}

/// The change with everything that a new map takes over from the one before, to know which models it needs.
pub fn whole(scene: &Scene, op: &Value) -> Value {
    let mut op = op.clone();
    if op["op"] == "match" && op["map"].is_object()
        && let Some(from) = has(scene).and_then(|id| scene.get(id)).and_then(|o| o.data.get("made")?["from"].as_object().cloned())
    {
        op["map"] = Value::Object(over(from, op["map"].as_object().into_iter().flatten()));
        // Which pieces take turns depends on how much stands there before them.
        let heroes = scene.objects.iter().filter(|o| is(o, "champion"));
        op["map"]["heroes"] = heroes.map(|o| json!({ "team": o.data.get("team"), "own": true })).collect();
    }
    op
}
/// What a map was made from, with changes. Another scenery brings its own ground and pieces.
fn over<'a>(mut from: Map<String, Value>, given: impl Iterator<Item = (&'a String, &'a Value)> + Clone) -> Map<String, Value> {
    if given.clone().any(|(k, v)| k == "scenery" && from.get("scenery") != Some(v)) {
        from.retain(|k, _| !["blocks", "ground", "square", "path"].contains(&k.as_str()));
    }
    for (k, v) in given {
        if v.is_null() { from.remove(k) } else { from.insert(k.clone(), v.clone()) };
    }
    from
}

/// A new champion, from one of those that come with the engine.
fn newcomer(given: &Value) -> Result<Map<String, Value>, String> {
    let given = given.as_object().ok_or("'add_hero' must be a set of fields")?;
    let all = super::heroes();
    let like = match given.get("like").or(given.get("name")).and_then(Value::as_str) {
        Some(n) => all.iter().find(|h| h["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n))),
        None => None,
    };
    if like.is_none() && given.contains_key("like") {
        return Err(format!("'like' must be one of: {}", all.iter().filter_map(|h| h["name"].as_str()).collect::<Vec<_>>().join(", ")));
    }
    let mut one = like.unwrap_or(&all[0]).as_object().cloned().unwrap_or_default();
    one.insert("model".into(), json!(super::model(one["name"].as_str().unwrap_or_default())));
    one.insert("team".into(), json!("player"));
    for (k, v) in given.iter().filter(|(k, _)| *k != "like") {
        one.insert(k.clone(), v.clone());
    }
    Ok(one)
}

/// Where a side's champions come back: behind its heart, or where others of them stand.
fn home(scene: &Scene, team: &str) -> (glam::Vec3, f32) {
    let mine: Vec<&Object> = scene.objects.iter().filter(|o| is(o, "champion") && o.data.get("team").map_or("player", |t| t.as_str().unwrap_or_default()) == team).collect();
    if let Some(o) = mine.first() {
        let n = mine.len() as f32;
        let feet = o.pos() - glam::Vec3::Y * o.size[1] * 0.5;
        // In a row with them, to both sides in turn.
        let side = (n / 2.0).ceil() * if mine.len() % 2 == 0 { -2.6 } else { 2.6 };
        return (feet + o.quat() * glam::Vec3::X * side, o.rotation[1]);
    }
    let core = scene.objects.iter().find(|o| is(o, "tower") && o.data.get("core") == Some(&json!(true)) && o.data.get("team") == Some(&json!(team)));
    let dir = if team == "player" { 1.0 } else { -1.0 };
    (core.map_or(glam::Vec3::ZERO, |o| glam::Vec3::new(o.position[0], o.position[1] - o.size[1] * 0.5, o.position[2] + 11.0 * dir)), if team == "player" { 180.0 } else { 0.0 })
}

/// Make the map anew with other settings. Champions, rules, goods and the looks of troops stay, and so does everything that people have added.
fn remake(scene: &mut Scene, given: &Value, library: &Library) -> Result<Value, String> {
    let given = fields(given, "map")?;
    let id = has(scene).unwrap_or_default();
    let data = scene.get(id).map(|o| o.data.clone()).unwrap_or_default();
    let Some((mut op, made)) = scene.get(id).and_then(|o| super::made(scene, o)) else {
        return Err("this map wasn't made with the change lanes, so it can't be made anew. Start one with {\"op\": \"lanes\"}".into());
    };
    if given.get("layout").is_some_and(|l| *l != op.get("layout").cloned().unwrap_or(json!("street"))) {
        return Err("a map can't change from one layout to the other. Start a new scene for it".into());
    }
    op = over(op, given.iter());
    if let Some(k) = ["heroes", "skill"].iter().find(|k| given.contains_key(**k)) {
        return Err(format!("'{k}' doesn't belong into 'map'. Change heroes with hero, add_hero and remove_hero"));
    }
    op.insert("op".into(), json!("lanes"));
    // The one that the person plays comes first.
    let body = scene.player.body;
    let mut champions: Vec<&Object> = scene.objects.iter().filter(|o| is(o, "champion")).collect();
    champions.sort_by_key(|o| Some(o.id) != body);
    let heroes: Vec<Value> = champions.iter().map(|o| {
        let mut h: Map<String, Value> = o.data.clone().into_iter().collect();
        h.insert("model".into(), json!(o.model));
        h.entry("name").or_insert(json!(o.name));
        h.entry("team").or_insert(json!("player"));
        h.insert("own".into(), json!(true));
        Value::Object(h)
    }).collect();
    op.insert("heroes".into(), json!(heroes));
    super::ops(&json!(op))?;
    let troops: Vec<Object> = scene.objects.iter().filter(|o| o.name.starts_with("Troop ")).cloned().collect();
    let shop = scene.objects.iter().find(|o| is(o, "market")).and_then(|o| o.data.get("goods").cloned());
    scene.objects.retain(|o| !made.contains(&o.id) && !is(o, "champion") && o.id != id);
    scene.cutscenes.iter_mut().for_each(|c| c.actors.retain(|a| scene.objects.iter().any(|o| o.id == a.object)));
    let answer = super::change(scene, &json!(op), library)?;
    // What was changed since.
    let new = has(scene).unwrap_or_default();
    for o in &mut scene.objects {
        if o.id == new {
            for (k, v) in &data {
                if k != "lanes" && k != "made" && !given.contains_key(k) {
                    o.data.insert(k.clone(), v.clone());
                }
            }
        } else if let Some(t) = troops.iter().find(|t| t.name == o.name) {
            let feet = o.position[1] - o.size[1] * 0.5;
            (o.model, o.size, o.tint) = (t.model.clone(), t.size, t.tint);
            o.position[1] = feet + o.size[1] * 0.5;
        } else if let Some(g) = shop.as_ref().filter(|_| is(o, "market")) {
            o.data.insert("goods".into(), g.clone());
        }
    }
    Ok(answer)
}

pub fn change(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    let all = op.as_object().ok_or("a change must be a set of fields")?;
    if let Some(k) = all.keys().find(|k| !PARTS.contains(&k.as_str())) {
        return Err(format!("match has no part '{k}'. It has: {}. Read lanes_guide", PARTS[1..].join(", ")));
    }
    let Some(id) = has(scene) else { return Err("this scene has no match yet. Make one with {\"op\": \"lanes\"}, or start one of the starter games gaslight-lanes and rune-vale".into()) };
    if all.len() < 2 {
        return Err(format!("say what to change: {}", PARTS[1..].join(", ")));
    }
    let mut told = Map::new();
    if let Some(v) = all.get("map") {
        told.insert("map".into(), remake(scene, v, library)?);
    }
    let id = has(scene).unwrap_or(id);
    if let Some(v) = all.get("add_hero") {
        let new = newcomer(v)?;
        let settings = without(&new, &["model"]);
        rules::champion(&settings, &[])?;
        let team = new["team"].as_str().unwrap_or("player");
        if scene.objects.iter().filter(|o| is(o, "champion")).count() >= 12 {
            return Err("there can be at most 12 champions".into());
        }
        let (at, yaw) = home(scene, team);
        let scale = if scene.player.kind == crate::scene::PlayerKind::None { super::above::CHAMPIONS } else { 1.0 };
        let done = crate::doc::apply(scene, &json!({ "op": "place", "block": new["model"], "scale": scale, "name": new["name"], "at": at.to_array(), "yaw": yaw, "object": { "script": "champion" } }), library)?;
        let n = done["added"].as_u64().unwrap_or_default() as u32;
        if let Some(o) = scene.get_mut(n) {
            settle(o, &settings)?;
            o.data.entry("skill".into()).or_insert(json!(0.5));
        }
        told.insert("added".into(), json!(n));
    }
    if let Some(v) = all.get("remove_hero") {
        let gone = hero(scene, v)?.id;
        scene.objects.retain(|o| o.id != gone);
        if scene.player.body == Some(gone) {
            scene.player.body = None;
            told.insert("note".into(), json!("that was the one the person played. Choose another with play_as"));
        }
    }
    if let Some(v) = all.get("hero") {
        let given = fields(v, "hero")?;
        let who = given.get("who").ok_or("'hero' needs 'who', the name or id of a champion")?;
        let scale = if scene.player.kind == crate::scene::PlayerKind::None { super::above::CHAMPIONS } else { 1.0 };
        let o = hero(scene, who)?;
        settle(o, &without(given, &["who", "model"]))?;
        if let Some(m) = given.get("model") {
            let m = m.as_str().ok_or("'model' must be the name of a model or character, such as character/NAME")?;
            let model = &library.models[library.find(m).ok_or_else(|| format!("there is no model '{m}'"))?].1;
            let feet = o.position[1] - o.size[1] * 0.5;
            (o.model, o.size) = (Some(m.into()), (model.size * scale).to_array());
            o.position[1] = feet + o.size[1] * 0.5;
        }
        told.insert("hero".into(), json!({ "id": o.id, "data": o.data }));
    }
    if let Some(v) = all.get("ability") {
        let given = fields(v, "ability")?;
        let slot = given.get("slot").and_then(Value::as_u64).filter(|s| (1..=4).contains(s)).ok_or("'ability' needs 'slot', from 1 to 4")? as usize;
        let o = hero(scene, given.get("who").unwrap_or(&Value::Null))?;
        let mut list = abilities(o);
        if given.get("remove") == Some(&json!(true)) {
            if slot > list.len() {
                return Err(format!("{} has no ability {slot}", o.name));
            }
            list.remove(slot - 1);
        } else {
            let mut new = without(given, &["who", "slot", "remove"]);
            // Without another one to be like, the old one is changed.
            if let Some(old) = list.get(slot - 1).and_then(Value::as_object).filter(|_| !new.contains_key("like")) {
                rules::check(rules::ABILITY, &new, &format!("ability {slot} of {}", o.name), &[])?;
                let mut old = old.clone();
                crate::doc::merge(&mut old, &new);
                new = old;
            }
            let new = rules::ability(&json!(new), &o.name)?;
            match slot - 1 {
                i if i < list.len() => list[i] = new,
                i if i == list.len() => list.push(new),
                _ => return Err(format!("{} has only {} abilities, so the next slot is {}", o.name, list.len(), list.len() + 1)),
            }
        }
        o.data.insert("abilities".into(), json!(list));
        told.insert("abilities".into(), json!(list));
    }
    if let Some(v) = all.get("play_as") {
        let above = scene.player.kind == crate::scene::PlayerKind::None;
        let o = hero(scene, v)?;
        if o.data.get("team") == Some(&json!("enemy")) {
            return Err(format!("{} is on the other side. Set its team to player first", o.name));
        }
        // Seen from above, all champions are the same kind of thing.
        o.solid = above;
        let (n, feet) = (o.id, [o.position[0], o.position[1] - o.size[1] * 0.5 + 0.1, o.position[2]]);
        if let Some(old) = scene.player.body.replace(n).filter(|b| *b != n).and_then(|b| scene.get_mut(b)) {
            old.solid = true;
        }
        scene.spawn = feet;
    }
    for (part, script) in [("towers", "tower"), ("creatures", "camp"), ("boons", "boon"), ("shops", "market")] {
        let Some(v) = all.get(part) else { continue };
        let n = each(scene, script, v, part, |o, w| {
            let yes = |k: &str| o.data.get(k) == Some(&json!(true));
            match (script, w) {
                ("tower", "core") => Some(yes("core")),
                ("tower" | "market", "player" | "enemy") => Some(!yes("core") && o.data.get("team").and_then(Value::as_str) == Some(w)),
                ("camp", "giant") => Some(yes("giant")),
                ("camp", "small") => Some(!yes("giant")),
                _ => None,
            }
        })?;
        if script == "market" {
            let given = fields(v, part)?;
            if ["goods", "good", "remove"].iter().any(|k| given.contains_key(*k)) {
                // All shops sell the same, and the computer buys from the same list.
                scene.objects.iter_mut().filter(|o| is(o, "market")).try_for_each(|o| sell(o, given))?;
            }
        }
        told.insert(part.into(), json!(format!("{n} changed")));
    }
    let Some(o) = scene.get_mut(id) else { return Ok(json!(told)) };
    if let Some(v) = all.get("rules") {
        let given = fields(v, "rules")?;
        rules::check(rules::MATCH, given, "'rules'", &["sends"])?;
        write(&mut o.data, "lanes", rules::MATCH, given);
    }
    for (part, key, names, table) in [("sides", "teams", vec!["player", "enemy"], rules::SIDE), ("troops", "troops", rules::TROOPS.iter().map(|t| t.0).collect(), rules::TROOP)] {
        let Some(v) = all.get(part) else { continue };
        let mut now = o.data.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
        for (name, one) in fields(v, part)? {
            if !names.contains(&name.as_str()) {
                return Err(format!("'{part}' has no '{name}'. It has: {}", names.join(", ")));
            }
            rules::check(table, fields(one, name)?, &format!("'{name}' in '{part}'"), &[])?;
            let mut all = now.get(name).and_then(Value::as_object).cloned().unwrap_or_default();
            crate::doc::merge(&mut all, fields(one, name)?);
            now.insert(name.clone(), json!(all));
        }
        o.data.insert(key.into(), json!(now));
    }
    told.insert("match".into(), json!(id));
    Ok(Value::Object(told))
}

/// What the match in the open scene is made of, short.
pub fn summary(scene: &Scene) -> Value {
    let Some(m) = has(scene).and_then(|id| scene.get(id)) else { return Value::Null };
    let count = |s: &str| scene.objects.iter().filter(|o| is(o, s)).count();
    json!({
        "rules": without(&m.data.clone().into_iter().collect(), &["lanes", "made"]),
        "map": m.data.get("made").map(|v| v["from"].clone()),
        "lanes": m.data.get("lanes").and_then(Value::as_array).map(|l| l.iter().map(|l| l["name"].clone()).collect::<Vec<_>>()),
        "heroes": scene.objects.iter().filter(|o| is(o, "champion")).map(|o| json!({
            "id": o.id, "name": o.name, "team": o.data.get("team").cloned().unwrap_or(json!("player")), "model": o.model, "played_by_the_person": scene.player.body == Some(o.id),
            "abilities": abilities(o).iter().map(|a| json!(format!("{} ({})", a["name"].as_str().unwrap_or_default(), a["does"].as_str().unwrap_or("bolt")))).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "towers": count("tower"), "creatures": count("camp"), "boons": count("boon"), "shops": count("market"),
    })
}

//! Enemies for the editor and for AI tools: making one out of any character, what its settings mean, and looking at how they do.
//! What they do in the game is in `ready/enemy.luau`, and how they find their way in `nav.rs`.

use crate::doc::{apply, merge, place_of, spot_of};
use crate::play::Play;
use crate::scene::{Object, Scene};
use glam::Vec3;
use serde_json::{Map, Value, json};

/// The script that makes somebody fight.
pub const SCRIPT: &str = "enemy";
pub struct Kind {
    pub name: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub health: f32,
    pub damage: f32,
    pub speed: f32,
    /// How it looks when nobody says who it is: the settings of a character. A file of the same name in the project replaces them.
    look: &'static str,
}

/// The same numbers as in the script. A test compares them.
pub const KINDS: [Kind; 4] = [
    Kind {
        name: "fighter",
        label: "Fighter",
        about: "Comes near and strikes",
        health: 60.0,
        damage: 15.0,
        speed: 4.4,
        look: include_str!("foes/fighter.json"),
    },
    Kind {
        name: "brute",
        label: "Brute",
        about: "Slow and strong, and hard to stop",
        health: 160.0,
        damage: 35.0,
        speed: 3.3,
        look: include_str!("foes/brute.json"),
    },
    Kind {
        name: "scout",
        label: "Scout",
        about: "Quick, and jumps out of the way",
        health: 40.0,
        damage: 10.0,
        speed: 5.8,
        look: include_str!("foes/scout.json"),
    },
    Kind {
        name: "caster",
        label: "Caster",
        about: "Throws light from far away and hides",
        health: 40.0,
        damage: 15.0,
        speed: 4.0,
        look: include_str!("foes/caster.json"),
    },
];

impl Kind {
    /// The name of its model.
    pub fn model(&self) -> String {
        format!("{}enemy-{}", crate::character::PREFIX, self.name)
    }
}

/// The settings of the character with this full name, if it is one of those that come with the engine.
pub fn look(full: &str) -> Option<&'static str> {
    KINDS
        .iter()
        .find(|k| k.model() == full)
        .map(|k| k.look)
        .or_else(|| {
            let name = full
                .strip_prefix(crate::character::PREFIX)?
                .strip_prefix("crew-")?;
            CREW.iter().find(|c| c.0 == name).map(|c| c.1)
        })
}

/// A team in field gear, as friends or opponents in games with weapons. Their models are `character/crew-NAME`.
pub const CREW: [(&str, &str); 5] = [
    ("trooper", include_str!("foes/crew/trooper.json")),
    ("breacher", include_str!("foes/crew/breacher.json")),
    ("recon", include_str!("foes/crew/recon.json")),
    ("medic", include_str!("foes/crew/medic.json")),
    ("engineer", include_str!("foes/crew/engineer.json")),
];

pub fn kind(o: &Object) -> &'static Kind {
    KINDS
        .iter()
        .find(|k| o.data.get("kind").is_some_and(|v| v == k.name))
        .unwrap_or(&KINDS[0])
}

pub fn is(o: &Object) -> bool {
    o.script.as_deref() == Some(SCRIPT)
}

/// A number among the settings of an enemy.
pub fn number(o: &Object, name: &str, usual: f32) -> f32 {
    o.data
        .get(name)
        .and_then(Value::as_f64)
        .map_or(usual, |v| v as f32)
}

/// The places that it walks along.
pub fn patrol(o: &Object) -> Vec<Vec3> {
    let list = o.data.get("patrol").and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter_map(|p| place_of(p, "patrol").ok())
        .collect()
}
pub fn set_patrol(o: &mut Object, places: &[Vec3]) {
    if places.is_empty() {
        o.data.remove("patrol");
    } else {
        o.data.insert(
            "patrol".into(),
            json!(
                places
                    .iter()
                    .map(|p| p.to_array().map(|v| (v * 100.0).round() / 100.0))
                    .collect::<Vec<_>>()
            ),
        );
    }
}

/// Settings with a number, and what it may be.
const NUMBERS: [(&str, f64, f64); 11] = [
    ("skill", 0.0, 1.0),
    ("health", 1.0, 100_000.0),
    ("damage", 0.0, 100_000.0),
    ("speed", 0.1, 30.0),
    ("sees", 0.0, 200.0),
    ("angle", 1.0, 360.0),
    ("hears", 0.0, 200.0),
    ("waits", 0.0, 600.0),
    ("roams", 0.0, 200.0),
    ("leash", 1.0, 10_000.0),
    ("courage", 0.0, 1.0),
];

/// Move the settings of an enemy out of a change, so that what is left belongs to the object.
fn settings(op: &Map<String, Value>, scene: &Scene) -> Result<Map<String, Value>, String> {
    let mut data = Map::new();
    for (name, low, high) in NUMBERS {
        if let Some(v) = op.get(name).filter(|v| !v.is_null()) {
            v.as_f64()
                .filter(|n| (low..=high).contains(n))
                .ok_or(format!("'{name}' must be a number from {low} to {high}"))?;
            data.insert(name.into(), v.clone());
        }
    }
    if let Some(v) = op.get("kind").filter(|v| !v.is_null()) {
        if !KINDS.iter().any(|k| v == k.name) {
            return Err(format!(
                "there is no kind of enemy called {v}. There are: {}",
                KINDS.map(|k| k.name).join(", ")
            ));
        }
        data.insert("kind".into(), v.clone());
    }
    if let Some(v) = op.get("patrol").filter(|v| !v.is_null()) {
        let list = v.as_array().ok_or("'patrol' must be a list of places")?;
        let places = list
            .iter()
            .map(|p| spot_of(p, "patrol", scene).map(|p| json!(p.to_array())))
            .collect::<Result<Vec<_>, _>>()?;
        data.insert("patrol".into(), json!(places));
    }
    for (name, right) in [
        (
            "team",
            op.get("team").is_none_or(|v| v.is_string() || v.is_null()),
        ),
        (
            "color",
            op.get("color").is_none_or(|v| v.is_string() || v.is_null()),
        ),
        (
            "cover",
            op.get("cover")
                .is_none_or(|v| v.is_boolean() || v.is_null()),
        ),
    ] {
        if !right {
            return Err(format!("'{name}' has the wrong kind of value"));
        }
        if let Some(v) = op.get(name).filter(|v| !v.is_null()) {
            data.insert(name.into(), v.clone());
        }
    }
    Ok(data)
}

/// What a fight needs around it: hearts for the player, and a way to hit back. Nothing that is there already is added again.
/// Gives back what was added.
pub fn prepare(scripts: &mut Vec<String>, objects: &[Object]) -> Vec<&'static str> {
    let mut added = vec![];
    let armed = objects
        .iter()
        .any(|o| o.script.as_deref() == Some(crate::arms::SCRIPT));
    for name in ["rules", "hero"] {
        // Who holds a weapon needs no other way to hit back.
        if name == "hero" && armed {
            continue;
        }
        if !scripts.iter().any(|s| s == name)
            && !objects.iter().any(|o| o.script.as_deref() == Some(name))
        {
            scripts.push(name.into());
            added.push(name);
        }
    }
    added
}

/// Turn an object into an enemy.
pub fn make(o: &mut Object) {
    (o.script, o.solid, o.dynamic) = (Some(SCRIPT.into()), true, false);
}

/// The change `enemy`: one or a few that fight, from a character, a model, or an object that is already there.
pub fn change(
    scene: &mut Scene,
    op: &Value,
    library: &crate::assets::Library,
) -> Result<Value, String> {
    let fields = op.as_object().ok_or("a change must be a set of fields")?;
    let data = settings(fields, scene)?;
    let mut ids = vec![];
    if op["id"].is_null() {
        let (at, yaw) = (
            spot_of(&op["at"], "at", scene)?,
            op["yaw"].as_f64().unwrap_or(0.0) as f32,
        );
        let count = op["count"].as_u64().unwrap_or(1);
        if !(1..=100).contains(&count) {
            return Err("'count' must be from 1 to 100".into());
        }
        let apart = op["apart"].as_f64().unwrap_or(2.2) as f32;
        // Several stand in rows beside each other, all looking the same way.
        let wide = (count as f32).sqrt().ceil() as u64;
        let turn = glam::Quat::from_rotation_y(yaw.to_radians());
        let before = scene.objects.iter().filter(|o| is(o)).count() as u64;
        for i in 0..count {
            let (row, place) = (i / wide, i % wide);
            let long = wide.min(count - row * wide);
            let off = turn
                * Vec3::new(
                    (place as f32 - (long - 1) as f32 * 0.5) * apart,
                    0.0,
                    -(row as f32) * apart,
                );
            // On land, each of them stands on its own spot of it.
            let spot = if op["at"].as_array().map(Vec::len) == Some(2) {
                spot_of(&json!([at.x + off.x, at.z + off.z]), "at", scene)?
            } else {
                at + off
            };
            let mut one = json!({
                "op": "place", "block": block(op), "at": spot.to_array(), "yaw": yaw, "object": op["object"],
                "name": op["name"].as_str().map_or_else(|| format!("Enemy {}", before + i + 1), |n| if count > 1 { format!("{n} {}", i + 1) } else { n.into() }),
            });
            for k in ["variant", "scale"] {
                if !op[k].is_null() {
                    one[k] = op[k].clone();
                }
            }
            let done = apply(scene, &one, library)?;
            ids.push(done["added"].as_u64().ok_or("internal error")? as u32);
        }
    } else {
        let id = op["id"]
            .as_u64()
            .and_then(|i| u32::try_from(i).ok())
            .ok_or("a number is needed for 'id'")?;
        if !op["object"].is_null() {
            apply(
                scene,
                &json!({ "op": "update", "id": id, "object": op["object"] }),
                library,
            )?;
        }
        ids.push(id);
    }
    for id in &ids {
        let o = scene
            .get_mut(*id)
            .ok_or(format!("there is no object with the id {id}"))?;
        make(o);
        let mut all: Map<String, Value> = std::mem::take(&mut o.data).into_iter().collect();
        merge(&mut all, &data);
        o.data = all.into_iter().collect();
    }
    let added = if op["prepare"] == false {
        vec![]
    } else {
        prepare(&mut scene.scripts, &scene.objects)
    };
    Ok(json!({ "enemies": ids, "scripts_added_to_the_scene": added }))
}

/// Who it is, for loading the model before.
pub fn block(op: &Value) -> String {
    let usual = || {
        KINDS
            .iter()
            .find(|k| op["kind"] == k.name)
            .unwrap_or(&KINDS[0])
            .model()
    };
    op["block"]
        .as_str()
        .or(op["model"].as_str())
        .map_or_else(usual, String::from)
}

/// What all enemies are doing in the game that is playing.
pub fn now(play: &mut Play) -> Result<Value, String> {
    let list = play.run(
        "local list = {}
        for id, o in if player.data.field then player.data.field.all else {} do
            local e = o.who
            if e.exists then
                table.insert(list, { id = id, name = e.name, team = o.team, state = e.data.state, health = e.data.left, walking = e.walking, position = { e.feet.x, e.feet.y, e.feet.z },
                    to_player = if player.exists then vector.magnitude(player.position - e.feet) else nil, sees_player = player.exists and e:sees(player, { far = e.data.sees or 18, angle = e.data.angle or 140 }) })
            end
        end
        table.sort(list, function(a, b) return a.id < b.id end)
        return { list = list, left = player.data.field and player.data.field.left or 0 }",
    )?;
    let empty = list["list"].as_array().is_none_or(Vec::is_empty);
    Ok(
        json!({ "enemies": if empty { json!([]) } else { list["list"].clone() }, "left": list["left"],
        "states": "guard: at its place or on patrol. look: has noticed something. fight. search: has lost the player. home: on the way back" }),
    )
}

/// Whether somebody can walk from one place to another, and how. Each is a place, an object's id, or "player".
pub fn way(play: &mut Play, args: &Value) -> Result<Value, String> {
    let end = |k: &str| -> Result<String, String> {
        Ok(match &args[k] {
            Value::Null if k == "from" => "player".into(),
            Value::String(s) if s == "player" => "player".into(),
            Value::Number(n) => {
                format!("(get({n}) or error('there is no object with the id {n}'))")
            }
            v => place_of(v, k)
                .map(|p| format!("vec({}, {}, {})", p.x, p.y, p.z))
                .map_err(|_| format!("'{k}' must be [x, y, z], an object's id or \"player\""))?,
        })
    };
    let size = |k: &str, usual: f64| args[k].as_f64().unwrap_or(usual);
    play.run(&format!(
        "local w = find_way({}, {}, {{ radius = {}, height = {} }})
        if not w then return {{ reaches = false }} end
        local points = {{}}
        for i, p in w.points do points[i] = {{ p.x, p.y, p.z }} end
        return {{ reaches = w.whole, metres = w.length, points = if #points > 0 then points else nil }}",
        end("from")?, end("to")?, size("radius", 0.3), size("height", 1.8)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Library;
    use std::path::Path;
    use std::rc::Rc;

    fn scene() -> (Scene, Library) {
        let mut l = Library::default();
        for m in ["kit/person/1", "kit/person/2"] {
            l.need(Path::new("none"), m).unwrap();
        }
        let mut s = Scene::default();
        s.add(Object {
            name: "Ground".into(),
            position: [0.0, -0.5, 0.0],
            size: [60.0, 1.0, 60.0],
            ..Default::default()
        });
        (s, l)
    }

    #[test]
    fn one_change_makes_a_fight() {
        let (mut s, l) = scene();
        let op = json!({"op": "enemy", "block": "person", "kind": "brute", "at": [0, 0, -9], "count": 5, "skill": 0.2, "patrol": [[0, 0, -9], [5, -9]]});
        assert_eq!(crate::doc::models_of(&op), ["kit/person/1"]);
        let done = apply(&mut s, &op, &l).unwrap();
        assert_eq!(done["enemies"].as_array().unwrap().len(), 5);
        assert_eq!(s.scripts, ["rules", "hero"]);
        let o = s.objects.last().unwrap().clone();
        assert_eq!(
            (o.name.as_str(), kind(&o).name, patrol(&o)[1]),
            ("Enemy 5", "brute", Vec3::new(5.0, 0.0, -9.0))
        );
        apply(
            &mut s,
            &json!({"op": "enemy", "id": o.id, "kind": "scout"}),
            &l,
        )
        .unwrap();
        assert_eq!(
            (
                kind(s.get(o.id).unwrap()).name,
                number(s.get(o.id).unwrap(), "skill", 1.0),
                s.scripts.len()
            ),
            ("scout", 0.2, 2)
        );
        for wrong in [
            json!({"kind": "dragon"}),
            json!({"skill": 7}),
            json!({"patrol": 3}),
            json!({"cover": "yes"}),
            json!({"count": 0}),
        ] {
            let mut op = json!({"op": "enemy", "block": "person", "at": [0, 0, 0]});
            merge(op.as_object_mut().unwrap(), wrong.as_object().unwrap());
            assert!(apply(&mut s, &op, &l).is_err(), "{op}");
        }
    }

    #[test]
    fn they_stand_on_the_land() {
        let (mut s, l) = scene();
        s.objects.clear();
        apply(
            &mut s,
            &json!({"op": "land", "do": "make", "shape": "hills", "size": 128}),
            &l,
        )
        .unwrap();
        apply(&mut s, &json!({"op": "enemy", "block": "person", "at": [30, 20], "count": 4, "apart": 6, "patrol": [[30, 20], [-20, 25]]}), &l).unwrap();
        let land = s.land.clone().unwrap();
        for o in &s.objects {
            for p in patrol(o)
                .into_iter()
                .chain([Vec3::from(o.position) - Vec3::Y * o.size[1] * 0.5])
            {
                assert!(
                    (p.y - land.height(glam::Vec2::new(p.x, p.z))).abs() < 0.02,
                    "{p}"
                );
            }
        }
    }

    #[test]
    fn tools_see_what_they_do() {
        let (mut s, l) = scene();
        apply(
            &mut s,
            &json!({"op": "enemy", "block": "person", "at": [0, 0, -9]}),
            &l,
        )
        .unwrap();
        let mut p = Play::new(&s, Rc::new(l), Path::new("no-scripts"));
        (0..120).for_each(|_| p.update(1.0 / 119.9, Default::default()));
        let v = now(&mut p).unwrap();
        assert_eq!(
            (&v["enemies"][0]["state"], &v["left"]),
            (&json!("fight"), &json!(1)),
            "{v}"
        );
        let id = v["enemies"][0]["id"].clone();
        assert_eq!(way(&mut p, &json!({"to": id})).unwrap()["reaches"], true);
        assert_eq!(
            way(&mut p, &json!({"to": [0, 9, 0]})).unwrap()["reaches"],
            false
        );
        assert!(way(&mut p, &json!({"to": 999})).is_err() && way(&mut p, &json!({})).is_err());
    }

    #[test]
    fn everybody_has_a_look_of_their_own() {
        for k in &KINDS {
            assert_eq!(
                crate::doc::models_of(&json!({"op": "enemy", "kind": k.name, "at": [0, 0, 0]})),
                [k.model()]
            );
            let c = crate::character::Character::read(look(&k.model()).unwrap()).unwrap();
            assert!(
                c.about.len() > 10
                    && crate::character::load(Path::new("none/models"), &k.model())
                        .unwrap()
                        .rig
                        .is_some()
            );
        }
    }

    #[test]
    fn the_kinds_are_those_of_the_script() {
        let source = crate::ready::ALL
            .iter()
            .find(|r| r.name == SCRIPT)
            .unwrap()
            .source;
        for k in KINDS {
            let line = format!(
                "{} = {{ health = {}, damage = {}, speed = {:?},",
                k.name, k.health, k.damage, k.speed
            );
            assert!(source.contains(&line), "{line}");
        }
    }
}

//! Games with lanes on the page for the scene: champions with their abilities, the rules, the map, towers, creatures and shops.
//! Every setting comes from the tables in `lanes/rules.rs`, so a new one only has to be written down there.

use super::widgets::{self as w, Kind, icon, spoken};
use super::{Editor, look::Palette, scene::chip};
use crate::doc::Doc;
use crate::lanes::change::{self, abilities, goods, has, write};
use crate::lanes::rules::{self, Field, Takes};
use crate::scene::{Object, Rgb};
use egui::Ui;
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Data = BTreeMap<String, Value>;

fn short(v: f32) -> Value {
    // No long tails of digits in the file.
    let v = (v as f64 * 1000.0).round() / 1000.0;
    if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
}

/// The controls for some settings. Says whether one has changed.
fn settings(ui: &mut Ui, c: &Palette, doc: &Doc, script: &str, all: &[Field], data: &mut Data, fits: impl Fn(&Field) -> bool) -> bool {
    let mut set = serde_json::Map::new();
    for f in all.iter().filter(|f| fits(f)) {
        let usual = f.usual(script, &|k| data.get(k).cloned());
        let now = data.get(f.name).cloned().unwrap_or(usual.clone());
        let mut new = None;
        match &f.takes {
            Takes::Number(low, high, unit) => {
                let base = usual.as_f64().map(|v| v as f32);
                let mut on = !now.is_null();
                // Some do nothing until there is a number.
                if base.is_none() && w::switch(ui, c, f.label, f.about, &mut on) {
                    new = Some(if on { short(high.min(low.max(high * 0.1))) } else { Value::Null });
                }
                if let Some(mut v) = now.as_f64().map(|v| v as f32) {
                    // The slider stays in what is common, and larger numbers can be typed.
                    let top = base.map_or(*high, |b| (b * 5.0).max(if *high <= 10.0 { *high } else { 10.0 })).min(*high).max(v);
                    if w::slider_to(ui, c, if base.is_none() { "How much" } else { f.label }, f.about, &mut v, (*low, top), (*low, *high), unit, base) {
                        new = Some(short(if matches!(f.name, "lane" | "order" | "level" | "clip") { v.round() } else { v }));
                    }
                }
            }
            Takes::Words => {
                let mut t = now.as_str().unwrap_or_default().to_string();
                if w::text(ui, c, f.label, f.about, &mut t, "", "") {
                    t.truncate(t.floor_char_boundary(200));
                    new = Some(json!(t));
                }
            }
            Takes::Colour => {
                let mut v: Option<Rgb> = serde_json::from_value(now).ok();
                if w::maybe(ui, c, f.label, f.about, &mut v, Rgb::hex(0xffb060)) {
                    new = Some(json!(v));
                }
            }
            Takes::Yes => {
                let mut on = now == json!(true);
                if w::switch(ui, c, f.label, f.about, &mut on) {
                    new = Some(json!(on));
                }
            }
            Takes::One(of) => {
                let mut v = of.iter().position(|o| Some(o.0) == now.as_str()).unwrap_or(usize::MAX);
                let all: Vec<(usize, &str)> = of.iter().enumerate().map(|(i, o)| (i, o.1)).collect();
                if w::choice(ui, c, f.label, &mut v, &all) {
                    new = of.get(v).map(|o| json!(o.0));
                }
            }
            Takes::Icon => {
                let all: Vec<(String, String)> = crate::menu::paint::ICONS_ALL.iter().map(|i| (i.0.to_string(), String::new())).collect();
                if let Some(i) = w::list(ui, c, f.label, f.about, now.as_str().unwrap_or_default(), &all) {
                    new = Some(json!(all[i].0));
                }
            }
            Takes::Effect => {
                let all: Vec<(String, String)> = std::iter::once("None".to_string()).chain(doc.effects.names()).map(|n| (n, String::new())).collect();
                if let Some(i) = w::list(ui, c, f.label, f.about, now.as_str().unwrap_or("None"), &all) {
                    new = Some(if i == 0 { Value::Null } else { json!(all[i].0) });
                }
            }
        }
        if let Some(v) = new {
            set.insert(f.name.into(), v);
        }
    }
    write(data, script, all, &set);
    !set.is_empty()
}

fn object(v: Option<&Value>) -> Data {
    v.and_then(Value::as_object).cloned().unwrap_or_default().into_iter().collect()
}
fn keep(data: &mut Data, name: &str, v: Data) {
    if v.is_empty() { data.remove(name) } else { data.insert(name.into(), json!(v)) };
}
fn any(_: &Field) -> bool {
    true
}

impl Editor {
    /// The settings of something that plays a part in a match. Says whether it is one.
    pub(super) fn match_part(&mut self, ui: &mut Ui, doc: &mut Doc, o: &mut Object) -> bool {
        let Some(script) = o.script.clone().filter(|s| rules::of(s).is_some()) else { return false };
        let c = self.colours;
        match script.as_str() {
            "champion" => self.champion(ui, doc, o),
            "lanes" => self.whole_match(ui, doc, o),
            "market" => shop(ui, &c, doc, o),
            s => {
                let (name, path) = match s {
                    "tower" => ("Tower", icon::SHIELD),
                    "camp" => ("Creature", icon::PEOPLE),
                    _ => ("Boon", icon::STAR),
                };
                w::section(ui, &c, name, path, true, |ui| {
                    settings(ui, &c, doc, s, rules::of(s).unwrap_or_default(), &mut o.data, any);
                    let given: serde_json::Map<String, Value> = o.data.iter().filter(|(k, _)| !matches!(k.as_str(), "name" | "team" | "lane" | "order" | "core" | "giant" | "first")).map(|(k, v)| (k.clone(), v.clone())).collect();
                    // What fits one usually fits all of its kind.
                    let giant = o.data.contains_key("giant") || o.data.contains_key("core");
                    if s != "boon" && !giant && !given.is_empty() && chip(ui, &c, "Use these for all like it", false) {
                        let mut given = given;
                        let which = if s == "camp" { json!("small") } else { o.data.get("team").cloned().unwrap_or(json!("enemy")) };
                        given.insert("which".into(), which);
                        self.scene.later = Some(json!({ "op": "match", if s == "camp" { "creatures" } else { "towers" }: given }));
                    }
                });
            }
        }
        true
    }

    fn champion(&mut self, ui: &mut Ui, doc: &mut Doc, o: &mut Object) {
        let c = self.colours;
        w::section(ui, &c, "Champion", icon::PEOPLE, true, |ui| {
            let mine = o.data.get("team").is_none_or(|t| t == "player");
            if doc.scene.player.body == Some(o.id) {
                w::about(ui, &c, "You play this one. The computer plays all others.");
            } else {
                w::about(ui, &c, if mine { "The computer plays it, on your side." } else { "The computer plays it, against you." });
                if mine && has(&doc.scene).is_some() && w::wide(ui, &c, "Play this one", Some(icon::PLAY), Kind::Plain) {
                    self.scene.later = Some(json!({ "op": "match", "play_as": o.id }));
                }
            }
            settings(ui, &c, doc, "champion", rules::CHAMPION, &mut o.data, any);
            if let Some(n) = o.data.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) {
                o.name = n.into();
            }
        });
        w::section(ui, &c, "Shots", icon::SPARK, false, |ui| {
            let mut attack = object(o.data.get("attack"));
            if settings(ui, &c, doc, "attack", rules::ATTACK, &mut attack, any) {
                keep(&mut o.data, "attack", attack);
            }
        });
        let mut all = abilities(o);
        let (mut changed, mut gone) = (false, None);
        let ready: Vec<(String, String)> = rules::ready().iter().map(|a| (a["name"].as_str().unwrap_or_default().into(), a["about"].as_str().unwrap_or_default().into())).collect();
        for (i, a) in all.iter_mut().enumerate() {
            ui.push_id(("ability", i), |ui| {
                w::section(ui, &c, &format!("Ability {}", i + 1), icon::STAR, i == 0, |ui| {
                    let name = a["name"].as_str().unwrap_or_default().to_string();
                    if let Some(n) = w::list(ui, &c, "Start from", "A ready ability, to change as you like", &name, &ready) {
                        *a = rules::ready()[n].clone();
                        changed = true;
                    }
                    let mut data = object(Some(a));
                    let does = data.get("does").and_then(Value::as_str).unwrap_or("bolt").to_string();
                    if let Some(d) = rules::DOES.iter().find(|d| d.0 == does) {
                        w::about(ui, &c, &format!("{}: {}.", d.1, d.2));
                    }
                    if settings(ui, &c, doc, "ability", rules::ABILITY, &mut data, |f| f.fits(&does)) {
                        data.entry("name".into()).or_insert(json!("Ability"));
                        *a = json!(data);
                        changed = true;
                    }
                    if chip(ui, &c, "Remove this ability", false) {
                        gone = Some(i);
                    }
                });
            });
        }
        if let Some(i) = gone {
            all.remove(i);
            changed = true;
        }
        if all.len() < 4 && w::wide(ui, &c, "Add an ability", Some(icon::PLUS), Kind::Plain) {
            // One that it doesn't have yet.
            let new = rules::ready().into_iter().rev().find(|r| r["level"].is_null() && !all.iter().any(|a| a["name"] == r["name"]));
            all.extend(new);
            changed = true;
        }
        if changed {
            o.data.insert("abilities".into(), json!(all));
        }
    }

    /// The object Match: everything that belongs to the whole game.
    fn whole_match(&mut self, ui: &mut Ui, doc: &mut Doc, o: &mut Object) {
        let c = self.colours;
        w::section(ui, &c, "Champions", icon::PEOPLE, true, |ui| {
            w::about(ui, &c, "Press one to change how it looks, shoots and what it can do.");
            let body = doc.scene.player.body;
            let all: Vec<(u32, String, bool)> = doc.scene.objects.iter().filter(|x| x.script.as_deref() == Some("champion")).map(|x| (x.id, x.name.clone(), x.data.get("team").is_none_or(|t| t == "player"))).collect();
            for (id, name, mine) in &all {
                let side = if body == Some(*id) { "You" } else if *mine { "Yours" } else { "Theirs" };
                ui.push_id(id, |ui| {
                    if w::row(ui, &c, name, Some(icon::PEOPLE), side, "", false) {
                        self.scene.turn_to = Some(*id);
                    }
                });
            }
            if all.len() < 12 {
                let n = all.len();
                let known = crate::lanes::heroes();
                for (words, team) in [("Add one to your side", "player"), ("Add one to the other side", "enemy")] {
                    if w::wide(ui, &c, words, Some(icon::PLUS), Kind::Plain) {
                        let like = known[n % known.len()]["name"].as_str().unwrap_or_default();
                        let name = (1..).map(|i| if i == 1 { "New champion".to_string() } else { format!("New champion {i}") }).find(|x| !all.iter().any(|a| a.1 == *x));
                        self.scene.later = Some(json!({ "op": "match", "add_hero": { "team": team, "like": like, "name": name } }));
                    }
                }
            }
        });
        w::section(ui, &c, "Rules", icon::GAMES, true, |ui| {
            settings(ui, &c, doc, "lanes", rules::MATCH, &mut o.data, any);
        });
        w::section(ui, &c, "Troops", icon::SHIELD, false, |ui| {
            let mut kinds = object(o.data.get("troops"));
            w::choice(ui, &c, "", &mut self.scene.troop, &[0, 1, 2].map(|i| (i, rules::TROOPS[i].1)));
            let (name, _, usual) = rules::TROOPS[self.scene.troop.min(2)];
            let mut one = object(kinds.get(name));
            for (f, usual) in rules::TROOP.iter().zip(usual) {
                let Takes::Number(low, high, unit) = f.takes else { continue };
                let mut v = one.get(f.name).and_then(Value::as_f64).map_or(usual, |v| v as f32);
                if f.name == "heals" && usual == 0.0 {
                    continue;
                }
                let top = (usual * 5.0).max(v).min(high);
                if w::slider_to(ui, &c, f.label, f.about, &mut v, (low, top), (low, high), unit, Some(usual)) {
                    if (v - usual).abs() < 0.0005 { one.remove(f.name) } else { one.insert(f.name.into(), short(v)) };
                }
            }
            keep(&mut kinds, name, one);
            if !kinds.is_empty() || o.data.contains_key("troops") {
                keep(&mut o.data, "troops", kinds);
            }
            w::about(ui, &c, "They look like the hidden objects called Troop. Give those another model to change all of them.");
        });
        w::section(ui, &c, "Sides", icon::GLOBE, false, |ui| {
            let mut teams = object(o.data.get("teams"));
            for (team, words) in [("player", "Yours"), ("enemy", "Theirs")] {
                ui.push_id(team, |ui| {
                    w::label(ui, &c, words);
                    let mut one = object(teams.get(team));
                    if settings(ui, &c, doc, "side", rules::SIDE, &mut one, any) {
                        one.retain(|_, v| v != "");
                        keep(&mut teams, team, one);
                        keep(&mut o.data, "teams", teams.clone());
                    }
                });
            }
        });
        if let Some(from) = o.data.get("made").map(|m| m["from"].clone()) {
            w::section(ui, &c, "The map", icon::ROAD, true, |ui| {
                // Seen from above it is always the same square, with another place around it.
                let classic = from["layout"] == "classic";
                let places: Vec<(String, String, String)> = (if classic { crate::lanes::above::places() } else { crate::lanes::sceneries() }).iter().map(|s| ["name", "label", "about"].map(|k| s[k].as_str().unwrap_or_default().to_string()).into())
                    .chain((!classic).then(|| ("none".into(), "None".into(), "Empty ground, for a place of your own".into()))).collect();
                let is = places.iter().position(|p| p.0 == from["scenery"].as_str().unwrap_or(if classic { "vale" } else { "gaslight" })).unwrap_or(0);
                let now = (from["lanes"].as_u64().unwrap_or(3) as u32, from["length"].as_f64().unwrap_or(200.0) as f32, is, from["seed"].as_f64().unwrap_or(1.0) as f32);
                let mut new = self.scene.map.filter(|m| m.0 == o.id).map_or(now, |m| m.1);
                if !classic {
                    w::choice(ui, &c, "Lanes", &mut new.0, &[(1, "1"), (2, "2"), (3, "3"), (4, "4")]);
                    w::slider(ui, &c, "Length", "From one base to the other, without the bases", &mut new.1, (150.0, 360.0), " m", Some(200.0));
                }
                let words: Vec<(String, String)> = places.iter().map(|p| (p.1.clone(), p.2.clone())).collect();
                if let Some(i) = w::list(ui, &c, "Scenery", "What kind of place it is. Another one also brings its own light", &places[new.2].1, &words) {
                    new.2 = i;
                }
                if places[new.2].0 != "none" {
                    let (words, about) = if classic { ("Woods", "Another number puts other trees and stones between the lanes") } else { ("Houses", "Another number puts other houses along the streets") };
                    w::slider(ui, &c, words, about, &mut new.3, (1.0, 50.0), "", Some(1.0));
                    new.3 = new.3.round();
                }
                self.scene.map = (new != now).then_some((o.id, new));
                if new != now {
                    w::about(ui, &c, "Champions, rules, goods and everything you have added stay. Changes to single towers and houses of the map are lost. Undo brings them back.");
                    if w::wide(ui, &c, "Make the map anew", Some(icon::AGAIN), Kind::Main) {
                        let mut map = if classic { json!({ "seed": new.3 }) } else { json!({ "lanes": new.0, "length": new.1.round(), "seed": new.3 }) };
                        // The light stays as it is as long as the place does.
                        if new.2 != is {
                            map["scenery"] = json!(places[new.2].0);
                        }
                        self.scene.later = Some(json!({ "op": "match", "map": map }));
                        self.scene.map = None;
                    }
                }
            });
        }
    }

    /// A button to make somebody a champion, under what makes them an enemy.
    pub(super) fn make_champion(&mut self, ui: &mut Ui, doc: &Doc, o: &mut Object) {
        let c = self.colours;
        if has(&doc.scene).is_some() && o.script.is_none() && w::wide(ui, &c, "Make it a champion of the match", Some(icon::STAR), Kind::Plain) {
            o.script = Some("champion".into());
            o.data.insert("name".into(), json!(spoken(&o.name)));
            o.data.insert("team".into(), json!("player"));
        }
    }

    /// A way to the match from the settings of the whole scene, as its object can't be seen.
    pub(super) fn match_button(&mut self, ui: &mut Ui, doc: &Doc) {
        let c = self.colours;
        if let Some(id) = has(&doc.scene)
            && w::wide(ui, &c, "Change the match", Some(icon::SHIELD), Kind::Main)
        {
            self.scene.turn_to = Some(id);
        }
    }

    /// What was asked for while the settings were drawn. Objects may be gone after it.
    pub(super) fn match_later(&mut self, doc: &mut Doc) -> Result<(), String> {
        if let Some(id) = self.scene.turn_to.take() {
            doc.selected = Some(id);
        }
        let Some(op) = self.scene.later.take() else { return Ok(()) };
        let op = doc.resolve(&op)?;
        doc.load_for(std::slice::from_ref(&op))?;
        let told = doc.edit(|scene, library| change::change(scene, &op, library))?;
        // Somebody new is shown at once, and after a new map the match again.
        let new = told["added"].as_u64().map(|i| i as u32);
        doc.selected = new.or(doc.selected.filter(|id| op["map"].is_null() && doc.scene.get(*id).is_some())).or(has(&doc.scene));
        Ok(())
    }
}

fn shop(ui: &mut Ui, c: &Palette, doc: &mut Doc, o: &mut Object) {
    w::section(ui, c, "Shop", icon::STAR, true, |ui| {
        settings(ui, c, doc, "market", rules::MARKET, &mut o.data, any);
    });
    let mut all = o.data.get("goods").and_then(Value::as_array).cloned().unwrap_or_else(goods);
    let (mut changed, mut gone) = (false, None);
    for (i, g) in all.iter_mut().enumerate() {
        ui.push_id(("good", i), |ui| {
            let name = g["name"].as_str().unwrap_or_default().to_string();
            w::section(ui, c, &format!("{}. {name}", i + 1), icon::GEM, false, |ui| {
                let mut data = object(Some(g));
                let mut new = settings(ui, c, doc, "good", rules::GOOD, &mut data, any);
                w::label(ui, c, "It gives");
                let mut gives = object(data.get("gives"));
                if settings(ui, c, doc, "gives", rules::GIVES, &mut gives, any) {
                    data.insert("gives".into(), json!(gives));
                    new = true;
                }
                if new {
                    // The price is always there, as the shop counts with it.
                    data.entry("price".into()).or_insert(json!(400));
                    *g = json!(data);
                    changed = true;
                }
                if chip(ui, c, "Take it out of the shop", false) {
                    gone = Some(i);
                }
            });
        });
    }
    if let Some(i) = gone {
        all.remove(i);
        changed = true;
    }
    if all.len() < 24 && w::wide(ui, c, "Add something to buy", Some(icon::PLUS), Kind::Plain) {
        all.push(json!({ "name": format!("Something new {}", all.len() + 1), "price": 400, "icon": "gem", "about": "", "gives": { "damage": 0.1 } }));
        changed = true;
    }
    if changed {
        o.data.insert("goods".into(), json!(all));
    }
}

//! What AI tools can do with skins, charms and voices.

use super::charm::{self, Charm};
use super::show::{Held, Show};
use super::skin::{self, MOMENTS, Skin};
use crate::doc::Doc;
use crate::editor::stage::{Back, Stage, WHOLE};
use crate::render::{Image, Renderer};
use crate::voice::{self, Voice};
use serde_json::{Value, json};

pub fn knows(command: &str) -> bool {
    matches!(command, "skin_guide" | "list_skins" | "read_skin" | "write_skin" | "change_skin" | "delete_skin")
}

/// Skins, charms and voices share their commands. `kind` tells which one is meant.
pub fn answer(doc: &mut Doc, command: &str, args: &Value) -> Result<Value, String> {
    let kind = kind(args)?;
    if command == "skin_guide" {
        return Ok(json!({ "guide": match kind { "charm" => charm::guide(), "voice" => voice::guide(), _ => skin::guide() } }));
    }
    let mut args = args.clone();
    if kind != "skin" && args["skin"].is_object() {
        args[kind] = args["skin"].take();
    }
    let name = args["save_as"].as_str().or(args["name"].as_str()).unwrap_or("").to_string();
    let done = match kind {
        "charm" => doc.charms.answer(command, &args, |_, c: &Charm| c.facts()),
        "voice" => doc.voices.answer(command, &args, |_, v: &Voice| v.facts()),
        _ => doc.skins.answer(command, &args, |_, s: &Skin| s.facts()),
    };
    let wrong = doc.gear_changed();
    let mut done = done?;
    let mut hints = match kind {
        _ if command == "list_skins" || command == "delete_skin" => vec![],
        "skin" => doc.skins.get(&name).map(|s| missing(doc, &s)).unwrap_or_default(),
        "voice" => doc.voices.get(&name).iter().flat_map(|v| v.lines.values().flatten()).filter(|l| !l.sound.is_empty() && !is_sound(doc, &l.sound)).map(|l| format!("there is no sound '{}'", l.sound)).collect(),
        _ => vec![],
    };
    hints.extend(wrong.err());
    if !hints.is_empty() {
        done["hints"] = json!(hints);
    }
    Ok(crate::vfx::tidy(done))
}

fn kind(args: &Value) -> Result<&'static str, String> {
    match args["kind"].as_str() {
        None | Some("skin") => Ok("skin"),
        Some("charm") => Ok("charm"),
        Some("voice") => Ok("voice"),
        Some(o) => Err(format!("there is no kind '{o}'. There are: skin, charm, voice")),
    }
}

fn is_sound(doc: &Doc, name: &str) -> bool {
    let folder = doc.sounds();
    crate::sound::info(name).is_some() || crate::studio::names(&folder).iter().any(|n| n == name) || crate::audio::files(&folder).iter().any(|f| f.0 == name)
}

/// Effects, sounds and banners that a skin names and nobody has.
pub fn missing(doc: &Doc, s: &Skin) -> Vec<String> {
    let mut out = vec![];
    let cues = || s.moments.values().flat_map(|m| &m.cues);
    for e in s.effects.values().chain(cues().map(|c| &c.effect)).filter(|e| !e.is_empty() && doc.effects.get(e).is_none()) {
        out.push(format!("there is no effect '{e}'. list_effects names all"));
    }
    for n in cues().map(|c| &c.sound).chain([&s.shot]).filter(|n| !n.is_empty() && !is_sound(doc, n)) {
        out.push(format!("there is no sound '{n}'. list_sounds names all"));
    }
    let b = &s.banner;
    if !b.is_empty() && !banner_of(doc, b, 1).is_some_and(|n| crate::menu::badge::load(&doc.badge_desk.folder, &n).is_ok()) {
        out.push(format!("there is no badge '{b}-1' or '{b}' for the banner. list_badges names all"));
    }
    out.sort();
    out.dedup();
    out
}

/// The badge that a banner shows for so many in a row.
pub fn banner_of(doc: &Doc, banner: &str, count: u32) -> Option<String> {
    let all = crate::menu::badge::names(&doc.badge_desk.folder);
    [format!("{banner}-{count}"), banner.to_string()].into_iter().find(|n| all.contains(n))
}

/// Several pictures side by side.
struct Sheet {
    tile: (usize, usize),
    across: usize,
    image: Image,
}
impl Sheet {
    fn new(tile: (u32, u32), count: usize) -> Self {
        let (across, down) = if count <= 3 { (count, 1) } else { (count.div_ceil(2), 2) };
        let (w, h) = (tile.0 * across as u32, tile.1 * down as u32);
        Self { tile: (tile.0 as usize, tile.1 as usize), across, image: Image { width: w, height: h, rgba: vec![255; (w * h * 4) as usize] } }
    }
    fn put(&mut self, n: usize, i: &Image) {
        let (w, h) = self.tile;
        let (x, y, whole) = (n % self.across * w, n / self.across * h, w * self.across);
        for (row, line) in i.rgba.chunks_exact(i.width as usize * 4).take(h).enumerate() {
            let (to, n) = (((y + row) * whole + x) * 4, line.len().min(w * 4));
            self.image.rgba[to..to + n].copy_from_slice(&line[..n]);
        }
    }
}

fn back_of(args: &Value) -> Result<Back, String> {
    match args["background"].as_str() {
        Some("night") => Ok(Back::Night),
        Some("day") => Ok(Back::Day),
        None | Some("studio") => Ok(Back::Studio),
        Some(o) => Err(format!("there is no background '{o}'. There are studio, night and day")),
    }
}

/// Several moments of a skin in the player's hands, or a charm from two sides. The caller has to show the scene again afterwards.
pub fn preview(doc: &mut Doc, r: &mut Renderer, args: &Value) -> Result<(Image, Value), String> {
    let name = args["name"].as_str().ok_or("'name' is needed")?;
    doc.skins.refresh();
    doc.charms.refresh();
    doc.gear_changed()?;
    match kind(args)? {
        "charm" => {
            doc.charms.find(name)?;
            return preview_charm(doc, r, name);
        }
        "voice" => return Err("a voice can only be heard, in a game or on the page Weapons".into()),
        _ => {}
    }
    let s = doc.skins.find(name)?;
    let moment = args["moment"].as_str().unwrap_or("look");
    if !MOMENTS.iter().any(|m| m.0 == moment) {
        return Err(format!("there is no moment '{moment}'. There are: {}", MOMENTS.map(|m| m.0).join(", ")));
    }
    // Knives are looked at in their own way, as in the game.
    let blade = super::ALL.iter().any(|a| Some(a.name) == args["weapon"].as_str() && a.blade());
    let moment = if moment == "look" && blade && s.moments.contains_key("look-blade") { "look-blade" } else { moment };
    let sidearm = super::ALL.iter().any(|a| Some(a.name) == args["weapon"].as_str() && a.group == "sidearm");
    let moment = if moment == "look" && sidearm && s.moments.contains_key("look-sidearm") { "look-sidearm" } else { moment };
    let long = skin::length(&s, moment);
    let times: Vec<f32> = match args["times"].as_array() {
        Some(t) => t.iter().filter_map(|t| Some(t.as_f64()? as f32)).filter(|t| (0.0..=15.0).contains(t)).take(12).collect(),
        None => [0.08, 0.25, 0.42, 0.58, 0.75, 0.92].map(|t| t * long).to_vec(),
    };
    if times.is_empty() {
        return Err("'times' must be a list of seconds".into());
    }
    let held = Held { weapon: args["weapon"].as_str().unwrap_or("rifle").into(), skin: name.into(), charm: args["charm"].as_str().unwrap_or("").into() };
    let mut show = Show::new(doc, held, moment, back_of(args)?)?;
    show_models(doc, r);
    const TILE: (u32, u32) = (560, 400);
    r.set_pane(Some(TILE));
    let scene = show.scene();
    r.set_environment(&scene.environment, crate::doc::room(scene), glam::Vec3::ZERO);
    r.set_lights(&doc.lights(&scene.objects, &Default::default()));
    r.hurry();
    // Bounced light would take longer than all the rest, and a weapon in the hands hardly shows it.
    r.in_passing = args["quick"] == true;
    let closer = args["closer"].as_f64().unwrap_or(1.0) as f32;
    let from = args["from"].as_array().map(|f| [0, 1].map(|i| f.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32));
    let mut sheet = Sheet::new(TILE, times.len());
    for (n, t) in times.iter().enumerate() {
        show.go_to(doc, *t);
        draw(doc, r, &show);
        for _ in 0..r.frames_to_settle().max(2) {
            r.render(&from.map_or_else(|| show.view(0.0, 0.0, closer), |f| show.around(f[0], f[1], closer)), *t, scene_exposure(&show))?;
        }
        sheet.put(n, &r.screenshot(false)?);
    }
    r.in_passing = false;
    r.set_effects(&[]);
    r.set_pane(None);
    let mut about = s.facts();
    crate::doc::merge(about.as_object_mut().ok_or("no facts")?, json!({
        "name": name, "weapon": show.held.weapon, "moment": moment, "seconds": long, "moments_shown": times.iter().map(|t| (t * 100.0).round() / 100.0).collect::<Vec<_>>(),
        "order": "from left to right, then the next row", "own": doc.skins.is_own(name),
    }).as_object().ok_or("no facts")?);
    let touches = super::touch::told(&super::touch::look(doc, &mut show, moment, long));
    let problems: Vec<String> = missing(doc, &s).into_iter().chain(show.problems()).chain(touches.into_iter().take(12)).collect();
    if !problems.is_empty() {
        about["hints"] = json!(problems);
    }
    Ok((sheet.image, crate::vfx::tidy(about)))
}

fn scene_exposure(s: &Show) -> f32 {
    s.scene().environment.exposure
}

/// Everything of the show as it is right now.
pub fn draw(doc: &Doc, r: &mut Renderer, show: &Show) {
    show.play().draw(|scene, poses, figures, more| {
        let mut shown = vec![];
        let mut items = doc.items(&scene.objects, poses, figures, &mut shown);
        items.extend(doc.items(more, &Default::default(), figures, &mut shown));
        r.set_items(&items, &shown, true);
    });
    r.set_effects(&show.effects());
}

fn show_models(doc: &Doc, r: &mut Renderer) {
    let models: Vec<_> = doc.library.models.iter().map(|m| &m.1).collect();
    let surfaces: Vec<_> = doc.library.surfaces.iter().map(|m| &m.1).collect();
    r.set_models(&models, &surfaces);
}

fn preview_charm(doc: &mut Doc, r: &mut Renderer, name: &str) -> Result<(Image, Value), String> {
    let mut stage = Stage::default();
    stage.show(doc, &charm::model_name(name), false)?;
    show_models(doc, r);
    const TILE: (u32, u32) = (560, 560);
    r.set_pane(Some(TILE));
    let s = &stage.scene;
    r.set_environment(&s.environment, crate::doc::room(s), glam::Vec3::ZERO);
    let mut shown = vec![];
    r.set_items(&doc.items(&s.objects, &Default::default(), &Default::default(), &mut shown), &shown, false);
    r.set_lights(&doc.lights(&s.objects, &Default::default()));
    r.set_effects(&[]);
    r.hurry();
    let mut sheet = Sheet::new(TILE, 2);
    for n in 0..2 {
        if n == 0 {
            stage.aim(WHOLE);
            stage.face_front();
        } else {
            stage.orbit(2.4, 0.1);
        }
        stage.jump();
        let view = stage.view();
        for _ in 0..r.frames_to_settle().max(2) {
            r.render(&view, 1.0, stage.scene.environment.exposure)?;
        }
        sheet.put(n, &r.screenshot(false)?);
    }
    r.set_pane(None);
    let c = doc.charms.find(name)?;
    let mut about = c.facts();
    about["name"] = json!(name);
    Ok((sheet.image, about))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::Kept;
    use crate::save::tests::Folder;

    #[test]
    fn everything_ready_fits_together() {
        let f = Folder::new("gear");
        let doc = Doc::open(&f.0.join("project"), None).unwrap();
        for (n, text) in Skin::ready() {
            let s = Skin::read(text).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert_eq!(missing(&doc, &s), Vec::<String>::new(), "{n}");
        }
        for (n, text) in Charm::ready() {
            Charm::read(text).unwrap_or_else(|e| panic!("{n}: {e}"));
        }
        for g in [skin::guide(), charm::guide(), voice::guide()] {
            assert!(!g.contains("{{"), "{g}");
        }
    }

    /// Every moment of every ready skin plays without a mistake, on weapons of different kinds.
    /// Light that jumps looks like a fault, and two skins that are looked at in the same way like one.
    #[test]
    fn ready_skins_stay_calm_and_move_in_their_own_way() {
        let all: Vec<(&str, Skin)> = Skin::ready().iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap())).collect();
        for (n, s) in &all {
            for (m, k) in s.moments.iter().filter(|(m, _)| ["draw", "look", "look-blade", "look-sidearm", "reload", "last"].contains(&m.as_str())) {
                let up = k.light.windows(2).filter(|w| w[1][1] > w[0][1] + 0.1).count();
                let quick = k.light.windows(2).map(|w| (w[1][1] - w[0][1]).abs() / (w[1][0] - w[0][0])).fold(0.0, f32::max);
                assert!(up <= 2 && quick <= 4.0 && k.light.iter().all(|l| l[1] <= 2.2), "{n} {m}: the light comes up {up} times, and by up to {quick} a second");
                let twice = k.cues.iter().enumerate().any(|(i, c)| k.cues[..i].contains(c));
                assert!(!twice, "{n} {m}: a cue is there twice");
            }
            for l in s.layers.iter().filter(|l| l.kind == "wave" && l.glow > 0.0) {
                assert!(l.speed.abs() <= 0.5, "{n}: its wave runs too fast");
            }
            for (o, other) in &all {
                for m in ["look", "look-blade", "look-sidearm"] {
                    if let (Some(a), Some(b)) = (s.moments.get(m), other.moments.get(m)) {
                        assert!(n == o || a.weapon != b.weapon, "{n} and {o} are looked at in the same way");
                    }
                }
            }
        }
    }

    #[test]
    fn whoever_aims_sees_past_every_skin() {
        let f = Folder::new("aiming");
        let mut doc = Doc::open(&f.0.join("project"), None).unwrap();
        let guns = ["rifle", "shotgun", "pistol", "heavy-pistol"];
        let table = super::super::points();
        for (n, _) in Skin::ready().iter().filter(|s| !["gilded-marble", "pixel-pop", "field-leaf"].contains(&s.0)) {
            let op = json!({ "op": "weapons", "list": guns, "skin": n });
            doc.load_for(std::slice::from_ref(&op)).unwrap();
            doc.edit(|s, l| super::super::change(s, &op, l)).unwrap();
            let held = doc.scene.objects.iter().find(|o| o.script.as_deref() == Some("gun")).unwrap().data["weapons"].as_array().unwrap().clone();
            let mut told = vec![];
            for w in &held {
                let name = w["name"].as_str().unwrap();
                let eye = |v: &serde_json::Value| glam::Vec3::from([0, 1, 2].map(|i| v["eye"][i].as_f64().unwrap() as f32));
                let (now, before) = (eye(&w["points"]), eye(&table[name]));
                let parts = ["body", "action"].iter().filter_map(|p| doc.library.find(&format!("arms/{name}-{p}/{n}")).map(|i| &doc.library.models[i].1));
                told.push(format!("{name} {:.0}", (now.y - before.y) * 1000.0));
                assert!(super::super::aim::free(parts, now, table[name]["sight"][2].as_f64().unwrap() as f32), "{n}: the {name} stands in front of the eye");
            }
            println!("{n}: {}", told.join(", "));
        }
    }

    #[test]
    fn whoever_aims_sees_past_every_plain_weapon() {
        let f = Folder::new("aiming-plain");
        let mut doc = Doc::open(&f.0.join("project"), None).unwrap();
        let table = super::super::points();
        // Whoever looks through a scope sees a picture of its own.
        let guns: Vec<&str> = table.as_object().unwrap().iter().filter(|(n, v)| v.get("eye").is_some() && v.get("sight").is_some() && !["marksman-rifle", "sniper-rifle"].contains(&n.as_str())).map(|(n, _)| n.as_str()).collect();
        assert!(guns.len() > 7, "{guns:?}");
        let op = json!({ "op": "weapons", "list": guns });
        doc.load_for(std::slice::from_ref(&op)).unwrap();
        doc.edit(|s, l| super::super::change(s, &op, l)).unwrap();
        let held = doc.scene.objects.iter().find(|o| o.script.as_deref() == Some("gun")).unwrap().data["weapons"].as_array().unwrap().clone();
        let mut blocked = vec![];
        for w in &held {
            let (name, finish) = (w["name"].as_str().unwrap(), w["finish"].as_u64().unwrap_or(0));
            let at = |n: &str| glam::Vec3::from([0, 1, 2].map(|i| table[name][n][i].as_f64().unwrap() as f32));
            let parts: Vec<_> = ["body", "action"].iter().filter_map(|p| doc.library.find(&format!("arms/{name}-{p}/{finish}")).map(|i| &doc.library.models[i].1)).collect();
            assert!(!parts.is_empty(), "{name} has no shape");
            if !super::super::aim::free(parts.into_iter(), at("eye"), at("sight").z) {
                blocked.push(name);
            }
        }
        assert!(blocked.is_empty(), "these stand in front of the eye: {}", blocked.join(", "));
    }

    /// No weapon goes through a hand or an arm, at any time of any moment of any ready skin.
    /// SKIN=name, GUN=name and MOMENT=name look at less, and then it tells everything.
    #[test]
    fn nothing_goes_through_the_hands() {
        let only = |k: &str| std::env::var(k).ok();
        let all: Vec<&str> = Skin::ready().iter().map(|s| s.0).filter(|n| only("SKIN").is_none_or(|s| s.split(',').any(|s| s == *n))).collect();
        let wrong: Vec<String> = std::thread::scope(|s| {
            let jobs: Vec<_> = all.chunks(all.len().div_ceil(4)).map(|names| s.spawn(move || {
                let mut out = vec![];
                for n in names {
                    let f = Folder::new(&format!("touch-{n}"));
                    let mut doc = Doc::open(&f.0.join("project"), None).unwrap();
                    for gun in ["rifle", "pistol", "knife"].into_iter().filter(|g| only("GUN").is_none_or(|o| o.split(',').any(|o| o == *g))) {
                        let held = Held { weapon: gun.into(), skin: n.to_string(), charm: String::new() };
                        let mut show = Show::new(&mut doc, held, "draw", Back::Studio).unwrap();
                        let skin = doc.skins.get(n).unwrap();
                        let mut moments: Vec<&str> = MOMENTS.iter().map(|m| m.0).filter(|m| *m == "draw" || skin.moments.contains_key(*m)).collect();
                        moments.retain(|m| match gun {
                            "knife" => !["reload", "look", "look-sidearm"].contains(m),
                            "pistol" => *m != "look-blade" && (*m != "look" || !skin.moments.contains_key("look-sidearm")),
                            _ => !["look-blade", "look-sidearm"].contains(m),
                        });
                        for m in moments.into_iter().filter(|m| only("MOMENT").is_none_or(|o| o.split(',').any(|o| o == *m))) {
                            let hits = crate::arms::touch::look(&doc, &mut show, m, skin::length(&skin, m));
                            out.extend(crate::arms::touch::told(&hits).into_iter().map(|t| format!("{n} {gun} {m}: {t}")));
                            assert_eq!(show.problems(), Vec::<String>::new(), "{n} {gun} {m}");
                        }
                    }
                }
                out
            })).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        assert!(wrong.is_empty(), "{} times:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn every_moment_plays() {
        let f = Folder::new("moments");
        let mut doc = Doc::open(&f.0.join("project"), None).unwrap();
        for (i, (n, _)) in Skin::ready().iter().enumerate() {
            let weapon = ["rifle", "knife", "pistol", "fold-knife", "shotgun"][i % 5];
            let held = Held { weapon: weapon.into(), skin: n.to_string(), charm: "little-ghost".into() };
            let mut show = Show::new(&mut doc, held, "draw", Back::Studio).unwrap_or_else(|e| panic!("{n}: {e}"));
            for (m, _) in MOMENTS {
                show.begin(&doc, m, 0.0);
                show.go_on(skin::length(&doc.skins.get(n).unwrap(), m) * 0.6);
                assert_eq!(show.problems(), Vec::<String>::new(), "{n} {m}");
                let held = show.play().game().world.held.len();
                assert!(held >= 3, "{n} {m}: {held} parts are in the hands");
            }
        }
    }

    #[test]
    fn a_changed_skin_reaches_the_scene() {
        let f = Folder::new("gear-changes");
        let mut doc = Doc::open(&f.0.join("project"), None).unwrap();
        let op = json!({ "op": "weapons", "list": [{ "name": "knife", "damage": 7 }], "skin": "ember-vein", "charm": "tea-robot" });
        doc.load_for(std::slice::from_ref(&op)).unwrap();
        doc.edit(|s, l| super::super::change(s, &op, l)).unwrap();
        let (gun, count) = (|d: &Doc| d.scene.objects.iter().find(|o| o.script.as_deref() == Some("gun")).unwrap().data["weapons"][0].clone(), |d: &Doc| d.scene.objects.len());
        let before = count(&doc);
        let told = answer(&mut doc, "change_skin", &json!({ "name": "ember-vein", "changes": { "pieces": { "0": null }, "moments": { "look": { "seconds": 6, "pieces": { "0": null } }, "draw": null, "reload": null, "fire": null, "hit": null, "down": null, "last": null } } })).unwrap();
        assert_eq!(told["file"], "skins/ember-vein.json");
        let now = gun(&doc);
        assert_eq!((now["show"]["moments"]["look"]["seconds"].as_f64(), now["damage"].as_f64()), (Some(6.0), Some(7.0)));
        assert!(count(&doc) < before, "the ring is gone");
        assert!(doc.scene.objects.iter().any(|o| o.name == "knife charm"));
        answer(&mut doc, "change_skin", &json!({ "name": "ember-vein", "undo": true })).unwrap();
        assert_eq!(count(&doc), before);
        assert!(answer(&mut doc, "change_skin", &json!({ "kind": "charm", "name": "tea-robot", "changes": { "cord": 2 }, "save_as": "my-robot" })).unwrap()["file"] == "charms/my-robot.json");
        assert!(answer(&mut doc, "write_skin", &json!({ "kind": "voice", "name": "me", "skin": { "lines": { "look": [{ "sound": "nope" }] } } })).unwrap()["hints"][0].as_str().unwrap().contains("nope"));
    }
}

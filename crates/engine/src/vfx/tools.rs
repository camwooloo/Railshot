//! What AI tools can do with effects.

use super::{
    Effect, Layer, MAX_LAYERS,
    draw::{Item, PATH},
};
use crate::doc::Doc;
use crate::editor::stage::{Back, Stage};
use crate::render::{Image, Renderer};
use glam::{Quat, Vec3};
use serde_json::{Value, json};
use std::sync::Arc;

pub fn knows(command: &str) -> bool {
    matches!(
        command,
        "effect_guide"
            | "list_effects"
            | "read_effect"
            | "write_effect"
            | "change_effect"
            | "delete_effect"
    )
}

pub fn guide() -> String {
    format!(
        "A visual effect is a file effects/NAME.json: a few layers that each throw many small pictures, lines or bolts. write_effect makes one,
change_effect changes parts of it, preview_effect shows a row of moments of it. Look at that after every change, as it is the only way to judge it.
The ready ones in list_effects are good starting points: read_effect shows how each is made. Saving under the name of a ready one replaces it in this project.

AN EFFECT
  {{\"about\": \"what it is\", \"seconds\": 2, \"endless\": false, \"sound\": \"explosion\", \"sound_volume\": 1, \"shake\": 0.4, \"turn\": [0, 0, 0], \"height\": 0,
    \"light\": {{\"color\": \"#ffab5c\", \"strength\": 60, \"range\": 9, \"height\": 0.5, \"flicker\": 0.2, \"fade\": [[0, 1], [1, 0]]}}, \"layers\": [..]}}
  seconds      how long new particles come. An endless one goes on until it is stopped, and repeats its bursts after so many seconds
  sound        the name of a sound or a piece, heard at the start. shake moves the view of a player nearby, from 0.1 for a bump to 1
  turn         degrees around X, Y and Z for the whole effect. [90, 0, 0] lets a flat circle stand like a gate
  height       how many metres above the ground it is usually placed. 0 for what stands on the ground
  flies        true for what belongs to something that flies. Previews then let it fly in a circle
  light        a lamp that burns along with it, or null. strength 10 is a small lamp, 100 a strong flash. fade is its strength over seconds
  layers       1 to {MAX_LAYERS}, each with a name of its own. Everything left out has its usual value

FIELDS OF A LAYER
{}
ADVICE
  Build from a few layers with one job each. An explosion: a flash (flare, burst 1, 0.1 s), a fireball (smoke picture, shine 0.85, glow 12, dissolve 0.9),
  smoke behind it (shine 0, lit 1, starts a moment later, lives 3 s), sparks (trails with weight), pieces (shard, free, bounce), a wave (ring, flat, grow from 0 to 1).
  What shines: shine 1, glow 3 to 20, colours from nearly white over the strong hue to a dark one. What covers: shine 0, lit 1, glow 1.
  Nothing should appear or vanish at once: let fade begin and end at 0, except for flashes. Let grow change too, so that nothing stays the same.
  Fast at first and then slowed by drag looks strong. Sizes and lives that differ look natural. Large, soft and faint layers tie the small bright ones together.
  Few large particles are cheaper than they look, but many large ones over each other cost the most. The answer tells how heavy an effect is.

PLAYING THEM
  In a scene: an object's fields effect (the name), effect_size, effect_up (metres above its middle) and effect_color (changes its hue), with change_scene.
  For an effect alone use an object with shape none. In scripts: effect(\"NAME\", position or object, {{..}}), see script_guide.",
        Layer::explain()
    )
}

/// What to know about an effect besides its file.
fn facts(doc: &Doc, name: &str, e: &Effect) -> Value {
    let (c, (mid, radius)) = (e.cost(), e.bounds());
    let mut hints = vec![];
    if c.part() > 0.8 {
        hints.push(
            "This is heavy. Lower size, rate, burst or life of the largest layers".to_string(),
        );
    }
    for l in e.layers.iter().filter(|l| l.on) {
        if l.rate <= 0.0 && l.burst < 1.0 {
            hints.push(format!(
                "'{}' has neither rate nor burst, so nothing is ever born",
                l.name
            ));
        }
        if !e.endless && l.start >= e.seconds && l.rate > 0.0 && l.lasts == 0.0 {
            hints.push(format!(
                "'{}' begins after new particles have stopped coming. Raise seconds",
                l.name
            ));
        }
        if l.shine > 0.5 && l.glow < 0.6 {
            hints.push(format!(
                "'{}' adds so little light that it can hardly be seen. Raise glow",
                l.name
            ));
        }
    }
    let known = |s: &str| {
        crate::sound::info(s).is_some()
            || crate::studio::names(&doc.sounds()).iter().any(|n| n == s)
            || crate::audio::files(&doc.sounds()).iter().any(|f| f.0 == s)
    };
    if !e.sound.is_empty() && !known(&e.sound) {
        hints.push(format!(
            "There is no sound '{}'. list_sounds names all",
            e.sound
        ));
    }
    json!({
        "name": name, "file": if doc.effects.is_own(name) { json!(format!("effects/{name}.json")) } else { Value::Null },
        "weight": c.words(), "particles_at_once": c.particles.ceil(), "seconds_in_all": if e.endless { Value::Null } else { json!((e.whole() * 100.0).round() / 100.0) },
        "reaches": { "metres": (radius * 10.0).round() / 10.0, "middle_above_its_place": (mid.y * 10.0).round() / 10.0 }, "hints": hints,
    })
}

pub fn answer(doc: &mut Doc, command: &str, args: &Value) -> Result<Value, String> {
    work(doc, command, args).map(super::tidy)
}

fn work(doc: &mut Doc, command: &str, args: &Value) -> Result<Value, String> {
    let name = || args["name"].as_str().ok_or("'name' is needed");
    for problem in if command == "effect_guide" {
        vec![]
    } else {
        doc.effects.refresh()
    } {
        if args["name"]
            .as_str()
            .is_some_and(|n| problem.starts_with(&format!("effects/{n}.json")))
            && command != "write_effect"
        {
            return Err(problem);
        }
    }
    match command {
        "effect_guide" => Ok(json!({ "guide": guide() })),
        "list_effects" => {
            let all: Vec<Value> = doc.effects.names().iter().filter_map(|n| Some((n, doc.effects.get(n)?))).map(|(n, e)| {
                json!({ "name": n, "about": e.about, "endless": e.endless, "own": doc.effects.is_own(n), "weight": e.cost().words() })
            }).collect();
            Ok(json!({ "effects": all }))
        }
        "read_effect" => {
            let e = doc.effects.find(name()?)?;
            let mut v = facts(doc, name()?, &e);
            v["effect"] = e.brief();
            Ok(v)
        }
        "write_effect" => {
            let e = Effect::from_value(args["effect"].clone())?;
            if e.layers.is_empty() {
                return Err(
                    "an effect needs at least one layer. effect_guide tells what goes into it"
                        .into(),
                );
            }
            keep(doc, name()?, e)
        }
        "change_effect" => {
            let name = name()?;
            if args["undo"] == true {
                if !doc.effects.undo(name, false)? {
                    return Err(format!(
                        "nothing was changed about '{name}' since the engine started"
                    ));
                }
                doc.touch();
                let e = doc.effects.find(name)?;
                return Ok(facts(doc, name, &e));
            }
            let e = doc.effects.find(name)?.changed(&args["changes"])?;
            keep(doc, args["save_as"].as_str().unwrap_or(name), e)
        }
        "delete_effect" => {
            doc.effects.remove(name()?)?;
            doc.touch();
            Ok(
                json!({ "deleted": name()?, "back_to_the_ready_one": doc.effects.get(name()?).is_some() }),
            )
        }
        _ => Err(format!("unknown command '{command}'")),
    }
}

fn keep(doc: &mut Doc, name: &str, e: Effect) -> Result<Value, String> {
    doc.effects.save(name, e)?;
    // A running game begins anew with it.
    doc.touch();
    let e = doc.effects.find(name)?;
    Ok(facts(doc, name, &e))
}

/// A sheet with several moments of an effect, drawn without the scene around it. The caller has to show the scene again afterwards.
pub fn preview(doc: &mut Doc, r: &mut Renderer, args: &Value) -> Result<(Image, Value), String> {
    doc.effects.refresh();
    let e = match &args["effect"] {
        Value::Null => doc
            .effects
            .find(args["name"].as_str().ok_or("'name' is needed")?)?,
        v => Arc::new(Effect::from_value(v.clone())?),
    };
    let back = match args["background"].as_str() {
        Some("night") => Back::Night,
        Some("day") => Back::Day,
        None | Some("studio") => Back::Studio,
        Some(o) => {
            return Err(format!(
                "there is no background '{o}'. There are studio, night and day"
            ));
        }
    };
    let times: Vec<f32> = match args["times"].as_array() {
        Some(t) => t
            .iter()
            .filter_map(|t| Some(t.as_f64()? as f32))
            .filter(|t| (0.0..=300.0).contains(t))
            .take(12)
            .collect(),
        // Most happens early in something short.
        None if e.endless => vec![e.longest() * 0.3, e.longest() + 0.4, e.longest() + 1.1],
        None => [0.03, 0.09, 0.2, 0.38, 0.62, 0.85]
            .map(|t| t * e.whole())
            .to_vec(),
    };
    if times.is_empty() {
        return Err("'times' must be a list of seconds".into());
    }
    let mut stage = Stage::default();
    stage.show_effect(&e, back, e.flies);
    stage.jump();
    if let Some(near) = args["closer"].as_f64() {
        stage.closer((near as f32).clamp(0.2, 8.0).ln());
        stage.jump();
    }
    const TILE: (u32, u32) = (480, 400);
    r.set_pane(Some(TILE));
    let s = &stage.scene;
    r.set_environment(&s.environment, crate::doc::room(s), glam::Vec3::ZERO);
    let mut shown = vec![];
    r.set_items(
        &doc.items(
            &s.objects,
            &Default::default(),
            &Default::default(),
            &mut shown,
        ),
        &shown,
        false,
    );
    r.set_lights(&doc.lights(&s.objects, &Default::default()));
    let (across, down) = if times.len() <= 4 {
        (times.len(), 1)
    } else {
        (times.len().div_ceil(2), 2)
    };
    let (w, h) = (TILE.0 as usize, TILE.1 as usize);
    let mut sheet = Image {
        width: (w * across) as u32,
        height: (h * down) as u32,
        rgba: vec![255; w * across * h * down * 4],
    };
    r.hurry();
    for (n, t) in times.iter().enumerate() {
        r.set_effects(&[on_stage(e.clone(), *t, e.flies)]);
        for _ in 0..r.frames_to_settle().max(2) {
            r.render(&stage.view(), *t, s.environment.exposure)?;
        }
        let i = r.screenshot(false)?;
        let (x, y) = (n % across * w, n / across * h);
        for (row, line) in i
            .rgba
            .chunks_exact(i.width as usize * 4)
            .take(h)
            .enumerate()
        {
            let to = ((y + row) * w * across + x) * 4;
            let n = line.len().min(w * 4);
            sheet.rgba[to..to + n].copy_from_slice(&line[..n]);
        }
    }
    r.set_effects(&[]);
    r.set_pane(None);
    let mut about = args["name"]
        .as_str()
        .map_or(json!({}), |n| facts(doc, n, &e));
    about["moments"] = json!(
        times
            .iter()
            .map(|t| (t * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    about["order"] = json!("from left to right, then the next row");
    Ok((sheet, super::tidy(about)))
}

/// How far from the middle a flying effect goes around, in metres.
pub const ROUND: f32 = 1.6;

/// The effect as it stands on the stage, or as it flies around there.
pub fn on_stage(e: Arc<Effect>, age: f32, flying: bool) -> Item {
    let up = Vec3::Y * e.height.max(if flying { 0.8 } else { 0.0 });
    let at = |t: f32| up + Quat::from_rotation_y(-t * 3.2) * Vec3::X * ROUND;
    let path = if flying {
        let gap = e.longest().clamp(0.1, 3.0) / (PATH - 2) as f32;
        (0..PATH)
            .map(|i| age - i as f32 * gap)
            .map(|t| at(t).extend(t))
            .collect()
    } else {
        vec![]
    };
    Item {
        age,
        floor: 0.0,
        seed: 3,
        path,
        ..Item::new(e, if flying { at(age) } else { up })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_names_every_setting() {
        let g = guide();
        for s in Layer::default().all() {
            assert!(g.contains(&format!("    {} ", s.name)), "{}", s.name);
        }
        assert!(g.contains("rune") && !g.contains("{{"));
    }
}

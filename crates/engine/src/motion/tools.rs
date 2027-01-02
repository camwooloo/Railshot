//! What AI tools can do with motions.

use super::make::{EDITS, LARGER, Made, Recipe};
use super::{bring, give, library, read};
use crate::doc::Doc;
use crate::editor::stage::{Stage, WHOLE};
use crate::render::{Image, Renderer};
use crate::world::STEP;
use serde_json::{Map, Value, json};
use std::path::Path;

pub fn knows(command: &str) -> bool {
    matches!(command, "motion_guide" | "list_motions" | "read_motion" | "write_motion" | "change_motion" | "delete_motion" | "give_motion" | "import_motion")
}

pub fn guide() -> String {
    format!(
        "A motion is what a body does: walking, vaulting, waving. Railshot brings {} of them, made for a body of its own, and fits each to any figure with two arms
and two legs, so that feet stand where they should. Make one from them with write_motion, look at it with preview_motion, and give it to a figure with give_motion.
The library is made with Ajian Motion (MIT license). list_motions shows all. Its names are used as they are: \"Vault\", \"Sit on a bench\".

A MOTION  motions/NAME.json. Only what differs from the usual has to be given:
  {{\"motion\": \"Jog\", \"mirror\": false, \"pace\": 1, \"lean\": 8, \"arms\": 1.2,
    \"then\": [{{\"motion\": \"Vault\", \"from\": 0.6, \"to\": 3, \"blend\": 0.3}}],
    \"over\": [{{\"motion\": \"Wave\", \"part\": \"right_arm\", \"at\": 0.5, \"from\": 0.6, \"to\": 2, \"blend\": 0.3}}],
    \"edits\": [{{\"joint\": \"Head\", \"keys\": [[0, 0, 0, 0], [0.5, 0, 40, 0], [1.2, 0, 0, 0]]}}]}}
  motion   a name of the library, of an imported motion, or of another one of the project
  steps    instead of motion: steps for a speed in metres a second, from 0.3 to 12. They go round and fit that speed exactly. Use them for Walk, Run and Sprint
  from, to the seconds of it that are used
  repeat   find two equal moments of its steps and go round between them
  mirror   left and right change places
  pace     how fast it is played, from 0.1 to 5
  travels  the body leaves its place inside the animation. Usually left out: the figure itself then goes along, see PLAYING
  then     what comes after it. It goes on from where the one before has got to, and both mix for `blend` seconds
  over     other motions for a part of the body: upper, arms, left_arm, right_arm or head. amount from 0 to 1
  edits    turns single joints further. Keys are [seconds, ahead, left, over to the left] in degrees, smooth in between. Ahead is where the body looks: an arm
           that hangs down is lifted to the front by minus 90. Joints: {}
  arms     how much the arms swing (1). lean: degrees ahead (-45 to 60). low: metres lower, as in sneaking (0.1 to 0.25). wide: metres between the feet (0.1)
  bounce   how much the hips go up and down (1). fists: how far hands are closed (0 to 1)

GIVING  give_motion {{\"model\": \"character/rin\", \"as\": \"Walk\", \"motion\": \"Stroll\"}}. What is called Idle, Walk, Run, Sprint, Jump or Fall plays by itself as the
  figure moves. Stop and Start play by themselves too, as far as the figure really goes. Everything else is played by scripts. model \"*\" means everybody with
  arms and legs. Without `motion` it is taken away again. Characters of the character maker already have Walk, Run, Sprint, Start, Stop, TurnLeft, TurnRight,
  TurnBack and Vault from here.
PLAYING  In scripts o:animate(\"Vault\", {{go = true}}) plays it and takes the object along its way. Without go it stays in place, and the script or the player moves it.
  In cutscenes use the name in an actor's animations.
IMPORTING  import_motion takes BVH, FBX, GLB and glTF recordings of any person's skeleton, and Ajian Motion's JSON. They become motions/NAME.motion and can be used as
  any other. Only import what may be used: check the licence of a recording first.

MAKING A GOOD ONE
  Begin with the closest motion of the library and change little. Cut what is not needed with from and to: games need an answer at once, so begin just before
  something happens. Join where both motions do about the same, such as on the same foot. A speed of its own looks better than a large pace.
  Look at preview_motion from the side and from the front after every change. Check the feet against the lines of the floor: a foot that stands must not slide.",
        library::all().len(),
        EDITS.join(", ")
    )
}

fn hundredths(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

/// What to know about a motion besides its settings.
pub fn facts(name: &str, m: &Made) -> Value {
    let mut v = json!({ "name": name, "seconds": hundredths(m.clip.seconds), "goes_round": m.repeats });
    if m.repeats {
        v["metres_a_second"] = json!(hundredths(m.clip.speed * LARGER));
    }
    if let Some(p) = m.path.last() {
        v["goes"] = json!({ "ahead": hundredths(p.y * LARGER), "to_the_left": hundredths(p.x * LARGER), "turns_degrees": p.z.to_degrees().round() });
    }
    v
}

/// Changes to a motion: what is null goes back to the usual.
fn merge(into: &mut Map<String, Value>, from: &Map<String, Value>) {
    for (k, v) in from {
        if v.is_null() {
            into.remove(k);
        } else {
            into.insert(k.clone(), v.clone());
        }
    }
}

pub fn recipe(v: &Value) -> Result<Recipe, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("this is no motion: {e}. See motion_guide"))
}

/// Write it down, and let everybody who has it learn it anew.
pub fn keep(doc: &mut Doc, name: &str, r: &Recipe) -> Result<Made, String> {
    let name = crate::assets::plain_name(name)?;
    if give::circles(&doc.root, name, r) {
        return Err(format!("{name} would be made of itself"));
    }
    let made = give::make(&doc.root, name, r)?;
    let folder = doc.root.join(give::FOLDER);
    let text = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    let fresh = folder.join(format!("{name}.new"));
    std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&fresh, text)).and_then(|_| std::fs::rename(&fresh, folder.join(format!("{name}.json")))).map_err(|e| format!("the motion could not be saved: {e}"))?;
    learn(doc);
    Ok(made)
}

/// Let every figure that is loaded learn what it has been given.
pub fn learn(doc: &mut Doc) {
    let root = doc.root.clone();
    doc.motions_revision += 1;
    if doc.learn_motions(&root) {
        doc.touch();
    }
}

/// Give a figure a motion under a name, or take it away again.
pub fn hand(doc: &mut Doc, model: &str, call: &str, motion: Option<&str>) -> Result<(), String> {
    let call = call.trim();
    if call.is_empty() || call.chars().count() > 60 {
        return Err("'as' is the name of the animation, such as Walk, with up to 60 letters".into());
    }
    if let Some(m) = motion {
        let r = give::recipe(&doc.root, m)?;
        let made = give::make(&doc.root, m, &r)?;
        if model != give::EVERYBODY {
            let folder = doc.models();
            let fresh = std::rc::Rc::make_mut(&mut doc.library).need(&folder, model)?;
            doc.assets_revision += fresh as u64;
            let at = doc.library.find(model).ok_or("the model is missing")?;
            give::taught(&doc.library.models[at].1, std::iter::once((call, &made)))?;
        }
    }
    let mut all = give::given(&doc.root);
    let own = all.entry(model.to_string()).or_default();
    let old: Vec<String> = own.keys().filter(|k| k.eq_ignore_ascii_case(call)).cloned().collect();
    for k in &old {
        own.remove(k);
    }
    match motion {
        Some(m) => _ = own.insert(call.into(), library::find(m).map_or(m, |e| &e.name).to_string()),
        None if old.is_empty() => return Err(format!("{model} has no motion '{call}' that was given")),
        None => {}
    }
    give::keep(&doc.root, &all)?;
    learn(doc);
    Ok(())
}

/// Bring in a file. Returns the names of its motions in the project.
pub fn import(doc: &mut Doc, file: &Path, call: Option<&str>) -> Result<Vec<(String, f32)>, String> {
    let all = bring::bring(file)?;
    let folder = doc.root.join(give::FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let many = all.len() > 1;
    let mut names = vec![];
    for (i, c) in all.iter().enumerate().take(500) {
        let base = match call {
            Some(n) => crate::assets::plain_name(n)?.to_string(),
            None => crate::surface::tidy_name(&c.name),
        };
        let base = if base.is_empty() { "motion".to_string() } else { base };
        let base = if many && call.is_some() && i > 0 { format!("{base}-{}", i + 1) } else { base };
        // What is there already stays, unless it was asked for by its name.
        let taken = |n: &str| folder.join(format!("{n}.json")).exists() || names.iter().any(|(m, _): &(String, f32)| m == n) || call.is_none() && folder.join(format!("{n}.motion")).exists();
        let name = if taken(&base) { (2..).map(|k| format!("{base}-{k}")).find(|n| !taken(n)).unwrap_or(base) } else { base };
        std::fs::write(folder.join(format!("{name}.motion")), read::pack(c)?).map_err(|e| format!("the motion could not be saved: {e}"))?;
        names.push((name, c.seconds));
    }
    learn(doc);
    Ok(names)
}

/// The motions of the project, and whether each was imported.
pub fn own(root: &Path) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = std::fs::read_dir(root.join(give::FOLDER)).into_iter().flatten().flatten().filter_map(|f| {
        let f = f.path();
        let raw = match f.extension()?.to_str()? { "json" => false, "motion" => true, _ => return None };
        Some((f.file_stem()?.to_str()?.to_string(), raw))
    }).collect();
    all.sort();
    all.dedup_by(|a, b| a.0 == b.0);
    all
}

pub fn delete(doc: &mut Doc, name: &str) -> Result<(), String> {
    let name = crate::assets::plain_name(name)?;
    let users: Vec<String> = give::given(&doc.root).iter().filter(|(_, m)| m.values().any(|v| v == name)).map(|(w, _)| w.clone()).collect();
    if !users.is_empty() && library::find(name).is_none() {
        return Err(format!("{} still has '{name}'. Take it away with give_motion first", users.join(", ")));
    }
    let mut gone = false;
    for ending in ["json", "motion"] {
        gone |= std::fs::remove_file(doc.root.join(give::FOLDER).join(format!("{name}.{ending}"))).is_ok();
    }
    if !gone {
        return Err(format!("the project has no motion '{name}'"));
    }
    learn(doc);
    Ok(())
}

/// Another name for a motion of the project. Whoever has it, and whatever is made of it, goes on having it.
pub fn rename(doc: &mut Doc, old: &str, new: &str) -> Result<(), String> {
    let (old, new) = (crate::assets::plain_name(old)?, crate::assets::plain_name(new)?);
    let folder = doc.root.join(give::FOLDER);
    let file = |n: &str, e: &str| folder.join(format!("{n}.{e}"));
    if library::find(new).is_some() || ["json", "motion"].iter().any(|e| file(new, e).exists()) {
        return Err(format!("there is already a motion called '{new}'"));
    }
    let follow = |n: &mut String| {
        if n == old {
            *n = new.to_string();
        }
    };
    for (n, _) in own(&doc.root) {
        if !file(&n, "json").is_file() {
            continue;
        }
        let was = give::recipe(&doc.root, &n)?;
        let mut r = was.clone();
        // One that goes by the name of a recording is made from it, and the recording gets the new name too.
        follow(&mut r.motion);
        r.then.iter_mut().for_each(|x| follow(&mut x.motion));
        r.over.iter_mut().for_each(|x| follow(&mut x.motion));
        if r != was {
            std::fs::write(file(&n, "json"), serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?).map_err(|e| format!("{n} could not be changed: {e}"))?;
        }
    }
    for e in ["json", "motion"] {
        if file(old, e).is_file() {
            std::fs::rename(file(old, e), file(new, e)).map_err(|e| format!("it could not get another name: {e}"))?;
        }
    }
    let mut all = give::given(&doc.root);
    all.values_mut().flat_map(|m| m.values_mut()).for_each(follow);
    give::keep(&doc.root, &all)?;
    learn(doc);
    Ok(())
}

pub fn answer(doc: &mut Doc, command: &str, args: &Value) -> Result<Value, String> {
    let name = || args["name"].as_str().ok_or("'name' is needed");
    match command {
        "motion_guide" => Ok(json!({ "guide": guide() })),
        "list_motions" => {
            let wanted = args["find"].as_str().unwrap_or("").to_lowercase();
            let group = args["group"].as_str().unwrap_or("").to_lowercase();
            let mut groups: Vec<(String, Vec<String>)> = vec![];
            for e in library::all().iter().filter(|e| e.group.to_lowercase().contains(&group) && (e.name.to_lowercase().contains(&wanted) || e.group.to_lowercase().contains(&wanted))) {
                let text = format!("{} ({:.1} s)", e.name, e.seconds);
                match groups.iter_mut().find(|g| g.0 == e.group) {
                    Some(g) => g.1.push(text),
                    None => groups.push((e.group.clone(), vec![text])),
                }
            }
            let library: Map<String, Value> = groups.into_iter().map(|(g, n)| (g, json!(n))).collect();
            let own: Vec<Value> = own(&doc.root).into_iter().map(|(n, raw)| json!({ "name": n, "imported": raw })).collect();
            Ok(json!({ "own": own, "library": library, "given": give::given(&doc.root) }))
        }
        "read_motion" => {
            let name = name()?;
            let r = give::recipe(&doc.root, name)?;
            let mut v = facts(name, &give::make(&doc.root, name, &r)?);
            v["motion"] = json!(r);
            Ok(v)
        }
        "write_motion" => {
            let r = recipe(&args["motion"])?;
            let made = keep(doc, name()?, &r)?;
            Ok(facts(name()?, &made))
        }
        "change_motion" => {
            let name = name()?;
            let mut all = match json!(give::recipe(&doc.root, name)?) { Value::Object(o) => o, _ => Map::new() };
            merge(&mut all, args["changes"].as_object().ok_or("'changes' must be a set of fields")?);
            let r = recipe(&Value::Object(all))?;
            let to = match args["save_as"].as_str() {
                Some(n) => n.to_string(),
                None if crate::assets::plain_name(name).is_ok() => name.into(),
                None => crate::surface::tidy_name(name),
            };
            let made = keep(doc, &to, &r)?;
            let mut v = facts(&to, &made);
            v["motion"] = json!(r);
            Ok(v)
        }
        "delete_motion" => delete(doc, name()?).map(|()| json!({ "deleted": args["name"] })),
        "give_motion" => {
            let model = args["model"].as_str().ok_or("'model' is needed, such as character/NAME, or * for everybody")?;
            hand(doc, model, args["as"].as_str().ok_or("'as' is needed: the name of the animation, such as Walk")?, args["motion"].as_str())?;
            Ok(json!({ "model": model, "has": give::given(&doc.root).get(model).cloned().unwrap_or_default() }))
        }
        "import_motion" => {
            let all = import(doc, Path::new(args["path"].as_str().ok_or("'path' is needed")?), args["name"].as_str())?;
            Ok(json!({ "imported": all.iter().map(|(n, s)| json!({ "name": n, "seconds": hundredths(*s) })).collect::<Vec<_>>() }))
        }
        _ => Err(format!("unknown command '{command}'")),
    }
}

/// Who shows a motion when nobody is named: somebody of the project, or the heroine that comes along.
pub fn usual_figure(doc: &Doc) -> String {
    doc.model_files().into_iter().find(|m| m.starts_with(crate::character::PREFIX) && doc.character(m).is_ok_and(|c| c.look == crate::character::Kind::Solid)).unwrap_or_else(|| format!("{}anime-heroine", crate::kit::PREFIX))
}

/// A sheet with several moments of a motion on a figure. The caller has to show the scene again afterwards.
pub fn preview(doc: &mut Doc, r: &mut Renderer, args: &Value) -> Result<(Image, Value), String> {
    let (name, recipe) = match &args["motion"] {
        Value::Null => {
            let n = args["name"].as_str().ok_or("'name' is needed")?;
            (n, give::recipe(&doc.root, n)?)
        }
        v => (args["name"].as_str().unwrap_or("trial"), recipe(v)?),
    };
    let made = give::make(&doc.root, name, &recipe)?;
    let model = args["model"].as_str().map_or_else(|| usual_figure(doc), String::from);
    let mut stage = Stage::default();
    stage.show_motion(doc, &model, &made, true)?;
    let seconds = made.clip.seconds;
    let mut times: Vec<f32> = args["times"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|t| (t as f32).clamp(0.0, seconds)).take(12).collect();
    if times.is_empty() {
        let n = if seconds < 1.5 { 6 } else { 10 };
        times = (0..n).map(|i| seconds * if made.repeats { i as f32 / n as f32 } else { i as f32 / (n - 1) as f32 }).collect();
    }
    times.sort_by(f32::total_cmp);
    stage.aim(WHOLE);
    let side = match args["view"].as_str() {
        None | Some("side") => 90f32,
        Some("front") => 0.0,
        Some("three") => 40.0,
        Some("back") => 180.0,
        Some(o) => return Err(format!("there is no view '{o}'. There are side, front, three and back")),
    };
    stage.from_side(side.to_radians());
    stage.jump();
    const TILE: (u32, u32) = (320, 420);
    // New models have to be known to the renderer.
    let models: Vec<_> = doc.library.models.iter().map(|m| &m.1).collect();
    let surfaces: Vec<_> = doc.library.surfaces.iter().map(|m| &m.1).collect();
    r.set_models(&models, &surfaces);
    r.set_pane(Some(TILE));
    r.set_environment(&stage.scene.environment, crate::doc::room(&stage.scene), glam::Vec3::ZERO);
    let across = if times.len() <= 6 { times.len() } else { times.len().div_ceil(2) };
    let (w, h) = (TILE.0 as usize, TILE.1 as usize);
    let down = times.len().div_ceil(across);
    let mut sheet = Image { width: (w * across) as u32, height: (h * down) as u32, rgba: vec![255; w * across * h * down * 4] };
    r.hurry();
    let mut now = 0.0;
    let drawn: Result<(), String> = times.iter().enumerate().try_for_each(|(n, t)| {
        // Hair and clothes swing along, so time has to go by.
        while now + STEP <= *t {
            now += STEP;
            stage.step(STEP * 1.001, doc);
        }
        if let Some(x) = &mut stage.trial {
            x.playing = false;
        }
        stage.seek(*t);
        stage.step(STEP * 1.001, doc);
        if let Some(x) = &mut stage.trial {
            x.playing = true;
        }
        let mut shown = vec![];
        let s = &stage.scene;
        r.set_items(&doc.items(&s.objects, &Default::default(), &stage.figures(doc), &mut shown), &shown, false);
        r.set_lights(&doc.lights(&s.objects, &Default::default()));
        for _ in 0..r.frames_to_settle().max(2) {
            r.render(&stage.view(), *t, s.environment.exposure)?;
        }
        let i = r.screenshot(false)?;
        let (x, y) = (n % across * w, n / across * h);
        for (row, line) in i.rgba.chunks_exact(i.width as usize * 4).take(h).enumerate() {
            let to = ((y + row) * w * across + x) * 4;
            let n = line.len().min(w * 4);
            sheet.rgba[to..to + n].copy_from_slice(&line[..n]);
        }
        Ok(())
    });
    r.set_pane(None);
    drawn?;
    let mut about = facts(name, &made);
    about["figure"] = json!(model);
    about["moments"] = json!(times.iter().map(|t| hundredths(*t)).collect::<Vec<_>>());
    about["order"] = json!("from left to right, then the next row. The lines on the floor are a metre apart, every fifth is orange");
    Ok((sheet, about))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motions_are_written_changed_given_and_taken_away() {
        let d = crate::doc::tests::project("motions");
        let mut doc = d;
        let mut ask = |c: &str, a: Value| answer(&mut doc, c, &a);
        assert!(ask("motion_guide", json!({})).unwrap()["guide"].as_str().unwrap().contains("LeftUpperArm"));
        assert!(ask("list_motions", json!({ "find": "vault" })).unwrap()["library"]["Vaults"].as_array().unwrap().len() > 5);
        let v = ask("write_motion", json!({ "name": "hurry", "motion": { "steps": 3.0, "lean": 10 } })).unwrap();
        assert!((v["metres_a_second"].as_f64().unwrap() - 3.0).abs() < 0.03 && v["goes_round"] == true, "{v}");
        assert!(ask("write_motion", json!({ "name": "bad", "motion": { "motion": "Nothing like it" } })).is_err());
        assert!(ask("write_motion", json!({ "name": "bad", "motion": { "legs": 3 } })).unwrap_err().contains("legs"));
        assert!(ask("write_motion", json!({ "name": "../bad", "motion": { "motion": "Walk" } })).is_err());
        let v = ask("change_motion", json!({ "name": "hurry", "changes": { "lean": null, "fists": 1 } })).unwrap();
        assert!(v["motion"].get("lean").is_none() && v["motion"]["fists"] == 1.0);
        let v = ask("change_motion", json!({ "name": "Quick vault and turn", "changes": { "mirror": true } })).unwrap();
        assert_eq!(v["name"], "quick-vault-and-turn");
        // One that is made of itself says so instead of going round for ever.
        ask("write_motion", json!({ "name": "one", "motion": { "motion": "Walk" } })).unwrap();
        ask("write_motion", json!({ "name": "two", "motion": { "motion": "one" } })).unwrap();
        assert!(ask("write_motion", json!({ "name": "one", "motion": { "motion": "two" } })).is_err());

        ask("give_motion", json!({ "model": "character/blue", "as": "Hurry", "motion": "hurry" })).unwrap_err();
        doc.make_character("blue", &Value::Null, None).unwrap();
        let mut ask = |c: &str, a: Value| answer(&mut doc, c, &a);
        ask("give_motion", json!({ "model": "character/blue", "as": "Hurry", "motion": "hurry" })).unwrap();
        assert!(ask("delete_motion", json!({ "name": "hurry" })).unwrap_err().contains("character/blue"));
        let has = |doc: &Doc| doc.library.models[doc.library.find("character/blue").unwrap()].1.rig.as_ref().unwrap().find("Hurry").is_some();
        assert!(has(&doc));
        let mut ask = |c: &str, a: Value| answer(&mut doc, c, &a);
        ask("give_motion", json!({ "model": "character/blue", "as": "Hurry" })).unwrap();
        ask("delete_motion", json!({ "name": "hurry" })).unwrap();
        assert!(!has(&doc));
        std::fs::remove_dir_all(&doc.root).unwrap();
    }
}

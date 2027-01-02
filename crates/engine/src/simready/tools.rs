//! What AI tools can do with NVIDIA's SimReady assets: find one, look at it, and take it into the project.

use super::{Fits, PREFIX, all, fetch, find, fits, folder, groups, keep, licence, makers, search};
use crate::doc::Doc;
use crate::editor::stage::Stage;
use crate::remote::Request;
use crate::render::{Image, Renderer};
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::Duration;

pub fn knows(command: &str) -> bool {
    matches!(command, "search_assets" | "look_at_asset" | "add_asset")
}

fn asked(args: &Value) -> Result<(usize, bool), String> {
    let id = args["id"].as_str().ok_or("'id' is needed, as search_assets gives it")?;
    let i = find(id).ok_or_else(|| format!("there is no asset '{id}'. Look for it with search_assets"))?;
    match fits(all()[i].licence) {
        Fits::No(why) => Err(why.into()),
        _ => Ok((i, args["every_detail"] == true)),
    }
}

/// What can take long happens on a thread, so that the engine goes on meanwhile. A request comes back here when its asset has arrived.
pub fn first(r: Request, again: impl Fn(Request) + Send + 'static) -> Option<Request> {
    if r.command == "search_assets" {
        std::thread::spawn(move || r.reply.send(look(&r.args)));
        return None;
    }
    let (i, full) = match asked(&r.args) {
        Ok(a) => a,
        Err(e) => {
            let _ = r.reply.send(Err(e));
            return None;
        }
    };
    if super::here(i, full) {
        return Some(r);
    }
    std::thread::spawn(move || {
        let (tell, hear) = mpsc::channel();
        std::thread::spawn(move || tell.send(fetch::only(i, full)));
        // Nobody waits for an answer longer than three minutes.
        match hear.recv_timeout(Duration::from_secs(150)) {
            Ok(Ok(())) => again(r),
            Ok(Err(e)) => drop(r.reply.send(Err(e))),
            Err(mpsc::RecvTimeoutError::Timeout) => drop(r.reply.send(Err("it is large and still on its way. Ask for the same again in a few minutes".into()))),
            Err(_) => drop(r.reply.send(Err("this asset could not be read. Its file is unusual".into()))),
        }
    });
    None
}

fn look(args: &Value) -> Result<Value, String> {
    let one = |key: &str, all: Vec<&'static str>| -> Result<Option<&'static str>, String> {
        let Some(s) = args[key].as_str().filter(|s| !s.is_empty()) else { return Ok(None) };
        all.iter().find(|a| a.eq_ignore_ascii_case(s)).copied().map(Some).ok_or_else(|| format!("there is no {key} '{s}'. There are {}", all.join(", ")))
    };
    let group = one("group", groups().iter().map(|g| g.0).collect())?;
    let maker = one("maker", makers().to_vec())?;
    let found = search(args["words"].as_str().unwrap_or(""), group, maker);
    let from = args["from"].as_u64().unwrap_or(0) as usize;
    let most = args["most"].as_u64().unwrap_or(20).clamp(1, 60) as usize;
    let some: Vec<usize> = found.iter().skip(from).take(most).copied().collect();
    let list: Vec<Value> = some.iter().map(|i| {
        let a = &all()[*i];
        let mut v = json!({ "id": a.id(), "title": a.title, "maker": a.maker, "kind": a.kind, "licence": licence(a.licence).0 });
        if a.megabytes > 0.0 {
            v["download_mb"] = json!(a.megabytes.ceil());
        }
        v
    }).collect();
    let mut out = json!({ "found": found.len(), "from": from, "assets": list });
    if found.is_empty() {
        out["groups"] = json!(groups().iter().map(|g| g.0).collect::<Vec<_>>());
        out["advice"] = json!("Try one simple English word, such as chair");
    }
    if args["pictures"] == true && !some.is_empty() {
        let some: Vec<usize> = some.into_iter().take(24).collect();
        if let Some(s) = sheet(&some)? {
            use base64::Engine;
            out["png"] = json!(base64::prelude::BASE64_STANDARD.encode(s.png()?));
            out["order"] = json!("the first assets of the list, from left to right, six in a row");
        }
    }
    Ok(out)
}

/// Small pictures side by side.
fn sheet(some: &[usize]) -> Result<Option<Image>, String> {
    let file = |i: usize| folder().join("pictures").join(format!("{}.png", all()[i].key()));
    let gone: Vec<usize> = some.iter().copied().filter(|i| !all()[*i].picture.is_empty() && !file(*i).is_file()).collect();
    fetch::pictures(&gone, &mpsc::channel().0);
    const SIDE: u32 = 192;
    let across = some.len().min(6) as u32;
    let mut out = image::RgbaImage::from_pixel(across * SIDE, some.len().div_ceil(6) as u32 * SIDE, image::Rgba([232, 232, 232, 255]));
    let mut any = false;
    for (n, i) in some.iter().enumerate() {
        let Ok(p) = image::open(file(*i)) else { continue };
        let p = p.resize(SIDE - 8, SIDE - 8, image::imageops::FilterType::Triangle).to_rgba8();
        let at = (n as u32 % 6 * SIDE + 4, n as u32 / 6 * SIDE + 4);
        image::imageops::overlay(&mut out, &p, at.0 as i64, at.1 as i64);
        any = true;
    }
    Ok(any.then(|| Image { width: out.width(), height: out.height(), rgba: out.into_raw() }))
}

/// Everything about an asset that is here, from its own file.
fn about(doc: &Doc, model: &str, i: usize, full: bool) -> Value {
    let mut v = doc.model_info(model, false);
    let a = &all()[i];
    if let Some(s) = super::Source::read(&super::models().join(a.model(full).trim_start_matches(PREFIX))) {
        v["licence"] = json!(s.licence);
        v["page"] = json!(s.address);
        if !s.notes.is_empty() {
            v["notes"] = json!(s.notes);
        }
    }
    (v["id"], v["title"], v["maker"]) = (json!(a.id()), json!(a.title), json!(a.maker));
    v
}

/// A picture of an asset on a stage of its own, with its joints where the caller wants them.
pub fn show(doc: &mut Doc, r: &mut Renderer, args: &Value) -> Result<(Image, Value), String> {
    let (i, full) = asked(args)?;
    let model = all()[i].model(full);
    let mut stage = Stage::default();
    stage.even = true;
    if let Err(e) = stage.show(doc, &model, false) {
        // A broken copy would stay broken.
        let _ = std::fs::remove_dir_all(super::models().join(model.trim_start_matches(PREFIX)));
        return Err(e);
    }
    let rig = doc.library.find(&model).and_then(|i| doc.library.models[i].1.rig.clone());
    if let Some(j) = args["joints"].as_object() {
        let rig = rig.ok_or("this asset has no joints")?;
        for (name, v) in j {
            let h = rig.hinge(name).ok_or_else(|| format!("there is no joint '{name}'. There are {}", rig.hinges.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", ")))?;
            stage.joints.insert(rig.hinges[h].name.clone(), v.as_f64().ok_or("a joint needs a number: degrees, or metres for those that slide")? as f32);
        }
        stage.settle(doc);
    }
    stage.fit(1.2, 0.85);
    stage.face_front();
    stage.orbit(-(args["turn"].as_f64().unwrap_or(0.0) as f32).to_radians(), 0.0);
    if let Some(near) = args["closer"].as_f64() {
        stage.closer((near as f32).clamp(0.2, 8.0).ln());
    }
    stage.jump();
    let models: Vec<_> = doc.library.models.iter().map(|m| &m.1).collect();
    let surfaces: Vec<_> = doc.library.surfaces.iter().map(|m| &m.1).collect();
    r.set_models(&models, &surfaces);
    r.set_pane(Some((960, 720)));
    let s = &stage.scene;
    r.set_environment(&s.environment, crate::doc::room(s), glam::Vec3::ZERO);
    let mut shown = vec![];
    r.set_items(&doc.items(&s.objects, &Default::default(), &stage.figures(doc), &mut shown), &shown, false);
    r.set_lights(&doc.lights(&s.objects, &Default::default()));
    r.set_effects(&[]);
    r.hurry();
    for _ in 0..r.frames_to_settle().max(2) {
        r.render(&stage.view(), 0.0, s.environment.exposure)?;
    }
    let image = r.screenshot(false);
    r.set_pane(None);
    Ok((image?, about(doc, &model, i, full)))
}

/// Take it into the project.
pub fn add(doc: &mut Doc, args: &Value) -> Result<Value, String> {
    let (i, full) = asked(args)?;
    let name = keep(&doc.root.join("models"), i, full)?;
    let new = std::rc::Rc::make_mut(&mut doc.library).need(&doc.root.join("models"), &name)?;
    doc.assets_revision += new as u64;
    let mut v = about(doc, &name, i, full);
    v["next"] = json!(format!("Place it with change_scene: {{\"op\": \"add\", \"object\": {{\"model\": \"{name}\", \"stand_on\": 0}}}}. An object's joints are set with \"joints\": {{\"name\": value}}, and scripts move them with o:move_joint. Its maker is named in the CREDITS.txt of an exported game by itself."));
    Ok(v)
}

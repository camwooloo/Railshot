//! The motions of a project, and which figure plays which.
//!
//! `motions/NAME.json` is a motion that somebody has put together (`make::Recipe`), `motions/NAME.motion` an imported one, and
//! `motions.json` says who has been given what, and under which name they play it: {"character/rin": {"Walk": "Stroll", "Vault": "my-vault"}}.

use super::fit::Fit;
use super::make::{Made, Recipe};
use super::{library, read};
use crate::assets::Model;
use crate::rig::{Clip, Rig};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const FOLDER: &str = "motions";
/// Who has been given what. Beside the folders of the project.
pub const FILE: &str = "motions.json";
/// Stands for every figure with arms and legs.
pub const EVERYBODY: &str = "*";
/// Motions may be made of others, but not of themselves.
const DEEPEST: usize = 6;

pub type Given = BTreeMap<String, BTreeMap<String, String>>;

pub fn given(root: &Path) -> Given {
    std::fs::read(root.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn keep(root: &Path, all: &Given) -> Result<(), String> {
    let all: Given = all.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(root.join(FILE), text).map_err(|e| format!("who has which motion could not be saved: {e}"))
}

fn file(root: &Path, name: &str, ending: &str) -> Option<PathBuf> {
    crate::assets::plain_name(name).ok().map(|n| root.join(FOLDER).join(format!("{n}.{ending}")))
}

/// What a name stands for. A motion of the project goes before one of the library.
pub fn recipe(root: &Path, name: &str) -> Result<Recipe, String> {
    if let Some(f) = file(root, name, "json").filter(|f| f.is_file()) {
        let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        return serde_json::from_str(&text).map_err(|e| format!("the motion {name} can't be read: {e}"));
    }
    if file(root, name, "motion").is_some_and(|f| f.is_file()) || library::find(name).is_some() {
        return Ok(Recipe::plain(name));
    }
    Err(format!("there is no motion called '{name}'"))
}

/// A motion as another one uses it, with all of its way.
fn raw(root: &Path, name: &str, deep: usize) -> Result<Clip, String> {
    if deep > DEEPEST {
        return Err(format!("{name} is made of itself"));
    }
    if let Some(f) = file(root, name, "json").filter(|f| f.is_file()) {
        let mut r: Recipe = serde_json::from_slice(&std::fs::read(f).map_err(|e| e.to_string())?).map_err(|e| format!("the motion {name} can't be read: {e}"))?;
        r.travels = true;
        return Ok(r.make(&|n| if n.eq_ignore_ascii_case(name) { own(root, n) } else { raw(root, n, deep + 1) })?.clip);
    }
    own(root, name)
}
/// An imported motion, or one of the library.
fn own(root: &Path, name: &str) -> Result<Clip, String> {
    if let Some(f) = file(root, name, "motion").filter(|f| f.is_file()) {
        return read::packed(name, &std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?);
    }
    library::find(name).map(library::clip).ok_or_else(|| format!("there is no motion called '{name}'"))
}

/// The motions of the project by their names.
pub fn own_names(root: &Path) -> Vec<String> {
    let files = std::fs::read_dir(root.join(FOLDER)).into_iter().flatten().flatten();
    let mut all: Vec<String> = files.filter_map(|f| f.file_name().into_string().ok()).filter_map(|n| n.strip_suffix(".json").or(n.strip_suffix(".motion")).map(String::from)).collect();
    all.sort();
    all.dedup();
    all
}

/// How long a motion is for one that is made of it.
pub fn seconds(root: &Path, name: &str) -> Result<f32, String> {
    raw(root, name, 0).map(|c| c.seconds)
}

/// Whether a motion would be made of itself, over others.
pub fn circles(root: &Path, name: &str, r: &Recipe) -> bool {
    let parts = |r: &Recipe| -> Vec<String> { std::iter::once(&r.motion).chain(r.then.iter().map(|n| &n.motion)).chain(r.over.iter().map(|o| &o.motion)).cloned().collect() };
    let mut all: Vec<String> = parts(r).into_iter().filter(|n| !n.eq_ignore_ascii_case(name)).collect();
    let mut i = 0;
    while i < all.len() {
        if let Some(r) = file(root, &all[i], "json").filter(|f| f.is_file()).and_then(|f| serde_json::from_slice::<Recipe>(&std::fs::read(f).ok()?).ok()) {
            for n in parts(&r).into_iter().filter(|n| !n.eq_ignore_ascii_case(&all[i])).collect::<Vec<_>>() {
                if n.eq_ignore_ascii_case(name) {
                    return true;
                }
                if !all.contains(&n) {
                    all.push(n);
                }
            }
        }
        i += 1;
    }
    false
}

pub fn make(root: &Path, name: &str, r: &Recipe) -> Result<Made, String> {
    // One that goes by the name of what it is made of means the one below it.
    r.make(&|n| if n.eq_ignore_ascii_case(name) { own(root, n) } else { raw(root, n, 0) })
}

/// Give a figure motions under these names. Only figures with two arms and two legs can have them.
pub fn teach_all<'a>(model: &mut Model, all: impl Iterator<Item = (&'a str, &'a Made)>) -> Result<(), String> {
    model.rig = Some(Arc::new(taught(model, all)?));
    Ok(())
}
/// The skeleton of a model as it is with these motions.
pub fn taught<'a>(model: &Model, all: impl Iterator<Item = (&'a str, &'a Made)>) -> Result<Rig, String> {
    let old = model.rig.as_ref().ok_or("it has no skeleton")?;
    let fit = Fit::new(read::body(), old).ok_or("motions need a figure with two arms and two legs, and bones with usual names")?;
    let size = fit.size();
    let corners = crate::import::corners(&model.mesh);
    let mut rig = (**old).clone();
    for (call, made) in all {
        let mut clip = fit.clip(&made.clip, made.manner);
        clip.name = call.trim().into();
        clip.speed = made.clip.speed * size;
        let path = made.path.iter().map(|p| glam::Vec3::new(p.x * size, p.y * size, p.z)).collect();
        rig.teach(clip, path, &corners, model.size);
    }
    Ok(rig)
}

/// Everything that somebody has been given, and nothing of what they had been given before. What can't be made is left out.
pub fn dress(root: &Path, name: &str, model: &mut Model) {
    if let Some(bare) = model.rig.as_ref().and_then(|r| r.bare.clone()) {
        model.rig = Some(bare);
    }
    if !model.rig.as_ref().is_some_and(|r| r.limbs.is_some()) {
        return;
    }
    let all = given(root);
    let mut new: Vec<(&str, Made)> = vec![];
    for (who, motions) in all.iter().filter(|(w, _)| w.as_str() == EVERYBODY || w.as_str() == name) {
        for (call, motion) in motions {
            // What is meant for one goes before what is meant for all.
            if who == EVERYBODY && all.get(name).is_some_and(|own| own.keys().any(|k| k.eq_ignore_ascii_case(call))) {
                continue;
            }
            match recipe(root, motion).and_then(|r| make(root, motion, &r)) {
                Ok(made) => new.push((call, made)),
                Err(e) => eprintln!("{name} can't have '{motion}': {e}"),
            }
        }
    }
    if new.is_empty() {
        return;
    }
    if let Ok(mut rig) = taught(model, new.iter().map(|(n, m)| (*n, m))) {
        rig.bare = model.rig.take();
        model.rig = Some(Arc::new(rig));
    }
}

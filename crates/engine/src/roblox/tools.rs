//! What AI tools and the page Roblox can do with games for Roblox.

use super::publish::{Keys, Target};
use super::write::{self, Report};
use super::{READY, Side, file, guide, own, read, run, save, source};
use crate::doc::Doc;
use crate::play::Play;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn knows(command: &str) -> bool {
    matches!(
        command,
        "roblox_guide"
            | "get_roblox_game"
            | "write_roblox_script"
            | "read_roblox_script"
            | "use_roblox_scripts"
            | "press_roblox"
            | "export_roblox"
            | "import_roblox"
    )
}

const NOT_YET: &str = "the open scene is not a game for Roblox. Begin one with start_roblox_game, or make this scene one with change_scene: {\"op\": \"scene\", \"roblox\": true}";

/// Write the place down as `exports/NAME.rbxl`, or as text with the ending `.rbxlx`.
pub fn export(doc: &mut Doc, text: bool, name: Option<&str>) -> Result<(PathBuf, Report), String> {
    if doc.scene.roblox.is_none() {
        return Err(NOT_YET.into());
    }
    let name = name.map_or(Ok(doc.file.as_str()), crate::assets::plain_name)?;
    let (dom, report) = write::place(&doc.scene, &doc.library, &doc.root)?;
    if !report.mistakes.is_empty() {
        return Err(format!(
            "these scripts have mistakes: {}",
            report.mistakes.join("; ")
        ));
    }
    let bytes = write::bytes(&dom, text)?;
    let folder = doc.root.join(crate::ship::OUT);
    let path = folder.join(format!("{name}.{}", if text { "rbxlx" } else { "rbxl" }));
    // Roblox Studio may be reading the old one, so the new one takes its place in one go.
    let part = path.with_extension("part");
    std::fs::create_dir_all(&folder)
        .and_then(|_| std::fs::write(&part, bytes))
        .and_then(|_| std::fs::rename(&part, &path))
        .map_err(|e| {
            format!(
                "{} could not be written: {e}. Is it open in Roblox Studio?",
                path.display()
            )
        })?;
    Ok((path, report))
}

/// Everything that is needed to send the open game to Roblox, on another thread.
pub fn to_send(doc: &mut Doc) -> Result<(PathBuf, Target, Report), String> {
    let to = Keys::mine().target(&doc.root, &doc.file)?;
    let (path, report) = export(doc, false, None)?;
    Ok((path, to, report))
}

/// A place of Roblox becomes a new scene, and its scripts files. Nothing of the project is replaced.
pub fn import(doc: &mut Doc, path: &Path, name: Option<&str>) -> Result<Value, String> {
    let mut found = read::read(path)?;
    let stem = path
        .file_stem()
        .map(|s| {
            s.to_string_lossy()
                .to_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "-")
        })
        .unwrap_or_default();
    let stem = stem.trim_matches('-');
    let name = crate::assets::plain_name(name.unwrap_or(if stem.is_empty() {
        "roblox-game"
    } else {
        stem
    }))?
    .to_string();
    let (mut used, mut wrong) = (vec![], vec![]);
    for (script, text) in &found.scripts {
        let (base, ending) = script.rsplit_once('.').unwrap_or((script, "server"));
        let mut to = script.clone();
        for n in 2.. {
            // The same script from an earlier try is taken again.
            if source(&doc.root, &to).is_ok_and(|t| t != *text) {
                to = format!("{base}-{n}.{ending}")
            } else {
                break;
            }
        }
        match save(&doc.root, &to, text) {
            Ok(_) => {
                if to != *script {
                    found.notes.push(format!("the script {script} is called {to} here, because there was another one of that name. Change what requires it"));
                }
                used.push(to);
            }
            Err(e) => wrong.push(format!("{script}: {e}")),
        }
    }
    if let Some(p) = &mut found.scene.roblox {
        p.scripts = used.clone();
    }
    found.scene.check()?;
    let (objects, title) = (found.scene.objects.len(), found.scene.name.clone());
    doc.take_scene(found.scene, &name)?;
    Ok(
        json!({ "made": title, "scene": doc.file, "objects": objects, "scripts": used, "scripts_with_mistakes": wrong, "notes": found.notes, "next": "Look with take_screenshot, try it with play and read_log, and keep it with save_scene" }),
    )
}

/// Take scripts into the game or out of it.
pub fn take(doc: &mut Doc, add: &[String], remove: &[String]) -> Result<(), String> {
    for s in add {
        source(&doc.root, s)?;
    }
    doc.edit(|scene, _| {
        let p = scene.roblox.as_mut().ok_or(NOT_YET)?;
        p.scripts.retain(|s| !remove.contains(s));
        for s in add {
            if !p.scripts.contains(s) {
                p.scripts.push(s.clone());
            }
        }
        Ok(())
    })
}

/// Everything about the open game, as the page shows it too.
pub fn state(doc: &Doc) -> Value {
    let keys = Keys::mine();
    let about = |n: &String| json!({ "name": n, "ready_made": !file(&doc.root, n).is_ok_and(|f| f.exists()), "about": source(&doc.root, n).map(|t| t.lines().next().unwrap_or_default().trim_start_matches(['-', ' ']).to_string()).unwrap_or_else(|e| e) });
    let here = doc.scene.roblox.as_deref();
    json!({
        "is_for_roblox": here.is_some(),
        "settings": here,
        "scripts_in_the_game": here.map(|p| p.scripts.iter().map(about).collect::<Vec<_>>()),
        "other_scripts_of_the_project": own(&doc.root).iter().filter(|s| here.is_none_or(|p| !p.scripts.contains(s))).map(about).collect::<Vec<_>>(),
        "ready_scripts": READY.iter().map(|r| json!({ "name": r.name, "about": r.about() })).collect::<Vec<_>>(),
        "starters": crate::starters::roblox::ALL.iter().map(|s| json!({ "game": s.name, "about": s.about })).collect::<Vec<_>>(),
        "can_publish": { "person_has_put_in_a_key": keys.has_key(), "place": keys.place(&doc.root, &doc.file) },
    })
}

pub fn told(path: &Path, r: &Report) -> Value {
    json!({ "file": path, "parts": r.parts, "scripts": r.scripts, "notes": r.notes, "next": "The person opens it in Roblox Studio with a double click, or sends it from the page Roblox" })
}

pub fn answer(
    doc: &mut Doc,
    play: Option<&mut Play>,
    command: &str,
    args: &Value,
) -> Result<Value, String> {
    let text = |k: &str| args[k].as_str().ok_or_else(|| format!("'{k}' is needed"));
    let list = |k: &str| {
        args[k]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect::<Vec<_>>()
    };
    match command {
        "roblox_guide" => Ok(json!({ "guide": guide::guide() })),
        "get_roblox_game" => Ok(state(doc)),
        "read_roblox_script" => Ok(json!({ "source": source(&doc.root, text("name")?)? })),
        "write_roblox_script" => {
            let name = text("name")?;
            let notes = save(&doc.root, name, text("source")?)
                .map_err(|e| format!("{e}. Nothing was saved"))?;
            let mut done = json!({ "saved": file(&doc.root, name)?.strip_prefix(&doc.root).map(|p| p.display().to_string().replace('\\', "/")).unwrap_or_default(), "look_at": notes });
            let used = doc
                .scene
                .roblox
                .as_ref()
                .is_some_and(|p| p.scripts.iter().any(|s| s == name));
            if args["use"] != false && !used {
                match take(doc, &[name.into()], &[]) {
                    Ok(()) => done["now_in_the_game"] = json!(true),
                    Err(e) => done["not_in_the_game"] = json!(e),
                }
            }
            Ok(done)
        }
        "use_roblox_scripts" => {
            take(doc, &list("add"), &list("remove"))?;
            Ok(json!({ "scripts": doc.scene.roblox.as_ref().map(|p| &p.scripts) }))
        }
        "press_roblox" => {
            let p = play.ok_or("nothing is playing. Call play first")?;
            let s = p
                .scripts_mut()
                .ok_or("nothing is playing that has scripts")?;
            s.press_roblox(args["what"].as_str())
        }
        "export_roblox" => {
            let (path, report) = export(doc, args["as_text"] == true, args["name"].as_str())?;
            Ok(told(&path, &report))
        }
        "import_roblox" => {
            if doc.unsaved() && args["discard_changes"] != true {
                return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
            }
            import(doc, Path::new(text("path")?), args["name"].as_str())
        }
        o => Err(format!("unknown command '{o}'")),
    }
}

/// What a new script begins with.
pub fn beginning(side: Side) -> &'static str {
    match side {
        Side::Server => {
            "-- What this script does, in a line.\nlocal Players = game:GetService(\"Players\")\n\nPlayers.PlayerAdded:Connect(function(player)\n\tprint(player.Name, \"has joined\")\nend)\n"
        }
        Side::Client => {
            "-- What this script does, in a line.\nlocal Players = game:GetService(\"Players\")\nlocal player = Players.LocalPlayer\n\nprint(\"Hello,\", player.Name)\n"
        }
        Side::Module => {
            "-- What other scripts get from here, in a line.\nlocal Shared = {}\n\nfunction Shared.twice(number)\n\treturn number * 2\nend\n\nreturn Shared\n"
        }
    }
}

/// Get the library ready that trying the game out needs.
pub fn ready(doc: &mut Doc) {
    if doc.scene.roblox.is_some()
        && let Err(e) = doc.load_for(&[json!({ "op": "add", "object": { "model": run::WEDGE } })])
    {
        eprintln!("{e}");
    }
}

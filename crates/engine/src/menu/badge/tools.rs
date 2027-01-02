//! What AI tools can do with badges. They work on the one that is open in the designer when it is the same, so that a
//! person sees every change and can take it back.

use super::{Badge, READY, bake, change, guide, load, own, play, read, save, shape};
use crate::doc::Doc;
use crate::play::Play;
use base64::Engine as _;
use serde_json::{Value, json};

pub fn knows(command: &str) -> bool {
    matches!(
        command,
        "badge_guide"
            | "list_badges"
            | "read_badge"
            | "write_badge"
            | "change_badge"
            | "preview_badge"
    )
}

pub fn answer(
    doc: &mut Doc,
    running: Option<&mut Play>,
    command: &str,
    args: &Value,
) -> Result<Value, String> {
    let folder = doc.badge_desk.folder.clone();
    match command {
        "badge_guide" => return Ok(json!({ "guide": guide::guide() })),
        "list_badges" => {
            let about = |n: &str| match load(&folder, n) {
                Ok(b) => {
                    json!({ "name": n, "about": b.about, "layers": b.layers.len(), "seconds": round(b.length()) })
                }
                Err(e) => json!({ "name": n, "problem": e }),
            };
            let mine = own(&folder);
            return Ok(json!({
                "in_this_project": mine.iter().map(|n| about(n)).collect::<Vec<_>>(),
                "ready_to_use": READY.iter().filter(|r| !mine.iter().any(|m| m == r.name)).map(|r| about(r.name)).collect::<Vec<_>>(),
                "shapes": shape::NAMES.map(|n| n.0),
                "materials": bake::MATERIALS.map(|m| m.0),
            }));
        }
        _ => {}
    }
    let name =
        crate::assets::plain_name(args["name"].as_str().ok_or("'name' is needed")?)?.to_string();
    let here = doc.badge_desk.is_open() && doc.badge_desk.name == name;
    let now = |doc: &Doc| {
        if here {
            Ok((*doc.badge_desk.sheet).clone())
        } else {
            load(&folder, &name)
        }
    };
    match command {
        "read_badge" => Ok(crate::menu::tidy(json!(now(doc)?))),
        "preview_badge" => Ok(json!({ "name": name, "png": picture(&now(doc)?, args)? })),
        _ => {
            let saved = if args["undo"] == true {
                if !(here && doc.badge_desk.undo()) {
                    return Err(format!("there is no change of '{name}' to take back"));
                }
                doc.badge_desk.save()?
            } else {
                let new = if command == "write_badge" {
                    read(&args["badge"]).map_err(|e| format!("{e}. Nothing was saved"))?
                } else {
                    // A copy under a new name starts from another one.
                    let old = match args["from"].as_str() {
                        Some(f) => load(&folder, f)?,
                        None => now(doc)?,
                    };
                    let none = json!([]);
                    change(
                        &old,
                        if args["changes"].is_null() {
                            &none
                        } else {
                            &args["changes"]
                        },
                    )
                    .map_err(|e| format!("{e}. Nothing was changed"))?
                };
                if here || !doc.badge_desk.unsaved() {
                    if !here && doc.badge_desk.open(&name).is_err() {
                        doc.badge_desk.begin(&name, new.clone());
                    }
                    doc.badge_desk.replace(new);
                    doc.badge_desk.save()?
                } else {
                    save(&folder, &name, &new)?;
                    format!("badges/{name}.json")
                }
            };
            let b = load(&folder, &name)?;
            if let Some(p) = running {
                p.game_mut().world.menus.read_again();
            }
            let mut v = json!({ "saved": saved, "layers": b.layers.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), "moves": b.moves.len(), "seconds": round(b.length()) });
            let notes = worries(&b, &doc.sounds());
            if !notes.is_empty() {
                v["check"] = json!(notes);
            }
            if args["picture"] != false {
                v["png"] = json!(picture(&b, args)?);
            }
            Ok(v)
        }
    }
}

fn round(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

/// Seven moments and how it rests, or the moments that were asked for. With `at` "rest" only that, and larger.
fn picture(b: &Badge, args: &Value) -> Result<String, String> {
    let (times, side): (Vec<Option<f32>>, u32) = match &args["at"] {
        Value::String(s) if s == "rest" => (vec![None], 640),
        Value::Number(n) => (vec![n.as_f64().map(|t| t as f32)], 640),
        Value::Array(a) if !a.is_empty() => (
            a.iter()
                .take(16)
                .map(|t| t.as_f64().map(|t| t as f32))
                .collect(),
            320,
        ),
        Value::Null if b.moves.is_empty() => (vec![None], 640),
        Value::Null => (
            (0..7)
                .map(|i| Some(b.length() * (i as f32 + 0.4) / 7.0))
                .chain([None])
                .collect(),
            320,
        ),
        _ => return Err("'at' must be a time in seconds, a list of times, or \"rest\"".into()),
    };
    let image = play::film(b, &times, side, 4);
    let mut png = std::io::Cursor::new(vec![]);
    image::DynamicImage::from(image)
        .to_rgb8()
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(base64::prelude::BASE64_STANDARD.encode(png.into_inner()))
}

/// What is allowed, but probably not meant.
fn worries(b: &Badge, sounds: &std::path::Path) -> Vec<String> {
    let mut all = vec![];
    for l in &b.layers {
        let r =
            egui::Rect::from_points(&shape::outlines(l).concat()).translate(egui::vec2(l.x, l.y));
        if r.left().min(r.top()) < -112.0 || r.right().max(r.bottom()) > 112.0 {
            all.push(format!(
                "'{}' goes far over the edge of the badge, which is at -100 and 100",
                l.id
            ));
        }
    }
    for m in b.moves.iter().filter(|m| m.what == super::What::Sound) {
        if crate::sound::info(&m.sound).is_none()
            && !crate::studio::names(sounds).contains(&m.sound)
            && !crate::audio::files(sounds).iter().any(|f| f.0 == m.sound)
        {
            all.push(format!(
                "there is no sound '{}'. list_sounds tells which there are",
                m.sound
            ));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ai_tool_makes_a_badge_and_takes_it_back() {
        let root =
            std::env::temp_dir().join(format!("railshot-badge-tools-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        let mut doc = Doc::open(&root, None).unwrap();
        let mut go = |command: &str, args: Value| answer(&mut doc, None, command, &args);
        assert!(
            go("list_badges", json!({})).unwrap()["ready_to_use"]
                .as_array()
                .unwrap()
                .len()
                > 10
        );
        let small = json!({ "about": "A test", "layers": [{ "id": "a", "shape": "star", "material": "ruby", "w": 90, "h": 90 }], "moves": [{ "do": "join", "layer": "a" }, { "do": "sound", "sound": "nothing-like-it" }] });
        let v = go(
            "write_badge",
            json!({ "name": "mine", "badge": small, "at": [0.1] }),
        )
        .unwrap();
        assert!(
            v["png"].as_str().unwrap().len() > 1000
                && v["check"][0].as_str().unwrap().contains("nothing-like-it"),
            "{v}"
        );
        go("change_badge", json!({ "name": "mine", "changes": [{ "op": "update", "id": "a", "set": { "material": "gold" } }], "picture": false })).unwrap();
        assert_eq!(
            go("read_badge", json!({ "name": "mine" })).unwrap()["layers"][0]["material"],
            "gold"
        );
        go(
            "change_badge",
            json!({ "name": "mine", "undo": true, "picture": false }),
        )
        .unwrap();
        assert_eq!(
            go("read_badge", json!({ "name": "mine" })).unwrap()["layers"][0]["material"],
            "ruby"
        );
        go(
            "change_badge",
            json!({ "name": "other", "from": "mine", "picture": false }),
        )
        .unwrap();
        assert!(root.join("badges/other.json").is_file());
        assert!(
            go(
                "write_badge",
                json!({ "name": "x", "badge": { "layers": [{ "id": "a", "shape": "cat" }] } })
            )
            .unwrap_err()
            .contains("Nothing was saved")
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

//! What AI tools can do with menus and displays.
//!
//! They work on the screen that is open in the designer when it is the same one, so that a person sees every change and
//! can take it back.

use super::{READY, Screen, guide, load, own, photo, read, run, save, theme, tidy};
use crate::doc::Doc;
use crate::play::Play;
use base64::Engine as _;
use serde_json::{Value, json};

pub fn knows(command: &str) -> bool {
    matches!(
        command,
        "menu_guide"
            | "list_menus"
            | "read_menu"
            | "write_menu"
            | "change_menu"
            | "picture_of_menu"
            | "press_menu"
            | "open_menu_designer"
    )
}

/// The name of a screen that the designer should show next, if that was asked for, comes back with the answer.
pub fn answer(
    doc: &mut Doc,
    play: Option<&mut Play>,
    command: &str,
    args: &Value,
) -> Result<(Value, Option<String>), String> {
    let folder = doc.menus();
    let done = |v: Value| Ok((v, None));
    match command {
        "menu_guide" => return done(json!({ "guide": guide::guide() })),
        "list_menus" => {
            let about = |n: &str| match load(&folder, n) {
                Ok(s) => {
                    json!({ "name": n, "about": s.about, "kind": if s.menu { "menu" } else { "display" } })
                }
                Err(e) => json!({ "name": n, "problem": e }),
            };
            let mine = own(&folder);
            return done(json!({
                "in_this_project": mine.iter().map(|n| about(n)).collect::<Vec<_>>(),
                "ready_to_use": READY.iter().filter(|r| !mine.iter().any(|m| m == r.name)).map(|r| about(r.name)).collect::<Vec<_>>(),
                "themes": theme::ALL.iter().map(|t| json!({ "name": t.name, "about": t.about, "for_graphics_styles": t.fits })).collect::<Vec<_>>(),
                "pictures": doc.names("pictures", super::paint::PICTURE_FILES),
                "fonts": doc.names("fonts", &["ttf", "otf"]),
                "the_open_scene": doc.scene.menus,
            }));
        }
        "press_menu" => {
            let Some(p) = play else {
                return Err("nothing is playing. Call play first".into());
            };
            let m = || p.game_mut();
            if let Some(key) = args["key"].as_str() {
                use super::Nav::*;
                let all = [
                    ("up", Up),
                    ("down", Down),
                    ("left", Left),
                    ("right", Right),
                    ("accept", Accept),
                    ("back", Back),
                    ("next", Next),
                    ("previous", Previous),
                    ("pause", Pause),
                ];
                let nav = all
                    .iter()
                    .find(|a| a.0 == key)
                    .ok_or_else(|| {
                        format!("'{key}' is not one of {}", all.map(|a| a.0).join(", "))
                    })?
                    .1;
                if !m().world.menus.navigate(nav) {
                    return Err("no menu is open. The key pause opens the pause menu".into());
                }
            }
            if let Some(id) = args["id"].as_str() {
                m().world.menus.press(
                    id,
                    (!args["value"].is_null()).then(|| args["value"].clone()),
                )?;
            }
            let v = m().world.menus.about();
            return done(v);
        }
        _ => {}
    }
    let name = match args["name"].as_str() {
        Some(n) => crate::assets::plain_name(n)?.to_string(),
        None if command == "open_menu_designer" => {
            return Ok((json!({ "designer": "open" }), Some(String::new())));
        }
        None => return Err("'name' is needed".into()),
    };
    // A person may be in the middle of changing it.
    let here = doc.menu_desk.is_open() && doc.menu_desk.name == name;
    let now = |doc: &Doc| {
        if here {
            Ok((*doc.menu_desk.sheet).clone())
        } else {
            load(&folder, &name)
        }
    };
    match command {
        "read_menu" => done(tidy(json!(now(doc)?))),
        "write_menu" | "change_menu" => {
            let saved = if args["undo"] == true {
                if !(here && doc.menu_desk.undo()) {
                    return Err(format!("there is no change of '{name}' to take back"));
                }
                doc.menu_desk.save()?
            } else {
                let new = if command == "write_menu" {
                    read(&args["screen"]).map_err(|e| format!("{e}. Nothing was saved"))?
                } else {
                    super::change(&now(doc)?, &args["changes"])
                        .map_err(|e| format!("{e}. Nothing was changed"))?
                };
                if here || !doc.menu_desk.unsaved() {
                    if !here && doc.menu_desk.open(&name).is_err() {
                        doc.menu_desk.begin(&name, new.clone());
                    }
                    doc.menu_desk.replace(new);
                    doc.menu_desk.save()?
                } else {
                    // Something else is open and not saved. Leave that alone.
                    save(&folder, &name, &new)?;
                    format!("menus/{name}.json")
                }
            };
            let s = load(&folder, &name)?;
            let mut v = json!({ "saved": saved, "elements": s.elements.iter().map(|e| e.id.as_str()).collect::<Vec<_>>() });
            let used = doc.scene.menus.show.contains(&name)
                || doc.scene.menus.pause == name
                || READY.iter().any(|r| r.name == name);
            if !used {
                v["to_see_it"] = json!(
                    "Nothing in the open scene shows it yet. Add it to the scene's menus, or open it from a script with menu.show or from another menu"
                );
            }
            if let Some(w) = worries(doc, &s) {
                v["check"] = w;
            }
            if let Some(p) = play {
                p.game_mut().world.menus.read_again();
            }
            if args["picture"] != false {
                v["png"] = json!(picture(doc, &s, args)?);
            }
            done(v)
        }
        "picture_of_menu" => {
            let s = now(doc)?;
            done(json!({ "name": name, "png": picture(doc, &s, args)? }))
        }
        _ => {
            if doc.menu_desk.unsaved() && !here {
                return Err(format!(
                    "'{}' is open there with changes that are not saved",
                    doc.menu_desk.name
                ));
            }
            load(&folder, &name)?;
            Ok((json!({ "designer": "open", "menu": name }), Some(name)))
        }
    }
}

fn picture(doc: &Doc, s: &Screen, args: &Value) -> Result<String, String> {
    let mut s = s.clone();
    if let Some(t) = args["theme"].as_str() {
        s.theme = theme::find(t)
            .ok_or_else(|| format!("there is no theme '{t}'. There are: {}", theme::names()))?
            .name
            .into();
    }
    if let Some(v) = args["values"].as_object() {
        s.examples.extend(v.clone());
    }
    let side = |k: &str, or: u64| args[k].as_u64().unwrap_or(or).clamp(200, 2560) as u32;
    let size = (side("width", 1280), side("height", 720));
    let image = photo::of(
        &s,
        &doc.scene.menus.theme,
        &doc.root,
        size,
        None,
        &run::examples(),
    );
    let mut png = std::io::Cursor::new(vec![]);
    image::DynamicImage::from(image)
        .to_rgb8()
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(base64::prelude::BASE64_STANDARD.encode(png.into_inner()))
}

/// What is allowed, but probably not meant.
fn worries(doc: &Doc, s: &Screen) -> Option<Value> {
    let mut all = vec![];
    let folder = doc.menus();
    let has = |f: &str, kinds: &[&str], n: &str| {
        kinds
            .iter()
            .any(|k| doc.root.join(f).join(format!("{n}.{k}")).is_file())
    };
    for e in &s.elements {
        for d in &e.does {
            if let super::Do::Open(n) | super::Do::Show(n) = d
                && !n.contains('{')
                && load(&folder, n).is_err()
            {
                all.push(format!("'{}' opens '{n}', which isn't there yet", e.id));
            }
        }
        if !e.picture.is_empty()
            && !e.picture.contains([':', '{'])
            && !has("pictures", super::paint::PICTURE_FILES, &e.picture)
        {
            all.push(format!(
                "'{}' shows the picture '{}', which isn't in the pictures folder",
                e.id, e.picture
            ));
        }
        if let Some(f) = e.font.as_deref().filter(|f| {
            *f != "title"
                && !super::paint::FONTS.iter().any(|x| x.0 == *f)
                && !has("fonts", &["ttf", "otf"], f)
        }) {
            all.push(format!("'{}' has the font '{f}', which isn't there", e.id));
        }
    }
    if s.menu && !s.elements.iter().any(super::Element::pressable) {
        all.push("it is a menu without anything to press".into());
    }
    let size = egui::vec2(super::WIDE, super::HIGH);
    let (keys, settings) = run::examples();
    let values = s.example_values();
    let guess = |e: &super::Element, t: &str, _: f32| {
        egui::vec2(t.chars().count() as f32 * 0.5, 1.28) * super::paint::usual_size(e)
    };
    let known = super::values::Known {
        values: &values,
        settings: &settings,
        keys: &keys,
        item: None,
    };
    let ask = super::layout::Ask {
        known,
        scroll: &Default::default(),
        force: &[],
        measure: &guess,
    };
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    for p in super::layout::place(s, size, &ask) {
        if p.scrolls.is_none()
            && p.rect.area() > 0.0
            && !area.expand(4.0).contains_rect(p.rect)
            && s.elements[p.e].pressable()
        {
            all.push(format!("'{}' goes over the edge of the screen", p.key));
        }
    }
    (!all.is_empty()).then(|| json!(all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ai_tool_makes_changes_and_sees_a_menu() {
        let root = std::env::temp_dir().join(format!("railshot-menu-tools-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        let mut doc = Doc::open(&root, None).unwrap();
        let mut go =
            |command: &str, args: Value| answer(&mut doc, None, command, &args).map(|v| v.0);
        assert!(
            go("list_menus", json!({})).unwrap()["ready_to_use"]
                .as_array()
                .unwrap()
                .len()
                > 10
        );
        let v = go("change_menu", json!({ "name": "title", "changes": [{ "op": "update", "id": "play", "set": { "text": "Begin", "do": ["open nowhere"] } }], "width": 320, "height": 200 })).unwrap();
        assert!(
            v["png"].as_str().unwrap().len() > 1000
                && v["check"][0].as_str().unwrap().contains("nowhere")
        );
        assert_eq!(
            go("read_menu", json!({ "name": "title" })).unwrap()["elements"][5]["text"],
            "Begin"
        );
        go(
            "change_menu",
            json!({ "name": "title", "undo": true, "picture": false }),
        )
        .unwrap();
        assert_eq!(
            go("read_menu", json!({ "name": "title" })).unwrap()["elements"][5]["text"],
            "Play"
        );
        assert!(
            go(
                "write_menu",
                json!({ "name": "x", "screen": { "elements": [{ "kind": "buton" }] } })
            )
            .unwrap_err()
            .contains("Nothing was saved")
        );
        assert!(go("press_menu", json!({ "key": "down" })).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

//! What AI tools can do with games from Unreal Engine. The work itself goes on in the background, and is the same as on the page.

use super::{Order, code, inside, version};
use crate::doc::Doc;
use crate::editor::unreal::Page;
use base64::Engine;
use serde_json::{Value, json};
use std::path::PathBuf;

const GUIDE: &str = "\
Bringing a game over from Unreal Engine
Only for games and projects that the person made or has the rights to. If it isn't clear that it is theirs, ask. Never look for keys or help around protection: if a game is encrypted, the person opens it on the page Unreal and types its key there. Don't ask for the key, and don't take one.

For single things out of a packaged game, which is what people want most:
   list_unreal_assets with the path of its .exe opens the game. Ask again until it is open, then look for things with `words` and `kind`: model, character, animation, material, picture, sound. look_at_unreal_assets shows up to 24 of them in one picture. import_unreal with `assets`, a list of ids, brings in only those, in seconds. Then get_unreal_import names the models that were made, and change_scene places them.
   Characters bring their most useful animations along, unless you name others with the same skeleton. Animations alone bring the first character that they fit. Sounds play by their names in scripts, and pictures are for menus and effects.

For a whole game:
1. import_unreal with the path of the project (.uproject) or of the packaged game's .exe. The project is better: the person's own Unreal Editor writes everything out at full quality, with Blueprints as text. It has to be installed, and starting it can take minutes. A packaged game needs no Unreal. It works in the background: ask get_unreal_import until it is done. Large games take minutes. `levels` brings only some.
2. The usmap, the list of the game's types that tools for Unreal ask for, is made from the .exe by itself. make_usmap writes it to a file when the person wants one.
3. Each level becomes a scene of its own, named GAME-LEVEL. Open one with open_scene and look at it with take_screenshot. Models are GAME-NAME in models, and materials in materials, shared by all models.
4. Read the notes: they say what of a level couldn't come across. Build it again with what Railshot has:
   Landscape: the change `land`. Particles: write_effect. Widgets: write_menu. Doors, pickups and enemies: ready-made scripts or your own.
5. Blueprints and C++ don't run here, so write the rules again as Luau. import_unreal writes out what the game does, and export_unreal_code does only that, in seconds. Read it with read_unreal_code: first README.md, which says how to read and convert it, then the files. `find` looks for words in all of them.
   From a packaged game you get each Blueprint's variables and what its functions do, the game's tables, and the outline of its C++: types, variables and functions, but not what the functions do. From a project you get the original C++ as source/. If a packaged game has much C++, ask the person for the .uproject.
   Tell the person what the game does and what you plan before you write it. Don't translate line by line: Railshot has walking, jumping, enemies, menus and saved games ready.
6. The light is only close to Unreal's. Compare with a picture of the original, if there is one, and change the scene's look.
Bringing the same game in again replaces its models and materials, and makes new scenes beside those that are there.";

/// Pictures of things in an open game take a moment, so they are made on another thread.
pub fn look(page: &Page, args: &Value) -> Result<impl FnOnce() -> Result<Value, String> + Send + 'static, String> {
    if page.busy().is_some() {
        return Err("something is being brought in right now. Ask get_unreal_import, and look when it is done".into());
    }
    let game = page.open_game().ok_or("no game is open. Open one with list_unreal_assets and its path")?;
    let ids: Vec<String> = match (&args["ids"], args["id"].as_str()) {
        (Value::Array(all), _) => all.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        (_, Some(id)) => vec![id.into()],
        _ => vec![],
    };
    if ids.is_empty() || ids.len() > 24 {
        return Err("'ids' has to name 1 to 24 things, as list_unreal_assets gives them".into());
    }
    let which = inside::numbers(&game.items, &ids)?;
    let order: Vec<String> = which.iter().map(|i| game.items[*i].id.clone()).collect();
    let paint = game.pictures(which)?;
    Ok(move || {
        let (p, without) = paint();
        let mut png = std::io::Cursor::new(vec![]);
        p.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(json!({ "from_left_to_right": order, "without_a_picture": without, "width": p.width(), "height": p.height(), "png": base64::prelude::BASE64_STANDARD.encode(png.into_inner()) }))
    })
}

/// A key is only ever typed by the person.
fn for_ai(e: String) -> String {
    if super::packed::locked(&e) { format!("{e}. If it is the person's own game, they can open it on the page Unreal and type its key there. Don't ask for the key yourself") } else { e }
}

fn list(page: &mut Page, doc: &mut Doc, args: &Value) -> Result<Value, String> {
    page.look(doc);
    if let Some(now) = page.busy() {
        return Ok(json!({ "working": true, "now": now.words, "percent": (now.part * 100.0).round(), "next": "Ask again in a moment" }));
    }
    let wanted = args["path"].as_str().map(PathBuf::from);
    if let Some(path) = wanted.filter(|p| page.open_game().is_none_or(|g| g.order.source != *p)) {
        // The second time, its own words say why it didn't open.
        if let Some(Err(e)) = page.said.take().filter(|_| page.source.as_ref() == Some(&path)) {
            // The person still has to see where the key goes.
            if super::packed::locked(&e) {
                page.said = Some(Err(e.clone()));
            }
            return Err(for_ai(e));
        }
        if !path.exists() {
            return Err(format!("there is nothing at {}", path.display()));
        }
        let mut order = Order::new(path, doc.root.clone());
        order.look = true;
        order.usmap = args["usmap"].as_str().map(PathBuf::from);
        order.version = args["version"].as_str().map(version).transpose()?;
        page.begin(order)?;
        return Ok(json!({ "working": true, "now": "Opening the game", "next": "Ask again in a moment. Reading a large game for the first time takes a minute or two" }));
    }
    let game = page.open_game().ok_or("no game is open yet. Give the 'path' of its .exe")?;
    let kind = match args["kind"].as_str() {
        None => None,
        Some(k) => Some(serde_json::from_value::<inside::Sort>(json!(k.to_lowercase())).map_err(|_| format!("'{k}' is not model, character, animation, material, picture or sound"))?),
    };
    let found = inside::search(&game.items, args["words"].as_str().unwrap_or(""), kind);
    let (from, most) = (args["from"].as_u64().unwrap_or(0) as usize, args["most"].as_u64().unwrap_or(60).clamp(1, 300) as usize);
    let counts: serde_json::Map<String, Value> = inside::counts(&game.items).into_iter().map(|(k, n)| (k.many().to_lowercase(), json!(n))).collect();
    let some: Vec<&inside::Item> = found.iter().skip(from).take(most).map(|i| &game.items[*i]).collect();
    Ok(json!({ "game": game.game, "in_the_game": counts, "found": found.len(), "from": from, "assets": some, "notes": game.notes }))
}

pub fn knows(command: &str) -> bool {
    matches!(command, "list_unreal_assets" | "unreal_guide" | "import_unreal" | "make_usmap" | "export_unreal_code" | "read_unreal_code" | "get_unreal_import" | "stop_unreal_import")
}

pub fn answer(page: &mut Page, doc: &mut Doc, command: &str, args: &Value) -> Result<Value, String> {
    match command {
        "unreal_guide" => Ok(json!({ "guide": GUIDE })),
        "list_unreal_assets" => list(page, doc, args),
        "read_unreal_code" => code::read(&doc.root, args["game"].as_str(), args["file"].as_str(), args["find"].as_str(), args["from"].as_u64().unwrap_or(1) as usize),
        "import_unreal" if args["assets"].is_array() && page.open_game().is_some_and(|g| args["path"].as_str().is_none_or(|p| g.order.source == PathBuf::from(p))) => {
            let ids: Vec<String> = args["assets"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
            let Some(l) = page.inside.take() else { return Err("no game is open".into()) };
            let done = inside::numbers(&l.game.items, &ids).and_then(|which| page.take(&l.game, which, doc.root.clone()));
            page.inside = Some(l);
            done?;
            Ok(json!({ "started": true, "next": "Ask get_unreal_import how far it is" }))
        }
        "import_unreal" | "make_usmap" | "export_unreal_code" => {
            let path = PathBuf::from(args["path"].as_str().ok_or("'path' is needed: the .uproject, the game's .exe, or its folder")?);
            if !path.exists() {
                return Err(format!("there is nothing at {}", path.display()));
            }
            let mut order = Order::new(path, doc.root.clone());
            order.only_usmap = command == "make_usmap";
            order.only_code = command == "export_unreal_code";
            order.usmap = args["usmap"].as_str().map(PathBuf::from);
            order.to = args["to"].as_str().map(PathBuf::from);
            order.version = args["version"].as_str().map(version).transpose()?;
            order.editor = args["editor"].as_str().map(PathBuf::from);
            order.levels = args["levels"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
            order.assets = args["assets"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
            page.begin(order)?;
            Ok(json!({ "started": true, "next": "Ask get_unreal_import how far it is" }))
        }
        "stop_unreal_import" => {
            page.stop();
            Ok(json!({ "stopping": page.busy().is_some() }))
        }
        _ => {
            page.look(doc);
            if let Some(now) = page.busy() {
                return Ok(json!({ "working": true, "step": now.steps.last().map(|s| s.0), "now": now.words, "percent": (now.part * 100.0).round() }));
            }
            match &page.said {
                None => Err("nothing has been brought in from Unreal yet. Use import_unreal".into()),
                Some(Err(e)) => Err(for_ai(e.clone())),
                Some(Ok(s)) => Ok(json!({ "working": false, "done": s, "usmap": page.usmap(), "code": page.code, "made": page.made })),
            }
        }
    }
}

//! What AI tools can do with games from Unreal Engine. The work itself goes on in the background, and is the same as on the page.

use super::{Order, code, version};
use crate::doc::Doc;
use crate::editor::unreal::Page;
use serde_json::{Value, json};
use std::path::PathBuf;

const GUIDE: &str = "\
Bringing a game over from Unreal Engine
Only for games and projects that the person made or has the rights to. If it isn't clear that it is theirs, ask. Never look for keys or help around protection: a key comes from the person, who has set it in their own project.

1. import_unreal with the path of the project (.uproject) or of the packaged game's .exe. The project is better: the person's own Unreal Editor writes everything out, with animations, sounds and Blueprints as text. It has to be installed, and starting it can take minutes. A packaged game needs no Unreal. It works in the background: ask get_unreal_import until it is done. Large games take minutes. `levels` brings only some.
2. The usmap, the list of the game's types that tools for Unreal ask for, is made from the .exe by itself. make_usmap writes it to a file when the person wants one.
3. Each level becomes a scene of its own, named GAME-LEVEL. Open one with open_scene and look at it with take_screenshot. Models are GAME-NAME in models, and materials in materials, shared by all models.
4. Read the notes: they say what of a level couldn't come across. Build it again with what Railshot has:
   Landscape: the change `land`. Particles: write_effect. Widgets: write_menu. Sounds: write_sound. Doors, pickups and enemies: ready-made scripts or your own.
5. Blueprints and C++ don't run here, so write the rules again as Luau. import_unreal writes out what the game does, and export_unreal_code does only that, in seconds. Read it with read_unreal_code: first README.md, which says how to read and convert it, then the files. `find` looks for words in all of them.
   From a packaged game you get each Blueprint's variables and what its functions do, the game's tables, and the outline of its C++: types, variables and functions, but not what the functions do. From a project you get the original C++ as source/. If a packaged game has much C++, ask the person for the .uproject.
   Tell the person what the game does and what you plan before you write it. Don't translate line by line: Railshot has walking, jumping, enemies, menus and saved games ready.
6. The light is only close to Unreal's. Compare with a picture of the original, if there is one, and change the scene's look.
Bringing the same game in again replaces its models and materials, and makes new scenes beside those that are there.";

pub fn knows(command: &str) -> bool {
    matches!(command, "unreal_guide" | "import_unreal" | "make_usmap" | "export_unreal_code" | "read_unreal_code" | "get_unreal_import" | "stop_unreal_import")
}

pub fn answer(page: &mut Page, doc: &mut Doc, command: &str, args: &Value) -> Result<Value, String> {
    match command {
        "unreal_guide" => Ok(json!({ "guide": GUIDE })),
        "read_unreal_code" => code::read(&doc.root, args["game"].as_str(), args["file"].as_str(), args["find"].as_str(), args["from"].as_u64().unwrap_or(1) as usize),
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
            order.key = args["key"].as_str().map(String::from);
            order.editor = args["editor"].as_str().map(PathBuf::from);
            order.levels = args["levels"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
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
                Some(Err(e)) => Err(e.clone()),
                Some(Ok(s)) => Ok(json!({ "working": false, "done": s, "usmap": page.usmap(), "code": page.code, "made": page.made })),
            }
        }
    }
}

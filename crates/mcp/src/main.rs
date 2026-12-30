//! Lets AI tools such as Claude use the engine over MCP.
//!
//! It is a small program that the AI tool starts itself. It speaks MCP on standard input and
//! output, and passes everything on to a running engine through the engine's control link.

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GUIDE: &str = "\
Controls Railshot, a game engine that runs on this computer: inspect and change scenes, play, and measure speed.
Call start_engine first, unless get_status already answers.
The quickest way to a good game: start_game with the starter that is closest to the person's idea and a graphics style, then change it.
Build places from list_building_blocks with the ops place, row and scatter, not from plain boxes: they are detailed and stand on the ground by themselves.
Sound, movement and an animated player work without doing anything. Ready-made scripts (coins, keys, doors, springs, creatures, goals) are in script_guide.
Units are metres and degrees. Y is up. A yaw of 0 looks towards -Z, and 90 looks towards -X.
A position is the centre of an object. Use stand_on to put its underside at a height instead.
Make related changes in one change_scene call: it is one undo step, and nothing changes if any part fails.
What a game does is written in scripts: read script_guide before writing one, then play, walk and read_log to test it.
Music and sound effects are made with the engine's own studio: read sound_guide, then write_sound. Every game needs them, and list_sounds has some that are ready.
How a scene looks is a graphics style: turn the person's words into one with list_graphics_styles.
Look at the result with take_screenshot. Changes stay in memory until save_scene.
The engine runs without a window. To look for themselves, the person clicks its icon in the system tray.
Call close_engine when the work is done, unless the person has the window open.
A person may be using the engine at the same time, so keep to what was asked, and undo rather than clear.";

const OBJECT: &str = "\
Fields of an object, all optional: name; shape: none, box, sphere, cylinder, crystal, rock or model; \
model: the name of an imported model (sets the shape, and the model's real size unless size is given); \
animation: for a model with animations, the one to play; leave it out, and characters stand, walk, run and jump by themselves; none keeps it still; \
material: stone, flagstone, ember_basalt, steel, iron, gold, ceramic, walnut, polymer, plaster, cobblestone, bricks, roof_tiles, grass, plain (only a colour) or glowing (shines in its tint, for lamps and screens); \
surface: the name of a material made from pictures, from list_materials, which replaces material on basic shapes, or null; \
tint: '#rrggbb' to recolour it, or null; position: [x,y,z]; rotation: [x,y,z] in degrees; size: [x,y,z]; \
stand_on: a height, in place of position y; glow: strength of glowing and of the cracks in ember_basalt; \
element: which style guide element glows, such as fire, lightning, void or ice; \
solid: blocks the player; dynamic: loose, can be pushed and falls; locked: can't be picked by clicking (for walls); \
visible: false hides it, for invisible walls and zones; script: name of a script that runs for this object, or null, own or ready-made; data: settings for the script, such as {\"key\": \"gate\"}; \
light: null or {kind: point or spot (shines along the object's own -Y), color, element (replaces color), \
intensity (10 is a small lamp, 100 a strong spot), range, angle, shadows (one spot per scene)}.";

fn tools() -> Vec<Tool> {
    let tool = |name: &'static str, about: String, fields: Value, needed: &[&str], reads: bool| {
        let schema = json!({ "type": "object", "properties": fields, "required": needed, "additionalProperties": false });
        let Value::Object(schema) = schema else { unreachable!() };
        Tool::new(name, about, Arc::new(schema)).with_annotations(ToolAnnotations::new().read_only(reads).open_world(false))
    };
    let point = |about: &str| json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": about });
    let text = |about: &str| json!({ "type": "string", "description": about });
    let number = |about: &str| json!({ "type": "number", "description": about });
    let flag = |about: &str| json!({ "type": "boolean", "description": about });
    let id = || json!({ "type": "integer", "description": "The object's id" });
    vec![
        tool(
            "start_engine",
            "Start the engine in the background: no window and no sound, so it never interrupts the person. Every tool works without a window. A person who wants to look clicks the Railshot icon in the system tray; you can't open the window for them. Does nothing if the engine is already running.".into(),
            json!({
                "mode": { "type": "string", "enum": ["edit", "play"], "description": "edit (default) or play" },
                "scene": text("A scene to open, by name. The first room if left out"),
                "width": { "type": "integer", "description": "Of the picture, 1600 if left out" }, "height": { "type": "integer", "description": "900 if left out" },
            }),
            &[],
            false,
        ),
        tool("close_engine", "Close the engine. Refused while there are unsaved changes.".into(),
            json!({ "discard_changes": flag("Close even so. Only when the person agrees") }), &[], false),
        tool("get_status", "What the engine is doing: mode, open scene, unsaved changes, player, camera, models and elements.".into(), json!({}), &[], true),
        tool("get_scene", "List the objects in the open scene with its settings.".into(),
            json!({ "find": text("Only objects with this in their name"), "details": flag("All fields of every object") }), &[], true),
        tool("get_object", "All fields of one object.".into(), json!({ "id": id() }), &["id"], true),
        tool(
            "change_scene",
            format!("Make one or many changes as a single undo step. If one fails, none are made. {OBJECT}"),
            json!({ "ops": {
                "type": "array", "minItems": 1,
                "description": "Done in order",
                "items": {
                    "type": "object",
                    "properties": {
                        "op": { "type": "string", "enum": ["add", "place", "row", "scatter", "update", "delete", "environment", "scene"], "description": "place puts one building block or model on a spot, row makes a line of them such as a fence, scatter spreads many over an area such as a forest" },
                        "block": { "type": "string", "description": "For place, row and scatter: a name from list_building_blocks, or an imported model" },
                        "blocks": { "type": "array", "items": { "type": "string" }, "description": "For scatter: several to choose from. Name one twice to get more of it" },
                        "variant": { "type": "integer", "minimum": 1, "maximum": 999, "description": "Every number gives a different build or colour of the block. Row and scatter mix them if left out" },
                        "variants": { "type": "integer", "description": "For row and scatter: how many different ones to mix, 1 to 12" },
                        "at": { "type": "array", "items": { "type": "number" }, "description": "For place: [x, y, z] of its foot, y is the ground" },
                        "yaw": { "type": "number", "description": "For place and row: turned by this. At 0 the front looks towards +Z" },
                        "scale": { "description": "For place and row a number, for scatter also [smallest, largest]" },
                        "from": { "type": "array", "items": { "type": "number" }, "description": "For row and scatter: one end or corner, [x, y, z]" },
                        "to": { "type": "array", "items": { "type": "number" }, "description": "For row and scatter: the other end or corner" },
                        "gap": { "type": "number", "description": "For row: metres between the pieces, as for lamps along a street. Without it they touch" },
                        "count": { "type": "integer", "description": "For scatter: how many" },
                        "apart": { "type": "number", "description": "For scatter: least metres between them" },
                        "clear": { "type": "array", "items": { "type": "object" }, "description": "For scatter: areas to keep free, each {from: [x, z], to: [x, z]}, for paths and houses" },
                        "seed": { "type": "integer", "description": "For scatter: another number gives another arrangement" },
                        "id": { "type": "integer", "description": "For update and delete" },
                        "object": { "type": "object", "description": "For add and update: the fields to set. For place, row and scatter: fields on top, such as script, data or solid" },
                        "environment": { "type": "object", "description": "For environment: settings of the look to change, by the names that list_graphics_styles explains" },
                        "style": { "type": "string", "description": "For environment: start from this graphics style, which replaces all settings of the look. Settings in environment then go on top" },
                        "name": { "type": "string", "description": "For scene: its title" },
                        "spawn": point("For scene: where the player starts, at the feet"),
                        "spawn_yaw": { "type": "number", "description": "For scene" },
                        "player": { "type": "object", "description": "For scene: kind first_person, third_person, top_down, side_view (moves along X only) or none (a still camera at the start point, for games made with scripts), walk_speed, run_speed, jump_height, gravity, height, camera_distance, camera_tilt (top_down, 90 is straight down), fov, jumps (2 allows one more in the air), air_control (0 to 1), camera_motion (0 to 2, how much the view moves with steps and landings), outfit (1 to 8, clothes of the walking figure), body (id of an object that shows the player instead of the walking figure)" },
                        "sound": { "type": "object", "description": "For scene: volume (0 to 2), movement (steps and jumps, true or false), impacts (true or false), music (the name of a piece, or none), music_volume, ambience (auto, none, or an endless sound such as rain, birds, city, cave)" },
                        "scripts": { "type": "array", "items": { "type": "string" }, "description": "For scene: names of the scripts that run for the whole scene. rules is ready-made: it counts finds, keeps hearts and checkpoints, and ends the game at a goal" },
                        "clear": { "type": "boolean", "description": "For scene: remove all objects. To start a new level, save the old one first, then clear, build and save under a new name" },
                    },
                    "required": ["op"],
                }
            } }),
            &["ops"],
            false,
        ),
        tool("list_starter_games", "Small complete games to start from, each with a detailed place, a player, sounds, rules and a goal.".into(), json!({}), &[], true),
        tool("start_game", "Make a new scene from a starter game in one step, in any graphics style. It is not saved until save_scene, and the scene that was open stays as it was saved. Refused while there are unsaved changes.".into(),
            json!({
                "game": { "type": "string", "enum": ["village-quest", "neon-city", "side-platformer", "sky-islands", "dungeon-escape", "top-down-forest", "moon-base", "blank"] },
                "style": text("A name from list_graphics_styles. The starter's own if left out"),
                "name": text("Name of the scene file: letters, digits, _ and -"), "title": text("Title of the game"),
                "discard_changes": flag("Go on even so. Only when the person agrees"),
            }), &["game"], false),
        tool("list_building_blocks", "About 90 detailed ready-made things in real size, by theme: houses, trees, streets, dungeons, space stations, people, pickups, platforms. Each has many variants. Use them with the ops place, row and scatter of change_scene.".into(),
            json!({ "theme": text("Only this theme: village, nature, city, people, dungeon, indoors, space, pickups or platforms") }), &[], true),
        tool("select_object", "Select an object in the editor, so the person sees which one is meant. No id clears the selection.".into(), json!({ "id": id() }), &[], false),
        tool("undo", "Take back the last change, or bring it back with redo.".into(), json!({ "redo": flag("Redo instead") }), &[], false),
        tool("save_scene", "Save the open scene.".into(), json!({ "name": text("Save under this name: letters, digits, _ and -. The open file if left out") }), &[], false),
        tool("open_scene", "Open a saved scene. Refused while there are unsaved changes.".into(),
            json!({ "name": text("The name of the scene"), "discard_changes": flag("Open even so. Only when the person agrees") }), &["name"], false),
        tool("play", "Start playing from the scene's start point.".into(), json!({}), &[], false),
        tool("stop", "Stop playing and go back to the editor. Loose objects return to their places.".into(), json!({}), &[], false),
        tool("walk", "Walk the player for some seconds, then report where they are. Starts playing if needed. Good for testing whether a level can be walked through.".into(),
            json!({
                "forward": number("-1 to 1"), "right": number("-1 to 1"),
                "seconds": number("0 to 30, 1 if left out. 0 only turns the player"),
                "yaw": number("Turn to this direction first"), "pitch": number("Look up or down, -89 to 89"),
                "run": flag("Run"), "jump": flag("Jump at the start"),
                "keys": { "type": "array", "items": { "type": "string" }, "description": "Hold these keys meanwhile, for scripts that read them, such as e or mouse1" },
            }), &[], false),
        tool("script_guide", "How to write scripts for this engine: everything they can do, with an example. Read it before the first script.".into(), json!({}), &[], true),
        tool("write_script", "Save a script as scripts/NAME.luau. It is checked first, and nothing is saved if it has a mistake in its grammar. If the game is playing, all scripts start again with it. An older script with the same name is replaced.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "source": text("The whole script") }), &["name", "source"], false),
        tool("read_script", "Read a script.".into(), json!({ "name": text("Its name") }), &["name"], true),
        tool("list_scripts", "The project's scripts, and what they run for in the open scene.".into(), json!({}), &[], true),
        tool("read_log", "What scripts have printed since playing started, their errors with file and line, and the texts on the screen.".into(),
            json!({ "lines": { "type": "integer", "description": "50 if left out" } }), &[], true),
        tool("run_code", "Run a line or more of script code in the game that is playing, and get back what it returns. For testing: return player.position, or find('Door').data.open. Only changes the running game, never the scene.".into(),
            json!({ "code": text("Luau code. Use return for the answer") }), &["code"], false),
        tool("sound_guide", "How to make music and sound effects with the engine's own studio: how to write a piece, all instruments and effects, and what makes music and effects good. Read it before the first piece.".into(), json!({}), &[], true),
        tool("list_sounds", "All music and sounds that a game can play: the project's own pieces and files, pieces that are ready to use, and simple built-in sounds.".into(), json!({}), &[], true),
        tool("read_sound", "A piece of music or a sound effect as it is written: tempo, tracks, instruments, notes and effects. Good examples are ember-ruins and magic-blast.".into(),
            json!({ "name": text("Its name"), "track": text("Only this track, with all its notes. Large pieces show their notes only this way") }), &["name"], true),
        tool("write_sound", "Make music or a sound effect and save it as sounds/NAME.json, in place of an older one with that name. Answers with measurements, warnings and a picture of the sound. Games play it by name, with sound() or music() in scripts, or as the scene's music.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "piece": { "type": "object", "description": "As in sound_guide" }, "check": flag("false saves without working out the sound, for a quicker answer") }), &["name", "piece"], false),
        tool("change_sound", "Change parts of a piece, save it, and measure it again. Also makes a changed copy of a ready one in the project, under the same name.".into(),
            json!({ "name": text("Its name"), "changes": { "type": "object", "description": "Only what is different, as in sound_guide. Tracks are found by their names" }, "undo": flag("Take the last change of this piece back instead"), "check": flag("false saves without working out the sound") }), &["name"], false),
        tool("check_sound", "Measure a finished piece and see its picture: loudness, balance from low to high, the loudness of each track, and what sounds wrong.".into(),
            json!({ "name": text("Its name"), "only_tracks": { "type": "array", "items": { "type": "string" }, "description": "Only these tracks together, to find where a problem comes from" } }), &["name"], true),
        tool("export_sound", "Write a piece as a wav file in reports/, for the person to listen to or for other programs. Games don't need it.".into(),
            json!({ "name": text("Its name") }), &["name"], false),
        tool("open_studio", "Open the studio in the editor with a piece, for the person who looks at the window next. They can play and change it there.".into(),
            json!({ "name": text("The piece. The one that is open if left out"), "track": text("Choose this track"),
                "show": { "type": "string", "enum": ["instrument", "effects", "mixer", "piece"] }, "close": flag("Close the studio instead") }), &[], false),
        tool("set_camera", "Place the view. In play mode it places the player.".into(),
            json!({ "eye": point("Where to look from"), "target": point("What to look at"), "object": { "type": "integer", "description": "Or: the id of an object to show" } }), &[], false),
        tool("take_screenshot", "A picture of what the engine shows now.".into(),
            json!({ "with_interface": flag("With the editor's panels or the FPS counter"), "full_size": flag("Not reduced to 1600 pixels wide"),
                "save_as": text("Also save it as reports/NAME.png") }), &[], true),
        tool("get_performance", "Live numbers: FPS, 1% low, frame times, processor and graphics card time, draw calls. Without a window almost nothing is drawn, so use run_benchmark to measure speed.".into(), json!({}), &[], true),
        tool("run_benchmark", "Fly a fixed route at full speed, and save a report in reports/. Works without a window; frames are then drawn but not shown, so compare those reports only with each other. Also compare only the same size, build and settings.".into(),
            json!({ "seconds": number("1 to 60, 8 if left out") }), &[], false),
        tool("list_models", "Imported models with their real size, triangle count and animations.".into(), json!({}), &[], true),
        tool("import_model", "Bring a model from this computer into the project, with its materials and pictures: .glb, .gltf, .fbx or .obj (from Fab, Sketchfab, Poly Haven, Blender and so on; characters keep their skeleton and animations), a 3D Builds export in the 'built 1' JSON format (bodies with the word glow in their name shine), or .stl. Give the file, or the folder of an unpacked download. The answer has its size in metres and notes on what could not be read. An older model with the same name is replaced. Then place it with change_scene. Files from Fab and most sites may be used in a game but not passed on by themselves, so keep them out of public repositories.".into(),
            json!({ "path": text("Full path of the file or folder"), "name": text("A short name: letters, digits, _ and -"),
                "scale": number("Make it larger or smaller, for files with the wrong unit: 0.01 if a chair comes out 90 m high"),
                "directx_normals": flag("Set it for models made for Unreal, if bumps look pushed in") }), &["path", "name"], false),
        tool("import_animations", "Give an imported character more animations from other files (.fbx, .glb, .gltf), such as those from Mixamo. The bones need the same names. Name them so that the engine finds them by itself: idle, walk, run, jump, fall. Anything else is played by scripts, see ANIMATION in script_guide. Characters from GLB and FBX files bring their own animations with import_model already.".into(),
            json!({ "model": text("The imported model"), "path": text("Full path of the file, or of a folder with one file for each animation"),
                "name": text("What to call it, such as walk. The name in the file is used if left out") }), &["model", "path"], false),
        tool("list_materials", "Materials made from pictures, such as scanned rock or bricks, with their settings. Use one on a basic shape with its surface field.".into(), json!({}), &[], true),
        tool("import_material", "Make a material from a folder with pictures of one surface (colour, normal, roughness and so on, as Poly Haven, ambientCG or Fab offer them), found by their usual names. It repeats over basic shapes.".into(),
            json!({ "folder": text("Full path of the folder"), "name": text("A short name: letters, digits, _ and -"),
                "settings": { "type": "object", "description": "Optional: about, source (where it comes from, and its licence), tile (metres that one picture covers, 2 if left out), normal_strength, glow" },
                "directx_normals": flag("If bumps look pushed in") }), &["folder", "name"], false),
        tool("list_graphics_styles", "Graphics styles to start from, such as realistic-day, rainy-neon, cartoon, hand-painted, low-poly or retro-pixel, each with what it looks like. With settings: every setting in plain words, with its range and value now. To give a scene a look: pick the nearest style, apply it with change_scene {\"op\": \"environment\", \"style\": \"name\", \"environment\": {settings to change}}, look with take_screenshot, and adjust.".into(),
            json!({ "settings": flag("Also explain every setting"), "name": text("With settings: those of this style, instead of the open scene") }), &[], true),
        tool("save_graphics_style", "Keep the look of the open scene as a named style in styles/, for other scenes.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "about": text("One sentence on what it looks like and what it is for") }), &["name", "about"], false),
        tool("set_quality", "How much the graphics card does for the picture: low, medium, high (default) or ultra. Lower is faster. Upscaling draws the scene smaller and builds the full picture from several frames: off (default), native (full size, only smoother), quality, balanced or performance (half the width and height). DLSS lets NVIDIA's network do that, in builds and on cards that have it. Ray tracing gives exact shadows and reflections on cards that can do it, at a high cost. It looks best together with upscaling. None of these belong to the scene.".into(),
            json!({ "level": { "type": "string", "enum": ["low", "medium", "high", "ultra"] },
                "upscale": { "type": "string", "enum": ["off", "native", "quality", "balanced", "performance"] },
                "dlss": { "type": "boolean" },
                "ray_tracing": { "type": "boolean" },
                "reflex": { "type": "string", "enum": ["off", "on", "boost"], "description": "Lower input delay on NVIDIA cards. Only matters with an open window" } }), &[], false),
        tool("set_discord", "Connect the game to Discord: what friends see while someone plays, group size, join requests and invites. The person makes an application at discord.com/developers/applications and gives its application id. Scripts decide what is shown, see DISCORD in script_guide. Without arguments it returns the settings, the connection and what would be shown. Settings are kept in discord.json at once.".into(),
            json!({ "application_id": text("The long number of the application. Empty turns Discord off"),
                "image": text("Name of a picture uploaded to the application under Rich Presence, Art Assets"), "image_text": text("Words when pointing at the picture"),
                "start_from_invites": flag("Let Windows start this game when an invite is clicked. Only turn this on when the person asks for it") }), &[], false),
        tool("import_style", "Read element colours from the tokens.json of a Design System artifact. Everything that glows changes at once.".into(),
            json!({ "path": text("Full path of tokens.json") }), &["path"], false),
    ]
}

/// The project folder: the nearest one with a `scenes` folder.
fn find_root() -> Option<PathBuf> {
    let start = [std::env::var_os("RAILSHOT_ROOT").map(PathBuf::from), std::env::current_exe().ok(), std::env::current_dir().ok()];
    start.into_iter().flatten().find_map(|p| p.ancestors().find(|a| a.join("scenes").is_dir()).map(Into::into))
}

/// Send one command to the running engine.
fn send(root: &Path, command: &str, args: &Value) -> Result<Value, String> {
    let closed = "the engine isn't running. Call start_engine first";
    let about = std::fs::read_to_string(root.join(".railshot/control.json")).map_err(|_| closed)?;
    let about: Value = serde_json::from_str(&about).map_err(|_| closed)?;
    let port = about["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or(closed)?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2)).map_err(|_| closed)?;
    let lost = |e: std::io::Error| format!("the connection to the engine was lost: {e}");
    stream.set_read_timeout(Some(Duration::from_secs(190))).map_err(lost)?;
    writeln!(stream, "{}", json!({ "token": about["token"], "command": command, "args": args })).map_err(lost)?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(lost)?;
    let mut answer: Value = serde_json::from_str(&line).map_err(|_| "the engine closed the connection".to_string())?;
    if answer["ok"] == true {
        Ok(answer["result"].take())
    } else {
        Err(answer["error"].as_str().unwrap_or("unknown problem").into())
    }
}

fn start(root: &Path, args: &Value) -> Result<Value, String> {
    if let Ok(status) = send(root, "status", &json!({})) {
        return Ok(json!({ "already_running": true, "status": status }));
    }
    // The engine that was built together with this program comes first.
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()));
    let program = beside
        .into_iter()
        .chain(["release", "fast", "debug"].map(|p| root.join("target").join(p)))
        .map(|p| p.join(format!("railshot{}", std::env::consts::EXE_SUFFIX)))
        .find(|p| p.is_file())
        .ok_or("the engine isn't built yet. Run: cargo build --release")?;
    let mut c = Command::new(&program);
    c.arg("--root").arg(root).current_dir(root);
    if args["mode"] != "play" {
        c.arg("--edit");
    }
    if let Some(s) = args["scene"].as_str() {
        c.args(["--scene", s]);
    }
    if let (Some(w), Some(h)) = (args["width"].as_u64(), args["height"].as_u64()) {
        c.args(["--size", &format!("{w}x{h}")]);
    }
    // Never in the way of the person at the computer. They can open the window from the tray.
    c.arg("--background");
    // Standard output belongs to MCP, so the engine must not write to it.
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // No console window.
    }
    let mut child = c.spawn().map_err(|e| format!("the engine did not start: {e}"))?;
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(30) {
        if let Ok(Some(_)) = child.try_wait() {
            let mut why = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut e, &mut why);
            }
            return Err(format!("the engine closed again: {}", why.trim()));
        }
        if let Ok(status) = send(root, "status", &json!({})) {
            // Keep reading, so that the engine never waits on a full pipe.
            if let Some(e) = child.stderr.take() {
                std::thread::spawn(move || std::io::copy(&mut BufReader::new(e), &mut std::io::sink()));
            }
            return Ok(json!({ "started": true, "status": status }));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("the engine did not answer within 30 seconds".into())
}

fn call(name: &str, args: Value) -> Result<Value, String> {
    let root = find_root().ok_or("the project folder was not found. Set RAILSHOT_ROOT to it")?;
    let command = match name {
        "start_engine" => return start(&root, &args),
        "close_engine" => "close",
        "get_status" => "status",
        "get_scene" => "scene",
        "get_object" => "object",
        "change_scene" => "apply",
        "select_object" => "select",
        "undo" if args["redo"] == true => "redo",
        "undo" => "undo",
        "save_scene" => "save",
        "open_scene" => "open",
        "play" | "stop" | "walk" | "sound_guide" | "list_sounds" | "read_sound" | "write_sound" | "change_sound" | "check_sound" | "export_sound" | "open_studio" | "import_model" | "import_animations" | "import_material" | "import_style" | "script_guide" | "write_script" | "read_script" | "run_code" => name,
        "list_scripts" => "scripts",
        "list_starter_games" => "starters",
        "start_game" => "start_game",
        "list_building_blocks" => "blocks",
        "read_log" => "log",
        "set_camera" => "camera",
        "take_screenshot" => "screenshot",
        "get_performance" => "performance",
        "run_benchmark" => "benchmark",
        "list_models" => "models",
        "list_materials" => "materials",
        "list_graphics_styles" => "styles",
        "save_graphics_style" => "save_style",
        "set_quality" => "quality",
        "set_discord" => "discord",
        other => return Err(format!("unknown tool '{other}'")),
    };
    send(&root, command, &args)
}

struct Server;

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("railshot", env!("CARGO_PKG_VERSION")))
            .with_instructions(GUIDE)
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(&self, r: CallToolRequestParams, _: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let args = Value::Object(r.arguments.unwrap_or_else(JsonObject::new));
        let name = r.name.to_string();
        let result = tokio::task::spawn_blocking(move || call(&name, args)).await;
        let answer = match result.unwrap_or_else(|e| Err(e.to_string())) {
            Ok(mut v) => {
                let image = v.get_mut("png").map(Value::take);
                if let (Some(Value::String(png)), Some(o)) = (image, v.as_object_mut()) {
                    o.remove("png");
                    CallToolResult::success(vec![ContentBlock::image(png, "image/png"), ContentBlock::text(v.to_string())])
                } else {
                    CallToolResult::success(vec![ContentBlock::text(v.to_string())])
                }
            }
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]),
        };
        Ok(answer.into())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    Server.serve(rmcp::transport::stdio()).await?.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn tools_are_well_formed() {
        let tools = super::tools();
        let mut names: Vec<_> = tools.iter().map(|t| t.name.to_string()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), tools.len());
        for t in &tools {
            let known = t.input_schema["properties"].as_object().unwrap();
            for r in t.input_schema["required"].as_array().unwrap() {
                assert!(known.contains_key(r.as_str().unwrap()), "{}", t.name);
            }
        }
    }
}

//! Lets AI tools such as Claude use the engine over MCP.
//!
//! It is a small program that the AI tool starts itself. It speaks MCP on standard input and
//! output, and passes everything on to a running engine through the engine's control link.

// The description of `change_scene` is one large json.
#![recursion_limit = "512"]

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
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GUIDE: &str = "\
Controls Railshot, a game engine that runs on this computer: inspect and change scenes, play, and measure speed.
Call start_engine first, unless get_status already answers.
To try several things, use run_tests: it runs them all at the same time, each in an engine of its own, and brings back every result and picture in one answer.
Or keep several engines open: give each a name with start_engine's test, then say which one you mean with test in every other tool. Agents that work at the same time each need a name of their own.
Tests of one project share its files, so scenes stay apart until save_scene, but scripts and models do not: give a script another name to try another version of it.
The quickest way to a good game: start_game with the starter that is closest to the person's idea and a graphics style, then change it.
Real things such as furniture, machines, robots, tools and vehicles are in search_assets, with doors, drawers and arms that move. Prefer them to building such things from boxes.
Build places from list_building_blocks with the ops place, row and scatter, not from plain boxes: they are detailed and stand on the ground by themselves.
Maps with walls, rooms, streets, stairs and doors, such as dungeons, arenas and levels for shooters, are drawn as a plan: read plan_guide, then use the op plan. People paint the same plan by hand on the page Map.
Hills, mountains, roads and whole open worlds are land: shape it with the op land, then place things on it with [x, z] instead of [x, y, z].
Sound, movement and an animated player work without doing anything. Ready-made scripts (coins, keys, doors, springs, creatures, goals) are in script_guide.
For enemies use the op enemy: they find their way around walls, see, hear, chase, take cover and fight without a script of your own. Check them with list_enemies and find_way.
Units are metres and degrees. Y is up. A yaw of 0 looks towards -Z, and 90 looks towards -X.
A position is the centre of an object. Use stand_on to put its underside at a height instead.
Make related changes in one change_scene call: it is one undo step, and nothing changes if any part fails.
What a game does is written in scripts: read script_guide before writing one, then play, walk and read_log to test it.
Tactical shooters with two sides, rounds, a shop and bots are there ready to play: start from the starter game terracotta, draw another map with the op plan, and read open_shooter.
Characters are made with make_character: start_from street-runner, breach-lead, point-guard, night-owl, storm-courier or ink-witch for somebody in the drawn style, then change anything. For a painted hero, as in brawlers and lane games, start_from lamplighter, beekeeper, bellfounder, ratcatcher, tailor or kite-flyer and mix their parts, build and colours with the setting hero. Only for clothes or gear that it doesn't have: read clothes_guide, then make_clothes makes them with Blender, once the person has allowed it in Railshot's settings.
Cutscenes are made with the op cutscene of change_scene: read cutscene_guide, and look with look_at_cutscene.
Scripts ask for actions such as jump or use, never for keys, so that gamepads and changed keys work: add yours with set_controls, for keys and gamepad both.
save_game and load_game keep a running game and go on with it, which also brings you back to the same moment while testing. Let players save too: see SAVING in script_guide.
Animations of people are made with motions: read motion_guide, then list_motions, write_motion, preview_motion and give_motion. Characters already walk, run, start and stop well.
Music and sound effects are made with the engine's own studio: read sound_guide, then write_sound. Every game needs them, and list_sounds has some that are ready.
Fire, smoke, magic, weather, hits and explosions are visual effects: list_effects has many that are ready, and effect_guide tells how to design your own with write_effect. Look at each with preview_effect. Objects wear them with the field effect, and scripts start them with effect().
Skins of weapons with their own movement and effects, charms and voices are made with write_skin and change_skin: read skin_guide first, start from one in list_skins, and look with preview_skin.
Title screens, pause menus, health bars, inventories and shops are made with write_menu: read menu_guide first. list_menus has ready ones that fit every style.
Animated ranks, medals and badges are made with write_badge and change_badge: read badge_guide first. list_badges has ten ranks and more that are ready.
How a scene looks is a graphics style: turn the person's words into one with list_graphics_styles.
Every graphics option that high-end games have (PBR materials, SSAO, SSGI, motion blur, lens flares, shadow quality and so on) is in list_graphics_options, and set_graphics_options changes them or applies a preset. Each costs nothing while it is off, so only turn on what shows.
It also knows the words artists use: surface imperfections, edge wear, decals, micro-bevels, panel seams, silhouette detail, procedural clutter, subsurface scattering, HDRI lighting (hdri is studio, or the path of an .hdr panorama). These work on everything in the scene at once. Good shapes still come from good models: use detailed building blocks, not options, where the form itself is too plain.
Realistic materials (PBR) are on by default. When the person wants none, pass realistic_materials: false to start_game, or set real_materials to false.
To turn the project into a program of its own, set its name and icon with game_settings, then use export_game. When the person wants to play or see a game themselves, use open_game.
For a game on Roblox, begin with roblox_guide and start_roblox_game: the map is built here like any other, the scripts are Roblox's own, play tries it out, and export_roblox makes the place. If you also have the tools of Roblox Studio, check the place there. publish_roblox only when the person asks for it.
To move the person's own game over from Unreal Engine, read unreal_guide and use import_unreal.
Look at the result with take_screenshot. Changes stay in memory until save_scene. Say in its what_is_new what has changed: the person gets a short clip of it under that title. make_clip films more, such as a few seconds of play.
Engines run without a window and stay out of the person's way. One icon in the system tray shows them what all of them are doing.
While the person needs the PC, tests go slower and fewer start. That is meant to be so.
Call close_engine when the work is done, unless the person has the window open.
A person may be using the engine at the same time, so keep to what was asked, and undo rather than clear.";

const OBJECT: &str = "\
Fields of an object, all optional: name; shape: none, box, sphere, cylinder, crystal, rock or model; \
model: the name of an imported model (sets the shape, and the model's real size unless size is given); \
animation: for a model with animations, the one to play; leave it out, and characters stand, walk, run and jump by themselves; none keeps it still; \
material: stone, flagstone, ember_basalt, steel, iron, gold, ceramic, walnut, polymer, plaster, cobblestone, bricks, roof_tiles, grass, plain (only a colour) or glowing (shines in its tint, for lamps and screens); \
surface: a name from list_materials, which replaces material on basic shapes, or null. Ready ones: concrete, asphalt, oak_planks, old_planks, marble, granite, glazed_tiles, leather, linen, sand, mud, gravel, snow, rusty_metal, copper, brushed_aluminium, diamond_plate, carbon_fibre; \
finish: null or how this one thing differs from its material, each from 0 to 1: {roughness (0 mirror, 1 chalk), metal, clearcoat (lacquer), sheen (velvet), subsurface (wax, jade), iridescence}; \
tint: '#rrggbb' to recolour it, or null; position: [x,y,z]; rotation: [x,y,z] in degrees; size: [x,y,z]; \
stand_on: a height, in place of position y; glow: strength of glowing and of the cracks in ember_basalt; \
element: which style guide element glows, such as fire, lightning, void or ice; \
solid: blocks the player; dynamic: loose, can be pushed and falls; locked: can't be picked by clicking (for walls); shadow: false leaves none; \
visible: false hides it, for invisible walls and zones; script: name of a script that runs for this object, or null, own or ready-made; data: settings for the script, such as {\"key\": \"gate\"}; \
effect: a visual effect that plays at the object, from list_effects, or null; effect_size: 1 is its own size; effect_up: metres above the object's middle; effect_color: '#rrggbb' to recolour it, or null; \
light: null or {kind: point or spot (shines along the object's own -Y), color, element (replaces color), \
intensity (10 is a small lamp, 100 a strong spot), range, angle, shadows (one spot per scene), bounce (false for short flashes and lamps that fly around: cheaper)}.";

fn tools() -> Vec<Tool> {
    let tool = |name: &'static str, about: String, fields: Value, needed: &[&str], reads: bool| {
        let mut fields = fields;
        if name != "run_tests" && name != "list_tests" && fields["test"].is_null() {
            fields["test"] = json!({ "type": "string", "description": "Which engine, by its name. The one you started if left out" });
        }
        let schema = json!({ "type": "object", "properties": fields, "required": needed, "additionalProperties": false });
        let Value::Object(schema) = schema else { unreachable!() };
        Tool::new(name, about, Arc::new(schema)).with_annotations(ToolAnnotations::new().read_only(reads).open_world(false))
    };
    let point = |about: &str| json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": about });
    let text = |about: &str| json!({ "type": "string", "description": about });
    let number = |about: &str| json!({ "type": "number", "description": about });
    let flag = |about: &str| json!({ "type": "boolean", "description": about });
    let kind = || json!({ "type": "string", "enum": ["skin", "charm", "voice"], "description": "skin if left out. A charm hangs on a weapon, and a voice is who speaks" });
    let id = || json!({ "type": "integer", "description": "The object's id" });
    vec![
        tool(
            "start_engine",
            "Start the engine in the background: no window and no sound, so it never interrupts the person. Every tool works without a window. A person who wants to look clicks the Railshot icon in the system tray; you can't open the window for them. Does nothing if that engine is already running. Several can run at once, each with its own scene: give each a name with test. The answer has the name.".into(),
            json!({
                "test": text("A name for this engine: letters, digits, _ and -. Needed for a second one"),
                "about": text("What you want to find out with it, in a few words that the person sees, such as: Can the third island be reached?"),
                "mode": { "type": "string", "enum": ["edit", "play"], "description": "edit (default) or play" },
                "scene": text("A scene to open, by name. The first room if left out"),
                "width": { "type": "integer", "description": "Of the picture, 1600 if left out" }, "height": { "type": "integer", "description": "900 if left out" },
            }),
            &[],
            false,
        ),
        tool("run_tests", "Try several things at the same time, each in a new engine in the background, and get all results in one answer. Each test opens a scene, a starter game or the open scene's file, goes through its steps in order, stops at the first one that fails, and closes. What it changes is thrown away unless a step saves it. Much faster than one after the other. More tests than fit on the PC wait for a place by themselves.".into(),
            json!({ "tests": {
                "type": "array", "minItems": 1, "maxItems": 16,
                "items": {
                    "type": "object",
                    "properties": {
                        "test": text("A short name: letters, digits, _ and -"),
                        "about": text("What it finds out, in a few words that the person sees"),
                        "scene": text("A saved scene to open. The first room if left out"),
                        "game": text("Or a starter game to start from, by name"),
                        "style": text("With game: a graphics style"),
                        "steps": { "type": "array", "minItems": 1, "maxItems": 60, "description": "Calls of the other tools, in order", "items": {
                            "type": "object",
                            "properties": {
                                "tool": text("Its name, such as change_scene, play, walk, run_code, read_log, take_screenshot or run_benchmark"),
                                "arguments": { "type": "object", "description": "What that tool needs" },
                            },
                            "required": ["tool"], "additionalProperties": false,
                        } },
                        "keep_open": flag("Leave this engine running, to go on with it by its name"),
                    },
                    "required": ["test", "steps"], "additionalProperties": false,
                },
            } }), &["tests"], false),
        tool("list_tests", "The engines that run in this project now, with what each is for and doing.".into(), json!({}), &[], true),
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
                        "op": { "type": "string", "enum": ["add", "place", "row", "scatter", "enemy", "weapons", "update", "delete", "environment", "scene", "cutscene", "land", "lanes", "match", "plan", "snap"], "description": "snap puts things against what is near them, side against side and standing on the ground, as people do by hand when they build: give id or ids after adding or moving something roughly to its place; plan draws a map from above as rows of letters, or changes the one that is there with a few strokes, and builds the whole place with walls, stairs, doors, cover, coins, keys and enemies, see plan_guide; match changes a game with lanes: its heroes, abilities, rules, towers, creatures, shops and map, see lanes_guide; lanes makes a whole map for a match between two sides as in a MOBA, with streets, towers, bases, creatures, shops, troops and champions, best in an empty scene with a third_person player who is agile, and the style gaslight. With layout classic it is a traditional MOBA instead, seen from above and played with the mouse, and brings its own player and camera; land makes and sculpts hills, mountains and roads, one thing for each op, chosen with do; cutscene makes, changes or deletes a cutscene, see cutscene_guide; place puts one building block or model on a spot, row makes a line of them such as a fence, scatter spreads many over an area such as a forest, enemy puts somebody who fights on a spot, or makes the character with the id one, weapons lets the player hold and fire weapons in first person, see list_weapons" },
                        "block": { "type": "string", "description": "For place, row, scatter and enemy: a name from list_building_blocks, an imported model, or character/NAME. If left out, an enemy gets the look of its kind" },
                        "list": { "type": "array", "items": {}, "description": "For weapons: what the player carries, up to 9, each a name from list_weapons or {name, finish, damage and other settings of the script gun}. An empty list takes them away" },
                        "finish": { "type": "integer", "minimum": 1, "description": "For weapons: the colours of all that name none themselves" },
                        "skin": { "type": "string", "description": "For weapons: a name from list_skins, for all that name none themselves" },
                        "charm": { "type": "string", "description": "For weapons: a small thing that hangs on them, from list_skins with kind charm" },
                        "banner": { "type": "string", "description": "For weapons: badges that are shown when the player knocks somebody out, NAME-1 to NAME-5, NAME-head and NAME-last, such as tally. none for no banner. A skin brings its own" },
                        "voice": { "type": "string", "description": "For weapons: who speaks for the player, from list_skins with kind voice" },
                        "ids": { "type": "array", "items": { "type": "integer" }, "description": "For snap: several objects, one after the other" },
                        "reach": { "type": "number", "description": "For snap: how near two sides have to be to meet, 0.4 m if left out" },
                        "grid": { "type": "number", "description": "For snap: what places are rounded to where nothing is near, 0.25 m if left out, 0 for not at all" },
                        "snap": { "type": "boolean", "description": "For place: also put it against what is near, like the change snap" },
                        "blocks": { "type": "array", "items": { "type": "string" }, "description": "For scatter: several to choose from. Name one twice to get more of it" },
                        "variant": { "type": "integer", "minimum": 1, "maximum": 999, "description": "Every number gives a different build or colour of the block. Row and scatter mix them if left out" },
                        "variants": { "type": "integer", "description": "For row and scatter: how many different ones to mix, 1 to 12" },
                        "at": { "type": "array", "items": { "type": "number" }, "description": "For place and enemy: [x, y, z] of its foot, y is the ground. On the land, [x, z] stands on it" },
                        "yaw": { "type": "number", "description": "For place, row and enemy: turned by this. At 0 the front looks towards +Z" },
                        "scale": { "description": "For place and row a number, for scatter also [smallest, largest]" },
                        "from": { "type": "array", "items": { "type": "number" }, "description": "For row and scatter: one end or corner, [x, y, z], or [x, z] on the land. For land grid: a corner, [x, z]" },
                        "to": { "type": "array", "items": { "type": "number" }, "description": "For row, scatter and land grid: the other end or corner" },
                        "gap": { "type": "number", "description": "For row: metres between the pieces, as for lamps along a street. Without it they touch" },
                        "count": { "type": "integer", "description": "For scatter: how many. For enemy: several beside each other" },
                        "kind": { "type": "string", "enum": ["fighter", "brute", "scout", "caster"], "description": "For enemy: fighter, brute (slow and strong), scout (quick, dodges), caster (throws light from far away and hides)" },
                        "skill": { "type": "number", "minimum": 0, "maximum": 1, "description": "For enemy, and for the computer's champions in lanes: 0 is easy, 1 hard, 0.5 if left out. Changes how fast it reacts, how well it aims and how many attack at the same time" },
                        "patrol": { "type": "array", "items": { "type": "array", "items": { "type": "number" } }, "description": "For enemy: places [x, y, z], or [x, z] on the land, to walk along until it notices somebody" },
                        "roams": { "type": "number", "description": "For enemy: metres to wander around its place, instead of a patrol" },
                        "sees": { "type": "number", "description": "For enemy: how far, 18 m if left out. Also angle (140 degrees), hears (9 m), health, damage, speed, leash (how far it follows, 45 m), cover (false never hides), color (of its light), waits (seconds at each place of the patrol)" },
                        "team": { "type": "string", "description": "For enemy: enemy, or player for a friend who follows and fights along. Other names fight everybody else" },
                        "hero": { "type": "object", "description": "For match: who (name or id) and what changes. Likewise ability {who, slot, like, ..}, add_hero, remove_hero, play_as, rules, sides, troops, towers, creatures, boons, shops, map, all in lanes_guide" },
                        "layout": { "type": "string", "enum": ["street", "classic", "empty", "rooms", "arena", "teams", "maze"], "description": "For lanes: street is 1 to 4 straight lanes that one walks along behind a champion, classic a square map seen from above: three lanes, woods with creatures, a river, five champions on each side, last hits for gold, and orders with the mouse. For plan: empty, rooms, arena, teams or maze, a whole drawing to start from instead of rows, another one for every seed" },
                        "lanes": { "type": "integer", "minimum": 1, "maximum": 4, "description": "For lanes: how many, 3 if left out" },
                        "length": { "type": "number", "description": "For lanes: metres from base to base, 150 to 360. 200 if left out" },
                        "heroes": { "description": "For lanes: champions on each side, 0 to 6, or a list of your own, each {name, team: player or enemy, model: character/NAME, health, attack, abilities}. The first of team player is the one the player plays. What is left out comes from the ready ones. The abilities are explained at the top of read_script champion" },
                        "scenery": { "type": "string", "enum": ["gaslight", "blossom", "ruins", "neon", "winter", "none", "vale", "frost"], "description": "For lanes: with the layout classic vale (a green valley), frost or blossom. Otherwise the place around the lanes with its light. A brick city, shrines and cherry trees, a fallen castle, a neon city, a winter village, or none for empty ground to build your own place on" },
                        "wave": { "type": "number", "description": "For lanes: seconds between two waves of troops. Also first (seconds until the first one), size (how big waves are, 1 as usual), limit (minutes after which the better side wins), teams {player: {name, color}, enemy: {name, color}}" },
                        "rows": { "type": "array", "items": { "type": "string" }, "description": "For plan: the map from north to south, one letter for each place of 4 x 4 m. plan_guide has the letters" },
                        "paint": { "type": "array", "items": { "type": "object" }, "description": "For plan: strokes on the drawing that is there, each {kind, and at, from with to, along or fill}, and height, wide, frame or mirror. Only what differs is built again" },
                        "place": { "type": "string", "enum": ["harbour", "dungeon", "station", "forest", "plain"], "description": "For plan: what it is built of" },
                        "closed": { "type": "boolean", "description": "For plan: a ceiling over everything" },
                        "mirror": { "type": "string", "enum": ["none", "sides", "ends", "turn"], "description": "For plan: make one half of the map the mirror of the other, for fair maps" },
                        "names": { "type": "array", "items": { "type": "object" }, "description": "For plan: names of places, each {name, at: [row, place]}" },
                        "colours": { "type": "array", "items": { "type": "integer" }, "description": "For plan of harbour: the colours of its houses, see plan_guide" },
                        "remove": { "type": "boolean", "description": "For plan: take the map and all it built away" },
                        "fresh": { "type": "boolean", "description": "For plan: build everything again, also what was changed or deleted by hand" },
                        "apart": { "type": "number", "description": "For scatter: least metres between them" },
                        "seed": { "type": "integer", "description": "For scatter, land and plan: another number gives another arrangement" },
                        "steepest": { "type": "number", "description": "For scatter on land: no ground steeper than this, in degrees. 35 if left out" },
                        "on": { "description": "For scatter on land: only where this layer lies, or one of these, such as grass" },
                        "do": { "type": "string", "enum": ["make", "raise", "lower", "smooth", "flatten", "roughen", "erode", "paint", "road", "grid", "settings", "remove"], "description": "For land. make: new land of a shape, which replaces all there was. raise, lower, smooth, flatten (to height), roughen, erode (rain) and paint (a layer) are brushes: give at or along. road: level and paint a way along points. grid: set heights yourself. settings: layers and steep. remove: no land" },
                        "shape": { "type": "string", "enum": ["flat", "plains", "hills", "mountains", "valley", "canyon", "dunes"], "description": "For land make. hills if left out. The middle stays calm enough to start in" },
                        "size": { "description": "For land make: metres from side to side, 64 to 8192. 1024 is a walk of four minutes. For plan: {places, rows}, how many places of 4 m from west to east and from north to south" },
                        "step": { "type": "number", "description": "For land make: metres between two points of the ground, 0.25 to 8. 1 if left out" },
                        "height": { "type": "number", "description": "For land make: metres from the lowest to the highest place. For flatten: the height to make level, or that of the place where the brush starts" },
                        "width": { "type": "number", "description": "For land make: metres from one hill to the next. For road: how wide it is" },
                        "erosion": { "type": "number", "description": "For land make: how much rain has worn it, 0 to 1" },
                        "along": { "type": "array", "items": { "type": "array", "items": { "type": "number" } }, "description": "For land brushes and road: points [x, z] that it goes through" },
                        "radius": { "type": "number", "description": "For land brushes: metres" },
                        "soft": { "type": "number", "description": "For land brushes: 0 for a hard edge, 1 for a soft one" },
                        "amount": { "type": "number", "description": "For land brushes: metres for raise, lower and roughen, otherwise 0 to 1" },
                        "layer": { "description": "For land paint and road: grass, earth, rock, sand or snow, or its number from 0" },
                        "layers": { "type": "array", "items": { "type": "object" }, "description": "For land settings: up to five, each {name, material, tint}. The third shows by itself on steep ground" },
                        "steep": { "type": "number", "description": "For land settings: from how many degrees bare rock shows. 90 for never" },
                        "heights": { "type": "array", "items": {}, "description": "For land grid: rows of metres, from -Z to +Z, each from -X to +X. Smoothed in between. For plan: as many lines of digits as rows, \"0012\", the height of every place in metres" },
                        "roblox": { "description": "For scene: true makes it a game for Roblox, null ends that, and a set of fields changes its settings: scripts, motions, walk_speed, jump_height, gravity, health, respawn, camera_far, lowest. See roblox_guide" },
                        "shooter": { "description": "For scene: true makes its game a tactical shooter, which Play opens then, null ends that, and a set of fields changes what it begins with: mode (rounds, deathmatch or free), rounds, side, kills, bots, rank and skin. See open_shooter" },
                        "load_distance": { "type": "number", "description": "For scene: things further away than this many metres sleep until the player comes near: not drawn, not solid, no scripts. For open worlds, 200 to 500. 0 keeps everything awake" },
                        "id": { "type": "integer", "description": "For update and delete, and for enemy to make one of somebody who is there" },
                        "object": { "type": "object", "description": "For add and update: the fields to set. For place, row, scatter and enemy: fields on top, such as script, data or solid" },
                        "environment": { "type": "object", "description": "For environment: settings of the look to change, by the names that list_graphics_styles explains" },
                        "style": { "type": "string", "description": "For environment: start from this graphics style, which replaces all settings of the look. Settings in environment then go on top" },
                        "spawn": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 3, "description": "For scene: where the player starts, at the feet: [x, y, z], or [x, z] on the land" },
                        "name": { "type": "string", "description": "For scene: its title. For cutscene: which one" },
                        "rows": { "type": "array", "items": { "type": "string" }, "description": "For plan: the map from north to south, one letter for each 4 x 4 m. Left out, it answers with the plan that is there" },
                        "heights": { "type": "array", "items": { "type": "string" }, "description": "For plan: digits 0 to 3, metres above the ground, in the shape of rows" },
                        "colours": { "type": "array", "items": { "type": "integer" }, "description": "For plan: variants 1 to 4 that the walls may have" },
                        "cutscene": { "type": "object", "description": "For cutscene: what to set, as in cutscene_guide" },
                        "delete": { "type": "boolean", "description": "For cutscene: remove it" },
                        "feet": { "type": "boolean", "description": "For scene: feet of characters fit stairs and slopes" },
                        "spawn_yaw": { "type": "number", "description": "For scene" },
                        "player": { "type": "object", "description": "For scene: kind first_person, third_person, top_down, side_view (moves along X only) or none (a still camera at the start point, for games made with scripts), agile (fast movement like in hero shooters: true for the usual one, false for none, or an object with what differs: stamina 3, stamina_back 4.5, dash 10, dash_seconds 0.68, air_dash 8, air_dash_seconds 0.47, air_dashes 1, dash_jump 2.87, dash_jump_speed 20.6, slide_from 8.9, slide_seconds 0.6, slide_drag 3.2, slide_hill 21.6, crouch_speed 4.75, wall_jump 4.4, wall_push 7.9, wall_slide 15.2, wall_run 0, mantle 3.4, mantle_slide 13.97 (crouch at the top of a ledge), dive 12.7, roll 0, glide 0, grip 4, air_steer 2, top_speed 38. 0 leaves a move out. Switching it on also sets speed, jumps, gravity and the camera to what fits, where they are still the usual ones. script_guide tells more), walk_speed, run_speed, jump_height, gravity, height, camera_distance, camera_tilt (top_down, 90 is straight down), fov, jumps (2 allows one more in the air), air_control (0 to 1), camera_motion (0 to 2, how much the view moves with steps and landings), outfit (1 to 8, clothes of the walking figure), body (id of an object that shows the player instead of the walking figure)" },
                        "sound": { "type": "object", "description": "For scene: volume (0 to 2), movement (steps and jumps, true or false), impacts (true or false), music (the name of a piece, or none), music_volume, ambience (auto, none, or an endless sound such as rain, birds, city, cave)" },
                        "menus": { "type": "object", "description": "For scene: show (a list of menus and displays that are there from the start, such as title and hud-action), pause (what Escape opens, or none) and theme (the look of them all). list_menus has the names" },
                        "scripts": { "type": "array", "items": { "type": "string" }, "description": "For scene: names of the scripts that run for the whole scene. rules is ready-made: it counts finds, keeps hearts and checkpoints, and ends the game at a goal. hero lets the player hit back at enemies with the main action, and dodge with the second one. The op enemy adds both" },
                        "clear": { "type": ["boolean", "array"], "description": "For scatter: a list of areas to keep free, each {from: [x, z], to: [x, z]}, for paths and houses. For scene: true to remove all objects and the land. To start a new level, save the old one first, then clear, build and save under a new name" },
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
                "game": { "type": "string", "enum": ["village-quest", "neon-city", "side-platformer", "sky-islands", "dungeon-escape", "top-down-forest", "moon-base", "shrine-hill", "ember-ruins", "raider-keep", "target-town", "terracotta", "wild-valley", "rooftop-run", "gaslight-lanes", "rune-vale", "blank"] },
                "style": text("A name from list_graphics_styles. The starter's own if left out"),
                "name": text("Name of the scene file: letters, digits, _ and -"), "title": text("Title of the game"),
                "realistic_materials": flag("Physically based materials (PBR). As the person has it for new games if left out, which is on unless they unticked it. False gives plain, matt colours"),
                "discard_changes": flag("Go on even so. Only when the person agrees"),
            }), &["game"], false),
        tool("list_building_blocks", "About 150 detailed ready-made things in real size, by theme: houses, trees, streets, dungeons, space stations, people, anime characters, shrines, painted plants, ruined castles, a brick city by gas light, pieces for shooter maps, pickups, platforms. Each has many variants. Use them with the ops place, row and scatter of change_scene.".into(),
            json!({ "theme": text("Only this theme: village, nature, city, people, dungeon, indoors, space, pickups, platforms, anime, shrine, painted, gaslight, ruins or tactical") }), &[], true),
        tool("list_weapons", "The ready-made weapons and gadgets for shooters, with their points (grip, muzzle, sight, magazine), finishes, and how to place them or let the player hold and fire them with the op weapons of change_scene.".into(), json!({}), &[], true),
        tool("skin_guide", "How to design skins for weapons, with patterns that move and glow, added parts, and their own movement and effects for taking out, looking, loading, firing and knocking somebody out. With kind also charms that hang on a weapon, and voices. Read it before the first one.".into(), json!({ "kind": kind() }), &[], true),
        tool("list_skins", "All skins that weapons can wear, the ready ones and the project's own. With kind the charms or the voices.".into(), json!({ "kind": kind() }), &[], true),
        tool("read_skin", "A skin as it is written. Good examples: night-orrery, storm-coil, paper-crane. Charms: sleepy-cat, tea-robot. Voices: pocket-robot.".into(), json!({ "name": text("Its name"), "kind": kind() }), &["name"], true),
        tool("write_skin", "Design a skin, charm or voice and save it in the project, in place of an older one with that name. Look at it with preview_skin afterwards. Give it to the player with the op weapons of change_scene. A scene that uses it follows at once.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "kind": kind(), "skin": { "type": "object", "description": "As in skin_guide for that kind" } }), &["name", "skin"], false),
        tool("change_skin", "Change parts of a skin, charm or voice and save it. Also makes a changed copy of a ready one in the project, under the same name or with save_as under another.".into(),
            json!({ "name": text("Its name"), "kind": kind(), "changes": { "type": "object", "description": "Only what is different. Things in a list are found by their number: {\"layers\": {\"0\": {\"speed\": 2}}}, \"+\" adds one, and null takes one away. A whole list replaces the old one" }, "save_as": text("Keep the old one and save the result under this name"), "undo": flag("Take the last change of it back instead") }), &["name"], false),
        tool("delete_skin", "Delete one of the project's own skins, charms or voices. A changed copy of a ready one goes back to the original.".into(), json!({ "name": text("Its name"), "kind": kind() }), &["name"], false),
        tool("preview_skin", "See a skin in the player's hands: one picture with several moments of what it does, on a stage without the scene around it. A charm is shown from two sides. Not while the game is playing.".into(),
            json!({ "name": text("Its name"), "kind": { "type": "string", "enum": ["skin", "charm"] },
                "moment": { "type": "string", "enum": ["draw", "look", "look-blade", "look-sidearm", "reload", "fire", "fire-2", "fire-3", "hit", "down", "last"], "description": "look if left out" },
                "times": { "type": "array", "items": { "type": "number" }, "maxItems": 12, "description": "Seconds from its start. Six spread over all of it if left out" },
                "weapon": text("rifle if left out. Skins fit every weapon, so look at a small one and a knife too"), "charm": text("Hang this charm on it"),
                "background": { "type": "string", "enum": ["studio", "night", "day"] }, "closer": number("Above 1 is nearer, such as 2 for details"),
                "from": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Look from the side: degrees to the right of the player's eye, and above it. [-60, 10] shows the palm side of the right hand" },
                "quick": flag("Without bounced light, for computers without a graphics card") }), &["name"], true),
        tool("select_object", "Select an object in the editor, so the person sees which one is meant. No id clears the selection.".into(), json!({ "id": id() }), &[], false),
        tool("undo", "Take back the last change, or bring it back with redo.".into(), json!({ "redo": flag("Redo instead") }), &[], false),
        tool("save_scene", "Save the open scene. Unless the person has switched it off, a short clip that shows what has changed since the last save is then filmed for them in the background.".into(), json!({ "name": text("Save under this name: letters, digits, _ and -. The open file if left out"),
            "what_is_new": text("What has changed, in a few plain words that the person reads as the title of the clip, such as: A watchtower on the hill") }), &[], false),
        tool("open_scene", "Open a saved scene. Refused while there are unsaved changes.".into(),
            json!({ "name": text("The name of the scene"), "discard_changes": flag("Open even so. Only when the person agrees") }), &["name"], false),
        tool("game_settings", "Read or change how this project becomes a game of its own: its name, the name of the program, its icon and how it opens. Without anything to change it only reads. The answer shows the icon, which files go along and what is missing.".into(),
            json!({
                "name": text("The name that players read"), "program": text("The name of the program, without .exe. The name if left out"),
                "maker": text("Who made it"), "version": text("Such as 1.0 or 1.2.3"),
                "start": text("The scene that the game begins with"),
                "icon": text("A picture file, by its whole path or from the project folder; or view: what take_screenshot shows right now, so set_camera on something striking first; or symbol: a simple icon from symbol and color"),
                "symbol": { "type": "string", "enum": ["game", "spark", "star", "gem", "shield", "cube", "moon", "sun", "globe", "rock", "smile", "play"] },
                "color": text("'#rrggbb', behind the symbol and around the icon while the game starts"),
                "opens": { "type": "string", "enum": ["full_screen", "window"] },
                "quality": { "type": "string", "enum": ["low", "medium", "high", "ultra"] },
                "vsync": flag("Follow the screen instead of running free"), "show_fps": flag("The FPS counter in the corner"),
                "form": { "type": "string", "enum": ["one_file", "folder"], "description": "one_file: a single program. folder: a program with its files beside it, best for Steam" },
                "zip": flag("Also make a zip file, for sending it to friends"),
                "everything": flag("Take every scene and file along, not only what the start scene leads to. For scripts that put names together by themselves"),
            }), &[], false),
        tool("export_game", "Make a program of the project that runs without Railshot, in the folder exports, as game_settings says. Save the scene first. Play through the game before with play, walk and read_log. The answer has the path of the program.".into(), json!({}), &[], false),
        tool("open_game", "Put the game on the person's screen, so that they can play or edit it. Only when they ask for it: everything else works without showing anything.".into(),
            json!({
                "as": { "type": "string", "enum": ["game", "editor", "exported"], "description": "game (default): play it as its players will. editor: the scene in Railshot's editor. exported: start the program that export_game has made" },
                "scene": text("Load this scene first, and begin with it. The start of the game if left out"),
            }), &[], false),
        tool("play", "Start playing, from the scene's start point or from any place.".into(),
            json!({
                "at": { "type": "array", "items": { "type": "number" }, "description": "[x, y, z] of the player's feet, to try out one part of a map at once. On the land, [x, z] stands on it" },
                "yaw": number("The direction to look in, in degrees. 0 looks towards -Z"),
            }), &[], false),
        tool("get_controls", "The game's actions with their keys and gamepad buttons, the names of all gamepad buttons, and whether a gamepad is connected.".into(), json!({}), &[], true),
        tool("set_controls", "Add or change actions that the player can do, such as dodge or open_map, with their keys and gamepad buttons. Scripts ask for them by name: input.pressed(\"dodge\"). Players can change the buttons themselves. Kept in controls.json.".into(),
            json!({
                "actions": { "type": "array", "description": "Only the fields that are given change", "items": { "type": "object", "properties": {
                    "name": text("Small letters, digits and _, such as open_map. Not the name of a key"), "label": text("What players read, such as Open map"),
                    "keys": { "type": "array", "items": { "type": "string" }, "description": "Keys and mouse buttons, each does it: m, space, shift, mouse1, f5" },
                    "pad": { "type": "array", "items": { "type": "string" }, "description": "Gamepad: pad_a, pad_b, pad_x, pad_y, pad_lb, pad_rb, pad_lt, pad_rt, pad_up, pad_down, pad_left, pad_right, pad_back, pad_start, pad_ls, pad_rs, or a stick's direction such as pad_rs_up" },
                }, "required": ["name"], "additionalProperties": false } },
                "remove": { "type": "array", "items": { "type": "string" }, "description": "Names of actions to take away" },
                "stick_turn": number("Degrees a second that the right stick turns the view, 190 if never set"), "dead_zone": number("How far a stick moves before it counts, 0 to 0.9"),
            }), &[], false),
        tool("save_game", "Save the game that is playing, as save.write does in a script. To test that a game comes back right: play, walk, save_game, load_game, then look.".into(),
            json!({ "slot": text("Name of the saved game: letters, digits, _ and -"), "label": text("What the player reads in a list") }), &["slot"], false),
        tool("load_game", "Go on playing from a saved game. Starts playing if needed, and opens its scene.".into(), json!({ "slot": text("Name of the saved game") }), &["slot"], false),
        tool("list_saves", "The saved games of this engine, the newest first. Yours are apart from the person's.".into(), json!({}), &[], true),
        tool("delete_save", "Delete a saved game.".into(), json!({ "slot": text("Name of the saved game") }), &["slot"], false),
        tool("stop", "Stop playing and go back to the editor. Loose objects return to their places.".into(), json!({}), &[], false),
        tool("walk", "Walk the player for some seconds, then report where they are. Starts playing if needed. Good for testing whether a level can be walked through.".into(),
            json!({
                "forward": number("-1 to 1"), "right": number("-1 to 1"),
                "seconds": number("0 to 30, 1 if left out. 0 only turns the player"),
                "yaw": number("Turn to this direction first"), "pitch": number("Look up or down, -89 to 89"),
                "run": flag("Run"), "jump": flag("Jump at the start"),
                "keys": { "type": "array", "items": { "type": "string" }, "description": "Hold these actions, keys or gamepad buttons meanwhile, such as use, e or pad_x. Scripts read them, and with fast movement jump, crouch and dash move the player" },
                "mouse": { "type": "array", "items": { "type": "number" }, "description": "Put the mouse there in the window first, [x, y] from 0 to 1, for games with a pointer" },
                "exact": flag("The game moves on by exactly these seconds and then stands still until the next walk, for pictures of one moment after another. Without it, it goes on by itself"),
            }), &[], false),
        tool("plan_guide", "How to draw a map from above as text, for any kind of game: every letter, heights, the places it can be built of, ready layouts, strokes that change it, and how to read the numbers that come back (ways, seconds, views, what can't be reached). Read it before the change plan.".into(), json!({}), &[], true),
        tool("lanes_guide", "How to make a game with lanes, as in a MOBA, and how to change its heroes, abilities, rules, shops, towers and map without writing a script: every setting with its usual value, the ready abilities, and what the match in the open scene is made of now. Read it before the changes lanes and match.".into(), json!({}), &[], true),
        tool("script_guide", "How to write scripts for this engine: everything they can do, with an example. Read it before the first script.".into(), json!({}), &[], true),
        tool("write_script", "Save a script as scripts/NAME.luau. It is checked first, and nothing is saved if it has a mistake in its grammar. If the game is playing, all scripts start again with it. An older script with the same name is replaced.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "source": text("The whole script") }), &["name", "source"], false),
        tool("read_script", "Read a script.".into(), json!({ "name": text("Its name") }), &["name"], true),
        tool("list_scripts", "The project's scripts, and what they run for in the open scene.".into(), json!({}), &[], true),
        tool("read_log", "What scripts have printed since playing started, their errors with file and line, and the texts on the screen.".into(),
            json!({ "lines": { "type": "integer", "description": "50 if left out" } }), &[], true),
        tool("run_code", "Run a line or more of script code in the game that is playing, and get back what it returns. For testing: return player.position, or find('Door').data.open. Only changes the running game, never the scene.".into(),
            json!({ "code": text("Luau code. Use return for the answer") }), &["code"], false),
        tool("effect_guide", "How to design visual effects such as fire, smoke, magic, weather, hits and explosions: what an effect is made of, every setting of its layers, and what makes effects look good. Read it before the first effect of your own.".into(), json!({}), &[], true),
        tool("list_effects", "All visual effects that a game can use: the ready ones and the project's own, with what each looks like and how heavy it is.".into(), json!({}), &[], true),
        tool("read_effect", "An effect as it is written, with all its layers. The ready ones are good examples: campfire, explosion, portal and lightning-strike.".into(),
            json!({ "name": text("Its name") }), &["name"], true),
        tool("write_effect", "Design a visual effect and save it as effects/NAME.json, in place of an older one with that name. Look at it with preview_effect afterwards. Games use it by name: in an object's field effect, or with effect() in scripts.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "effect": { "type": "object", "description": "As in effect_guide" } }), &["name", "effect"], false),
        tool("change_effect", "Change parts of an effect and save it. Also makes a changed copy of a ready one in the project, under the same name or with save_as under another.".into(),
            json!({ "name": text("Its name"), "changes": { "type": "object", "description": "Only what is different, as in effect_guide. Layers are found by their names" }, "save_as": text("Keep the old one and save the result under this name"), "undo": flag("Take the last change of this effect back instead") }), &["name"], false),
        tool("delete_effect", "Delete one of the project's own effects. A changed copy of a ready effect goes back to the original.".into(),
            json!({ "name": text("Its name") }), &["name"], false),
        tool("preview_effect", "See an effect: one picture with several moments of it side by side, on a stage without the scene around it. Give effect instead of name to try a design without saving it. Not while the game is playing.".into(),
            json!({ "name": text("Its name"), "effect": { "type": "object", "description": "Or a whole effect, as in effect_guide" },
                "times": { "type": "array", "items": { "type": "number" }, "maxItems": 12, "description": "The seconds to show. Fitting ones if left out" },
                "background": { "type": "string", "enum": ["studio", "night", "day"], "description": "studio (default) is dark. Check in the light that the game will have" },
                "closer": number("Above 1 is nearer, such as 2 for details") }), &[], true),
        tool("list_enemies", "What everybody with the script enemy is doing in the game that is playing: state, health, place, and whether they see the player. For testing a fight: play, walk towards them, then ask again.".into(), json!({}), &[], true),
        tool("find_way", "Whether somebody can walk from one place to another, how many metres it is, and where the way turns. Starts playing if needed. Good for checking that a level can be walked through and that enemies reach the player.".into(),
            json!({
                "from": { "description": "[x, y, z] on the ground, an object's id, or \"player\", which it is if left out" },
                "to": { "description": "The same" },
                "radius": number("Of whoever walks, 0.3 m if left out"), "height": number("1.8 m if left out"),
            }), &["to"], false),
        tool("cutscene_guide", "How to make a cutscene, a short film inside a scene: camera moves and cuts, characters that walk, act and speak, sounds and messages to scripts, all kept in the scene and made with the op cutscene of change_scene. Read it before the first one.".into(), json!({}), &[], true),
        tool("look_at_cutscene", "Pictures of several moments of a cutscene in one, left to right and then down, with the words that are shown. Look after every change, because a wall may stand before the camera.".into(),
            json!({ "name": text("Its name"), "times": { "type": "array", "items": { "type": "number" }, "maxItems": 12, "description": "Seconds from its start. Six moments spread over all of it if left out" } }), &["name"], true),
        tool("motion_guide", "How to make, change, join and give animations of people: walking, vaulting, waving and 200 more that come along. Read it before the first motion.".into(), json!({}), &[], true),
        tool("list_motions", "All motions: those of the project, over 200 of the library by groups with their seconds, and which figure has been given which.".into(),
            json!({ "find": text("Only names and groups with this word"), "group": text("Only this group, such as Vaults") }), &[], true),
        tool("read_motion", "The settings of a motion, how long it is, how fast its steps are and where it goes.".into(), json!({ "name": text("Its name") }), &["name"], true),
        tool("write_motion", "Make a motion from those of the library and save it as motions/NAME.json. Look at it with preview_motion, then give it to somebody with give_motion.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "motion": { "type": "object", "description": "As in motion_guide" } }), &["name", "motion"], false),
        tool("change_motion", "Change some settings of a motion and save it. One of the library becomes a changed copy in the project.".into(),
            json!({ "name": text("Its name"), "changes": { "type": "object", "description": "Only what is different. null goes back to the usual. Lists take the place of the old ones" }, "save_as": text("Save under another name and leave this one as it is") }), &["name", "changes"], false),
        tool("delete_motion", "Delete a motion of the project.".into(), json!({ "name": text("Its name") }), &["name"], false),
        tool("preview_motion", "Several moments of a motion on a figure in one picture, left to right and then down, over a floor with a line for every metre. Look after every change.".into(),
            json!({ "name": text("Its name"), "motion": { "type": "object", "description": "Look at these settings without saving them" }, "model": text("The figure, such as character/NAME. Somebody of the project if left out"),
                "times": { "type": "array", "items": { "type": "number" }, "maxItems": 12, "description": "Seconds" }, "view": { "type": "string", "enum": ["side", "front", "three", "back"] } }), &[], true),
        tool("give_motion", "Give a figure a motion under a name, or take it away. Idle, Walk, Run, Sprint, Jump, Fall, Start and Stop play by themselves, all others in scripts with o:animate.".into(),
            json!({ "model": text("The figure, such as character/NAME, or * for everybody with arms and legs"), "as": text("The name of the animation, such as Walk or Wave"), "motion": text("A motion of the library or the project. Left out takes it away") }), &["model", "as"], false),
        tool("import_motion", "Bring in recordings from a BVH, FBX, GLB or glTF file with any person's skeleton, so that every figure can have them. Only files whose licence allows it.".into(),
            json!({ "path": text("The full path of the file"), "name": text("What to call it: letters, digits, _ and -") }), &["path"], false),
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
        tool("unreal_guide", "How to bring the person's own game over from Unreal Engine, what comes across, and how to make the rest again. Read it before import_unreal.".into(), json!({}), &[], true),
        tool("import_unreal", "Bring an Unreal Engine project or packaged game into this project: its levels as scenes, with models, materials, lights and the player's start. With 'assets' it brings in only those things out of a packaged game, in seconds, without its levels. A .uproject also gives Blueprints as text, through the person's own Unreal Editor. Only games that the person made or has the rights to. It works in the background, so ask get_unreal_import until it is done.".into(),
            json!({
                "path": text("The .uproject, or a packaged game's .exe or folder. Left out only with 'assets' of the game that list_unreal_assets has opened"),
                "assets": { "type": "array", "items": { "type": "string" }, "description": "Only these things of a packaged game, as list_unreal_assets names them. Characters bring their most useful animations along" },
                "editor": text("UnrealEditor-Cmd.exe for a .uproject, only if the answer says that it can't be found"),
                "levels": { "type": "array", "items": { "type": "string" }, "description": "Names of levels, if not all are wanted" },
                "version": text("Unreal's version, such as 5.4, only if the answer says that it can't be told"),
                "usmap": text("A .usmap file, if the person has one. It is made from the .exe otherwise")
            }), &[], false),
        tool("list_unreal_assets", "Open the person's own packaged Unreal game and find the models, characters, animations, materials, pictures and sounds in it. The first time give 'path' and ask again until it is open. Then look at some with look_at_unreal_assets, and bring them in with import_unreal and 'assets'. Only games that the person made or has the rights to.".into(),
            json!({ "path": text("The game's .exe or folder. Left out, the game that is open"), "words": text("Parts of names or folders, such as 'wall brick'. All have to fit"), "kind": text("Only model, character, animation, material, picture or sound"),
                "from": number("Leave out so many of the first results, for the next page"), "most": number("How many to list, up to 300, 60 if left out"),
                "version": text("Unreal's version, such as 5.4, only if the answer says that it can't be told"),"usmap": text("A .usmap file, only if the .exe can't be read") }), &[], true),
        tool("look_at_unreal_assets", "See things of the open Unreal game in one picture, up to 24 beside each other: models with their materials, characters, a moment of an animation, materials on a ball, pictures, and how loud a sound is over time. One alone is shown large. Needs no graphics card, and nothing in the project changes.".into(),
            json!({ "ids": { "type": "array", "items": { "type": "string" }, "description": "As list_unreal_assets gives them" } }), &["ids"], true),
        tool("make_usmap", "Write the .usmap of the person's own Unreal game, the list of its types that other tools ask for, from its .exe alone. Ask get_unreal_import when it is done.".into(),
            json!({ "path": text("The game's .exe, or the folder it is in"), "to": text("The file to write. Beside the .exe if left out"), "version": text("Unreal's version, if it can't be told") }), &["path"], false),
        tool("export_unreal_code", "Write out what the person's own Unreal game does, so that you can write the same rules for Railshot: its Blueprints as readable code, its tables, and its C++. From a packaged game's .exe the C++ is only an outline, and from a .uproject it is the whole source. Ask get_unreal_import when it is done, then use read_unreal_code.".into(),
            json!({ "path": text("The .uproject, or a packaged game's .exe or folder"), "version": text("Unreal's version, if it can't be told"),"usmap": text("A .usmap file, only if the .exe can't be read") }), &["path"], false),
        tool("read_unreal_code", "Read what export_unreal_code or import_unreal wrote out. Without 'file' it lists all files. Start with README.md, which explains how to read and convert them.".into(),
            json!({ "file": text("A name from the list, such as README.md or blueprints/bp-door.txt. With 'find', the folder or file to look in"), "find": text("Show the lines with these words instead"), "from": { "type": "integer", "description": "The line to begin with, when a file is long" }, "game": text("Which game, if several were written out") }), &[], true),
        tool("get_unreal_import", "How far import_unreal, export_unreal_code or make_usmap is, and at the end what was made: scenes, models, and what couldn't come across.".into(), json!({}), &[], true),
        tool("stop_unreal_import", "Stop bringing in an Unreal game. What was made until then stays.".into(), json!({}), &[], false),
        tool("roblox_guide", "How to make a game for Roblox with this engine: measures in studs, tags and attributes, which script runs where, what the try-out can't do, and all ready-made scripts. Read it before anything else for Roblox.".into(), json!({}), &[], true),
        tool("start_roblox_game", "Make a new scene for Roblox from a starter game that already plays. It is not saved until save_scene. Refused while there are unsaved changes.".into(),
            json!({
                "game": { "type": "string", "enum": ["roblox-obby", "roblox-falling-tiles", "roblox-tycoon", "roblox-coin-park", "roblox-blank"], "description": "An obstacle course, rounds on falling tiles, a tycoon with plots, a park with coins and a key, or only a baseplate" },
                "style": text("A name from list_graphics_styles, which becomes Roblox's light and sky. The starter's own if left out"),
                "name": text("Name of the scene file: letters, digits, _ and -"), "title": text("Title of the game"),
                "discard_changes": flag("Go on even so. Only when the person agrees"),
            }), &["game"], false),
        tool("get_roblox_game", "The open scene as a game for Roblox: its settings, its scripts, those that could be added, and whether the person has put in what publishing needs.".into(), json!({}), &[], true),
        tool("write_roblox_script", "Save a Roblox script in the folder roblox and take it into the open game. It is checked first: nothing is saved if its grammar is wrong, and the answer names classes that Roblox doesn't have and what can't work on that side. A game that is playing starts its scripts again.".into(),
            json!({ "name": text("With its side: NAME.server, NAME.client or NAME.module"), "source": text("The whole script, in Roblox's Luau"), "use": flag("false only saves it") }), &["name", "source"], false),
        tool("read_roblox_script", "Read a Roblox script, one of the project's or a ready-made one.".into(), json!({ "name": text("Such as coins.server") }), &["name"], true),
        tool("use_roblox_scripts", "Take scripts into the open Roblox game, or out of it. Their files stay.".into(),
            json!({ "add": { "type": "array", "items": { "type": "string" }, "description": "Names of ready-made ones or the project's own" }, "remove": { "type": "array", "items": { "type": "string" } } }), &[], false),
        tool("press_roblox", "Press something in the Roblox game that is playing, as the player does: a button on the screen, a ProximityPrompt, a ClickDetector or a tool. Without what it lists everything that can be pressed now.".into(),
            json!({ "what": text("Its words or its name") }), &[], false),
        tool("export_roblox", "Write the open game as a Roblox place, exports/NAME.rbxl, which Roblox Studio opens. The answer tells what could not come along, and has check_in_studio: a piece of Luau for execute_luau of Roblox Studio's own server, if you have that. roblox_guide says how to check a game there.".into(),
            json!({ "name": text("Of the file. The scene's if left out"), "as_text": flag("true makes an .rbxlx that can be read and compared") }), &[], false),
        tool("import_roblox", "Bring a Roblox place or model (.rbxl, .rbxlx, .rbxm, .rbxmx) into a new scene with its parts, tags, settings and scripts.".into(),
            json!({ "path": text("The whole path of the file"), "name": text("Name of the new scene"), "discard_changes": flag("Go on even so. Only when the person agrees") }), &["path"], false),
        tool("publish_roblox", "Send the open game to Roblox. Only when the person has asked for it in their own words. It needs a key and the number of the place, which only the person can put in, in the program under Export, Roblox.".into(),
            json!({ "for_players": flag("true puts it in front of players at once. Otherwise it is only saved as a new version, which the person publishes themselves") }), &[], false),
        tool("open_shooter", "Open the tactical shooter in place of the scene: precise movement, recoil, bots, a shop, matches and skins. The open scene becomes its map, with a minimap and a large map made from it, and the weapons are Railshot's own, which may be used in any game. Play does the same in a scene whose setting shooter is on: {\"op\": \"scene\", \"shooter\": {\"mode\": \"rounds\", \"rounds\": 5, \"side\": \"chance\", \"kills\": 40, \"bots\": 4, \"rank\": \"Easy\", \"skin\": \"\"}}, and what is left out here comes from there. Goals for the charge are the letters A, B and C of a plan, or objects called `goal A`. The sides start at objects called `spawn attackers` and `spawn defenders`. Without them good places are looked for. Name places on the map with objects called `place NAME`, such as `place Market`. Look at it with take_screenshot. The answer tells where the player stands.".into(),
            json!({ "map": text("Scene for the scene that is open in Railshot, also if left out, or Skins for the shooting range"), "mode": { "type": "string", "enum": ["rounds", "deathmatch", "free"], "description": "rounds: two sides of five with bots, one plants a charge and the other defuses it, in short rounds with money and a shop, and the sides swap. deathmatch: each against all, with thirteen bots, the quickest way to try out a map. free: a few bots and no match" },
                "rounds": { "type": "integer", "description": "Rounds that win the match, 2 to 13. 5 if left out" }, "side": { "type": "string", "enum": ["chance", "attack", "defend"], "description": "Who begins with the charge" }, "kills": { "type": "integer", "description": "Kills that win the deathmatch, 5 to 100. 40 if left out" }, "bots": { "type": "integer", "description": "In a free game, up to 10" },
                "bots_rank": text("How good the bots are: Newcomer, Easy, Casual, Medium, Sharp, Hard, Expert, Master or Merciless"), "skin": text("One of list_skins for all weapons and the knife, such as ember-vein. What they wore the last time if left out, and none for an empty text") }), &[], false),
        tool("play_shooter", "Play the open shooter for a moment without a window: hold some of the player's actions, look somewhere, and get back where everything is, the score and the weapon. Time stands still between two calls.".into(),
            json!({
                "seconds": { "type": "number", "description": "Up to 30. 1 if left out" },
                "hold": { "type": "array", "items": { "type": "string", "enum": ["forward", "back", "left", "right", "jump", "crouch", "walk", "primary", "secondary", "melee", "last_weapon", "fire", "aim", "reload", "inspect", "use", "spike", "ability1", "ability2", "signature", "ultimate", "scoreboard", "map", "restart"] }, "description": "Held down all the time" },
                "yaw": { "type": "number", "description": "Look this way first, in degrees. 0 is along +X, 90 along +Y. Here Z is up" }, "pitch": { "type": "number", "description": "Degrees, up is above 0" },
                "aim": { "type": "string", "enum": ["head", "body", "orbs"], "description": "Keep looking at the nearest bot, through walls too. orbs, in the map Rhythm: look at each orb and shoot it in its moment" },
                "song": text("In the map Rhythm: play this song from the start, by its title. get_shooter names them"), "from": { "type": "number", "description": "Seconds into the song" },
                "weapon": text("Take this weapon first, one of Pistol, Autopistol, Revolver, SMG, Shotgun, Carbine, Rifle, Marksman, Sniper and Machinegun"), "skin": text("With this skin. One of list_skins, such as night-orrery"), "bots": { "type": "integer", "description": "So many bots at once, and the match from the beginning. 0 for none" },
                "buy": text("In a match with rounds, before one begins: buy this weapon, light shield or full shield. Once more gives it back"),
                "show": text("Open the choice of weapons with buy, a page of the menu with match, weapons, general, controls, crosshair, video or sound, one part of it such as controls/1, or the skins of one weapon with collection/Rifle, to look at it in the next screenshot"),
                "settings": { "type": "object", "description": "Settings of the shooter as numbers, such as {\"bots_shoot\": 0, \"bots_near\": 1, \"bots_weapon\": 6, \"bots_mode\": 3}. Weapons count from 0, -1 is any. Modes: 0 mixed, 1 stand, 2 move after shooting, 3 back and forth, 4 peek" },
            }), &[], false),
        tool("get_shooter", "Where the player and the bots of the open shooter are, with the weapon, the score and anything that could not be loaded.".into(), json!({}), &[], true),
        tool("close_shooter", "Close the shooter and go back to the open scene.".into(), json!({}), &[], false),
        tool("menu_guide", "How to make menus and on-screen displays: title screens, pause and settings menus, health bars, inventories, shops and dialogues, with nine themes that fit the graphics styles. Read it before the first one.".into(), json!({}), &[], true),
        tool("list_menus", "All menus and displays that the game can show: the project's own and the ready-made ones, with the themes, pictures and fonts, and what the open scene shows.".into(), json!({}), &[], true),
        tool("read_menu", "A menu or display as it is written. The ready-made ones are good examples: title, pause, hud-adventure, hud-action, inventory, shop, dialogue.".into(), json!({ "name": text("Its name") }), &["name"], true),
        tool("write_menu", "Make a whole menu or display and save it as menus/NAME.json, in place of an older one with that name. Answers with a picture of it and what looks wrong. A running game shows it at once.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "screen": { "type": "object", "description": "As in menu_guide" }, "picture": flag("false for a quicker answer without a picture") }), &["name", "screen"], false),
        tool("change_menu", "Change parts of a menu or display, save it, and see its picture. Also makes a changed copy of a ready-made one in the project, under the same name, which then takes its place.".into(),
            json!({ "name": text("Its name"), "changes": { "type": "array", "items": { "type": "object" }, "description": "Done in order, all or none: {op: update, id, set: {field: value, or null for what the theme says}}, {op: add, element: {...}, before: id}, {op: delete, id}, {op: move, id, before: id} to change what is in front, and {op: screen, set: {theme, behind, values and other fields of the screen}}" },
                "undo": flag("Take the last change of this menu back instead"), "picture": flag("false for a quicker answer without a picture") }), &["name"], false),
        tool("picture_of_menu", "A picture of a menu or display with its example values, without playing. Quick, and needs no graphics card.".into(),
            json!({ "name": text("Its name"), "theme": text("Try it in this theme"), "values": { "type": "object", "description": "Other values to show, such as {\"health\": 10}" },
                "width": { "type": "integer", "description": "1280 if left out" }, "height": { "type": "integer", "description": "720 if left out. Try 2560 by 1080 for wide screens" } }), &["name"], true),
        tool("press_menu", "Use the menus of the game that is playing, as a player does. Without anything it only tells which menus are open, what can be pressed there and all values.".into(),
            json!({ "id": text("The element to press"), "value": { "description": "For a slider, switch, choice or text field: what to set it to" },
                "key": { "type": "string", "enum": ["up", "down", "left", "right", "accept", "back", "next", "previous", "pause"], "description": "Or: a key or button of the gamepad. pause opens the pause menu" } }), &[], false),
        tool("open_menu_designer", "Open the designer in the editor with a menu, for the person who looks at the window next. They can change it there.".into(),
            json!({ "name": text("The menu. The one that is open if left out") }), &[], false),
        tool("badge_guide", "How to make animated badges, ranks, medals and emblems out of layers of metal, gems and glass with a timeline, and how games show them. Read it before the first one.".into(), json!({}), &[], true),
        tool("list_badges", "All badges that the game can show: the project's own and the ready ones, such as ten ranks from rank-iron to rank-legend, with all shapes and materials.".into(), json!({}), &[], true),
        tool("read_badge", "A badge as it is written. The ready ones are good examples: rank-gold, rank-legend, medal, guardian.".into(), json!({ "name": text("Its name") }), &["name"], true),
        tool("write_badge", "Make a whole badge and save it as badges/NAME.json, in place of an older one with that name. Answers with a picture of several moments and what looks wrong. A running game shows it at once.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "badge": { "type": "object", "description": "As in badge_guide: {about, layers, moves}" }, "at": { "description": "Which moments the picture shows: seconds, a list of them, or \"rest\" for the finished badge, large" }, "picture": flag("false for a quicker answer without a picture") }), &["name", "badge"], false),
        tool("change_badge", "Change parts of a badge, save it, and see its picture. With from it starts as a copy of another one under a new name.".into(),
            json!({ "name": text("Its name"), "from": text("Start from this badge instead, such as rank-gold"), "changes": { "type": "array", "items": { "type": "object" }, "description": "Done in order, all or none: {op: update, id, set: {field: value, or null for the usual}}, {op: add, layer: {...}, before: id}, {op: delete, id}, {op: order, id, to: place from 0 at the back}, {op: recolor, from: gold, to: ruby}, {op: update_all, set: {...}}, {op: add_move, move: {...}}, {op: update_move, index, set}, {op: delete_move, index}, {op: moves, moves: [...]} for a whole new timeline, {op: animate, style: assemble, pop, grand or calm} for a ready one that fits the layers, and {op: about, about}" },
                "at": { "description": "Which moments the picture shows: seconds, a list of them, or \"rest\"" }, "undo": flag("Take the last change of this badge back instead"), "picture": flag("false for a quicker answer without a picture") }), &["name"], false),
        tool("preview_badge", "See a badge: one picture with several moments of it, or one moment large. Needs no graphics card.".into(),
            json!({ "name": text("Its name"), "at": { "description": "Seconds, a list of them, or \"rest\" for the finished badge, large. Eight moments if left out" } }), &["name"], true),
        tool("set_camera", "Place the view. In play mode it places the player.".into(),
            json!({ "eye": point("Where to look from"), "target": point("What to look at"), "object": { "type": "integer", "description": "Or: the id of an object to show" } }), &[], false),
        tool("make_clip", "Film a short clip of the game to show the person, as an mp4 video. By itself it shows what you have changed: how it was before the last save, a wipe across, and how it is now, with the camera around what is new. After save_scene such a clip is made without this, so use it when the person asks for a clip, or to show how something plays. It is filmed in the background, usually within a minute, and answers with the path and a picture of six moments. Nothing that it does changes the game.".into(),
            json!({ "title": text("A few plain words that stand in the picture"), "object": { "type": "integer", "description": "Show this object, by its id" },
                "eye": point("Film from here instead"), "target": point("With eye: what to look at"), "before": flag("false to show only how it is now"),
                "cutscene": text("Film this cutscene instead"),
                "play": { "type": "array", "description": "Film the game while it is played, from its start and up to 20 seconds in all. Steps in order, tried with walk before", "items": { "type": "object", "additionalProperties": false, "required": ["seconds"], "properties": {
                    "seconds": number("How long"), "forward": number("-1 to 1"), "right": number("-1 to 1"), "run": flag(""), "jump": flag("At the start of the step"),
                    "yaw": number("Look there at once, in degrees"), "pitch": number("The same, up and down"), "turn": number("Turn on the way, degrees a second, to the left above 0"), "tilt": number("The same, up above 0"),
                    "keys": { "type": "array", "items": { "type": "string" }, "description": "Keys to hold down, as in walk" }, "press": text("First press this element of the open menu, such as the play button of a title screen"), "code": text("First run this Luau, as run_code does") } } } }), &[], false),
        tool("take_screenshot", "A picture of what the engine shows now.".into(),
            json!({ "with_interface": flag("With the editor's panels or the FPS counter"), "full_size": flag("Not reduced to 1600 pixels wide"),
                "save_as": text("Also save it as reports/NAME.png") }), &[], true),
        tool("get_performance", "Live numbers: FPS, 1% low, frame times, processor and graphics card time, draw calls. Without a window almost nothing is drawn, so use run_benchmark to measure speed.".into(), json!({}), &[], true),
        tool("run_benchmark", "Fly a fixed route at full speed, and save a report in reports/. Works without a window; frames are then drawn but not shown, so compare those reports only with each other. Also compare only the same size, build and settings. Only one engine on this PC measures at a time, while all others rest, and only when the person isn't using the graphics card, so this may take a few minutes.".into(),
            json!({ "seconds": number("1 to 60, 8 if left out") }), &[], false),
        tool("list_models", "Imported models with their real size, triangle count and animations.".into(), json!({}), &[], true),
        tool("search_assets", "Find detailed, real objects that are ready to use: NVIDIA's SimReady collection, thousands of robots, furniture, tools, kitchen and hospital things, food, vehicles and industry parts from many makers. They have their real size, and doors, drawers, wheels and arms that really move. Free for games that are sold, with the maker's name, which exported games get by themselves. Look at one with look_at_asset, then bring it in with add_asset.".into(),
            json!({ "words": text("One or a few simple English words, such as office chair. All are looked for if left out"), "group": text("Only this group, as the first part of an asset's kind"), "maker": text("Only from this maker"),
                "from": number("Leave out so many of the first results, for the next page"), "most": number("How many to list, up to 60, 20 if left out"), "pictures": flag("Also a sheet with the small pictures of the first 24, to choose by looks") }), &[], true),
        tool("look_at_asset", "Fetch a SimReady asset and see it on a stage of its own, with its size, triangles and the joints that move. Nothing in the project changes. The first time it is downloaded, which can take minutes. Not while the game is playing.".into(),
            json!({ "id": text("As search_assets gives it"), "joints": { "type": "object", "description": "Move its joints first, as {\"name\": degrees}, or metres for those that slide" },
                "turn": number("See it from so many degrees further around"), "closer": number("Above 1 is nearer"), "every_detail": flag("The original with all triangles, instead of the lighter version for games") }), &["id"], true),
        tool("add_asset", "Bring a SimReady asset into the project as a model, with its materials and joints. Then place it with change_scene. The lighter version (about 80000 triangles at most) keeps games fast.".into(),
            json!({ "id": text("As search_assets gives it"), "every_detail": flag("The original with all triangles. Only for something seen from very near") }), &["id"], false),
        tool("import_model", "Bring a model from this computer into the project, with its materials and pictures: .glb, .gltf, .fbx, .obj or .usd/.usda/.usdc/.usdz (from Fab, Sketchfab, Poly Haven, Blender and so on; characters keep their skeleton and animations), a 3D Builds export in the 'built 1' JSON format (bodies with the word glow in their name shine), or .stl. Give the file, or the folder of an unpacked download. The answer has its size in metres and notes on what could not be read. An older model with the same name is replaced. Then place it with change_scene. Files from Fab and most sites may be used in a game but not passed on by themselves, so keep them out of public repositories.".into(),
            json!({ "path": text("Full path of the file or folder"), "name": text("A short name: letters, digits, _ and -"),
                "scale": number("Make it larger or smaller, for files with the wrong unit: 0.01 if a chair comes out 90 m high"),
                "directx_normals": flag("Set it for models made for Unreal, if bumps look pushed in"),
                "most_triangles": number("Make it simpler until it has about this many. USD files get 80000 if left out, others stay as they are"),
                "most_pixels": number("USD files: the longest side of a picture, 1024 if left out") }), &["path", "name"], false),
        tool("make_character", "Make a detailed anime character from a few simple settings, or change one that exists: only the settings given change, and null brings back a default. Without settings a new one gets good defaults. It has a skeleton, hair and cloth that sway, a face that blinks, and animations for standing, walking, running, jumping and waving, and the poses Ready, Glance, Crossed and Kneel (set as animation). Objects that show it change at once. Put it in the scene with change_scene: {\"op\": \"add\", \"object\": {\"model\": \"character/<name>\", \"stand_on\": 0}}. To play as it, set the player's body to that object. It is kept in characters/<name>.json, and undo does not reach it.".into(),
            json!({ "name": text("A short name: letters, digits, _ and -"), "start_from": text("Another character to begin as a copy of, or a ready one: street-runner (baggy clothes and headphones), breach-lead and point-guard (for shooters, with vests), night-owl (oversized shirt, loose bun), storm-courier (jacket and scarf) or ink-witch (fantasy), all drawn in ink. They look best with the graphics style ink-pop. lamplighter, beekeeper, bellfounder (huge), ratcatcher (small and hunched), tailor (a tall dummy without a face) and kite-flyer (young, with paper wings) are painted heroes"),
                "settings": { "type": "object", "description": "Any of these, nested as {\"hair\": {\"color\": \"#d8c8a0\"}}. look: 3d, 2d for drawn games, or hero. about: a note. With look hero: a painted figure, sculpted and painted by hand, for brawlers and lane games. Only height and hero count then, nothing of skin, face, hair and outfit below. hero: name (whose body and clothes: lamplighter, a burly old one in a caped coat with a street lamp; beekeeper, a tall one in a quilted jacket and split skirt with a hive; bellfounder, huge and wide, in a leather apron, with one arm of iron and a cracked bell; ratcatcher, small and hunched, in a ragged tailcoat and a crooked tall hat, with a cage; tailor, a very tall, thin dressmaker's dummy without a face, with rolls of cloth; kite-flyer, a young one in a short jacket and wide trousers, with folded kite wings), head, hat, back (whose: the same names, and none for no hat or nothing on the back; left out, those of name), moves (who it moves and fights like), build (legs, arms, shoulders, bulk, head, hands, each from 0.6 to 1.6 where 1 is as made), colors (any of main, second, lining, scarf, trousers, leather, boots, skin, hair, iron, brass, eyes, pupils, flame, lips, core). To make somebody new, mix the parts of several, change build clearly and give at least main, second and hair other colours. skin: colour. height: metres, 0.3 to 10. build: 0 slim, 1 broad. head: 0 small as on a tall adult, 1 large as in drawn comedies. stance: how it stands and carries itself: relaxed, proud, wary, weary, graceful, bold or casual, with a hand in the pocket. drawn: 0 painted with soft light (the default), 1 a flat drawing with two clean tones and bold lines of ink, which suits plain clothes of today. face: width, length, jaw (0 slim, 1 strong), chin (0 round, 1 pointed), nose, mouth, brows (0 thin, 1 thick), mood (0 gentle, 1 stern), age (0 a young adult and the default, 1 old), mark (none, scar, freckles, paint or mole). eyes: color, shape (almond, round, sharp or soft), size, tilt, open, lashes. hair: style (long, ponytail, short, bob, bun, braid, twin for two tails, or wild, cut in uneven layers that stand off), color, tips (colour of the ends), length, fringe, curl (true or false, one that stands up on top), loose (thin strands that stick out: 0 none, which is the default, 0.5 untidy, 1 very wild), lines (colour of the drawn lines), pin (true or false, a feathered pin). outfit: top (jacket, open over a shirt, wrap with crossed panels and a wide sash, breastplate of the armour's metal, shirt with a harness, tee, an oversized T-shirt with a print over bare arms, in the second colour, or vest, a plate carrier with pouches and a radio over that T-shirt), length (of the jacket, 0 above the waist, 1 over the hips), waist (corset, belt, or sash with hanging ends), cut (skirts, coat for a long one that is open in front, robe, closed to the ground, or trousers, baggy ones with pockets, belt, chain and chunky shoes, in the main colour), main, second, accent, lining (colours), scarf (a colour, or false for a high collar with a stone), cape (true or false), crown (none, crown for a band of dark metal with long thorns, mask, which also covers one eye with glowing shards, royal for a high crown of braided thorns with arches and hanging lights, raven for a feathered mask around both eyes, headphones, headset for ones with a microphone, or helmet, a hard one with a headset), torn, shoes (a colour, worn with trousers), knee_pads (true or false, worn with trousers), gear (colour of the vest; the helmet and the knee pads are in the metal of the armour, and the vest too if this is left out), pieces (a list of clothes that were made for this project, by name or as {name, color, detail, trim}: see list_clothes and clothes_guide), gown (a long evening dress of real cloth that hangs, swings and flares by itself, in place of all the clothes and the armour above; {} is a good one, null takes it off again: fabric satin or brocade with a woven pattern of leaves, color, second for the pattern, neckline one_shoulder, straps or strapless, length 0 to the knee to 1 down to the ground, full for how much cloth is in it, train for how much longer it is behind, slit for how high it is open at one side, sheer, the colour of a second skirt of thin silk over it, or false, trim, the colour of a stitched band along the hem, or false. All numbers from 0 to 1. Only for the 3d look; stance graceful suits it). armour: amount (none, light or full), style (thorn, knight for broad, plain plates, or ranger, mostly of leather), metal, accent (colours). Colours are written #rrggbb. All other settings are numbers from 0 to 1, where 0.5 is the usual look. Anything left out gets a good default." } }), &["name"], false),
        tool("clothes_guide", "How to make a new piece of clothing or gear for characters with Blender: how the script is written, the body it has to fit, the limits, how to check it with a picture, with a whole example. Also says whether this computer has Blender, how to get it, and whether the person allows scripts in it. Read it before the first piece. Characters, colours and the clothes that are ready need none of this: see make_character.".into(), json!({}), &[], true),
        tool("list_clothes", "The clothes that were made for this project: what each replaces, its colours, triangles and who wears it.".into(),
            json!({ "script_of": text("Also bring back the script of this piece, to change it") }), &[], true),
        tool("make_clothes", "Make a piece of clothing or gear from a Python script that runs in Blender on this computer, in the background and without a window. It takes 5 to 90 seconds. The piece is checked and kept in the project's own folder clothes/NAME with its script, and every character that wears it changes at once. If something is wrong, the answer says where, and an older piece with this name stays as it was. Without 'script' the one it was made with runs again. It only works once the person has switched on 'Let AI make clothes with Blender' in Railshot's settings, which is off at first and which only they can do: if it is off, ask them. Read clothes_guide first, and look at the result with take_screenshot.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "script": text("The whole script, as in clothes_guide"), "start_from": text("Instead of a script: an example (hoodie, shorts, beanie, sling-bag, storm-coat, quilted-jacket, pleated-skirt or long-scarf; the last four swing while walking), or another piece of this project"),
                "wear_on": { "type": "array", "items": { "type": "string" }, "description": "Characters that put it on right away. It takes the place of what they wore there. Others wear it with outfit.pieces in make_character" },
                "blender": text("Full path of Blender, only if it wasn't found. It is remembered") }), &["name"], false),
        tool("import_animations", "Give an imported character more animations from other files (.fbx, .glb, .gltf), such as those from Mixamo. The bones need the same names. Name them so that the engine finds them by itself: idle, walk, run, jump, fall. Anything else is played by scripts, see ANIMATION in script_guide. Characters from GLB and FBX files bring their own animations with import_model already.".into(),
            json!({ "model": text("The imported model"), "path": text("Full path of the file, or of a folder with one file for each animation"),
                "name": text("What to call it, such as walk. The name in the file is used if left out") }), &["model", "path"], false),
        tool("list_materials", "Materials for basic shapes, with real roughness, metal and bumps: 18 ready ones that the engine paints itself, such as concrete, marble, leather and rusty_metal, and those imported from pictures. Use one with the surface field of an object.".into(), json!({}), &[], true),
        tool("import_material", "Make a material from a folder with pictures of one surface (colour, normal, roughness and so on, as Poly Haven, ambientCG or Fab offer them), found by their usual names. It repeats over basic shapes.".into(),
            json!({ "folder": text("Full path of the folder"), "name": text("A short name: letters, digits, _ and -"),
                "settings": { "type": "object", "description": "Optional: about, source (where it comes from, and its licence), tile (metres that one picture covers, 2 if left out), normal_strength, glow" },
                "directx_normals": flag("If bumps look pushed in") }), &["folder", "name"], false),
        tool("list_graphics_styles", "Graphics styles to start from, such as realistic-day, rainy-neon, cartoon, anime-2d, hand-painted, low-poly or retro-pixel, each with what it looks like. With settings: every setting in plain words, with its range and value now. To give a scene a look: pick the nearest style, apply it with change_scene {\"op\": \"environment\", \"style\": \"name\", \"environment\": {settings to change}}, look with take_screenshot, and adjust.".into(),
            json!({ "settings": flag("Also explain every setting"), "name": text("With settings: those of this style, instead of the open scene") }), &[], true),
        tool("save_graphics_style", "Keep the look of the open scene as a named style in styles/, for other scenes.".into(),
            json!({ "name": text("Letters, digits, _ and -"), "about": text("One sentence on what it looks like and what it is for") }), &["name", "about"], false),
        tool("set_quality", "How much the graphics card does for the picture: low, medium, high (default) or ultra. Lower is faster. Upscaling draws the scene smaller and builds the full picture from several frames: off (default), native (full size, only smoother), quality, balanced or performance (half the width and height). DLSS lets NVIDIA's network do that, in builds and on cards that have it. Ray tracing gives exact shadows and reflections on cards that can do it, at a high cost. It looks best together with upscaling. None of these belong to the scene.".into(),
            json!({ "level": { "type": "string", "enum": ["low", "medium", "high", "ultra"] },
                "upscale": { "type": "string", "enum": ["off", "native", "quality", "balanced", "performance"] },
                "dlss": { "type": "boolean" },
                "ray_tracing": { "type": "boolean" },
                "reflex": { "type": "string", "enum": ["off", "on", "boost"], "description": "Lower input delay on NVIDIA cards. Only matters with an open window" } }), &[], false),
        tool("list_graphics_options", "All graphics options that engines and games have, by the names people know (PBR, SSAO, SSGI, SSR, PCSS, TAA, MSAA, LOD, bloom, motion blur, depth of field, tone mapping, HDRI lighting, edge wear, decals, panel seams and about 80 more): what each does, its value now, its range, what it costs, and where it is kept. Use find for a part of them.".into(),
            json!({ "find": text("Only options about this, such as ssao, shadows or lens") }), &[], true),
        tool("set_graphics_options", "Change graphics options, all in one step: {\"contact_shadows\": 0.8, \"motion_blur\": 0.4, \"shadow_size\": 4096}. null brings back what is usual. A preset sets many at once, and options given with it win. Those of the scene's look are undone with undo; those of the project are kept in graphics.json and go into exported games.".into(),
            json!({ "options": { "type": "object", "description": "Names from list_graphics_options with their new values" },
                "preset": { "type": "string", "enum": ["fast", "balanced", "high_end", "film"], "description": "fast: the most frames. balanced: how the engine starts. high_end: the most real surfaces and light, for strong cards. film: like a film camera" } }), &[], false),
        tool("set_discord", "Connect the game to Discord: what friends see while someone plays, group size, join requests and invites. The person makes an application at discord.com/developers/applications and gives its application id. Scripts decide what is shown, see DISCORD in script_guide. Without arguments it returns the settings, the connection and what would be shown. Settings are kept in discord.json at once.".into(),
            json!({ "application_id": text("The long number of the application. Empty turns Discord off"),
                "image": text("Name of a picture uploaded to the application under Rich Presence, Art Assets"), "image_text": text("Words when pointing at the picture"),
                "start_from_invites": flag("Let Windows start this game when an invite is clicked. Only turn this on when the person asks for it") }), &[], false),
        tool("import_style", "Read element colours from the tokens.json of a Design System artifact. Everything that glows changes at once.".into(),
            json!({ "path": text("Full path of tokens.json") }), &["path"], false),
    ]
}

/// The project folder: the nearest one with a `scenes` folder, or the one that the start window of an installed engine keeps.
fn find_root() -> Option<PathBuf> {
    let start = [std::env::var_os("RAILSHOT_ROOT").map(PathBuf::from), std::env::current_exe().ok(), std::env::current_dir().ok()];
    start.into_iter().flatten().find_map(|p| p.ancestors().find(|a| a.join("scenes").is_dir()).map(Into::into)).or_else(chosen_project)
}

fn chosen_project() -> Option<PathBuf> {
    let home = std::env::var_os("RAILSHOT_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".railshot")))?;
    let start: Value = serde_json::from_str(&std::fs::read_to_string(home.join("start.json")).ok()?).ok()?;
    Some(PathBuf::from(start["project"].as_str()?)).filter(|p| p.is_dir())
}

/// The engine that is meant when no name is given, unless this program has started one.
const MAIN: &str = "main";

/// The engine that this program started last without being told a name for it, or with one.
static OWN: Mutex<Option<String>> = Mutex::new(None);

fn own() -> Option<String> {
    OWN.lock().ok()?.clone()
}

/// Tells the engines of this session from those of others.
fn owner() -> String {
    std::process::id().to_string()
}

/// Where an engine says how to reach it.
fn control(root: &Path, test: &str) -> Option<Value> {
    let file = if test == MAIN { "control.json".into() } else { format!("control-{test}.json") };
    serde_json::from_str(&std::fs::read_to_string(root.join(".railshot").join(file)).ok()?).ok()
}

fn good_name(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then_some(name).ok_or(format!("'{name}' can't be the name of a test. Use up to 40 letters, digits, _ and -"))
}

/// Which engine a call is for.
fn which(root: &Path, args: &Value) -> Result<String, String> {
    if let Some(name) = args["test"].as_str() {
        return good_name(name).map(Into::into);
    }
    if let Some(name) = own() {
        return Ok(name);
    }
    // One that another AI session works in is not for us, unless it is asked for by name.
    let other = control(root, MAIN).and_then(|c| c["owner"].as_str().map(|o| o != owner())).unwrap_or(false);
    if other && send(root, MAIN, "status", &json!({})).is_ok() {
        return Err("the engine that runs here belongs to another AI session. Call start_engine for one of your own, or pass test: 'main' if you mean that one".into());
    }
    Ok(MAIN.into())
}

/// Send one command to a running engine.
fn send(root: &Path, test: &str, command: &str, args: &Value) -> Result<Value, String> {
    let closed = if test == MAIN { "the engine isn't running. Call start_engine first".to_string() } else { format!("there is no engine called '{test}' running. Call start_engine first, or list_tests to see which there are") };
    let closed = closed.as_str();
    let about = control(root, test).ok_or(closed)?;
    let port = about["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or(closed)?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2)).map_err(|_| closed)?;
    let lost = |e: std::io::Error| format!("the connection to the engine was lost: {e}");
    // A benchmark may have to wait for its turn.
    let longest = if matches!(command, "benchmark" | "make_clothes" | "make_clip") { 410 } else { 190 };
    stream.set_read_timeout(Some(Duration::from_secs(longest))).map_err(lost)?;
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

/// The engines of this project that answer.
fn list(root: &Path) -> Value {
    let files = std::fs::read_dir(root.join(".railshot")).into_iter().flatten().flatten();
    let mut names: Vec<String> = files
        .filter_map(|f| {
            let f = f.file_name().into_string().ok()?;
            let name = f.strip_prefix("control")?.strip_suffix(".json")?;
            Some(name.strip_prefix('-').unwrap_or(MAIN).to_string())
        })
        .collect();
    names.sort();
    let tests: Vec<Value> = names
        .iter()
        .filter_map(|n| {
            let s = send(root, n, "status", &json!({})).ok()?;
            let yours = control(root, n)?["owner"] == json!(owner());
            Some(json!({ "test": n, "about": s["about"], "doing": s["doing"], "scene": s["scene"], "window": s["window"], "unsaved_changes": s["unsaved_changes"], "started_by_you": yours }))
        })
        .collect();
    json!({ "tests": tests })
}

/// Start an engine, or find the one that runs already.
fn start(root: &Path, args: &Value, by: &str) -> Result<Value, String> {
    let named = args["test"].as_str().map(good_name).transpose()?;
    let mut test = named.map(Into::into).or_else(own).unwrap_or(MAIN.to_string());
    if let Ok(status) = send(root, &test, "status", &json!({})) {
        // Without a name it could be the engine of another AI session. Theirs stays theirs.
        let theirs = control(root, &test).and_then(|c| c["owner"].as_str().map(|o| o != owner())).unwrap_or(false);
        if named.is_some() || !theirs {
            own_is(&test);
            return Ok(json!({ "already_running": true, "test": test, "status": status }));
        }
        test = (2..).map(|i| format!("{MAIN}-{i}")).find(|n| send(root, n, "status", &json!({})).is_err()).unwrap_or(test);
    }
    let status = launch(root, &test, args, by, Duration::from_secs(120))?;
    own_is(&test);
    Ok(json!({ "started": true, "test": test, "status": status }))
}

fn own_is(test: &str) {
    if let Ok(mut o) = OWN.lock() {
        *o = Some(test.into());
    }
}

/// Start an engine and wait until it answers. It may have to wait for a free place first.
fn launch(root: &Path, test: &str, args: &Value, by: &str, longest: Duration) -> Result<Value, String> {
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
    c.args(["--test", test, "--by", by, "--owner", &owner(), "--about", args["about"].as_str().unwrap_or("")]);
    if args["mode"] != "play" {
        c.arg("--edit");
    }
    if let Some(s) = args["scene"].as_str() {
        c.args(["--scene", s]);
    }
    if let Some(g) = args["game"].as_str() {
        c.args(["--game", g]);
    }
    if let Some(s) = args["style"].as_str() {
        c.args(["--style", s]);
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
    while began.elapsed() < longest {
        if let Ok(Some(_)) = child.try_wait() {
            let mut why = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut e, &mut why);
            }
            return Err(format!("the engine closed again: {}", why.trim()));
        }
        if let Ok(status) = send(root, test, "status", &json!({})) {
            // Keep reading, so that the engine never waits on a full pipe.
            if let Some(e) = child.stderr.take() {
                std::thread::spawn(move || std::io::copy(&mut BufReader::new(e), &mut std::io::sink()));
            }
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Nobody waits for it any more. It is our own, and has nothing to lose yet.
    let _ = child.kill();
    Err(format!("the engine was not ready within {} seconds. Other tests may be taking all places on this PC: list_tests shows those of this project. Close what you no longer need", longest.as_secs()))
}

/// Run several tests at the same time.
fn run_tests(root: &Path, args: &Value, by: &str) -> Result<Value, String> {
    let tests = args["tests"].as_array().ok_or("'tests' must be a list")?;
    let mut names = std::collections::HashSet::new();
    for t in tests {
        let name = good_name(t["test"].as_str().ok_or("every test needs a name in 'test'")?)?;
        if !names.insert(name) {
            return Err(format!("two tests are called '{name}'"));
        }
        for s in t["steps"].as_array().ok_or(format!("'{name}' has no steps"))? {
            let tool = s["tool"].as_str().unwrap_or("");
            if matches!(tool, "start_engine" | "close_engine") || command(tool, &s["arguments"]).is_none() {
                return Err(format!("'{name}': '{tool}' can't be a step. Nothing was started"));
            }
        }
    }
    let began = Instant::now();
    let results: Vec<Value> = std::thread::scope(|s| {
        let all: Vec<_> = tests.iter().map(|t| s.spawn(move || run_test(root, t, by))).collect();
        all.into_iter().map(|t| t.join().unwrap_or_else(|_| json!({ "error": "the test could not be run" }))).collect()
    });
    Ok(json!({ "seconds": began.elapsed().as_secs(), "tests": results }))
}

fn run_test(root: &Path, t: &Value, by: &str) -> Value {
    let name = t["test"].as_str().unwrap_or("");
    let failed = |why: String| json!({ "test": name, "ok": false, "error": why });
    if send(root, name, "status", &json!({})).is_ok() {
        return failed("an engine with this name is already running".into());
    }
    // All of them are started at once, so the last ones may wait for the first ones to finish.
    if let Err(e) = launch(root, name, t, by, Duration::from_secs(900)) {
        return failed(e);
    }
    let began = Instant::now();
    let (mut steps, mut ok) = (vec![], true);
    for s in t["steps"].as_array().into_iter().flatten() {
        let tool = s["tool"].as_str().unwrap_or("");
        let none = json!({});
        let args = if s["arguments"].is_object() { &s["arguments"] } else { &none };
        let Some(command) = command(tool, args) else { continue };
        match send(root, name, command, args) {
            Ok(v) => steps.push(json!({ "tool": tool, "result": v })),
            Err(e) => {
                steps.push(json!({ "tool": tool, "error": e }));
                ok = false;
                break;
            }
        }
    }
    let mut result = json!({ "test": name, "ok": ok, "seconds": began.elapsed().as_secs(), "steps": steps });
    if t["keep_open"] == true {
        result["still_open"] = json!(true);
    } else if let Err(e) = send(root, name, "close", &json!({ "discard_changes": true })) {
        result["not_closed"] = json!(e);
    }
    result
}

fn call(name: &str, mut args: Value, by: &str) -> Result<Value, String> {
    let root = find_root().ok_or("the project folder was not found. Set RAILSHOT_ROOT to it")?;
    match name {
        "start_engine" => return start(&root, &args, by),
        "run_tests" => return run_tests(&root, &args, by),
        "list_tests" => return Ok(list(&root)),
        _ => {}
    }
    let command = command(name, &args).ok_or(format!("unknown tool '{name}'"))?;
    let test = which(&root, &args)?;
    if let Some(a) = args.as_object_mut() {
        a.remove("test");
    }
    let result = send(&root, &test, command, &args)?;
    if command == "close"
        && let Ok(mut o) = OWN.lock()
        && o.as_ref() == Some(&test)
    {
        *o = None;
    }
    Ok(result)
}

/// What a tool is called in the engine.
fn command<'a>(name: &'a str, args: &Value) -> Option<&'a str> {
    Some(match name {
        "get_controls" | "set_controls" => "controls",
        "list_saves" => "saves",
        "save_game" | "load_game" | "delete_save" | "make_clip" => name,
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
        "play" | "stop" | "skin_guide" | "list_skins" | "read_skin" | "write_skin" | "change_skin" | "delete_skin" | "preview_skin" | "plan_guide" | "lanes_guide" | "search_assets" | "look_at_asset" | "add_asset" | "motion_guide" | "list_motions" | "read_motion" | "write_motion" | "change_motion" | "delete_motion" | "preview_motion" | "give_motion" | "import_motion" | "walk" | "find_way" | "sound_guide" | "effect_guide" | "list_effects" | "read_effect" | "write_effect" | "change_effect" | "delete_effect" | "preview_effect" | "cutscene_guide" | "look_at_cutscene" | "list_sounds" | "read_sound" | "write_sound" | "change_sound" | "check_sound" | "export_sound" | "open_studio" | "menu_guide" | "list_menus" | "read_menu" | "write_menu" | "change_menu" | "picture_of_menu" | "press_menu" | "open_menu_designer" | "badge_guide" | "list_badges" | "read_badge" | "write_badge" | "change_badge" | "preview_badge" | "import_model" | "make_character" | "clothes_guide" | "list_clothes" | "make_clothes" | "import_animations" | "import_material" | "import_style" | "script_guide" | "write_script" | "read_script" | "run_code" => name,
        "list_enemies" => "enemies",
        "game_settings" | "export_game" | "open_game" => name,
        "unreal_guide" | "list_unreal_assets" | "look_at_unreal_assets" | "import_unreal" | "make_usmap" | "export_unreal_code" | "read_unreal_code" | "get_unreal_import" | "stop_unreal_import" => name,
        "roblox_guide" | "get_roblox_game" | "write_roblox_script" | "read_roblox_script" | "use_roblox_scripts" | "press_roblox" | "export_roblox" | "import_roblox" | "publish_roblox" => name,
        "start_roblox_game" => "start_game",
        "open_shooter" | "play_shooter" | "close_shooter" => name,
        "get_shooter" => "shooter",
        "list_scripts" => "scripts",
        "list_starter_games" => "starters",
        "start_game" => "start_game",
        "list_building_blocks" => "blocks",
        "list_weapons" => "weapons",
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
        "list_graphics_options" => "graphics_options",
        "set_graphics_options" => "set_graphics",
        "set_discord" => "discord",
        _ => return None,
    })
}

/// Take the pictures out of an answer, so that they can be sent as pictures. Each leaves its number behind.
fn pictures(v: &mut Value, found: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            if let Some(Value::String(png)) = o.remove("png") {
                found.push(png);
                o.insert("picture".into(), json!(found.len()));
            }
            o.values_mut().for_each(|v| pictures(v, found));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| pictures(v, found)),
        _ => {}
    }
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

    async fn call_tool(&self, r: CallToolRequestParams, context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let args = Value::Object(r.arguments.unwrap_or_else(JsonObject::new));
        let name = r.name.to_string();
        let by = context.peer.peer_info().map(|i| i.client_info.name.clone()).unwrap_or_default();
        let result = tokio::task::spawn_blocking(move || call(&name, args, &by)).await;
        let answer = match result.unwrap_or_else(|e| Err(e.to_string())) {
            Ok(mut v) => {
                let mut found = vec![];
                pictures(&mut v, &mut found);
                let mut all: Vec<_> = found.into_iter().map(|p| ContentBlock::image(p, "image/png")).collect();
                all.push(ContentBlock::text(v.to_string()));
                CallToolResult::success(all)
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
            let special = ["start_engine", "run_tests", "list_tests"].contains(&&*t.name);
            assert!(special || super::command(&t.name, &serde_json::json!({})).is_some(), "{} leads nowhere", t.name);
            let known = t.input_schema["properties"].as_object().unwrap();
            for r in t.input_schema["required"].as_array().unwrap() {
                assert!(known.contains_key(r.as_str().unwrap()), "{}", t.name);
            }
        }
    }

    #[test]
    fn pictures_leave_their_number_behind() {
        let mut v = serde_json::json!({ "tests": [{ "steps": [{ "result": { "png": "a", "width": 1 } }] }, { "steps": [{ "result": { "png": "b" } }] }] });
        let mut found = vec![];
        super::pictures(&mut v, &mut found);
        assert_eq!((found.len(), &v["tests"][1]["steps"][0]["result"]["picture"]), (2, &serde_json::json!(2)));
        assert!(!v.to_string().contains("png"));
    }
}

//! What AI tools read before they make a game for Roblox.

use super::{READY, Ready};

const GUIDE: &str = r##"GAMES FOR ROBLOX
The map is built in Railshot like any other scene, the scripts are Roblox's own Luau, play tries all of it out here, and export_roblox writes a real place file that Roblox Studio opens and publish_roblox can send.

THE WAY TO WORK
1. start_roblox_game with the closest starter, or make a scene for Roblox with change_scene: {"op": "scene", "roblox": true}.
2. Build with change_scene: boxes, spheres and cylinders are one part each. Building blocks (place, row, scatter) become models of several parts. Look with take_screenshot.
3. Give things tags and attributes in data, and let scripts find them by the tag: {"op": "update", "id": 7, "object": {"data": {"tags": "Coin", "Value": 5}}}
4. Use ready scripts or write_roblox_script. Then play, walk, press_roblox, run_code and read_log. Fix every error.
5. save_scene, then export_roblox. Nothing goes to Roblox unless the person asks: publish_roblox uses a key that only they can put in, under Export, Roblox.

MEASURES
The scene is in metres, scripts are in studs: 1 m is 3 studs. A box of 4 by 1 by 4 m at y 0.5 is a Part of 12, 3, 12 at y 1.5. Numbers in data go to scripts as they are, so write them in studs.
A player is 5 studs (1.67 m) tall, walks 16 studs a second (5.3 m) and jumps 7.2 studs high (2.4 m) and about 8 studs (2.7 m) far on level ground. Make gaps of 2 m, steps of up to 2 m, doors at least 2.4 m high and 1.4 m wide, and corridors 3 m wide, because the camera is behind the player.

SETTINGS of the game, with {"op": "scene", "roblox": {...}}, in studs as in Roblox: scripts (list of names in the order they are kept), motions, walk_speed 16, jump_height 7.2, gravity 196.2, health 100, respawn 3, camera_far 128 (0.5 keeps it in first person), lowest -200 (who is below it dies).
Where players start is the scene's spawn and spawn_yaw.

HOW THINGS ARE CALLED IN SCRIPTS
Everything stands in workspace under its own name. A name with a slash makes a folder: "Stage 1/Lava" is workspace["Stage 1"].Lava. Building blocks are Models.
An object's data: tags ("Coin" or "Coin Spinner") are for CollectionService, every other field is an attribute: numbers, words, true and false, three numbers as a Vector3, "#rrggbb" as a Color3.
data.roblox sets real properties of the part, such as {"Transparency": 0.5, "Material": "Glass", "Reflectance": 0.1}, or makes it another class: {"class": "SpawnLocation"}, {"class": "Seat"}, {"class": "TrussPart"} for ladders, {"class": "MeshPart", "MeshId": "rbxassetid://..."}. children adds what lies in it: {"children": [{"class": "ClickDetector", "MaxActivationDistance": 20}]}.
solid: false is CanCollide false, dynamic: true is Anchored false, visible: false is Transparency 1, light becomes a PointLight or SpotLight.
Scripts of Railshot itself (coin, hazard, mover, door, key, spring, checkpoint, goal, crumble, spinner, heart) turn into the tag and the ready Roblox script by themselves. Other Railshot scripts, menus, effects and cutscenes stay behind.
A Wedge is the building block "wedge". Land becomes real Terrain when the game starts.

SCRIPTS
The ending of the name says where it runs: coins.server is a Script in ServerScriptService, hud.client a LocalScript in StarterPlayerScripts, shared.module a ModuleScript in ReplicatedStorage: require(game:GetService("ReplicatedStorage"):WaitForChild("shared")).
The server decides everything that counts: points, damage, buying, who has won. The client has keys, mouse, camera, screens and sounds. They talk through RemoteEvents, and the server never believes what a client says: check distance, price and time.
Make RemoteEvents on the server and WaitForChild them on the client. Values of leaderstats (a Folder of that name in the player with IntValues) show on the leaderboard.
Make screens in a .client script with Instance.new("ScreenGui") in PlayerGui, with ResetOnSpawn = false. Use Scale for places and a UISizeConstraint or Offset for sizes, and leave room at the top for Roblox's bar. Most players have phones: buttons at least 44 high, nothing that needs a key.
Use task.wait, task.spawn and task.delay, never wait, spawn and delay. Give connections an end: destroy what is over, and Debris:AddItem what should vanish.
What moves with players on it has to be moved by physics: unanchored with AlignPosition, as in movers.server. Setting CFrame on an anchored platform leaves players behind on Roblox.

THE STAND-IN
play runs the same place that is exported, with one player called Player1. print, warn and errors are in read_log with script and line. run_code runs on the server, or on the player's side with "-- client" as its first line: return game.Players.Player1.leaderstats.Coins.Value
To get somewhere quickly: workspace.Player1:PivotTo(CFrame.new(0, 10, -60)). press_roblox without anything lists all buttons, prompts, ClickDetectors and tools, and with what it presses one.
It differs from Roblox: server and client share one world here, so a part that a client makes is also there for the server, which it isn't on Roblox. There is one player. Sounds are silent, pictures and animations with an id from Roblox aren't shown (motions are), changes of Lighting aren't seen, and everything collides in spite of collision groups. DataStores last until the engine closes, and purchases, badges and teleports only write to the log. Humanoids without a player walk with MoveTo and PathfindingService, in simple bodies.
So tell the person what has to be tried in Roblox itself: several players, phones, saving, sounds and purchases.

MOTIONS
Railshot's own motions play on every Roblox character, R15 and R6, without uploading an animation: {"op": "scene", "roblox": {"motions": {"Idle": "Stand", "Walk": "Stroll", "Run": "Easy run", "Kick": "my-kick"}}}. Left is the name in the game, right a motion of list_motions, which can be one of your own from write_motion. null takes one away.
Idle, Walk, Run, Jump and Fall play by themselves on everybody, as fast as they move. Without one of those Roblox's own animation stays. Walking 16 studs a second is a run.
Others are played by scripts: local Motions = require(game:GetService("ReplicatedStorage"):WaitForChild("motions")), then Motions.play(character, "Kick") or Motions.play(character, "Kick", {upper = true, speed = 1.2, loop = false, fade = 0.1}), Motions.stop(character) and Motions.length("Kick"). Call it on the server and everybody sees it. A character of the scene with data {"Motion": "Wave"} plays that from the start.
Only the look moves: a hit has to be found out by the server, at the moment the motion lands. Take few motions, since every player loads them all.

LOOKS
Light, sky, fog, bloom and colours of the scene's style come along as Lighting, Atmosphere and effects, and materials become the closest of Roblox's. Roblox draws them in its own way, so bright, clear colours and plain shapes are the safest. Under 15,000 parts is fine for phones: use boxes for large things and blocks for details.
Everything that isn't made here (sounds, pictures, meshes) needs an id from Roblox's Creator Store. Never use things of other games.

AN EXAMPLE: a button that opens a gate for everybody for five seconds
change_scene: {"op": "add", "object": {"name": "Gate", "shape": "box", "size": [4, 4, 0.4], "position": [0, 2, -10], "data": {"tags": "Gate"}}} and {"op": "add", "object": {"name": "Button", "shape": "cylinder", "material": "glowing", "tint": "#ff5544", "size": [1, 0.3, 1], "position": [3, 0.15, -7], "data": {"tags": "GateButton", "roblox": {"children": [{"class": "ProximityPrompt", "ActionText": "Open"}]}}}}
write_roblox_script gate.server:
local Tags = game:GetService("CollectionService")
local TweenService = game:GetService("TweenService")
for _, button in Tags:GetTagged("GateButton") do
	local prompt = button:FindFirstChildOfClass("ProximityPrompt")
	prompt.Triggered:Connect(function(player)
		print(player.Name, "opens the gate")
		prompt.Enabled = false
		for _, gate in Tags:GetTagged("Gate") do
			local home = gate.Position
			TweenService:Create(gate, TweenInfo.new(0.6), { Position = home + Vector3.new(0, 12, 0) }):Play()
			task.delay(5, function()
				TweenService:Create(gate, TweenInfo.new(0.6), { Position = home }):Play()
				prompt.Enabled = true
			end)
		end
	end)
end

READY SCRIPTS, to use without writing anything: use_roblox_scripts puts them into the game, and read_roblox_script shows one. Saving one under its own name makes the project's own copy.
"##;

pub fn guide() -> String {
    let ready: Vec<String> = READY.iter().map(|r: &Ready| format!("{}: {}", r.name, r.about())).collect();
    format!("{GUIDE}{}\n{}", ready.join("\n"), super::studio::GUIDE)
}

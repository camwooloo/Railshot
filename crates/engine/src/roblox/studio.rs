//! Checking an exported game in Roblox Studio itself. Studio has a server for AI tools of its own, which the person switches on.
//! Railshot says what has to be there, as a piece of Luau for that server's tool execute_luau, and how to go on from there.

use rbx_dom_weak::WeakDom;
use rbx_types::Variant;
use std::collections::BTreeMap;

const CHECK: &str = r#"local wrong = {}
local function find(path)
	local at = game
	for i, name in string.split(path, "/") do
		at = if i == 1 then game:GetService(name) else at and at:FindFirstChild(name)
	end
	return at
end
for path, class in SCRIPTS do
	local s = find(path)
	if not s or s.ClassName ~= class then
		table.insert(wrong, `{path} is not there`)
	end
end
local parts = 0
for _, thing in workspace:GetDescendants() do
	if thing:IsA("BasePart") and not thing:IsA("Terrain") then
		parts += 1
	end
end
if parts < PARTS then
	table.insert(wrong, `there are {parts} parts instead of {PARTS}`)
end
for tag, count in TAGS do
	local there = #game:GetService("CollectionService"):GetTagged(tag)
	if there < count then
		table.insert(wrong, `{there} things have the tag {tag} instead of {count}`)
	end
end
return if #wrong == 0 then `everything from Railshot is there: {parts} parts` else "WRONG: " .. table.concat(wrong, "; ")
"#;

/// A piece of Luau that compares what Roblox Studio has opened with the place that was written.
pub fn check(dom: &WeakDom) -> String {
    let (mut scripts, mut tags, mut parts) = (vec![], BTreeMap::<String, usize>::new(), 0);
    let mut todo: Vec<(rbx_types::Ref, String)> = dom.root().children().iter().map(|c| (*c, String::new())).collect();
    while let Some((r, above)) = todo.pop() {
        let Some(i) = dom.get_by_ref(r) else { continue };
        let path = if above.is_empty() { i.class.to_string() } else { format!("{above}/{}", i.name) };
        if path == "Workspace/Terrain" {
            continue;
        }
        let in_world = path.starts_with("Workspace");
        if ["Script", "LocalScript", "ModuleScript"].contains(&i.class.as_str()) {
            scripts.push(format!("[{:?}] = \"{}\"", path, i.class));
        } else if in_world && super::values::is_a(&i.class, "BasePart") {
            parts += 1;
        }
        for v in i.properties.values() {
            if let Variant::Tags(l) = v {
                l.iter().for_each(|t| *tags.entry(t.to_string()).or_default() += 1);
            }
        }
        todo.extend(i.children().iter().map(|c| (*c, path.clone())));
    }
    scripts.sort();
    let tags: Vec<String> = tags.iter().map(|(t, n)| format!("[{t:?}] = {n}")).collect();
    format!("local PARTS = {parts}\nlocal SCRIPTS = {{ {} }}\nlocal TAGS = {{ {} }}\n{CHECK}", scripts.join(", "), tags.join(", "))
}

/// How to check a game in Roblox Studio, for `roblox_guide`.
pub const GUIDE: &str = r#"
CHECK IT IN ROBLOX STUDIO, when you have the tools of Roblox's own server (open_place, start_stop_play, get_console_output and others). It is the only real test, so do it after every larger change. Without them, say once how the person gets them: install Roblox Studio, open it, turn on Assistant > Settings > MCP Servers > Enable Studio as MCP server, and add the server to their AI tool. In Claude Code that is the plugin "Roblox Studio" in /plugin, and elsewhere on Windows the command cmd.exe /c %LOCALAPPDATA%\Roblox\mcp.bat. Never install anything for them without asking.
1. export_roblox. Its answer has the whole path of the file and check_in_studio, a piece of Luau.
2. open_place with that path. Studio has to show its start page for it. If the game is still open from before, close_place first: what was changed in Studio alone is lost, so ask the person if they have worked on it there.
3. execute_luau with check_in_studio, in the data model Edit. It says what didn't arrive.
4. start_stop_play, wait a few seconds, then get_console_output: every error and warning with its script and line.
5. character_navigation to the places that matter (a coin, a button, the goal), user_keyboard_input for keys, and screen_capture to look at it. execute_luau in the data model Server reads values: return game.Players:GetPlayers()[1].leaderstats.Coins.Value
6. Stop, mend it here in Railshot and export again. Never mend it in Studio: the next export would undo that.
Never publish from Studio, and never turn on access to data stores or other settings of the person's account without asking."#;

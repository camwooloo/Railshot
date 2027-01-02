//! Roblox games: a scene can become a Roblox place. Its objects turn into parts, its scripts are real Roblox scripts in
//! Luau, and the result is a place file that Roblox Studio opens and Roblox runs.
//!
//! `write.rs` makes the place, `run.rs` with `world.luau` stands in for Roblox while the game is tried out here, and both
//! work on the same instances: what is tried out is what goes into the file. `read.rs` brings place files back.
//! Roblox measures in studs, this engine in metres: one metre is `STUDS` of them.

use crate::assets::plain_name;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub mod guide;
pub mod moves;
pub mod publish;
pub mod read;
pub mod run;
pub mod screen;
pub mod studio;
pub mod tools;
pub mod values;
pub mod write;

/// Studs in a metre. A character of Roblox is about 5.4 studs tall, as tall as a person of 1.8 m here.
pub const STUDS: f32 = 3.0;
/// The folder with the scripts of Roblox games.
pub const FOLDER: &str = "roblox";
/// Roblox doesn't take longer scripts.
const LONGEST: usize = 199_000;

/// Where a script runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Once for the whole game, on Roblox's computers. Rules, points and saving belong here.
    Server,
    /// For every player, on their own device: the screen, keys and the camera.
    Client,
    /// Runs nowhere by itself. Others load it with `require`.
    Module,
}

impl Side {
    pub const ALL: [(Side, &'static str); 3] = [(Side::Server, "server"), (Side::Client, "client"), (Side::Module, "module")];
    pub fn word(self) -> &'static str {
        Self::ALL[self as usize].1
    }
    pub fn class(self) -> &'static str {
        ["Script", "LocalScript", "ModuleScript"][self as usize]
    }
}

/// `coins.server` as its name and side.
pub fn part(name: &str) -> Result<(&str, Side), String> {
    let (stem, word) = name.rsplit_once('.').ok_or_else(|| format!("'{name}' needs to say where it runs: {name}.server, {name}.client or {name}.module"))?;
    let side = Side::ALL.iter().find(|s| s.1 == word).ok_or_else(|| format!("'{name}' has to end in .server, .client or .module"))?.0;
    Ok((plain_name(stem)?, side))
}

/// Everything about a scene that only counts on Roblox.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Place {
    /// Its scripts, such as `coins.server`, by the names of files in the folder `roblox` or of ready-made ones.
    pub scripts: Vec<String>,
    /// Motions by the names that the game plays them under, such as `{"Walk": "stroll", "Wave": "wave-big"}`. They are those of the page Motions.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub motions: BTreeMap<String, String>,
    /// Studs a second.
    pub walk_speed: f32,
    /// Studs. 7.2 is usual.
    pub jump_height: f32,
    /// Studs a second, every second. 196.2 is usual, less is floaty.
    pub gravity: f32,
    pub health: f32,
    /// Seconds until somebody who died is back.
    pub respawn: f32,
    /// How many studs the camera can go away. 128 is usual, and 0.5 keeps it in first person.
    pub camera_far: f32,
    /// Height in studs below which everybody falls out of the world.
    pub lowest: f32,
}

impl Default for Place {
    fn default() -> Self {
        Self { scripts: vec![], motions: BTreeMap::new(), walk_speed: 16.0, jump_height: 7.2, gravity: 196.2, health: 100.0, respawn: 3.0, camera_far: 128.0, lowest: -200.0 }
    }
}

impl Place {
    pub fn check(&self) -> Result<(), String> {
        for (i, s) in self.scripts.iter().enumerate() {
            part(s)?;
            if self.scripts[..i].contains(s) {
                return Err(format!("the Roblox script '{s}' is there twice"));
            }
        }
        if self.motions.len() > moves::MOST {
            return Err(format!("a Roblox game takes up to {} motions", moves::MOST));
        }
        self.motions.iter().try_for_each(|(call, motion)| moves::check(call, motion))?;
        let within = |name: &str, v: f32, low: f32, high: f32| (low..=high).contains(&v).then_some(()).ok_or_else(|| format!("{name} of the Roblox game must be from {low} to {high}"));
        within("walk_speed", self.walk_speed, 0.0, 500.0)?;
        within("jump_height", self.jump_height, 0.0, 300.0)?;
        within("gravity", self.gravity, 1.0, 1000.0)?;
        within("health", self.health, 1.0, 1e6)?;
        within("respawn", self.respawn, 0.0, 60.0)?;
        within("camera_far", self.camera_far, 0.5, 2000.0)?;
        within("lowest", self.lowest, -50_000.0, 0.0)
    }

    /// For a scene that isn't made for Roblox: its player's pace in studs.
    pub fn like(p: &crate::scene::PlayerSettings) -> Self {
        let usual = Self::default();
        if matches!(p.kind, crate::scene::PlayerKind::None) {
            return usual;
        }
        Self {
            // Roblox has one pace, and people on it mostly run.
            walk_speed: (p.run_speed.max(p.walk_speed) * STUDS).clamp(0.0, 500.0),
            jump_height: (p.jump_height * STUDS).clamp(0.0, 300.0),
            gravity: (p.gravity * STUDS).clamp(1.0, 1000.0),
            camera_far: if p.kind == crate::scene::PlayerKind::FirstPerson { 0.5 } else { usual.camera_far },
            ..usual
        }
    }

    /// The player of this engine with the same pace, for trying the game out.
    pub fn player(&self) -> crate::scene::PlayerSettings {
        crate::scene::PlayerSettings {
            kind: if self.camera_far < 1.0 { crate::scene::PlayerKind::FirstPerson } else { crate::scene::PlayerKind::ThirdPerson },
            walk_speed: self.walk_speed / STUDS,
            run_speed: self.walk_speed / STUDS,
            jump_height: self.jump_height / STUDS,
            gravity: self.gravity / STUDS,
            air_control: 1.0,
            camera_motion: 0.0,
            camera_distance: 4.6,
            fov: 70.0,
            ..Default::default()
        }
    }
}

pub struct Ready {
    pub name: &'static str,
    pub source: &'static str,
}

macro_rules! ready {
    ($($name:literal),* $(,)?) => { &[$(Ready { name: $name, source: include_str!(concat!("roblox/ready/", $name, ".luau")) }),*] };
}
/// Scripts that come with the engine. They look for parts with a tag, so they work without changing a line.
pub const READY: &[Ready] = ready!(
    "coins.server", "checkpoints.server", "hazards.server", "springs.client", "movers.server", "spinners.client", "crumble.server", "doors.server", "goal.server", "saving.server",
    "messages.client", "rounds.server", "tycoon.server", "hud.client", "sprint.client", "motions.module", "motions.client",
);

impl Ready {
    /// The comment at the top: what it does, its tags and their settings.
    pub fn about(&self) -> String {
        self.source.lines().map_while(|l| l.strip_prefix("-- ")).collect::<Vec<_>>().join(" ")
    }
}

pub fn file(root: &Path, name: &str) -> Result<PathBuf, String> {
    let (stem, side) = part(name)?;
    Ok(root.join(FOLDER).join(if side == Side::Module { format!("{stem}.luau") } else { format!("{stem}.{}.luau", side.word()) }))
}

/// The project's own scripts, whether the open scene uses them or not.
pub fn own(root: &Path) -> Vec<String> {
    let files = std::fs::read_dir(root.join(FOLDER)).into_iter().flatten().flatten();
    let mut all: Vec<String> = files
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".luau")?;
            let full = if stem.ends_with(".server") || stem.ends_with(".client") { stem.to_string() } else { format!("{stem}.module") };
            part(&full).is_ok().then_some(full)
        })
        .collect();
    all.sort();
    all
}

/// The text of a script: the project's own, or the one that comes with the engine.
pub fn source(root: &Path, name: &str) -> Result<String, String> {
    match (std::fs::read_to_string(file(root, name)?), READY.iter().find(|r| r.name == name)) {
        (Ok(s), _) => Ok(s),
        (_, Some(r)) => Ok(r.source.into()),
        _ => Err(format!("there is no Roblox script '{name}'")),
    }
}

/// Write a script down. What can't be read by Roblox is refused.
pub fn save(root: &Path, name: &str, text: &str) -> Result<Vec<String>, String> {
    let path = file(root, name)?;
    let notes = check(name, text)?;
    std::fs::create_dir_all(root.join(FOLDER)).and_then(|_| std::fs::write(&path, text)).map_err(|e| format!("the script could not be saved: {e}"))?;
    Ok(notes)
}

/// Find mistakes without running anything. An error is about writing that can't be read, and the notes are about what
/// Roblox doesn't know or what can't work where the script runs.
pub fn check(name: &str, text: &str) -> Result<Vec<String>, String> {
    let (_, side) = part(name)?;
    if text.len() > LONGEST {
        return Err(format!("Roblox takes scripts of {LONGEST} letters at most, and this has {}. Put a part of it into a module", text.len()));
    }
    let lua = mlua::Lua::new();
    lua.load(text).set_name(format!("={name}")).into_function().map_err(|e| {
        let e = e.to_string();
        e.lines().next().unwrap_or_default().trim_start_matches("syntax error: ").to_string()
    })?;
    let mut notes = vec![];
    for (i, line) in text.lines().enumerate() {
        let code = line.split("--").next().unwrap_or_default();
        let mut say = |words: String| notes.push(format!("{name}:{}: {words}", i + 1));
        for class in between(code, "Instance.new(") {
            if !values::is_class(class) {
                say(format!("Roblox has no class '{class}'"));
            } else if !values::can_make(class) {
                say(format!("a script can't make a '{class}'"));
            }
        }
        for service in between(code, "GetService(") {
            if !values::is_class(service) {
                say(format!("Roblox has no service '{service}'"));
            } else if side == Side::Client && ["ServerScriptService", "ServerStorage", "DataStoreService", "MessagingService"].contains(&service) {
                say(format!("{service} is only there on the server, and this script runs on the player's device"));
            }
        }
        if side == Side::Server && code.contains(".LocalPlayer") {
            say("LocalPlayer is nil on the server. Use Players.PlayerAdded, or move this into a .client script".into());
        }
        if side == Side::Server && code.contains("UserInputService") {
            say("the server has no keys or mouse. Move this into a .client script and tell the server with a RemoteEvent".into());
        }
        for (old, new) in [("wait(", "task.wait("), ("spawn(", "task.spawn("), ("delay(", "task.delay(")] {
            let alone = code.match_indices(old).any(|(at, _)| !code[..at].ends_with(|c: char| c.is_alphanumeric() || "._:".contains(c)));
            if alone {
                say(format!("{old}) is out of date. Use {new})"));
            }
        }
    }
    Ok(notes)
}

/// The words in quotes that come right after this.
fn between<'a>(code: &'a str, start: &'a str) -> impl Iterator<Item = &'a str> {
    code.match_indices(start).filter_map(move |(at, _)| {
        let rest = code[at + start.len()..].trim_start();
        let quote = rest.chars().next().filter(|c| "\"'".contains(*c))?;
        rest[1..].split(quote).next()
    })
}

/// A name that Roblox shows, from a name as it is in a file.
pub fn spoken(name: &str) -> String {
    let mut s = name.replace(['-', '_'], " ");
    if let Some(c) = s.get_mut(0..1) {
        c.make_ascii_uppercase();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_scripts_are_explained_and_right() {
        for r in READY {
            assert!(r.about().len() > 30, "{}", r.name);
            assert_eq!(check(r.name, r.source), Ok(vec![]), "{}", r.name);
        }
    }

    #[test]
    fn mistakes_are_found() {
        assert!(check("a.server", "local x = = 1").unwrap_err().contains("a.server:1"));
        let notes = check("a.server", "local p = Instance.new(\"Prat\")\nlocal s = game:GetService('Playrs')\nwait(1) task.wait(2)\nprint(game.Players.LocalPlayer) -- wait(1)").unwrap();
        assert_eq!(notes.len(), 4, "{notes:#?}");
        assert!(check("a.client", "local s = game:GetService(\"DataStoreService\")").unwrap().len() == 1);
        assert!(check("a", "").is_err() && check("a.other", "").is_err() && check("../a.server", "").is_err());
    }
}

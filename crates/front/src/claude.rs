//! Connects Claude to the engine: Claude Code and the Claude desktop app both start `railshot-mcp`, once they know where it is.

use crate::pc;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NAME: &str = "railshot";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Link {
    /// This program is not on the PC.
    #[default]
    Missing,
    Off,
    On,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub code: Link,
    pub desktop: Link,
}

impl State {
    pub fn on(&self) -> bool {
        self.code == Link::On || self.desktop == Link::On
    }
    /// Everything of Claude's that is here is connected.
    pub fn complete(&self) -> bool {
        self.on() && self.code != Link::Off && self.desktop != Link::Off
    }
    pub fn words(&self) -> &'static str {
        match (self.code, self.desktop) {
            (Link::On, Link::On) => "Claude is connected",
            (Link::On, _) => "Claude Code is connected",
            (_, Link::On) => "The Claude app is connected",
            _ => "Connect to Claude",
        }
    }
}

/// The program that Claude starts.
fn server() -> Result<PathBuf, String> {
    pc::program("railshot-mcp").ok_or("railshot-mcp.exe is missing. Install Railshot again to repair it.".into())
}

fn user() -> Option<PathBuf> {
    std::env::home_dir()
}

/// Claude Code keeps the servers of a person here.
fn code_file() -> Option<PathBuf> {
    let own = std::env::var_os("CLAUDE_CONFIG_DIR").map(|d| PathBuf::from(d).join(".claude.json"));
    own.or_else(|| user().map(|u| u.join(".claude.json")))
}

/// The command line tool of Claude Code, from its own installer or from npm.
fn code_tool() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let more = [user().map(|u| u.join(".local").join("bin")), std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("npm"))];
    let folders: Vec<PathBuf> = std::env::split_paths(&path).chain(more.into_iter().flatten()).collect();
    folders.iter().flat_map(|f| names.iter().map(move |n| f.join(n))).find(|f| f.is_file())
}

/// The settings of the Claude app. There are two kinds of the app, which keep them in different folders.
fn desktop_files() -> Vec<PathBuf> {
    let mut folders = vec![];
    if let Some(a) = std::env::var_os("APPDATA") {
        folders.push(PathBuf::from(a).join("Claude"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        let packages = std::fs::read_dir(PathBuf::from(l).join("Packages")).into_iter().flatten().flatten();
        folders.extend(packages.filter(|p| p.file_name().to_string_lossy().starts_with("Claude_")).map(|p| p.path().join("LocalCache").join("Roaming").join("Claude")));
    }
    folders.into_iter().filter(|f| f.is_dir()).map(|f| f.join("claude_desktop_config.json")).collect()
}

fn read(file: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(file) {
        Ok(t) if t.trim().is_empty() => Ok(json!({})),
        Ok(t) => serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{} can't be read: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Whether this file already names our server, at the place where it is now.
fn has(file: &Path, server: &Path) -> bool {
    read(file).is_ok_and(|v| v["mcpServers"][NAME]["command"].as_str().is_some_and(|c| same(Path::new(c), server)))
}

fn same(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&b.to_string_lossy().replace('/', "\\")) } else { a == b }
}

/// Add our server to a file with settings, or take it out with `None`. Everything else in it stays, and the old file is kept beside it.
fn put(file: &Path, server: Option<Value>) -> Result<(), String> {
    let mut all = read(file)?;
    let bad = || format!("{} doesn't look like settings of Claude, so it was left alone", file.display());
    let servers = all.as_object_mut().ok_or_else(bad)?.entry("mcpServers").or_insert_with(|| Value::Object(Map::new())).as_object_mut().ok_or_else(bad)?;
    match server {
        Some(s) => servers.insert(NAME.into(), s),
        None => servers.remove(NAME),
    };
    if file.is_file() {
        let _ = std::fs::copy(file, file.with_extension("before-railshot.json"));
    }
    pc::write(file, &serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?)
}

pub fn state() -> State {
    let Ok(server) = server() else { return State::default() };
    let link = |here: bool, on: bool| if on { Link::On } else if here { Link::Off } else { Link::Missing };
    let code = code_file().filter(|f| f.is_file());
    let desktop = desktop_files();
    State {
        code: link(code.is_some() || code_tool().is_some(), code.is_some_and(|f| has(&f, &server))),
        desktop: link(!desktop.is_empty(), !desktop.is_empty() && desktop.iter().all(|f| has(f, &server))),
    }
}

fn tool(claude: &Path, args: &[&str]) -> Result<(), String> {
    let out = pc::quiet(Command::new(claude).args(args).stdin(Stdio::null())).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let said = [out.stderr, out.stdout].iter().map(|s| String::from_utf8_lossy(s).trim().to_string()).find(|s| !s.is_empty());
    Err(said.unwrap_or_else(|| "Claude Code gave no reason".into()))
}

fn connect_code(server: &Path) -> Result<(), String> {
    let path = server.display().to_string();
    if let Some(claude) = code_tool() {
        // One from an older place would be in the way.
        let _ = tool(&claude, &["mcp", "remove", "--scope", "user", NAME]);
        match tool(&claude, &["mcp", "add", "--transport", "stdio", "--scope", "user", NAME, "--", &path]) {
            Ok(()) if code_file().is_some_and(|f| has(&f, server)) => return Ok(()),
            Ok(()) => {}
            Err(e) => pc::log(&format!("claude mcp add: {e}")),
        }
    }
    let file = code_file().ok_or("this PC has no folder for its user")?;
    put(&file, Some(json!({ "type": "stdio", "command": path, "args": [], "env": {} })))
}

/// Connect everything of Claude's that is on this PC. What worked stays, even if something else fails.
pub fn connect() -> (State, Result<(), String>) {
    let result = server().and_then(|server| {
        let now = state();
        let mut problems = vec![];
        if now.code == Link::Off {
            problems.extend(connect_code(&server).err());
        }
        if now.desktop == Link::Off {
            for f in desktop_files() {
                problems.extend(put(&f, Some(json!({ "command": server.display().to_string(), "args": [] }))).err());
            }
        }
        if problems.is_empty() { Ok(()) } else { Err(problems.join(". ")) }
    });
    if let Err(e) = &result {
        pc::log(&format!("connect: {e}"));
    }
    (state(), result)
}

/// Take our server out again, wherever it is ours.
pub fn disconnect() -> (State, Result<(), String>) {
    let result = server().and_then(|server| {
        let mut files = desktop_files();
        files.extend(code_file());
        files.iter().filter(|f| has(f, &server)).try_for_each(|f| put(f, None))
    });
    (state(), result)
}

/// For other AI tools that speak MCP: what to put into their settings.
pub fn for_others() -> String {
    let server = server().map_or("railshot-mcp.exe".into(), |s| s.display().to_string());
    serde_json::to_string_pretty(&json!({ "mcpServers": { NAME: { "command": server, "args": [] } } })).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_settings_stay_when_ours_come_and_go() {
        let folder = std::env::temp_dir().join(format!("railshot-claude-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("claude_desktop_config.json");
        let server = Path::new("/apps/Railshot/railshot-mcp");
        std::fs::write(&file, r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#).unwrap();
        put(&file, Some(json!({ "command": server, "args": [] }))).unwrap();
        assert!(has(&file, server) && !has(&file, Path::new("/elsewhere/railshot-mcp")));
        let v = read(&file).unwrap();
        assert!(v["theme"] == "dark" && v["mcpServers"]["other"]["command"] == "x");
        put(&file, None).unwrap();
        assert!(!has(&file, server) && read(&file).unwrap()["mcpServers"]["other"]["command"] == "x");
        // Something that is not ours to repair is never written over.
        std::fs::write(&file, "{ broken").unwrap();
        assert!(put(&file, Some(json!({}))).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
        // A new file is made where there was none.
        let new = folder.join("new.json");
        put(&new, Some(json!({ "command": server }))).unwrap();
        assert!(has(&new, server));
        let _ = std::fs::remove_dir_all(&folder);
    }
}

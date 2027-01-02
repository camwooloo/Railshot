//! What this program keeps on the PC, the person's project, and the engines that run.

use crate::watch::Entry;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The same folder as the engine's.
pub fn home() -> PathBuf {
    let own = std::env::var_os("RAILSHOT_HOME").map(PathBuf::from);
    own.or_else(|| std::env::home_dir().map(|h| h.join(".railshot"))).unwrap_or_else(|| PathBuf::from(".railshot"))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Light {
    /// As Windows is set.
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub light: Light,
    /// The folder of the person's project. The engine and the MCP server read it too.
    pub project: Option<PathBuf>,
    /// Look for new versions and put them in by itself.
    pub updates: bool,
    /// New games start with physically based materials.
    pub realistic: bool,
    /// Make a short clip whenever an AI tool has changed a game.
    pub clips: bool,
    /// So many megabytes of them are kept in each project. The oldest go first.
    pub clips_space: u32,
    /// The version whose notes the person has seen. The first one they had counts as seen.
    pub seen: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { light: Light::Auto, project: None, updates: true, realistic: true, clips: true, clips_space: 500, seen: None }
    }
}

impl Settings {
    pub fn load() -> Self {
        let text = std::fs::read_to_string(home().join("start.json")).ok();
        text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write(&home().join("start.json"), &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?)
    }
}

/// Whether the person lets AI tools run scripts in Blender. It has a file of its own, as every open window writes all of
/// its other settings at once. Only the switch in the settings changes it: nothing that AI tools can call may do that.
pub fn scripts_allowed() -> bool {
    std::fs::read_to_string(home().join(SCRIPTS)).is_ok_and(|t| t.trim() == "on")
}
pub fn allow_scripts(on: bool) -> Result<(), String> {
    write(&home().join(SCRIPTS), if on { "on" } else { "off" })
}
const SCRIPTS: &str = "blender-scripts.txt";

/// Write beside the file first, so nobody ever reads half of it.
pub fn write(file: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    if let Some(f) = file.parent() {
        std::fs::create_dir_all(f).map_err(fail)?;
    }
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, text).map_err(fail)?;
    let mut result = std::fs::rename(&temp, file);
    for _ in 0..20 {
        // Windows refuses while somebody is reading it.
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        result = std::fs::rename(&temp, file);
    }
    result.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        fail(e)
    })
}

pub fn own_folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_default()
}

/// The examples that the installer puts beside this program. Without them this is not an installed copy.
pub fn examples() -> Option<PathBuf> {
    Some(own_folder().join("examples")).filter(|e| e.is_dir())
}

/// A program of ours: beside this one, or where cargo puts it.
pub fn program(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let beside = own_folder().join(&file);
    beside.is_file().then_some(beside)
}

/// The project that is open here: the source folder while developing, otherwise the chosen one or a new one with the examples.
pub fn project(s: &mut Settings) -> Result<PathBuf, String> {
    let own = own_folder();
    if let Some(r) = own.ancestors().find(|a| a.join("scenes").is_dir()) {
        return Ok(r.into());
    }
    // Before the examples are marked as those of this version.
    if s.seen.is_none() && examples().is_some() {
        s.seen = Some(had(s.project.as_deref()));
        s.save()?;
    }
    if let Some(p) = s.project.clone().filter(|p| p.is_dir()) {
        give_examples(&p)?;
        crate::project::give_file(&p)?;
        return Ok(p);
    }
    // Not in Documents: Windows and OneDrive may keep programs from writing there.
    let folder = std::env::home_dir().ok_or("this PC has no folder for its user")?.join("Railshot").join("My game");
    std::fs::create_dir_all(folder.join("scenes")).map_err(|e| format!("{}: {e}", folder.display()))?;
    give_examples(&folder)?;
    crate::project::give_file(&folder)?;
    s.project = Some(folder.clone());
    s.save()?;
    Ok(folder)
}

/// The version that was here before, for settings from a time when they didn't say so.
fn had(project: Option<&Path>) -> String {
    let Some(p) = project else { return VERSION.into() };
    let list = std::fs::read_to_string(p.join(".railshot").join("examples.json")).ok();
    let list = list.and_then(|t| serde_json::from_str::<Value>(&t).ok());
    // The last one that didn't show its notes.
    list.and_then(|l| Some(l["version"].as_str()?.into())).unwrap_or_else(|| "0.3.1".into())
}

/// Copy examples that this project never had. What a person has changed or thrown away stays as it is.
fn give_examples(to: &Path) -> Result<(), String> {
    let Some(from) = examples() else { return Ok(()) };
    // Only into the project that we made, not into any folder with a game in it.
    let list = to.join(".railshot").join("examples.json");
    let known = std::fs::read_to_string(&list).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if known.as_ref().is_some_and(|k| k["version"] == VERSION) {
        return Ok(());
    }
    if known.is_none() && std::fs::read_dir(to.join("scenes")).is_ok_and(|mut d| d.next().is_some()) {
        return Ok(());
    }
    let mut had: BTreeSet<String> = known.and_then(|k| serde_json::from_value(k["files"].clone()).ok()).unwrap_or_default();
    let mut folders = vec![PathBuf::new()];
    while let Some(f) = folders.pop() {
        for e in std::fs::read_dir(from.join(&f)).map_err(|e| e.to_string())?.flatten() {
            let path = f.join(e.file_name());
            if e.path().is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.to_string_lossy().replace('\\', "/");
            let target = to.join(&path);
            if had.insert(name) && !target.exists() {
                let fail = |e: std::io::Error| format!("{}: {e}", target.display());
                std::fs::create_dir_all(target.parent().unwrap_or(to)).map_err(fail)?;
                std::fs::copy(e.path(), &target).map_err(fail)?;
            }
        }
    }
    write(&list, &json!({ "version": VERSION, "files": had }).to_string())
}

/// The scenes of a project, by name. Those that were not saved in the end are left out.
pub fn scenes(project: &Path) -> Vec<String> {
    let files = std::fs::read_dir(project.join("scenes")).into_iter().flatten().flatten();
    let mut all: Vec<String> = files.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".json")?.to_string())).filter(|n| !n.ends_with("-unsaved")).collect();
    all.sort();
    all
}

/// "red-moor" as "Red moor".
pub fn title(name: &str) -> String {
    let mut c = name.chars().map(|c| if c == '-' || c == '_' { ' ' } else { c });
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Without the black window that programs for the command line bring along.
pub fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn said() -> PathBuf {
    home().join("program.log")
}

/// Start the program itself. What it says goes into a file, because it lives on when this one has ended.
pub fn start_engine(project: &Path) -> Result<Child, String> {
    let engine = program("railshot").ok_or("railshot.exe is missing. Install Railshot again to repair it.")?;
    let _ = std::fs::create_dir_all(home());
    let errors = std::fs::File::create(said()).map_or_else(|_| Stdio::null(), Stdio::from);
    let mut c = Command::new(engine);
    c.arg("--root").arg(project).arg("--program").current_dir(project).stdin(Stdio::null()).stdout(Stdio::null()).stderr(errors);
    quiet(&mut c).spawn().map_err(|e| format!("Railshot could not be started: {e}"))
}

fn last_line(said: &str) -> String {
    said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it gave no reason").trim().into()
}

/// What the program said when it stopped by itself.
pub fn why_it_stopped() -> String {
    last_line(&std::fs::read_to_string(said()).unwrap_or_default())
}

/// What a tool said when it stopped.
pub fn last_words(child: &mut Child) -> String {
    let mut said = String::new();
    if let Some(e) = &mut child.stderr {
        let _ = e.take(100_000).read_to_string(&mut said);
    }
    last_line(&said)
}

/// Every engine that runs now, the newest first.
pub fn engines() -> Vec<Entry> {
    let files = std::fs::read_dir(home().join("running")).into_iter().flatten().flatten().map(|f| f.path());
    let mut all: Vec<Entry> = files
        .filter(|f| f.extension().is_some_and(|e| e == "json"))
        .filter(|f| {
            // An engine holds its lock as long as it lives.
            let lock = std::fs::File::options().read(true).write(true).open(f.with_extension("lock"));
            lock.is_ok_and(|l| l.try_lock().is_err())
        })
        .filter_map(|f| serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok())
        .collect();
    all.sort_by_key(|e| std::cmp::Reverse(e.started));
    all
}

/// Ask a running engine for something over its control link.
pub fn ask(port: u16, token: &str, command: &str, longest: Duration) -> Result<Value, String> {
    let lost = |e: std::io::Error| e.to_string();
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(1)).map_err(lost)?;
    stream.set_read_timeout(Some(longest)).map_err(lost)?;
    writeln!(stream, "{}", json!({ "token": token, "command": command, "args": {} })).map_err(lost)?;
    let mut line = String::new();
    BufReader::new(stream.take(16_000_000)).read_line(&mut line).map_err(lost)?;
    let mut answer: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    if answer["ok"] == true { Ok(answer["result"].take()) } else { Err(answer["error"].as_str().unwrap_or("unknown problem").into()) }
}

/// Open a web page or a folder.
pub fn show(what: &str) {
    let program = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    let _ = Command::new(program).arg(what).spawn();
}

/// The person chooses a model. Only on Windows, like the engine.
#[cfg(windows)]
pub fn choose_model() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Import a model").add_filter("Models", &["glb", "gltf", "fbx", "obj", "stl", "json"]).pick_file()
}
#[cfg(windows)]
pub fn choose_folder() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Choose the folder of your project").pick_folder()
}
#[cfg(windows)]
pub fn choose_project() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Open a project").add_filter("Railshot projects", &[crate::project::ENDING]).pick_file()
}
#[cfg(windows)]
pub fn complain(e: &str) {
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Railshot").set_description(e).show();
}
#[cfg(not(windows))]
pub fn choose_model() -> Option<PathBuf> {
    None
}
#[cfg(not(windows))]
pub fn choose_folder() -> Option<PathBuf> {
    None
}
#[cfg(not(windows))]
pub fn choose_project() -> Option<PathBuf> {
    None
}
#[cfg(not(windows))]
pub fn complain(_: &str) {}

/// A note for finding out what went wrong on somebody's PC.
pub fn log(line: &str) {
    let file = home().join("start.log");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::rename(&file, file.with_extension("old.log"));
    }
    let _ = std::fs::create_dir_all(home());
    if let Ok(mut f) = std::fs::File::options().create(true).append(true).open(file) {
        let _ = writeln!(f, "{} {line}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    }
}

/// Only one start window at a time. `None` if there is one already.
pub fn only_one() -> Option<std::fs::File> {
    let _ = std::fs::create_dir_all(home());
    let f = std::fs::File::options().create(true).truncate(false).write(true).read(true).open(home().join("start.lock")).ok()?;
    f.try_lock().ok().map(|()| f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_before_is_known_after_an_update() {
        assert_eq!(had(None), VERSION, "a new installation has nothing to tell");
        let p = std::env::temp_dir().join(format!("railshot-had-{}", std::process::id()));
        assert_eq!(had(Some(&p)), "0.3.1");
        write(&p.join(".railshot").join("examples.json"), r#"{"version":"0.2.0","files":[]}"#).unwrap();
        assert_eq!(had(Some(&p)), "0.2.0");
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn names_are_shown_as_words() {
        assert_eq!(title("fallen-keep-red"), "Fallen keep red");
        assert_eq!(title(""), "");
    }
}

//! Projects as people see them: a folder with a file NAME.railshot in it, which opens the folder with a double click.

use crate::pc;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ENDING: &str = "railshot";
/// How many are remembered.
const MOST: usize = 24;

/// What stands in the file. It only names the project: whatever else belongs to it lies beside the file, so that a file
/// from somebody else can't lead anywhere else on this PC.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct File {
    /// The format, 1 so far.
    railshot: u32,
    name: String,
}

/// The project file of a folder.
pub fn file(folder: &Path) -> Option<PathBuf> {
    let all = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path());
    all.filter(|p| is_one(p)).min()
}

/// Whether this is a project file. The folder .railshot, which every project has for its own notes, is none.
fn is_one(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ENDING)) && p.is_file()
}

fn read(file: &Path) -> Result<File, String> {
    let fail = |e: String| format!("{}: {e}", file.display());
    if std::fs::metadata(file).map_err(|e| fail(e.to_string()))?.len() > 100_000 {
        return Err(fail("this is no project of Railshot".into()));
    }
    let text = std::fs::read_to_string(file).map_err(|e| fail(e.to_string()))?;
    let f: File = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| fail("this is no project of Railshot".into()))?;
    if f.railshot > 1 { Err(fail("a newer Railshot made this project. Update Railshot first".into())) } else { Ok(f) }
}

/// The folder that a person means with a project file, or with the folder itself.
pub fn folder(what: &Path) -> Result<PathBuf, String> {
    let what = std::path::absolute(what).map_err(|e| format!("{}: {e}", what.display()))?;
    if what.is_dir() {
        return Ok(what);
    }
    if !is_one(&what) {
        return Err(format!("{} is no project of Railshot", what.display()));
    }
    read(&what)?;
    let folder = what.parent().ok_or("the project has no folder")?;
    // A lone file, such as one in Downloads, must not turn all that lies around it into a project.
    if !folder.join("scenes").is_dir() {
        return Err(format!("{} is only the file of a project. Its scenes are missing beside it, so get the whole folder of the project", what.display()));
    }
    Ok(folder.into())
}

/// What a person calls it.
pub fn name(folder: &Path) -> String {
    let own = file(folder).and_then(|f| read(&f).ok()).map(|f| f.name).filter(|n| !n.trim().is_empty());
    own.or_else(|| folder.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "Project".into())
}

/// Make the file of a project that has none yet. The folder with the source of Railshot gets none.
pub fn give_file(folder: &Path) -> Result<(), String> {
    if file(folder).is_some() || folder.join("crates").join("engine").is_dir() {
        return Ok(());
    }
    let name = name(folder);
    let file = File { railshot: 1, name: name.clone() };
    pc::write(&folder.join(format!("{name}.{ENDING}")), &serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?)
}

/// A project that was open here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub folder: PathBuf,
    /// The scene that was open last.
    #[serde(default)]
    pub scene: String,
    /// In seconds since 1970.
    #[serde(default)]
    pub time: u64,
}

fn list() -> PathBuf {
    pc::home().join("recent.json")
}

/// The last one first, and only those that are still there.
pub fn recent() -> Vec<Recent> {
    let all: Vec<Recent> = std::fs::read_to_string(list()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    all.into_iter().filter(|r| r.folder.is_dir()).collect()
}

pub fn remember(folder: &Path, scene: &str) {
    let mut all = recent();
    put_first(&mut all, Recent { folder: folder.into(), scene: scene.into(), time: now() });
    if let Err(e) = serde_json::to_string_pretty(&all).map_err(|e| e.to_string()).and_then(|t| pc::write(&list(), &t)) {
        pc::log(&e);
    }
}

fn put_first(all: &mut Vec<Recent>, r: Recent) {
    all.retain(|o| o.folder != r.folder);
    all.insert(0, r);
    all.truncate(MOST);
}

/// The scene that was open in this project the last time, if it is still there.
pub fn last_scene(folder: &Path) -> Option<String> {
    recent().into_iter().find(|r| r.folder == folder).map(|r| r.scene).filter(|s| plain(s) && scene_file(folder, s).is_file())
}

/// A name, and not a way to some other folder.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

fn scene_file(folder: &Path, scene: &str) -> PathBuf {
    folder.join("scenes").join(format!("{scene}.json"))
}

/// When a scene was saved last, in seconds since 1970. 0 if it never was.
pub fn saved(folder: &Path, scene: &str) -> u64 {
    let time = std::fs::metadata(scene_file(folder, scene)).and_then(|m| m.modified());
    time.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// The picture of a scene as it was left the last time. It belongs to this PC and not to the project.
pub fn picture(folder: &Path, scene: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(folder.to_string_lossy().as_bytes());
    h.update([0]);
    h.update(scene.as_bytes());
    let name: String = h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect();
    pc::home().join("pictures").join(format!("scene-{name}.jpg"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// How long ago, in words.
pub fn ago(time: u64, now: u64) -> String {
    let s = now.saturating_sub(time);
    let many = |n: u64, what: &str| format!("{n} {what}{} ago", if n == 1 { "" } else { "s" });
    match s {
        0..=89 => "just now".into(),
        90..=3599 => many((s + 30) / 60, "minute"),
        3600..=86_399 => many(s / 3600, "hour"),
        86_400..=172_799 => "yesterday".into(),
        172_800..=1_209_599 => many(s / 86_400, "day"),
        1_209_600..=5_183_999 => many(s / 604_800, "week"),
        5_184_000..=63_071_999 => many(s / 2_592_000, "month"),
        _ => many(s / 31_536_000, "year"),
    }
}

/// Another program asks the one that is open to open a project. It looks for this all the time it is open.
fn wish() -> PathBuf {
    pc::home().join("open-project.txt")
}
pub fn ask_for(folder: &Path) -> Result<(), String> {
    pc::write(&wish(), &folder.to_string_lossy())
}
pub fn asked_for() -> Option<PathBuf> {
    let text = std::fs::read_to_string(wish()).ok()?;
    let _ = std::fs::remove_file(wish());
    Some(PathBuf::from(text.trim())).filter(|f| f.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("railshot-project-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("scenes")).unwrap();
        p
    }

    #[test]
    fn a_project_gets_one_file_and_opens_by_it() {
        let p = place("Mein Spiel");
        // The folder with notes is no project file, even if its name looks like one.
        std::fs::create_dir(p.join(".railshot")).unwrap();
        std::fs::create_dir(p.join("x.railshot")).unwrap();
        assert!(file(&p).is_none());
        give_file(&p).unwrap();
        let f = file(&p).unwrap();
        assert_eq!(f.file_stem(), p.file_name());
        assert_eq!(folder(&f).unwrap(), p);
        assert_eq!(folder(&p).unwrap(), p);
        // Somebody gives it another name, in the file and for the file.
        std::fs::write(&f, r#"{"railshot":1,"name":"Ember"}"#).unwrap();
        std::fs::rename(&f, p.join("other.railshot")).unwrap();
        give_file(&p).unwrap();
        assert_eq!((name(&p), file(&p).unwrap()), ("Ember".into(), p.join("other.railshot")));
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn files_that_are_none_are_refused() {
        let p = place("odd");
        let f = p.join("a.railshot");
        for text in ["", "{}", "[1]", r#"{"railshot":2,"name":"From the future"}"#] {
            std::fs::write(&f, text).unwrap();
            assert!(folder(&f).is_err(), "{text}");
        }
        std::fs::write(p.join("a.txt"), "{}").unwrap();
        assert!(folder(&p.join("a.txt")).is_err() && folder(&p.join("missing.railshot")).is_err());
        // Anything more in the file is left alone: it can't name a program or another folder.
        std::fs::write(&f, r#"{"railshot":1,"name":"A","scene":"../../x","run":"calc.exe"}"#).unwrap();
        assert_eq!(folder(&f).unwrap(), p);
        // Alone, without a game beside it, it makes no project of the folder it lies in.
        std::fs::remove_dir(p.join("scenes")).unwrap();
        assert!(folder(&f).unwrap_err().contains("whole folder"));
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn the_last_project_comes_first_and_only_once() {
        let r = |f: &str| Recent { folder: f.into(), scene: "a".into(), time: 1 };
        let mut all = vec![r("a"), r("b")];
        put_first(&mut all, r("b"));
        assert_eq!(all, [r("b"), r("a")]);
        (0..40).for_each(|i| put_first(&mut all, r(&i.to_string())));
        assert!(all.len() == MOST && all[0] == r("39"));
        assert!(plain("red-moor") && !plain("../x") && !plain("c:x") && !plain(""));
    }

    #[test]
    fn times_are_said_in_words() {
        for (s, words) in [(5, "just now"), (120, "2 minutes ago"), (3600, "1 hour ago"), (90_000, "yesterday"), (345_600, "4 days ago"), (1_300_000, "2 weeks ago")] {
            assert_eq!(ago(10_000_000, 10_000_000 + s), words);
        }
        assert_eq!(ago(9, 3), "just now");
    }
}

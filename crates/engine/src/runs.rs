//! All engines that run on this PC, whichever project and AI tool they belong to, and how they share it.
//!
//! Every engine writes a small file about itself into `.railshot` in the person's own folder, so that one tray icon
//! can show them all. Taking turns is done with locked files: Windows lets go of them even when a program crashes.

use crate::pc::{self, Load};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// So many engines may draw at the same moment. The others wait some milliseconds.
const DRAWING: usize = 2;
/// While the person needs the PC, no more than this many start.
const LEAST: usize = 2;

/// Milliseconds since 1970.
pub fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Not in AppData, where some programs that start us see a copy of their own.
pub fn home() -> Option<PathBuf> {
    let own = std::env::var_os("RAILSHOT_HOME").map(PathBuf::from);
    own.or_else(|| std::env::home_dir().map(|h| h.join(".railshot")))
}

/// Write beside the file first, so nobody ever reads half of it.
pub fn write(file: &Path, value: &impl Serialize) -> Result<(), String> {
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    let mut result = std::fs::write(&temp, text).and_then(|_| std::fs::rename(&temp, file));
    for _ in 0..20 {
        // Windows refuses while somebody is reading it.
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
        result = std::fs::rename(&temp, file);
    }
    result.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("{}: {e}", file.display())
    })
}

pub fn open_lock(path: &Path) -> Result<File, String> {
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .read(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Take a lock if it is free right now.
pub fn grab(path: &Path) -> Option<File> {
    let f = open_lock(path).ok()?;
    f.try_lock().ok().map(|()| f)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub pid: u32,
    /// The name of the test.
    pub name: String,
    /// What it tries out, in the words of the AI tool.
    pub about: String,
    /// The AI tool that started it.
    pub by: String,
    pub root: PathBuf,
    /// The control link. A benchmark from the command line has none.
    pub port: Option<u16>,
    pub token: String,
    pub started: u64,
    /// Started without a window.
    pub background: bool,
    /// The person has its window open.
    pub open: bool,
    pub playing: bool,
    /// Only here to measure speed from the command line. It has a line of its own, so it takes no place.
    pub measures: bool,
    /// What it waits for before it can start.
    pub waiting: Option<String>,
}

/// This engine in the list of all. It leaves the list when this is dropped.
pub struct Run {
    folder: PathBuf,
    pub entry: Entry,
    lock: Option<File>,
}

impl Run {
    pub fn join(mut entry: Entry) -> Result<Self, String> {
        let folder = home()
            .ok_or("this PC has no folder for its user")?
            .join("running");
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        (entry.pid, entry.started) = (std::process::id(), clock());
        let _ = std::fs::remove_file(folder.join(format!("{}.stop", entry.pid)));
        let lock = open_lock(&folder.join(format!("{}.lock", entry.pid)))?;
        lock.lock().map_err(|e| e.to_string())?;
        let run = Self {
            folder,
            entry,
            lock: Some(lock),
        };
        run.tell()?;
        Ok(run)
    }

    fn file(&self, ending: &str) -> PathBuf {
        self.folder.join(format!("{}.{ending}", self.entry.pid))
    }

    fn tell(&self) -> Result<(), String> {
        write(&self.file("json"), &self.entry)
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Entry)) {
        let before = self.entry.clone();
        change(&mut self.entry);
        if self.entry != before
            && let Err(e) = self.tell()
        {
            eprintln!("{e}");
        }
    }

    /// The person has asked for an end in the tray, while there was no other way to say so.
    pub fn told_to_stop(&self) -> bool {
        self.file("stop").exists()
    }

    /// Wait until fewer engines run than may run at once. First come, first served.
    pub fn wait_for_room(&mut self) -> Result<(), String> {
        let room = self.folder.with_file_name("room.lock");
        loop {
            {
                let lock = open_lock(&room)?;
                lock.lock().map_err(|e| e.to_string())?;
                let all = running();
                let most = most_at_once();
                if first_in_line(&all, &self.entry, most) {
                    self.change(|e| e.waiting = None);
                    return Ok(());
                }
                self.change(|e| {
                    e.waiting = Some(if most == 1 {
                        "Waits until the other test has finished".into()
                    } else {
                        format!("Waits until one of {most} tests has finished")
                    })
                });
            }
            if self.told_to_stop() {
                return Err("stopped by the person at the computer".into());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.file("json"));
        let _ = std::fs::remove_file(self.file("stop"));
        drop(self.lock.take());
        let _ = std::fs::remove_file(self.file("lock"));
    }
}

fn first_in_line(all: &[Entry], me: &Entry, most: usize) -> bool {
    let others = || {
        all.iter()
            .filter(|e| e.background && !e.measures && e.pid != me.pid)
    };
    let running = others().filter(|e| e.waiting.is_none()).count();
    let before = others()
        .filter(|e| e.waiting.is_some() && (e.started, e.pid) < (me.started, me.pid))
        .count();
    running + before < most
}

/// Every engine that runs now, the oldest first. Cleans up after those that crashed.
pub fn running() -> Vec<Entry> {
    let Some(folder) = home().map(|h| h.join("running")) else {
        return vec![];
    };
    let files = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path());
    let mut all: Vec<Entry> = files
        .filter(|f| f.extension().is_some_and(|e| e == "json"))
        .filter_map(|f| {
            let lock = f.with_extension("lock");
            if let Some(free) = grab(&lock) {
                // Its engine is gone.
                let _ = std::fs::remove_file(&f);
                let _ = std::fs::remove_file(f.with_extension("stop"));
                drop(free);
                return None;
            }
            serde_json::from_str(&std::fs::read_to_string(&f).ok()?).ok()
        })
        .collect();
    all.sort_by_key(|e| (e.started, e.pid));
    all
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How many tests may run at once. Chosen to fit the PC if there is none.
    pub at_once: Option<usize>,
}

impl Settings {
    pub fn load() -> Self {
        let text = home().and_then(|h| std::fs::read_to_string(h.join("settings.json")).ok());
        text.and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn save(&self) -> Result<(), String> {
        write(
            &home()
                .ok_or("this PC has no folder for its user")?
                .join("settings.json"),
            self,
        )
    }
    pub fn at_once(&self) -> usize {
        self.at_once.unwrap_or_else(fitting).clamp(1, 16)
    }
}

/// A few for every PC, and more where there is a lot of memory and many cores.
fn fitting() -> usize {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    (pc::memory() as usize / 6).min(cores / 3).clamp(2, 8)
}

fn most_at_once() -> usize {
    let most = Settings::load().at_once();
    if Load::now().is_some_and(|l| l.in_use) {
        most.min(LEAST)
    } else {
        most
    }
}

/// The right to use the graphics card for a moment. Ends when it is dropped.
pub struct Turn(#[expect(dead_code, reason = "the lock ends when this is dropped")] Vec<File>);

fn place(i: usize) -> Option<PathBuf> {
    Some(home()?.join(format!("drawing-{i}.lock")))
}

/// Somebody measures speed, or is about to. Everything else on the graphics card and the processor rests.
pub fn measuring() -> bool {
    let Some(f) = home().and_then(|h| {
        File::options()
            .read(true)
            .write(true)
            .open(h.join("measuring.lock"))
            .ok()
    }) else {
        return false;
    };
    f.try_lock_shared().is_err()
}

/// A turn to draw, if there is one now.
pub fn try_to_draw(in_use: bool) -> Option<Turn> {
    if measuring() {
        return None;
    }
    let turn = (0..if in_use { 1 } else { DRAWING }).find_map(|i| grab(&place(i)?))?;
    // A measurement may have begun in between.
    (!measuring()).then(|| Turn(vec![turn]))
}

pub fn wait_to_draw(in_use: bool, longest: Duration) -> Result<Turn, String> {
    let began = Instant::now();
    loop {
        if let Some(t) = try_to_draw(in_use) {
            return Ok(t);
        }
        if began.elapsed() > longest {
            return Err("other tests have been using the graphics card or measuring speed all this time. Try again".into());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// The way to a measurement: first in line, then everybody else has to finish drawing.
#[derive(Default)]
pub struct Measuring(Vec<File>);

impl Measuring {
    /// Call this again and again until it returns true. The PC is then ours until this is dropped.
    pub fn ready(&mut self) -> bool {
        if self.0.is_empty() {
            self.0
                .extend(home().and_then(|h| grab(&h.join("measuring.lock"))));
        }
        while (1..=DRAWING).contains(&self.0.len()) {
            let Some(f) = place(self.0.len() - 1).and_then(|p| grab(&p)) else {
                return false;
            };
            self.0.push(f);
        }
        !self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, started: u64, waiting: bool) -> Entry {
        Entry {
            pid,
            started,
            background: true,
            waiting: waiting.then(String::new),
            ..Default::default()
        }
    }

    #[test]
    fn the_first_to_come_starts_first() {
        let (a, b, c) = (entry(1, 10, false), entry(2, 20, true), entry(3, 30, true));
        let all = [a.clone(), b.clone(), c.clone()];
        assert!(!first_in_line(&all, &b, 1));
        assert!(first_in_line(&all, &b, 2) && !first_in_line(&all, &c, 2));
        assert!(first_in_line(&all, &c, 3));
        let window = Entry {
            background: false,
            ..a
        };
        assert!(
            first_in_line(&[window, b.clone()], &b, 1),
            "a window of the person takes no place"
        );
    }

    /// One test for all of it, because they share one folder.
    #[test]
    fn engines_are_listed_and_take_turns() {
        let folder = std::env::temp_dir().join(format!("railshot-runs-{}", std::process::id()));
        // SAFETY: no other test reads this name.
        unsafe { std::env::set_var("RAILSHOT_HOME", &folder) };
        let run = Run::join(Entry {
            name: "jump".into(),
            ..Default::default()
        })
        .unwrap();
        // One that crashed: a file, but nobody holds its lock.
        write(&folder.join("running/99.json"), &entry(99, 1, false)).unwrap();
        assert_eq!(
            running()
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["jump"]
        );
        assert!(!folder.join("running/99.json").exists());
        drop(run);
        assert!(running().is_empty());

        assert!(!measuring());
        let (a, b) = (try_to_draw(false).unwrap(), try_to_draw(false).unwrap());
        assert!(try_to_draw(false).is_none(), "only two at a time");
        drop(b);
        assert!(
            try_to_draw(true).is_none(),
            "only one while the person needs the PC"
        );
        let mut m = Measuring::default();
        assert!(
            !m.ready() && measuring() && try_to_draw(false).is_none(),
            "nobody new may draw"
        );
        assert!(!Measuring::default().ready());
        drop(a);
        assert!(m.ready() && try_to_draw(false).is_none());
        drop(m);
        assert!(!measuring() && try_to_draw(false).is_some());
        let _ = std::fs::remove_dir_all(&folder);
    }
}

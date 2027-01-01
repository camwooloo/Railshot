//! Skin list and background reading of the game, with a log of what is being read.
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// `color` and `level` are the paths of the files in the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skin {
    pub name: String,
    pub color: String,
    pub level: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Nothing,
    Now,
    Done,
    Failed,
}

/// Runs the extractor, which is a program of its own, and follows what it says.
pub struct GameReader {
    cache: PathBuf,
    program: Option<PathBuf>,
    log: PathBuf,
    process: Option<Child>,
    /// Of the last read that ended.
    result: Reading,
    lines: Vec<String>,
}

impl GameReader {
    /// `home`: the folder with the extractor, or any folder inside of it. `cache`: where it writes what it reads.
    pub fn new(home: &Path, cache: &Path, log: &str) -> Self {
        let places = [
            "extractor/extractor.exe",
            "tools/extractor/bin/Release/net10.0/extractor.exe",
        ];
        let program = home
            .ancestors()
            .flat_map(|d| places.map(|p| d.join(p)))
            .find(|p| p.exists());
        Self {
            cache: cache.into(),
            program,
            log: cache.join(log),
            process: None,
            result: Reading::Nothing,
            lines: Vec::new(),
        }
    }

    pub fn available(&self) -> bool {
        self.program.is_some()
    }

    /// Where it writes what it reads.
    pub fn cache(&self) -> &Path {
        &self.cache
    }

    /// False if a read is already in progress or if it did not start.
    pub fn start(&mut self, args: &[&str]) -> bool {
        let Some(program) = self.program.as_ref().filter(|_| self.process.is_none()) else {
            return false;
        };
        let begin = || -> io::Result<Child> {
            let log = File::create(&self.log)?;
            let mut c = Command::new(program);
            c.args(args)
                .stdin(Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const NO_WINDOW: u32 = 0x0800_0000;
                const BELOW_NORMAL: u32 = 0x4000;
                c.creation_flags(NO_WINDOW | BELOW_NORMAL);
            }
            c.spawn()
        };
        let Ok(process) = begin() else { return false };
        self.process = Some(process);
        self.lines.clear();
        self.result = Reading::Nothing;
        true
    }

    /// Ends the read, only of the extractor that this started; what was already saved stays.
    pub fn stop(&mut self) {
        if let Some(mut p) = self.process.take() {
            let _ = p.kill();
            let _ = p.wait();
        }
    }

    pub fn check(&mut self) -> Reading {
        let Some(p) = &mut self.process else {
            return Reading::Nothing;
        };
        let ended = p.try_wait();
        // after asking: what it said last is already there when it ended
        self.read_log();
        self.result = match ended {
            Ok(None) => return Reading::Now,
            Ok(Some(s)) if s.success() => Reading::Done,
            _ => Reading::Failed,
        };
        self.process = None;
        self.result
    }

    fn read_log(&mut self) {
        let text = fs::read(&self.log).unwrap_or_default();
        self.lines = String::from_utf8_lossy(&text)
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect();
    }

    pub fn log(&self) -> &[String] {
        &self.lines
    }

    /// Of the last read that ended, as `check` gives it.
    pub fn result(&self) -> Reading {
        self.result
    }

    /// What the log says went wrong: the first line of an exception says what, and the others where. Without one, the last thing it said.
    pub fn failure(&self) -> String {
        let after = |l: &str| l.split_once(": ").map(|p| p.1.to_owned());
        let thrown = self
            .lines
            .iter()
            .filter(|l| l.starts_with("Unhandled exception."))
            .filter_map(|l| after(l))
            .next_back();
        thrown.unwrap_or_else(|| {
            let last = self.lines.last().map_or("", String::as_str);
            split_moment(last).map_or(last, |p| p.1).to_owned()
        })
    }
}

impl Drop for GameReader {
    fn drop(&mut self) {
        self.stop();
    }
}

/// "[00:12] what happens": the moment, with the space after it, and the rest.
fn split_moment(l: &str) -> Option<(&str, &str)> {
    l.starts_with('[')
        .then(|| l.find("] "))
        .flatten()
        .map(|k| l.split_at(k + 2))
}

/// The log file keeps the extractor's full messages. The screen shows the step and, from the detail, only game names and paths; the
/// notices stay in the file.
const STEPS: &[&str] = &[
    "Check the .env file",
    "Opening the game packages",
    "Moving water",
    "Charm animation this skin does not have",
    "Animation read",
    "Weapon ready",
    "Weapon bullets",
    "Init bank read",
    "Bot ready",
    "Glows read",
    "Hitboxes read",
    "Action layer",
    "Skin layers",
    "Permanent effect loop",
    "Kill flash",
    "Collision and spawns",
    "Distance curve",
    "Sight effect",
    "Effect hidden while aiming",
    "Effect spawned by script",
    "Effects read",
    "Grip",
    "Weapon attachment",
    "Heats up while firing",
    "Skin states",
    "FAILED to read the lighting",
    "FAILED to read the sublevel",
    "Left out",
    "Impacts ready",
    "Reading the map lighting",
    "Reading the fog",
    "Reading the color grading",
    "Reading the scenery",
    "Reading materials and textures",
    "Reading the reflections",
    "Reading the sun",
    "Skin list ready",
    "Map ready",
    "Audio markers",
    "Action material",
    "Weapon material",
    "Random material on equip and kill",
    "Material changed by script",
    "Music meter",
    "Animated sight",
    "Model read",
    "Change with kills",
    "Music read",
    "Running number",
    "Weapon numbers read",
    "Bone matched to the model",
    "Packages open",
    "Extra part attached to",
    "Part read",
    "Spinning part",
    "Part shown only with ",
    "Part shown only during an action",
    "Loose part",
    "Skin character",
    "Reticle read",
    "Animation pace",
    "Kill sound",
    "Effect sound",
    "Sound read",
    "Looping sound",
    "Contact shadows",
    "State sounds",
    "Sublevel of another mode, not read",
    "Surfaces",
    "Light textures",
    "Material change during an action",
    "Variant stored on the player",
    "Skin voice",
];

/// Nothing when it is not meant to be shown.
pub fn screen_log_line(l: &str) -> Option<String> {
    let (moment, rest) = split_moment(l)?;
    let step = STEPS
        .iter()
        .filter(|s| rest.starts_with(**s))
        .max_by_key(|s| s.len())?;
    let said = match *step {
        "Check the .env file" => "Check the key and the mappings in the .env file",
        s => s,
    };
    let detail = &rest[step.len()..];
    let detail = detail.strip_prefix(": ").unwrap_or(detail);
    let detail = detail.split([' ', ',', ':', ';']).next().unwrap_or("");
    let is_name = detail.len() > 4 && detail.contains(['_', '/']);
    Some(if is_name {
        format!("{moment}{said}: {detail}")
    } else {
        format!("{moment}{said}")
    })
}

/// Progress of the extraction of all skins, taken from the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: i32,
    pub total: i32,
    pub failures: i32,
    pub seconds: i32,
    pub name: String,
}

pub fn progress(log: &[String]) -> Option<Progress> {
    log.iter().rev().find_map(|l| {
        let mut rest = l.strip_prefix("PROGRESS")?;
        let mut number = || {
            let from = rest.trim_start();
            let (n, after) = from.split_at(from.find(' ').unwrap_or(from.len()));
            rest = after;
            n.parse().ok()
        };
        Some(Progress {
            done: number()?,
            total: number()?,
            failures: number()?,
            seconds: number()?,
            name: rest.trim_start().to_owned(),
        })
    })
}

/// One skin for each line: its name, color and level, with tabs between them.
pub fn load_skins(file: &Path) -> Vec<Skin> {
    let text = fs::read(file).unwrap_or_default();
    let skin = |l: &str| {
        let mut parts = l.splitn(3, '\t').map(str::to_owned);
        Some(Skin {
            name: parts.next()?,
            color: parts.next()?,
            level: parts.next()?,
        })
    };
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(skin)
        .collect()
}

/// Deletes every skin file already read, of weapons and knives: how many went and how many could not.
pub fn delete_skins(cache: &Path) -> (usize, usize) {
    let files = fs::read_dir(cache.join("skins")).into_iter().flatten();
    let files: Vec<_> = files
        .flatten()
        .map(|f| f.path())
        .filter(|f| f.extension().is_some_and(|e| e == "weapon"))
        .collect();
    let mut failed = 0;
    for f in &files {
        failed += usize::from(fs::remove_file(f).is_err());
        let mut version = f.clone().into_os_string();
        version.push(".version");
        let _ = fs::remove_file(version);
    }
    (files.len() - failed, failed)
}

pub fn skin_file(cache: &Path, s: &Skin) -> PathBuf {
    let name = s.color.rsplit('/').next().unwrap_or("");
    cache.join("skins").join(format!("{name}.weapon"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_only_shows_steps_and_names() {
        let shown = |l| screen_log_line(l).unwrap_or_default();
        assert_eq!(
            shown("[00:01] Model read: Gun_Body, 12 parts"),
            "[00:01] Model read: Gun_Body"
        );
        assert_eq!(shown("[00:01] Model read: 12"), "[00:01] Model read");
        assert_eq!(
            shown("[00:02] Check the .env file now"),
            "[00:02] Check the key and the mappings in the .env file"
        );
        assert_eq!(shown("[00:03] something else"), "");
        assert_eq!(shown("Model read"), "");
    }

    #[test]
    fn the_last_progress_counts() {
        let log = [
            "PROGRESS 1 9 0 -1 First one",
            "PROGRESS 2 9 1 40 Second one",
            "PROGRESS x",
        ];
        let p = progress(&log.map(str::to_owned)).unwrap();
        assert_eq!((p.done, p.total, p.failures, p.seconds), (2, 9, 1, 40));
        assert_eq!(p.name, "Second one");
    }

    #[test]
    fn skins_are_listed_and_deleted() {
        let d = std::env::temp_dir().join(format!("skins-{}", std::process::id()));
        fs::create_dir_all(d.join("skins")).unwrap();
        fs::write(
            d.join("list"),
            "One\tA/B/Red\tA/L\r\nbroken\tline\nTwo\tC\tD\tE\n",
        )
        .unwrap();
        let all = load_skins(&d.join("list"));
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].level.as_str(), all[1].level.as_str()),
            ("A/L", "D\tE")
        );
        let file = skin_file(&d, &all[0]);
        assert_eq!(file, d.join("skins").join("Red.weapon"));
        fs::write(&file, "").unwrap();
        fs::write(d.join("skins/Red.weapon.version"), "").unwrap();
        assert_eq!(delete_skins(&d), (1, 0));
        assert_eq!(fs::read_dir(d.join("skins")).unwrap().count(), 0);
        fs::remove_dir_all(d).unwrap();
    }
}

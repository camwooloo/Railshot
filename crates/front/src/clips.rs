//! Short clips that show what AI tools have changed in a project.
//!
//! The engine makes them, see `clips.rs` there. Each is a folder `.railshot/clips/NAME` with `clip.json`, which is written
//! last, small pictures `000.jpg` and so on for showing it without a video player, and `clip.mp4` for passing it on.

use crate::pc;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How many of the small pictures there are in a second, and their size.
pub const RATE: u32 = 12;
pub const SIZE: (u32, u32) = (480, 270);
pub const VIDEO: &str = "clip.mp4";
const ABOUT: &str = "clip.json";

/// What `clip.json` says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    /// What is new, in plain words.
    pub title: String,
    /// The file of the scene, without its ending, and its name.
    pub scene: String,
    pub scene_name: String,
    /// The AI tool that made the change.
    pub by: String,
    /// Milliseconds since 1970.
    pub made: u64,
    /// The person has seen it.
    pub seen: bool,
    pub seconds: f32,
    pub frames: u32,
    /// It begins with how things were before.
    pub before: bool,
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub folder: PathBuf,
    pub about: About,
    /// Missing where the PC has nothing that can write one.
    pub video: Option<PathBuf>,
}

pub fn folder(project: &Path) -> PathBuf {
    project.join(".railshot").join("clips")
}

/// The finished clips of a project, the newest first. Those that are still being made are left out.
pub fn list(project: &Path) -> Vec<Clip> {
    let folders = std::fs::read_dir(folder(project)).into_iter().flatten().flatten().map(|f| f.path());
    let mut all: Vec<Clip> = folders.filter_map(|f| open(&f)).collect();
    all.sort_by(|a, b| (b.about.made, &b.folder).cmp(&(a.about.made, &a.folder)));
    all
}

pub fn open(folder: &Path) -> Option<Clip> {
    let about = serde_json::from_str(&std::fs::read_to_string(folder.join(ABOUT)).ok()?).ok()?;
    let video = Some(folder.join(VIDEO)).filter(|v| v.is_file());
    Some(Clip { folder: folder.into(), about, video })
}

/// Where a small picture lies, counted from 0.
pub fn picture(folder: &Path, i: u32) -> PathBuf {
    folder.join(format!("{i:03}.jpg"))
}

impl Clip {
    /// One of the small pictures, as a JPEG file.
    pub fn frame(&self, i: u32) -> Option<Vec<u8>> {
        std::fs::read(picture(&self.folder, i)).ok()
    }
    /// Which of them belongs to this time. It starts again after its end.
    pub fn at(&self, seconds: f64) -> u32 {
        (seconds.max(0.0) * RATE as f64) as u32 % self.about.frames.max(1)
    }
    /// The one that shows best what it is about, for a picture that stands still.
    pub fn best(&self) -> u32 {
        self.about.frames.saturating_sub(1) * 3 / 4
    }
    pub fn mark_seen(&mut self) -> Result<(), String> {
        if self.about.seen {
            return Ok(());
        }
        self.about.seen = true;
        self.write()
    }
    /// The engine calls this when everything else is there.
    pub fn write(&self) -> Result<(), String> {
        pc::write(&self.folder.join(ABOUT), &serde_json::to_string_pretty(&self.about).map_err(|e| e.to_string())?)
    }
    pub fn delete(&self) -> Result<(), String> {
        // First this, so that nobody finds half of a clip.
        let _ = std::fs::remove_file(self.folder.join(ABOUT));
        std::fs::remove_dir_all(&self.folder).map_err(|e| format!("{}: {e}", self.folder.display()))
    }
    fn bytes(&self) -> u64 {
        std::fs::read_dir(&self.folder).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()
    }
}

/// Delete the oldest clips until all together take no more than this. The newest always stays.
pub fn tidy(project: &Path, megabytes: u32) {
    let mut used = 0;
    for (i, c) in list(project).iter().enumerate() {
        used += c.bytes();
        if i > 0 && used > megabytes as u64 * 1_000_000 {
            let _ = c.delete();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_make_room() {
        let project = std::env::temp_dir().join(format!("railshot-clips-{}", std::process::id()));
        for i in 0..4u64 {
            let f = folder(&project).join(format!("c{i}"));
            std::fs::create_dir_all(&f).unwrap();
            std::fs::write(picture(&f, 0), vec![0; 600_000]).unwrap();
            if i < 3 {
                Clip { folder: f, about: About { made: i, frames: 24, ..Default::default() }, video: None }.write().unwrap();
            }
        }
        let made = || list(&project).iter().map(|c| c.about.made).collect::<Vec<_>>();
        assert_eq!(made(), [2, 1, 0], "the newest first, and none that isn't finished");
        let mut c = list(&project).remove(0);
        assert_eq!((c.at(0.5), c.at(2.5), c.frame(0).map(|f| f.len()), c.frame(1)), (6, 6, Some(600_000), None));
        c.mark_seen().unwrap();
        assert!(list(&project)[0].about.seen && !list(&project)[1].about.seen);
        tidy(&project, 2);
        assert_eq!(made(), [2, 1, 0]);
        tidy(&project, 1);
        assert_eq!(made(), [2]);
        tidy(&project, 0);
        assert_eq!(made(), [2], "the newest stays");
        assert!(folder(&project).join("c3").exists(), "one that is being made is left alone");
        std::fs::remove_dir_all(&project).unwrap();
    }
}

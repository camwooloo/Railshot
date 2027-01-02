//! Everything the tactical shooter reads, made by ourselves: our own weapons in a data folder like that of ValEngine. It is written the
//! first time somebody plays without ValEngine's folder, and then kept.

use super::arms::{GUNS, KNIFE, PICTURE, crowd, hits, is_painted, numbers, weapon};
use super::own::Painter;
use crate::scene::Material;
use crate::studio::{self, mix, piece::Piece};
use image::RgbaImage;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Raise it when anything in these files changes, so that they are made again.
const VERSION: u32 = 3;
/// It is written last: with it, everything is there.
const LAST: &str = "WeaponStats.txt";
/// The marks of bullets, and with them everything that is heard of a surface.
const HITS: &str = "Impacts.fx";

/// A ready sound in some versions, as the shooter plays it.
fn heard(name: &str, versions: u32) -> Result<Vec<Vec<i16>>, String> {
    let piece: Arc<Piece> = Arc::new(studio::load(Path::new(""), name)?);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let one = |version| {
        let done = mix::render(&piece, version, &mix::Samples::default(), threads);
        done.data
            .iter()
            .flatten()
            .map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect()
    };
    Ok((0..versions).map(one).collect())
}

/// The numbers of all guns as a table, for what the bots hold and what the shop shows.
fn table() -> String {
    let mut t = String::from("TRN1\n");
    for g in &GUNS {
        for (name, all) in numbers(g) {
            let _ = write!(t, "{} {name}", g.name);
            all.iter().for_each(|v| _ = write!(t, " {v}"));
            t.push('\n');
        }
    }
    t
}

type Painted = HashMap<(Material, u32), [RgbaImage; 2]>;

/// The work of making the folder, on threads of its own.
pub struct Work {
    thread: Option<JoinHandle<Result<(), String>>>,
    done: Arc<AtomicUsize>,
}

fn place(own: &Path) -> PathBuf {
    own.join("shooter").join(format!("weapons-{VERSION}"))
}

/// The folder with our own weapons and bots, inside of `own`, if it was made already.
pub fn ready(own: &Path) -> Option<PathBuf> {
    Some(place(own)).filter(|p| p.join(LAST).is_file())
}

/// Every file with the name that it gets, apart from the last one.
fn files() -> Vec<String> {
    let weapons = GUNS
        .iter()
        .map(|g| g.name)
        .chain([KNIFE])
        .map(|n| format!("{n}.weapon"));
    // What takes longest comes first.
    ["Bot.bot".to_string()]
        .into_iter()
        .chain(crowd::CREW.iter().map(|c| format!("agents/{}.agent", c.1)))
        .chain(weapons)
        .chain([HITS.to_string()])
        .collect()
}

impl Work {
    /// Only the painting needs the graphics card, and it is done at once.
    pub fn start(own: &Path, painter: Painter) -> Self {
        let all = Material::ALL
            .into_iter()
            .filter(|m| is_painted(*m))
            .map(|m| ((m, PICTURE), painter(m, PICTURE)));
        let (painted, own, done): (Painted, _, _) = (
            all.collect(),
            own.to_path_buf(),
            Arc::<AtomicUsize>::default(),
        );
        let count = done.clone();
        Self {
            thread: Some(std::thread::spawn(move || make(&own, &painted, &count))),
            done,
        }
    }
    /// How many files there are, and how many there will be.
    pub fn so_far(&self) -> (usize, usize) {
        (self.done.load(Ordering::Relaxed), files().len())
    }
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
    /// Waits for the end of it.
    pub fn end(mut self) -> Result<(), String> {
        self.thread.take().map_or(Ok(()), |t| {
            t.join()
                .unwrap_or_else(|_| Err("our own weapons could not be made".into()))
        })
    }
}

fn make(own: &Path, painted: &Painted, done: &AtomicUsize) -> Result<(), String> {
    let to = place(own);
    // Those of an older version are of no use any more.
    for old in 1..VERSION {
        let _ = std::fs::remove_dir_all(own.join("shooter").join(format!("weapons-{old}")));
    }
    for folder in ["agents", "surfaces"] {
        std::fs::create_dir_all(to.join(folder)).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    let save = |name: &str, bytes: &[u8]| {
        valengine::files::save(&to.join(name), bytes)
            .map_err(|e| format!("{name} could not be written: {e}"))
    };
    let sounds: Mutex<HashMap<String, Vec<Vec<i16>>>> = Mutex::default();
    let (files, next) = (files(), AtomicUsize::new(0));
    let one = |file: &str| -> Result<(), String> {
        let paint = |m: Material, size: u32| {
            painted
                .get(&(m, size))
                .cloned()
                .unwrap_or_else(|| [RgbaImage::new(4, 4), RgbaImage::new(4, 4)])
        };
        let sound = |name: &str, versions: u32| {
            let known = || {
                sounds
                    .lock()
                    .ok()?
                    .get(name)
                    .filter(|s| s.len() >= versions as usize)
                    .cloned()
            };
            if let Some(s) = known() {
                return Ok(s);
            }
            let s = heard(name, versions)?;
            if let Ok(mut all) = sounds.lock() {
                all.insert(name.into(), s.clone());
            }
            Ok(s)
        };
        if file == "Bot.bot" {
            save(file, &crowd::bots(&paint, &sound)?)
        } else if file == HITS {
            for (name, bytes) in hits::surfaces(&sound)? {
                save(&format!("surfaces/{name}"), &bytes)?;
            }
            save(file, &hits::impacts())
        } else if let Some(name) = file
            .strip_prefix("agents/")
            .and_then(|f| f.strip_suffix(".agent"))
        {
            save(file, &crowd::agent(name)?)
        } else {
            let name = file.trim_end_matches(".weapon");
            // No skins yet, but the list is asked for.
            save(&format!("{name}.skins"), b"")?;
            save(file, &weapon(name, &paint, &sound)?)
        }
    };
    let worker = || -> Result<(), String> {
        while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            one(f)?;
            done.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    };
    // One is left for the program itself. More than six would only need more memory.
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get().saturating_sub(1))
        .clamp(1, 6);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(worker)).collect();
        all.into_iter().try_for_each(|t| {
            t.join()
                .unwrap_or_else(|_| Err("our own weapons could not be made".into()))
        })
    })?;
    let list: String = crowd::CREW
        .iter()
        .map(|(name, file)| format!("{name}\t{file}\n"))
        .collect();
    save("agents/list.txt", list.as_bytes())?;
    save(LAST, table().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use valengine::weapons::stats::stats_of;

    #[test]
    fn the_numbers_of_every_gun_can_be_read() {
        let all = stats_of(&table()).unwrap();
        assert_eq!(all.len(), GUNS.len());
        for g in &GUNS {
            let n = &all[g.name];
            assert_eq!(n.magazine, i32::from(g.rounds), "{}", g.name);
            assert_eq!(n.zoom.len(), g.zoom.len());
        }
    }

    #[test]
    fn every_weapon_can_be_made() {
        let plain = |_: Material, _: u32| [RgbaImage::new(4, 4), RgbaImage::new(4, 4)];
        let quiet = |_: &str, n: u32| Ok(vec![vec![0; 64]; n as usize]);
        for name in GUNS.iter().map(|g| g.name).chain([KNIFE]) {
            let b = weapon(name, &plain, &quiet).unwrap();
            assert!(b.len() > 100_000, "{name}: {}", b.len());
        }
    }

    /// Everybody gets a body, and the bots a skeleton with every movement that they are asked for.
    #[test]
    fn bots_can_do_everything_they_are_asked_for() {
        let plain = |_: Material, _: u32| [RgbaImage::new(4, 4), RgbaImage::new(4, 4)];
        let quiet = |_: &str, n: u32| Ok(vec![vec![0; 64]; n as usize]);
        let b = crowd::bots(&plain, &quiet).unwrap();
        let has = |name: &str| b.windows(name.len()).any(|w| w == name.as_bytes());
        for name in [
            "Idle_LB",
            "RunN_LB",
            "CrouchWalkSW_LB",
            "Death_Head_Back",
            "RifleReload_UB",
            "SniperZoomedCrouchAimNE_UB",
            "PistolFireAdd",
            "JumpLandAdd",
        ] {
            assert!(has(name), "{name}");
        }
        assert!(crowd::agent("medic").unwrap().len() > 1_000_000);
    }
}

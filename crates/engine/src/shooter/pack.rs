//! Everything the tactical shooter reads, made by ourselves: our own weapons in a data folder like that of ValEngine. It is written the
//! first time somebody plays without ValEngine's folder, and then kept.

use super::arms::worn::dressed;
use super::arms::{GUNS, KNIFE, PICTURE, crowd, hits, is_painted, numbers, weapon};
use super::display::{display, icons};
use super::own::Painter;
use crate::arms::skin::Skin;
use crate::kept::Store;
use crate::scene::Material;
use crate::studio::{self, mix, piece::Piece};
use image::RgbaImage;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Raise it when anything in these files changes, so that they are made again.
const VERSION: u32 = 12;
const ABILITIES: &str = valengine::abilities::own_view::FILE;
/// It is written last: with it, everything is there.
const LAST: &str = "WeaponStats.txt";
/// The marks of bullets, and with them everything that is heard of a surface.
const HITS: &str = "Impacts.fx";
/// Everything that is drawn over the picture, with the sounds of the menus.
const DISPLAY: &str = "Game.hud";

/// A ready sound in some versions, as the shooter plays it.
fn heard(folder: &Path, name: &str, versions: u32) -> Result<Vec<Vec<i16>>, String> {
    let piece: Arc<Piece> = Arc::new(studio::load(folder, name)?);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let one = |version| {
        let done = mix::render(&piece, version, &mix::Samples::default(), threads);
        done.data.iter().flatten().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect()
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

fn all_painted(painter: Painter) -> Painted {
    Material::ALL.into_iter().filter(|m| is_painted(*m)).map(|m| ((m, PICTURE), painter(m, PICTURE))).collect()
}
fn paint_from(all: &Painted, m: Material, size: u32) -> [RgbaImage; 2] {
    all.get(&(m, size)).cloned().unwrap_or_else(|| [RgbaImage::new(4, 4), RgbaImage::new(4, 4)])
}

/// Our skins on our weapons. Their files would take gigabytes, so each is made when somebody puts it on.
struct Skins {
    root: PathBuf,
    painted: Painted,
}

/// Between the weapon and the skin in the name of such a file.
const WITH: &str = "--";

/// The names of all skins that the shooter can show: the ready ones and those of the project.
pub fn skins(root: &Path) -> Vec<String> {
    let mut all = Store::<Skin>::open(root).names();
    all.sort();
    all
}
/// How the shooter calls one of them on a weapon.
pub fn skin_called(weapon: &str, skin: &str) -> String {
    format!("railshot/{weapon}{WITH}{skin}")
}

impl Skins {
    fn of(&self, file: &Path) -> Option<(&'static str, String)> {
        if file.parent()?.file_name()? != "skins" || file.extension()? != "weapon" {
            return None;
        }
        let (weapon, skin) = file.file_stem()?.to_str()?.split_once(WITH)?;
        let weapon = GUNS.iter().map(|g| g.name).chain([KNIFE]).find(|n| *n == weapon)?;
        // Others have further grips in files of their own.
        (!skin.contains('~')).then(|| (weapon, skin.to_string()))
    }
}

impl valengine::make::Maker for Skins {
    fn has(&self, file: &Path) -> bool {
        self.of(file).is_some_and(|(_, skin)| crate::kept::load::<Skin>(&self.root, &skin).is_ok())
    }
    fn make(&self, file: &Path) -> Result<Vec<u8>, String> {
        let (weapon, skin) = self.of(file).ok_or("this is no skin of ours")?;
        let sounds = self.root.join("sounds");
        dressed(weapon, &skin, &self.root, &|m, size| paint_from(&self.painted, m, size), &|name, versions| heard(&sounds, name, versions))
    }
}

/// Lets the shooter wear our skins. `data`: the folder with our weapons, `root`: the project.
pub fn lend_skins(data: &Path, root: &Path, painter: Painter) -> Result<(), String> {
    let all = skins(root);
    for weapon in GUNS.iter().map(|g| g.name).chain([KNIFE]) {
        let list: String = all.iter().map(|s| format!("{}\t{}\t-\n", crate::editor::widgets::spoken(s), skin_called(weapon, s))).collect();
        let file = data.join(format!("{weapon}.skins"));
        if std::fs::read(&file).ok().as_deref() != Some(list.as_bytes()) {
            valengine::files::save(&file, list.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    draw_skins(data, root, all);
    valengine::render::living::use_patterns(include_str!("../shaders/living.wgsl"));
    valengine::make::use_maker(Some(Arc::new(Skins { root: root.into(), painted: all_painted(painter) })));
    Ok(())
}

/// The pictures of all skins for the collection, one weapon after the other on a thread of its own, as nobody has to wait for them. Only what changed.
fn draw_skins(data: &Path, root: &Path, all: Vec<String>) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let (folder, root) = (data.join("icons"), root.to_path_buf());
    std::thread::spawn(move || {
        let mut hash = std::hash::DefaultHasher::new();
        for s in &all {
            (s, std::fs::read(root.join("skins").join(format!("{s}.json"))).ok()).hash(&mut hash);
        }
        let now = format!("{:x}", hash.finish());
        for (name, arm) in all_weapons() {
            let stamp = folder.join(format!("{name}.txt"));
            if std::fs::read_to_string(&stamp).is_ok_and(|t| t == now) {
                continue;
            }
            let done = valengine::files::save(&folder.join(format!("{name}.icons")), &icons(name, arm, &all, &root)).and_then(|_| valengine::files::save(&stamp, now.as_bytes()));
            if let Err(e) = done {
                eprintln!("the pictures of the skins could not be written: {e}");
                break;
            }
        }
        BUSY.store(false, Ordering::Release);
    });
}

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

/// Each with the name of its model.
fn all_weapons() -> impl Iterator<Item = (&'static str, &'static str)> {
    GUNS.iter().map(|g| (g.name, g.arm)).chain([(KNIFE, "knife")])
}

/// Every file with the name that it gets, apart from the last one.
fn files() -> Vec<String> {
    let weapons = GUNS.iter().map(|g| g.name).chain([KNIFE]).map(|n| format!("{n}.weapon"));
    // What takes longest comes first.
    ["Bot.bot".to_string()].into_iter().chain(crowd::CREW.iter().map(|c| format!("agents/{}.agent", c.1))).chain(weapons).chain([DISPLAY.to_string(), HITS.to_string(), ABILITIES.to_string()]).collect()
}

impl Work {
    /// Only the painting needs the graphics card, and it is done at once.
    pub fn start(own: &Path, painter: Painter) -> Self {
        let (painted, own, done) = (all_painted(painter), own.to_path_buf(), Arc::<AtomicUsize>::default());
        let count = done.clone();
        Self { thread: Some(std::thread::spawn(move || make(&own, &painted, &count))), done }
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
        self.thread.take().map_or(Ok(()), |t| t.join().unwrap_or_else(|_| Err("our own weapons could not be made".into())))
    }
}

fn make(own: &Path, painted: &Painted, done: &AtomicUsize) -> Result<(), String> {
    let to = place(own);
    // Those of an older version are of no use any more.
    for old in 1..VERSION {
        let _ = std::fs::remove_dir_all(own.join("shooter").join(format!("weapons-{old}")));
    }
    for folder in ["agents", "surfaces", "icons"] {
        std::fs::create_dir_all(to.join(folder)).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    let save = |name: &str, bytes: &[u8]| valengine::files::save(&to.join(name), bytes).map_err(|e| format!("{name} could not be written: {e}"));
    let sounds: Mutex<HashMap<String, Vec<Vec<i16>>>> = Mutex::default();
    let (files, next) = (files(), AtomicUsize::new(0));
    let one = |file: &str| -> Result<(), String> {
        let paint = |m: Material, size: u32| paint_from(painted, m, size);
        let sound = |name: &str, versions: u32| {
            let known = || sounds.lock().ok()?.get(name).filter(|s| s.len() >= versions as usize).cloned();
            if let Some(s) = known() {
                return Ok(s);
            }
            let s = heard(Path::new(""), name, versions)?;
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
        } else if file == ABILITIES {
            save(file, &hits::abilities(&sound)?)
        } else if file == DISPLAY {
            save(file, &display(&sound)?)
        } else if let Some(name) = file.strip_prefix("agents/").and_then(|f| f.strip_suffix(".agent")) {
            save(file, &crowd::agent(name)?)
        } else {
            let name = file.trim_end_matches(".weapon");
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
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 6);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(worker)).collect();
        all.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("our own weapons could not be made".into())))
    })?;
    let list: String = crowd::CREW.iter().map(|(name, file)| format!("{name}\t{file}\n")).collect();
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
        for name in ["Idle_LB", "RunN_LB", "CrouchWalkSW_LB", "Death_Head_Back", "RifleReload_UB", "SniperZoomedCrouchAimNE_UB", "PistolFireAdd", "JumpLandAdd"] {
            assert!(has(name), "{name}");
        }
        assert!(crowd::agent("medic").unwrap().len() > 1_000_000);
    }
}

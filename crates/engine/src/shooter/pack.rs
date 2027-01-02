//! Everything the tactical shooter reads, made by ourselves: our own weapons in a data folder like that of ValEngine. It is written the
//! first time somebody plays without ValEngine's folder, and then kept.

use super::arms::{GUNS, KNIFE, numbers, weapon};
use super::own::Painter;
use crate::scene::Material;
use crate::studio::{self, mix, piece::Piece};
use image::RgbaImage;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Raise it when anything in these files changes, so that they are made again.
const VERSION: u32 = 1;
/// It is written last: with it, everything is there.
const LAST: &str = "WeaponStats.txt";

/// A ready sound in some versions, as the shooter plays it.
fn heard(name: &str, versions: u32) -> Result<Vec<Vec<i16>>, String> {
    let piece: Arc<Piece> = Arc::new(studio::load(Path::new(""), name)?);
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

/// The folder with our own weapons, inside of `own`. Made if it isn't there yet.
pub fn folder(own: &Path, painter: Painter) -> Result<PathBuf, String> {
    let to = own.join("shooter").join(format!("weapons-{VERSION}"));
    if to.join(LAST).is_file() {
        return Ok(to);
    }
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    let known: RefCell<HashMap<(Material, u32), [RgbaImage; 2]>> = RefCell::default();
    let once = |m: Material, size: u32| known.borrow_mut().entry((m, size)).or_insert_with(|| painter(m, size)).clone();
    let sounds: RefCell<HashMap<String, Vec<Vec<i16>>>> = RefCell::default();
    let sound = |name: &str, versions: u32| {
        if let Some(s) = sounds.borrow().get(name) {
            return Ok(s.clone());
        }
        let s = heard(name, versions)?;
        sounds.borrow_mut().insert(name.into(), s.clone());
        Ok(s)
    };
    let save = |name: &str, bytes: &[u8]| valengine::files::save(&to.join(name), bytes).map_err(|e| format!("{name} could not be written: {e}"));
    for name in GUNS.iter().map(|g| g.name).chain([KNIFE]) {
        save(&format!("{name}.weapon"), &weapon(name, &once, &sound)?)?;
        // No skins yet, but the list is asked for.
        save(&format!("{name}.skins"), b"")?;
    }
    save(LAST, table().as_bytes())?;
    Ok(to)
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
}

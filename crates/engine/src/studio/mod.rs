//! The studio: music and sound effects made of notes, instruments and effects, all worked out by the engine.
//! Nothing is recorded, so there are no licences to mind and a piece is a small text file.
//!
//! A piece in the project's `sounds` folder (`sounds/NAME.json`) plays by its name like any other sound. It is turned
//! into finished sound once, before it is needed, so playing it costs a game no more than a sound file does.

mod board;
pub mod desk;
pub mod drums;
mod dsp;
pub mod effects;
mod force;
pub mod guide;
pub mod live;
pub mod maker;
pub mod measure;
pub mod mix;
pub mod panel;
pub mod patch;
pub mod piece;
pub mod presets;
pub mod tools;
mod voice;

pub use dsp::{RATE, to_db};
use piece::Piece;
use serde_json::{Value, json};
use std::path::Path;

pub struct Ready {
    pub name: &'static str,
    source: &'static str,
}

macro_rules! ready {
    ($($name:literal),* $(,)?) => { &[$(Ready { name: $name, source: include_str!(concat!("pieces/", $name, ".json")) }),*] };
}

/// Pieces that come with the engine. One of the project's own with the same name takes the place of one.
pub const READY: &[Ready] = ready!("bullet-dirt", "bullet-wood", "boots-grass", "boots-metal", "boots-stone", "boots-wood", "boots-land-grass", "boots-land-metal", "boots-land-stone", "boots-land-wood", "boots-jump", "bullet-hit", "bullet-metal", "charge-beep", "charge-set", "charge-stopped", "dash", "dry-click", "ember-ruins", "explosion", "fire-burst", "flash-burst", "head-hit", "heavy-impact", "hit-mark", "knife-swing", "knock-out", "level-up", "magic-blast", "magic-charge", "pickup", "portal", "quiet-village", "reload-bolt", "reload-in", "reload-out", "robot-happy", "robot-hello", "robot-no", "robot-sad", "robot-think", "robot-yes", "round-lost", "round-start", "round-won", "shield-break", "shot-heavy", "shot-machine", "shot-marksman", "shot-pistol", "shot-rifle", "shot-shotgun", "shot-smg", "shot-sniper", "smoke-pop", "thunder", "ui-back", "ui-confirm", "ui-tap");

impl Ready {

    pub fn piece(&self) -> Result<Piece, String> {
        piece::read(&serde_json::from_str(self.source).map_err(|e| format!("{}: {e}", self.name))?)
    }
}

pub fn ready(name: &str) -> Option<&'static Ready> {
    READY.iter().find(|r| r.name == name)
}

/// The project's own pieces.
pub fn own(folder: &Path) -> Vec<String> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
    let mut all: Vec<String> =
        files.filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect();
    all.sort();
    all
}

/// Every piece that a game in this project can play.
pub fn names(folder: &Path) -> Vec<String> {
    let mut all = own(folder);
    all.extend(READY.iter().map(|r| r.name.to_string()));
    all.sort();
    all.dedup();
    all
}

/// The names among `known` that a scene is sure to use, or that one of its scripts mentions. Music comes first.
pub fn needed(scene: &crate::scene::Scene, scripts: &Path, known: &std::collections::HashSet<String>, effects: &crate::vfx::Store) -> Vec<String> {
    let mut all = vec![scene.sound.music.clone(), scene.sound.ambience.clone()];
    let of_effect = |name: &str| effects.get(name).map(|e| e.sound.clone());
    all.extend(scene.objects.iter().filter_map(|o| of_effect(o.effect.as_deref()?)));
    let mut used: Vec<&String> = scene.scripts.iter().chain(scene.objects.iter().filter_map(|o| o.script.as_ref())).collect();
    used.sort();
    used.dedup();
    for source in used.into_iter().filter_map(|s| crate::script::source(scripts, s).ok()) {
        // Every second part between quotation marks is a text. Names in other places do no harm.
        all.extend(source.split(['"', '\'']).filter(|t| known.contains(*t)).map(String::from));
        all.extend(source.split(['"', '\'']).filter_map(of_effect));
    }
    let mut once = std::collections::HashSet::new();
    all.retain(|n| known.contains(n) && once.insert(n.clone()));
    all
}

/// Read a piece by its name: the project's own first, then one that comes with the engine.
pub fn load(folder: &Path, name: &str) -> Result<Piece, String> {
    let file = folder.join(format!("{}.json", crate::assets::plain_name(name)?));
    if file.is_file() {
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let v = serde_json::from_str(&text).map_err(|e| format!("sounds/{name}.json: {e}"))?;
        return piece::read(&v).map_err(|e| format!("sounds/{name}.json: {e}"));
    }
    ready(name).ok_or_else(|| format!("there is no piece '{name}'"))?.piece()
}

pub fn save(folder: &Path, name: &str, piece: &Piece) -> Result<(), String> {
    let file = folder.join(format!("{}.json", crate::assets::plain_name(name)?));
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    std::fs::write(file, text(&tidy(json!(piece)))).map_err(|e| e.to_string())
}

/// Numbers as short as they were written.
pub fn tidy(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => json!(patch::short(n.as_f64().unwrap_or(0.0) as f32)),
        Value::Array(a) => a.into_iter().map(tidy).collect(),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, tidy(v))).collect()),
        v => v,
    }
}

/// Short lists on one line, so that people can read a piece and see what changed in it.
fn text(v: &Value) -> String {
    fn flat(v: &Value) -> bool {
        match v {
            Value::Array(a) => a.iter().all(|x| !x.is_object() && !x.is_array()),
            Value::Object(o) => o.len() <= 3 && o.values().all(|x| !x.is_object() && !x.is_array()),
            _ => true,
        }
    }
    fn write(v: &Value, deep: usize, out: &mut String) {
        let pad = "  ".repeat(deep + 1);
        let end = "  ".repeat(deep);
        match v {
            _ if flat(v) => out.push_str(&v.to_string()),
            // Notes, several on a line.
            Value::Array(a) if a.iter().all(|x| x.is_array() && flat(x)) => {
                for (i, x) in a.iter().enumerate() {
                    let head = if i == 0 { format!("[\n{pad}") } else if i % 6 == 0 { format!(",\n{pad}") } else { ", ".into() };
                    out.push_str(&head);
                    out.push_str(&x.to_string());
                }
                out.push_str(&format!("\n{end}]"));
            }
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    out.push_str(if i == 0 { "[\n" } else { ",\n" });
                    out.push_str(&pad);
                    write(x, deep + 1, out);
                }
                out.push_str(&format!("\n{end}]"));
            }
            Value::Object(o) => {
                for (i, (k, x)) in o.iter().enumerate() {
                    out.push_str(if i == 0 { "{\n" } else { ",\n" });
                    out.push_str(&format!("{pad}{}: ", json!(k)));
                    write(x, deep + 1, out);
                }
                out.push_str(&format!("\n{end}}}"));
            }
            _ => out.push_str(&v.to_string()),
        }
    }
    let mut out = String::new();
    write(v, 0, &mut out);
    out.push('\n');
    out
}

/// For `--export-sound`: write a finished piece as a wav file, with a picture and measurements beside it.
pub fn export(root: &Path, name: &str) -> Result<Value, String> {
    let piece = std::sync::Arc::new(load(&root.join("sounds"), name)?);
    let samples = mix::samples(&piece, &root.join("sounds"))?;
    let folder = root.join("reports");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let began = std::time::Instant::now();
    let done = mix::render(&piece, 0, &samples, cores());
    let took = began.elapsed().as_secs_f32();
    for v in 1..piece.versions {
        let more = mix::render(&piece, v, &samples, cores());
        std::fs::write(folder.join(format!("{name}-{}.wav", v + 1)), measure::wav(&more.data)).map_err(|e| e.to_string())?;
    }
    std::fs::write(folder.join(format!("{name}.wav")), measure::wav(&done.data)).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(format!("{name}.png")), desk::png(&piece, &done)?).map_err(|e| e.to_string())?;
    let mut v = measure::report(&piece, &done);
    v["worked_out_in_seconds"] = json!((took * 1000.0).round() / 1000.0);
    v["saved_as"] = json!(format!("reports/{name}.wav"));
    Ok(tidy(v))
}

/// How many threads may work on a piece when nothing else is going on. Half of the computer stays free.
pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn ready_pieces_are_heard_and_well_made() {
        for r in READY {
            let p = r.piece().unwrap_or_else(|e| panic!("{}: {e}", r.name));
            assert!(p.about.len() > 10, "{}", r.name);
            let done = mix::render(&Arc::new(p.clone()), 0, &Default::default(), cores());
            let report = measure::report(&p, &done);
            assert!(done.data.iter().flatten().all(|v| v.is_finite()), "{}", r.name);
            assert_eq!(report["warnings"], json!([]), "{}: {report}", r.name);
            assert!((report["loudness_lufs"].as_f64().unwrap() - p.loudness as f64).abs() < 2.0, "{}: {report}", r.name);
            // Reading what was written gives the same piece.
            let text = text(&tidy(json!(p)));
            assert_eq!(piece::read(&serde_json::from_str(&text).unwrap()).unwrap(), p, "{}", r.name);
        }
    }

    /// SOUND_FILES=folder writes ready pieces to listen to or to look at, and SOUNDS=shot,step only those whose names begin so.
    #[test]
    fn ready_pieces_as_files() {
        let Ok(folder) = std::env::var("SOUND_FILES") else { return };
        let only = std::env::var("SOUNDS").unwrap_or_default();
        for r in READY.iter().filter(|r| only.split(',').any(|o| r.name.starts_with(o))) {
            // The file itself, so that a change can be heard without building again.
            let file = format!("{}/src/studio/pieces/{}.json", env!("CARGO_MANIFEST_DIR"), r.name);
            let p = piece::read(&serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap());
            let p = Arc::new(p.unwrap_or_else(|e| panic!("{}: {e}", r.name)));
            for v in 0..p.versions.clamp(1, 2) {
                let done = mix::render(&p, v, &Default::default(), cores());
                std::fs::write(format!("{folder}/{}-{v}.wav", r.name), measure::wav(&done.data)).unwrap();
                println!("{} {v}: {}", r.name, measure::report(&p, &done));
            }
        }
    }

    fn small(endless: bool) -> Piece {
        piece::read(&json!({ "tempo": 120, "endless": endless, "loudness": -18, "tracks": [
            { "name": "Drums", "instrument": "studio-kit", "patterns": { "a": { "steps": { "kick": "x...x...", "hat": "x.x.x.x." } } }, "clips": [{ "pattern": "a", "at": 0, "times": 2 }] },
            { "name": "Pad", "instrument": "warm-pad", "room": 0.4, "duck": { "by": "Drums" }, "patterns": { "a": { "chords": "Am:4" } } },
            { "name": "Bass", "instrument": "deep-bass", "patterns": { "a": { "line": "A1:2 E1:2" } }, "effects": [{ "kind": "eq", "low": 2 }], "moves": { "cutoff": [[0, 200], [4, 4000]] } },
        ] }))
        .unwrap()
    }

    #[test]
    fn a_piece_is_always_the_same_however_many_threads_help() {
        let p = Arc::new(small(false));
        let a = mix::render(&p, 0, &Default::default(), 1);
        let b = mix::render(&p, 0, &Default::default(), 4);
        assert_eq!(a.data.len(), b.data.len());
        assert!(a.data.iter().flatten().zip(b.data.iter().flatten()).all(|(x, y)| (x - y).abs() < 1e-4));
        assert!((measure::loudness(&a.data) + 18.0).abs() < 1.5);
        let other = mix::render(&p, 1, &Default::default(), 1);
        assert_ne!(other.data, a.data);
    }

    #[test]
    fn an_endless_piece_has_no_seam() {
        let done = mix::render(&Arc::new(small(true)), 0, &Default::default(), 2);
        assert_eq!(done.data.len(), 96_000);
        let jump = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        let usual = done.data.windows(2).map(|w| jump(w[0], w[1])).fold(0.0, f32::max);
        assert!(jump(done.data[95_999], done.data[0]) <= usual);
    }

    #[test]
    fn pieces_are_kept_in_files() {
        let folder = std::env::temp_dir().join(format!("railshot-piece-files-{}", std::process::id()));
        let p = small(true);
        save(&folder, "tune", &p).unwrap();
        assert_eq!((own(&folder), load(&folder, "tune").unwrap()), (vec!["tune".to_string()], p));
        assert!(load(&folder, "../tune").is_err() && load(&folder, "nothing").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

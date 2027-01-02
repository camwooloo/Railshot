//! Saved games, and what a player has set for themselves: keys, volume and the like.
//!
//! A saved game holds the whole scene as it was: everything that isn't where the scene file puts it, what scripts
//! keep in `data`, and what they give back in `saving()`. Only differences from the scene file are written, so a
//! game can be improved without spoiling what its players have saved.

use crate::assets::plain_name;
use crate::controls::Controls;
use crate::runs;
use crate::scene::Object;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

const FORMAT: u32 = 1;
/// Nobody's saved game is this big, so it is a mistake of a script.
const LARGEST: usize = 256 << 20;
const MOST_SLOTS: usize = 1000;

/// The folder of a player: saves/SLOT.json and settings.json.
#[derive(Clone, Debug, PartialEq)]
pub struct Place(PathBuf);

impl Place {
    /// For trying a game out in the program. AI tools have folders of their own, and never touch what the person has saved.
    pub fn editor(root: &Path, test: Option<&str>) -> Self {
        let base = root.join(".railshot");
        Self(match test {
            None => base.join("player"),
            Some(t) => base.join("players").join(t),
        })
    }
    /// For an exported game, by a name that never changes, or its players would lose what they have saved.
    pub fn own(game: &str) -> Self {
        let plain: String = game
            .chars()
            .map(|c| {
                if c.is_control() || "<>:\"/\\|?*".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let plain = plain.trim().trim_end_matches('.').trim();
        // Windows keeps a few names for itself.
        let device = matches!(
            plain.to_ascii_lowercase().split('.').next().unwrap_or(""),
            "" | "con" | "prn" | "aux" | "nul"
        ) || plain.len() == 4
            && matches!(&plain.to_ascii_lowercase().as_bytes()[..3], b"com" | b"lpt");
        let name = if device {
            format!("Game {plain}").trim().to_string()
        } else {
            plain.to_string()
        };
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|h| h.join(".local/share")));
        Self(base.unwrap_or_else(std::env::temp_dir).join(name))
    }
    pub fn folder(&self) -> &Path {
        &self.0
    }
}

/// What a player has set. Each belongs to a game, and is there again the next time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taste {
    /// 1 is as the game was made, for all but the last two.
    pub volume: f32,
    pub music_volume: f32,
    pub mouse_speed: f32,
    pub stick_speed: f32,
    /// Strength of the shaking in the gamepad, from 0 to 1.
    pub rumble: f32,
    /// Pushing up looks down.
    pub invert_look: bool,
}

impl Taste {
    fn of(s: &Map<String, Value>) -> Self {
        let n = |k: &str, most: f32| {
            s.get(k)
                .and_then(Value::as_f64)
                .map_or(1.0, |v| (v as f32).clamp(0.0, most))
        };
        Self {
            volume: n("volume", 2.0),
            music_volume: n("music_volume", 2.0),
            mouse_speed: n("mouse_speed", 10.0),
            stick_speed: n("stick_speed", 10.0),
            rumble: n("rumble", 1.0),
            invert_look: s
                .get("invert_look")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }
}

/// `settings.json` in the folder of a player.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Own {
    settings: Map<String, Value>,
    /// Only the actions whose buttons the player has changed: keys, then gamepad.
    buttons: BTreeMap<String, (Vec<String>, Vec<String>)>,
}

/// One saved game, for lists.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Slot {
    pub slot: String,
    pub label: String,
    pub scene: String,
    /// Seconds.
    pub played: f64,
    /// Seconds since 1970.
    pub time: u64,
    /// It can't be read.
    pub broken: bool,
}

#[derive(Serialize, Deserialize)]
struct Head {
    format: u32,
    #[serde(default)]
    label: String,
    scene: String,
    played: f64,
    time: u64,
}

/// A whole saved game.
#[derive(Serialize, Deserialize)]
pub struct Saved {
    #[serde(flatten)]
    head: Head,
    pub session: Session,
    pub state: Snapshot,
}

impl Saved {
    pub fn new(scene: &str, label: String, session: Session, state: Snapshot) -> Self {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Self {
            head: Head {
                format: FORMAT,
                label,
                scene: scene.into(),
                played: session.played,
                time,
            },
            session,
            state,
        }
    }
    pub fn scene(&self) -> &str {
        &self.head.scene
    }
}

/// What goes along when a game changes to another scene, and into every saved game.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Session {
    /// `save.data` of the scripts.
    pub data: Value,
    /// Seconds played since the game was begun.
    pub played: f64,
    /// Scenes that stay as they were left.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kept: BTreeMap<String, Snapshot>,
}

/// A scene in the middle of a game, as far as it differs from its file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub time: f32,
    pub player: PlayerState,
    /// Objects of the file that don't exist any more.
    pub gone: Vec<u32>,
    pub things: Vec<ThingState>,
    pub scripts: Vec<ScriptState>,
    /// Land that scripts have changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<crate::land::LandState>,
    /// The cutscene that plays, and how far it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutscene: Option<(String, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerState {
    pub feet: [f32; 3],
    /// Radians.
    pub look: [f32; 2],
    pub velocity: [f32; 3],
    pub enabled: bool,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub data: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThingState {
    pub id: u32,
    /// The whole object, if a script has made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made: Option<Box<Object>>,
    /// Fields that differ from the scene file.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
    /// Place and turn, if it isn't where the file puts it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pose: Option<([f32; 3], [f32; 4])>,
    /// Metres and radians a second, for loose objects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<([f32; 3], [f32; 3])>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<u8>,
    /// Lies on the ground as a loose body.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fallen: bool,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub data: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptState {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object: Option<u32>,
    /// What its `saving()` has returned.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub state: Value,
    /// What touches its object now. Null stands for the player.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub touching: Vec<Option<u32>>,
}

/// The fields in which an object differs from what it was. Null takes a field away.
pub fn difference(was: &Object, is: &Object) -> Map<String, Value> {
    let (Value::Object(was), Value::Object(is)) = (json!(was), json!(is)) else {
        return Map::new();
    };
    let mut out = Map::new();
    for (k, v) in &is {
        // The place is kept more exactly, and the settings for the script don't change while playing.
        if !matches!(k.as_str(), "id" | "position" | "rotation" | "data") && was.get(k) != Some(v) {
            out.insert(k.clone(), v.clone());
        }
    }
    for k in was.keys().filter(|k| *k != "data" && !is.contains_key(*k)) {
        out.insert(k.clone(), Value::Null);
    }
    out
}

/// An object with other values in some fields.
pub fn with_fields(o: &Object, fields: &Map<String, Value>) -> Result<Object, String> {
    let Value::Object(mut all) = json!(o) else {
        return Err("internal error".into());
    };
    for (k, v) in fields {
        if v.is_null() {
            drop(all.remove(k))
        } else {
            drop(all.insert(k.clone(), v.clone()))
        }
    }
    let new: Object = serde_json::from_value(Value::Object(all)).map_err(|e| e.to_string())?;
    crate::scene::check_object(&new)?;
    Ok(new)
}

/// The saves and settings of whoever plays. Without a place nothing is written, as in tests.
#[derive(Debug, Default)]
pub struct Store {
    place: Option<Place>,
    own: RefCell<Own>,
    /// The game's list, and the same with what the player has changed.
    usual: RefCell<Controls>,
    controls: RefCell<Rc<Controls>>,
    taste: Cell<Option<Taste>>,
    /// Goes up with every change of a setting or button.
    revision: Cell<u64>,
    written: Cell<u64>,
    writing: RefCell<Option<(String, JoinHandle<Result<(), String>>)>>,
    /// Slots that were written, and whether that went well, for those who wait for it.
    news: RefCell<Vec<(String, Result<(), String>)>>,
}

impl Store {
    /// Of whoever plays.
    pub fn folder(&self) -> Option<&Path> {
        self.place.as_ref().map(Place::folder)
    }
    pub fn new(place: Place, usual: Controls) -> Self {
        let file = place.0.join("settings.json");
        let own = match std::fs::read(&file) {
            Ok(text) => serde_json::from_slice(&text).unwrap_or_else(|e| {
                eprintln!("{}: {e}", file.display());
                // Somebody may want to have a look at it.
                let _ = std::fs::rename(&file, file.with_extension("broken.json"));
                Own::default()
            }),
            Err(_) => Own::default(),
        };
        let mut store = Self::default();
        (store.place, store.own) = (Some(place), RefCell::new(own));
        store.set_usual(usual);
        store.written.set(store.revision.get());
        store
    }

    pub fn revision(&self) -> u64 {
        self.revision.get()
    }
    fn changed(&self) {
        self.revision.set(self.revision.get() + 1);
        self.taste.set(None);
    }

    // Settings and buttons

    pub fn setting(&self, name: &str) -> Option<Value> {
        self.own.borrow().settings.get(name).cloned()
    }
    /// Null takes it away, so that it is as the game was made.
    pub fn set_setting(&self, name: &str, value: Value) {
        {
            let all = &mut self.own.borrow_mut().settings;
            if all.get(name) == Some(&value) || value.is_null() && !all.contains_key(name) {
                return;
            }
            if value.is_null() {
                drop(all.remove(name))
            } else {
                drop(all.insert(name.into(), value))
            }
        }
        self.changed();
    }
    pub fn settings(&self) -> Map<String, Value> {
        self.own.borrow().settings.clone()
    }
    pub fn taste(&self) -> Taste {
        self.taste.get().unwrap_or_else(|| {
            let t = Taste::of(&self.own.borrow().settings);
            self.taste.set(Some(t));
            t
        })
    }

    /// The game's list with the player's own buttons.
    pub fn controls(&self) -> Rc<Controls> {
        self.controls.borrow().clone()
    }
    /// The game's list without them.
    pub fn usual(&self) -> Controls {
        self.usual.borrow().clone()
    }
    /// The list of the game has changed.
    pub fn set_usual(&self, usual: Controls) {
        let mut mixed = usual.clone();
        for (name, (keys, pad)) in &self.own.borrow().buttons {
            if let Some(a) = mixed.find_mut(name) {
                let known = |l: &Vec<String>, pad: bool| {
                    l.iter()
                        .filter(|b| {
                            crate::controls::is_button(b) && crate::controls::is_pad(b) == pad
                        })
                        .cloned()
                        .collect()
                };
                (a.keys, a.pad) = (known(keys, false), known(pad, true));
            }
        }
        *self.usual.borrow_mut() = usual;
        *self.controls.borrow_mut() = Rc::new(mixed);
        self.changed();
    }
    /// A player gives an action another button.
    pub fn bind(&self, action: &str, button: &str) -> Result<(), String> {
        let mut new = (*self.controls()).clone();
        new.bind(action, button)?;
        {
            let (usual, mut own) = (self.usual.borrow(), self.own.borrow_mut());
            own.buttons = new
                .actions
                .iter()
                .filter(|a| {
                    usual
                        .find(&a.name)
                        .is_none_or(|u| (&u.keys, &u.pad) != (&a.keys, &a.pad))
                })
                .map(|a| (a.name.clone(), (a.keys.clone(), a.pad.clone())))
                .collect();
        }
        *self.controls.borrow_mut() = Rc::new(new);
        self.changed();
        Ok(())
    }
    /// The player's changes of the buttons are forgotten.
    pub fn reset_controls(&self) {
        self.own.borrow_mut().buttons.clear();
        self.set_usual(self.usual());
    }
    /// The same for one action.
    pub fn forget_buttons(&self, action: &str) {
        let had = self.own.borrow_mut().buttons.remove(action).is_some();
        if had {
            self.set_usual(self.usual());
        }
    }
    pub fn has_own_buttons(&self) -> bool {
        !self.own.borrow().buttons.is_empty()
    }

    /// Write the settings if they have changed. It costs nothing when they haven't.
    pub fn flush(&self) {
        if self.written.get() == self.revision.get() {
            return;
        }
        self.written.set(self.revision.get());
        if let Some(p) = &self.place
            && let Err(e) = std::fs::create_dir_all(&p.0)
                .map_err(|e| e.to_string())
                .and_then(|()| runs::write(&p.0.join("settings.json"), &*self.own.borrow()))
        {
            eprintln!("the settings could not be saved: {e}");
        }
    }

    // Saved games

    fn file(&self, slot: &str) -> Result<PathBuf, String> {
        let p = self.place.as_ref().ok_or("games can't be saved here")?;
        // Windows doesn't tell big letters from small ones.
        Ok(p.0
            .join("saves")
            .join(format!("{}.json", plain_name(slot)?.to_lowercase())))
    }

    /// Wait until the last game is on the disk. The answer tells whether it got there.
    pub fn finish(&self) -> Result<(), String> {
        let Some((slot, w)) = self.writing.borrow_mut().take() else {
            return Ok(());
        };
        let result = w
            .join()
            .unwrap_or_else(|_| Err("saving has crashed".into()));
        self.news.borrow_mut().push((slot, result.clone()));
        result
    }
    /// A game that has just been written, and whether that went well. It costs nothing while there is none.
    pub fn written(&self) -> Option<(String, Result<(), String>)> {
        if self
            .writing
            .borrow()
            .as_ref()
            .is_some_and(|w| w.1.is_finished())
        {
            let _ = self.finish();
        }
        self.news.borrow_mut().pop()
    }

    /// Another thread writes it, so that the game doesn't stop for the disk. The game saved there before is only
    /// replaced once the new one is complete, and stays beside it in case the new one can't be read.
    pub fn write(&self, slot: &str, saved: &Saved) -> Result<(), String> {
        let file = self.file(slot)?;
        // An error of the one before has nobody left to go to.
        let _ = self.finish();
        if !file.is_file() && self.list().len() >= MOST_SLOTS {
            return Err(format!("there are already {MOST_SLOTS} saved games"));
        }
        let text = serde_json::to_vec(saved).map_err(|e| e.to_string())?;
        if text.len() > LARGEST {
            return Err(format!(
                "the game would need {} MB. A script keeps too much in its data",
                text.len() >> 20
            ));
        }
        let write = std::thread::spawn(move || {
            let new = file.with_extension("new");
            let put = || {
                std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
                let mut f = std::fs::File::create(&new)?;
                f.write_all(&text)?;
                // A power cut must not leave half a game behind.
                f.sync_all()?;
                drop(f);
                if file.is_file() {
                    std::fs::rename(&file, file.with_extension("before"))?;
                }
                std::fs::rename(&new, &file)
            };
            put().map_err(|e| format!("{}: {e}", file.display()))
        });
        *self.writing.borrow_mut() = Some((slot.into(), write));
        Ok(())
    }

    pub fn read(&self, slot: &str) -> Result<Saved, String> {
        let file = self.file(slot)?;
        let _ = self.finish();
        let one = |f: &Path| -> Result<Saved, String> {
            let text = std::fs::read(f).map_err(|e| e.to_string())?;
            let saved: Saved =
                serde_json::from_slice(&text).map_err(|e| format!("it is damaged: {e}"))?;
            if saved.head.format > FORMAT {
                return Err("it was saved by a newer version of this game".into());
            }
            Ok(saved)
        };
        let before = file.with_extension("before");
        if !file.is_file() && !before.is_file() {
            return Err(format!("there is no saved game '{slot}'"));
        }
        one(&file).or_else(|e| {
            one(&before).map_err(|_| format!("the saved game '{slot}' can't be used, because {e}"))
        })
    }

    pub fn exists(&self, slot: &str) -> bool {
        let _ = self.finish();
        self.file(slot)
            .is_ok_and(|f| f.is_file() || f.with_extension("before").is_file())
    }

    /// The newest first.
    pub fn list(&self) -> Vec<Slot> {
        let _ = self.finish();
        let Some(list) = self
            .place
            .as_ref()
            .and_then(|p| std::fs::read_dir(p.0.join("saves")).ok())
        else {
            return vec![];
        };
        let mut names: Vec<PathBuf> = list
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json" || e == "before"))
            .collect();
        for p in &mut names {
            p.set_extension("json");
        }
        names.sort();
        names.dedup();
        let head = |f: &Path| {
            std::fs::read(f)
                .ok()
                .and_then(|t| serde_json::from_slice::<Head>(&t).ok())
        };
        let mut all: Vec<Slot> = names
            .into_iter()
            .filter_map(|f| {
                let slot = plain_name(f.file_stem()?.to_str()?).ok()?.to_string();
                Some(
                    match head(&f).or_else(|| head(&f.with_extension("before"))) {
                        Some(h) => Slot {
                            slot,
                            label: h.label,
                            scene: h.scene,
                            played: h.played,
                            time: h.time,
                            broken: h.format > FORMAT,
                        },
                        None => Slot {
                            slot,
                            broken: true,
                            ..Default::default()
                        },
                    },
                )
            })
            .collect();
        all.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.slot.cmp(&b.slot)));
        all
    }

    /// Returns whether there was one.
    pub fn delete(&self, slot: &str) -> Result<bool, String> {
        let file = self.file(slot)?;
        let _ = self.finish();
        let mut any = false;
        for f in [file.with_extension("before"), file] {
            match std::fs::remove_file(&f) {
                Ok(()) => any = true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", f.display())),
            }
        }
        Ok(any)
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        if let Err(e) = self.finish() {
            eprintln!("{e}");
        }
        self.flush();
    }
}

/// Something that scripts and menus ask for, done after the step.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Save { slot: String, label: String },
    Load(String),
}

/// Where a game goes on after `load_scene`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    /// The scene that is left stays as it is now, for the next time.
    pub keep: bool,
    /// Where the player's feet start, and the direction in degrees.
    pub at: Option<[f32; 3]>,
    pub yaw: Option<f32>,
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder of its own for a test, which goes away with it.
    pub struct Folder(pub PathBuf);
    impl Folder {
        pub fn new(name: &str) -> Self {
            let f =
                std::env::temp_dir().join(format!("railshot-save-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&f);
            Self(f)
        }
        pub fn store(&self) -> Store {
            Store::new(Place(self.0.clone()), Controls::default())
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn games_are_written_listed_and_survive_damage() {
        let f = Folder::new("files");
        let s = f.store();
        let game = |label: &str, played| {
            Saved::new(
                "cave",
                label.into(),
                Session {
                    played,
                    ..Default::default()
                },
                Snapshot::default(),
            )
        };
        assert!(
            s.list().is_empty()
                && !s.exists("one")
                && s.read("one").is_err()
                && s.write("../one", &game("", 0.0)).is_err()
        );
        s.write("one", &game("First", 1.0)).unwrap();
        s.write("One", &game("Second", 2.5)).unwrap();
        s.finish().unwrap();
        let l = s.list();
        assert_eq!(
            (
                l.len(),
                l[0].slot.as_str(),
                l[0].label.as_str(),
                l[0].scene.as_str(),
                l[0].played
            ),
            (1, "one", "Second", "cave", 2.5)
        );
        // Half a file, as after a crash of the PC: the one before is still there.
        std::fs::write(f.0.join("saves/one.json"), "{\"format\":1,").unwrap();
        assert_eq!(s.read("one").unwrap().head.label, "First");
        assert_eq!(s.list()[0].label, "First");
        std::fs::write(f.0.join("saves/one.before"), "nothing").unwrap();
        assert!(s.list()[0].broken && s.read("one").is_err_and(|e| e.contains("damaged")));
        assert!(s.delete("one").unwrap() && !s.delete("one").unwrap() && s.list().is_empty());
    }

    #[test]
    fn settings_and_buttons_come_back() {
        let f = Folder::new("settings");
        {
            let s = f.store();
            s.set_setting("volume", json!(0.25));
            s.set_setting("hard", json!(true));
            s.bind("jump", "k").unwrap();
            s.bind("use", "pad_y").unwrap();
        }
        let s = f.store();
        assert_eq!(
            (s.taste().volume, s.taste().mouse_speed, s.setting("hard")),
            (0.25, 1.0, Some(json!(true)))
        );
        assert_eq!(
            (
                s.controls().find("jump").unwrap().keys.clone(),
                s.controls().find("use").unwrap().pad.clone()
            ),
            (vec!["k".to_string()], vec!["pad_y".to_string()])
        );
        assert!(s.has_own_buttons() && s.usual() == Controls::default());
        s.reset_controls();
        assert!(!s.has_own_buttons() && *s.controls() == Controls::default());
        s.set_setting("volume", Value::Null);
        assert_eq!((s.taste().volume, s.setting("volume")), (1.0, None));
        drop(s);
        std::fs::write(f.0.join("settings.json"), "{broken").unwrap();
        assert!(f.store().settings().is_empty() && f.0.join("settings.broken.json").is_file());
    }

    #[test]
    fn a_game_has_a_folder_that_windows_accepts() {
        let name = |g: &str| {
            Place::own(g)
                .0
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(
            (name("Moon: Base?"), name("Ember Ruins")),
            ("Moon_ Base_".into(), "Ember Ruins".into())
        );
        assert_eq!(
            (name("con"), name("COM1"), name("..."), name("Com")),
            (
                "Game con".into(),
                "Game COM1".into(),
                "Game".into(),
                "Com".into()
            )
        );
    }
}

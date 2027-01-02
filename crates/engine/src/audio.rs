//! Plays sounds: the built-in ones, pieces made in the studio, and files from the project's `sounds` folder.

use crate::sound::{RATE, SOUNDS, make};
use crate::studio::maker::Maker;
use crate::world::{How, Sound};
use glam::Vec3;
use kira::effect::reverb::{ReverbBuilder, ReverbHandle};
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, Frame, Mix, Tween};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub const FILES: &[&str] = &["wav", "ogg", "mp3", "flac"];
/// Bigger files would take too long to unpack and too much memory.
const LARGEST: u64 = 60 << 20;
/// The same sound can't start again sooner. Ten things that land together would only be loud.
const APART: Duration = Duration::from_millis(28);

/// Tests must not make a noise.
#[cfg(test)]
type Speakers = kira::backend::mock::MockBackend;
#[cfg(not(test))]
type Speakers = kira::DefaultBackend;

type Shelf = Arc<Mutex<HashMap<String, Vec<StaticSoundData>>>>;

struct Loop {
    handle: StaticSoundHandle,
    volume: f32,
    /// Weather and wind are quieter under a roof.
    outside: bool,
}

struct Music {
    name: String,
    handle: StaticSoundHandle,
    volume: f32,
}

pub struct Audio {
    manager: AudioManager<Speakers>,
    /// Sounds that happen in the world, with the echo of the place around the player.
    place: TrackHandle,
    reverb: ReverbHandle,
    built_in: Shelf,
    files: Shelf,
    maker: Maker,
    music: Option<Music>,
    seen: HashMap<PathBuf, Option<SystemTime>>,
    loops: HashMap<String, Loop>,
    /// Loops that were asked for before their sound was ready.
    waiting: Vec<Sound>,
    last: HashMap<String, Instant>,
    count: u32,
    volume: f32,
    /// On top of that, only for music.
    music_volume: f32,
    ear: Vec3,
    right: Vec3,
    roof: bool,
}

fn settings() -> AudioManagerSettings<Speakers> {
    #[allow(unused_mut)]
    let mut s = AudioManagerSettings::<Speakers>::default();
    #[cfg(test)]
    {
        s.backend_settings.sample_rate = RATE;
    }
    s
}
fn decibels(strength: f32) -> Decibels {
    Decibels(20.0 * strength.max(0.0005).log10())
}
fn slowly(seconds: f32) -> Tween {
    Tween {
        duration: Duration::from_secs_f32(seconds),
        ..Default::default()
    }
}

impl Audio {
    /// Returns nothing when the computer has no sound output. The game then runs silently.
    pub fn new() -> Option<Self> {
        let mut manager = AudioManager::<Speakers>::new(settings()).ok()?;
        let mut track = TrackBuilder::new();
        let reverb = track.add_effect(
            ReverbBuilder::new()
                .feedback(0.72)
                .damping(0.45)
                .mix(Mix(0.04)),
        );
        let place = manager.add_sub_track(track).ok()?;
        let built_in = Shelf::default();
        let shelf = built_in.clone();
        std::thread::spawn(move || {
            for s in SOUNDS {
                let versions =
                    (0..s.versions)
                        .filter_map(|v| make(s.name, v))
                        .map(|d| StaticSoundData {
                            sample_rate: RATE,
                            frames: d
                                .into_iter()
                                .map(|[left, right]| Frame { left, right })
                                .collect(),
                            settings: StaticSoundSettings::default(),
                            slice: None,
                        });
                let versions = versions.collect();
                if let Ok(mut shelf) = shelf.lock() {
                    shelf.insert(s.name.into(), versions);
                }
            }
        });
        Some(Self {
            manager,
            place,
            reverb,
            built_in,
            files: Shelf::default(),
            maker: Maker::new(),
            music: None,
            seen: HashMap::new(),
            loops: HashMap::new(),
            waiting: vec![],
            last: HashMap::new(),
            count: 0,
            volume: 1.0,
            music_volume: 1.0,
            ear: Vec3::ZERO,
            right: Vec3::X,
            roof: false,
        })
    }

    /// A game begins: read new files in the project's folder, and start in silence. Only music goes on, until the game
    /// says what comes next. `first` are the names of sounds that it is sure to need soon.
    pub fn begin(&mut self, folder: &Path, first: &[String]) {
        self.stop_loops();
        self.maker.begin(folder, first);
        let mut fresh = vec![];
        for (name, path) in files(folder) {
            let at = std::fs::metadata(&path)
                .ok()
                .filter(|m| m.len() <= LARGEST)
                .and_then(|m| m.modified().ok());
            if at.is_some() && self.seen.get(&path) != Some(&at) {
                self.seen.insert(path.clone(), at);
                fresh.push((name, path));
            }
        }
        if fresh.is_empty() {
            return;
        }
        let shelf = self.files.clone();
        std::thread::spawn(move || {
            for (name, path) in fresh {
                match (StaticSoundData::from_file(&path), shelf.lock()) {
                    (Ok(d), Ok(mut shelf)) => drop(shelf.insert(name, vec![d])),
                    (Err(e), _) => eprintln!("{}: {e}", path.display()),
                    _ => {}
                }
            }
        });
    }

    /// How loud everything is together, and music on top of that. What plays already changes too.
    pub fn set_volume(&mut self, all: f32, music: f32) {
        if (all, music) == (self.volume, self.music_volume) {
            return;
        }
        (self.volume, self.music_volume) = (all, music);
        for l in self.loops.values_mut() {
            l.handle.set_volume(
                decibels(l.volume * all * if l.outside && self.roof { 0.3 } else { 1.0 }),
                slowly(0.1),
            );
        }
        if let Some(m) = &mut self.music {
            m.handle
                .set_volume(decibels(m.volume * all * music), slowly(0.1));
        }
    }

    fn stop_loops(&mut self) {
        self.waiting.clear();
        for (_, mut l) in self.loops.drain() {
            l.handle.stop(slowly(0.25));
        }
    }
    pub fn stop_all(&mut self) {
        self.stop_loops();
        if let Some(mut m) = self.music.take() {
            m.handle.stop(slowly(0.25));
        }
    }
    /// For the studio, which plays what is being worked on.
    pub fn play_live(&mut self, out: crate::studio::live::Out) {
        let _ = self.manager.play(out);
    }

    /// Any of the sounds with this name: a file, a piece, or one that is built in. Also how many versions it has.
    fn find(&self, name: &str, pick: usize) -> Option<(StaticSoundData, usize)> {
        let from = |shelf: &Shelf| {
            shelf.lock().ok().and_then(|m| {
                m.get(name)
                    .filter(|v| !v.is_empty())
                    .map(|v| (v[pick % v.len()].clone(), v.len()))
            })
        };
        from(&self.files).or_else(|| {
            if self.maker.has(name) {
                self.maker.get(name, pick)
            } else {
                from(&self.built_in)
            }
        })
    }

    /// The music changes over to another piece, or ends when there is no name. There is only ever one.
    fn change_music(&mut self, s: Sound, seconds: f32) {
        self.waiting.retain(|w| !matches!(w.how, How::Music(_)));
        let loud = decibels(s.volume * self.volume * self.music_volume);
        if let Some(m) = self.music.as_mut().filter(|m| m.name == s.name) {
            m.volume = s.volume;
            return m.handle.set_volume(loud, slowly(seconds));
        }
        // What plays now goes on until the next one is ready.
        let next = if s.name.is_empty() {
            None
        } else {
            self.find(&s.name, 0)
        };
        if next.is_none() && !s.name.is_empty() {
            return self.waiting.push(s);
        }
        if let Some(mut m) = self.music.take() {
            m.handle.stop(slowly(seconds));
        }
        if let Some((data, _)) = next {
            let data = data
                .volume(loud)
                .playback_rate(s.pitch as f64)
                .loop_region(0.0..)
                .fade_in_tween(slowly(seconds));
            self.music = self.manager.play(data).ok().map(|handle| Music {
                name: s.name,
                handle,
                volume: s.volume,
            });
        }
    }
    /// What plays as music now.
    #[cfg(test)]
    pub fn music(&self) -> Option<&str> {
        self.music.as_ref().map(|m| &*m.name)
    }

    /// Where the listener is, and what lies around: whether there is a roof, and how far the walls are.
    pub fn listen(&mut self, ear: Vec3, right: Vec3) {
        (self.ear, self.right) = (ear, right);
        for s in std::mem::take(&mut self.waiting) {
            self.play(s);
        }
    }
    pub fn surroundings(&mut self, roof: bool, walls: f32) {
        let size = (walls / 14.0).clamp(0.0, 1.0);
        self.reverb.set_mix(
            Mix(if roof { 0.09 + 0.13 * size } else { 0.03 }),
            slowly(0.6),
        );
        self.reverb.set_feedback(
            if roof { 0.62 + 0.24 * size as f64 } else { 0.6 },
            slowly(0.6),
        );
        if roof != self.roof {
            self.roof = roof;
            let whole = self.volume;
            for l in self.loops.values_mut().filter(|l| l.outside) {
                l.handle.set_volume(
                    decibels(l.volume * whole * if roof { 0.3 } else { 1.0 }),
                    slowly(0.8),
                );
            }
        }
    }

    pub fn play(&mut self, s: Sound) {
        if let How::Music(seconds) = s.how {
            return self.change_music(s, seconds.clamp(0.02, 30.0));
        }
        if s.how == How::Stop {
            if let Some(mut l) = self.loops.remove(&s.name) {
                l.handle.stop(slowly(0.6));
            }
            return self.waiting.retain(|w| w.name != s.name);
        }
        let on = s.how == How::Loop;
        if on && self.loops.contains_key(&s.name) {
            return;
        }
        let (now, mut loud) = (Instant::now(), s.volume * self.volume);
        let mut pan = 0.0;
        if let Some(at) = s.at {
            let to = at - self.ear;
            let far = to.length();
            loud /= 1.0 + (far / 7.0).powi(2);
            pan = to.normalize_or_zero().dot(self.right) * 0.75 * (far / 2.0).min(1.0);
        }
        if loud < 0.004 || !on && self.last.get(&s.name).is_some_and(|t| now - *t < APART) {
            return;
        }
        self.count = self
            .count
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let pick = (self.count >> 16) as usize;
        let Some((data, versions)) = self.find(&s.name, pick) else {
            if on && self.waiting.len() < 32 {
                self.waiting.push(s);
            }
            return;
        };
        // Sounds with several versions happen again and again, so no two of them are quite alike.
        let vary = if versions > 1 {
            1.0 + ((pick % 97) as f32 / 48.0 - 1.0) * 0.05
        } else {
            1.0
        };
        let outside = on
            && s.at.is_none()
            && matches!(
                &*s.name,
                "rain" | "wind" | "air" | "birds" | "night" | "city"
            );
        let hidden = if outside && self.roof { 0.3 } else { 1.0 };
        let data = data
            .volume(decibels(loud * hidden))
            .playback_rate((s.pitch * vary) as f64)
            .panning(pan);
        let data = if on {
            data.loop_region(0.0..).fade_in_tween(slowly(0.8))
        } else {
            data
        };
        // What isn't in the world, such as buttons and music, has no echo.
        let handle = if s.at.is_some() {
            self.place.play(data)
        } else {
            self.manager.play(data)
        };
        match handle {
            Ok(handle) if on => drop(self.loops.insert(
                s.name,
                Loop {
                    handle,
                    volume: s.volume,
                    outside,
                },
            )),
            _ => drop(self.last.insert(s.name, now)),
        }
    }
}

/// Sound files in a project's folder, by the name that scripts use.
pub fn files(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(list) = std::fs::read_dir(folder) else {
        return vec![];
    };
    let mut all: Vec<_> = list
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| FILES.iter().any(|f| e.eq_ignore_ascii_case(f)))
        })
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p)))
        .collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(name: &str, how: How) -> Sound {
        Sound {
            name: name.into(),
            volume: 1.0,
            pitch: 1.0,
            at: None,
            how,
        }
    }
    fn run(a: &mut Audio) {
        let b = a.manager.backend_mut();
        b.on_start_processing();
        for _ in 0..8 {
            b.process();
        }
    }

    #[test]
    fn sounds_play_loop_and_stop() {
        let mut a = Audio::new().unwrap();
        // Asked for before it is ready, a loop starts as soon as it is.
        a.play(sound("water", How::Loop));
        for _ in 0..1200 {
            if a.built_in.lock().unwrap().len() == SOUNDS.len() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        a.listen(Vec3::ZERO, Vec3::X);
        assert!(a.loops.contains_key("water") && a.waiting.is_empty());
        a.surroundings(true, 6.0);
        a.play(Sound::once("step/stone", 1.0, Vec3::new(3.0, 0.0, 0.0)));
        run(&mut a);
        assert_eq!(
            (a.manager.main_track().num_sounds(), a.place.num_sounds()),
            (1, 1)
        );
        // Too far away to be heard, and the same again too soon.
        a.play(Sound::once("step/stone", 1.0, Vec3::new(3.0, 0.0, 0.0)));
        a.play(Sound::once("coin", 1.0, Vec3::new(3000.0, 0.0, 0.0)));
        a.play(sound("no such sound", How::Once));
        run(&mut a);
        assert_eq!(a.place.num_sounds(), 1);
        a.play(sound("water", How::Stop));
        assert!(a.loops.is_empty());
    }

    #[test]
    fn pieces_play_by_name_and_music_changes_over() {
        let folder = std::env::temp_dir().join(format!("railshot-pieces-{}", std::process::id()));
        for (name, pitch) in [("calm", "C4"), ("fight", "C3")] {
            let v = serde_json::json!({ "tempo": 240, "endless": true, "tracks": [
                { "name": "a", "instrument": "marimba", "patterns": { "a": { "notes": [[0, pitch, 1, 0.8]] } } }] });
            crate::studio::save(&folder, name, &crate::studio::piece::read(&v).unwrap()).unwrap();
        }
        let mut a = Audio::new().unwrap();
        a.begin(&folder, &["calm".into()]);
        let until = |a: &mut Audio, name: &str| {
            for _ in 0..600 {
                a.listen(Vec3::ZERO, Vec3::X);
                if a.music() == Some(name) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("{name} never came");
        };
        a.play(sound("calm", How::Music(0.1)));
        until(&mut a, "calm");
        a.play(sound("fight", How::Music(0.1)));
        // The old music goes on until the new one is ready.
        assert!(a.music().is_some());
        until(&mut a, "fight");
        assert!(a.maker.has("ui-tap") && !a.maker.has("coin"));
        a.play(sound("", How::Music(0.1)));
        assert!(a.music().is_none() && a.waiting.is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_projects_own_files_are_found() {
        let folder = std::env::temp_dir().join(format!("railshot-sounds-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // A tenth of a second of silence, 8000 numbers of one byte a second.
        let mut f = b"RIFF\x44\x03\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x20\x03\0\0".to_vec();
        f.extend([128u8; 800]);
        std::fs::write(folder.join("horn.wav"), f).unwrap();
        std::fs::write(folder.join("notes.txt"), "no sound").unwrap();
        assert_eq!(files(&folder).len(), 1);
        let mut a = Audio::new().unwrap();
        a.begin(&folder, &[]);
        for _ in 0..100 {
            if !a.files.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(a.files.lock().unwrap()["horn"][0].num_frames(), 800);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

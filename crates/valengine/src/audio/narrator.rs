//! Plays the narration: the announcer, the agent of the player and what one hears of the enemies. The files were read from the installed
//! game; a voice that did not arrive yet stays silent.
use crate::assets::reader::FileReader;
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent, read_heard};
use crate::files::read_whole;
use crate::modes::narration::{VoiceLine, interrupts};
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

pub const VERSION: &[u8; 4] = b"TVO3";
pub const ANNOUNCER: &str = "Announcer";
const ENEMY: &str = ".enemy";

/// The name of each line is its moment.
type Voice = Vec<(Arc<SoundEvent>, Curves)>;

/// What one of them is saying.
#[derive(Default)]
struct Mouth {
    line: Option<Arc<SoundEvent>>,
    until: f64,
    priority: i32,
}

struct Waiting {
    line: Arc<SoundEvent>,
    how: Manner,
    until: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Who {
    Announcer,
    Player,
}

/// How a line is said. `waits`: for the announcer to finish; `delay` and `patience` as in `VoiceLine`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Manner {
    pub priority: i32,
    pub waits: bool,
    pub delay: f32,
    pub patience: f32,
}

pub struct Narrator {
    folder: PathBuf,
    agent: String,
    time: f64,
    announcer: Mouth,
    player: Mouth,
    /// Of the agent.
    waiting: Option<Waiting>,
    voices: HashMap<String, Voice>,
    loading: HashMap<String, Arc<OnceLock<Option<Voice>>>>,
    /// When to look again for one still being extracted.
    missing: HashMap<String, f64>,
    /// What was said, while a test keeps it.
    pub played: Option<String>,
}

pub fn file_of(folder: &Path, who: &str) -> PathBuf {
    folder.join(format!("{who}.voices"))
}

/// A broken file, or one of another version, is the same as none.
fn read(file: &Path) -> Option<Voice> {
    let b = read_whole(file).ok()?;
    let rest = b.strip_prefix(VERSION)?;
    read_heard(&mut FileReader::new(rest)).ok()
}

/// How long the variation that was just drawn lasts, with the delay the game puts before it.
fn lasted(e: &SoundEvent) -> f32 {
    let of = |v: &crate::audio::event::SoundVoice| {
        let x = v.variations.get(v.last.load(Ordering::Relaxed))?;
        Some(v.lag + x.pcm.len() as f32 / (x.channels as u32 * x.rate) as f32)
    };
    e.voices.iter().filter_map(of).fold(0.0, f32::max)
}

impl Narrator {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            agent: String::new(),
            time: 0.0,
            announcer: Mouth::default(),
            player: Mouth::default(),
            waiting: None,
            voices: HashMap::new(),
            loading: HashMap::new(),
            missing: HashMap::new(),
            played: None,
        }
    }

    /// The one of the player, by the name of its file.
    pub fn use_agent(&mut self, agent: &str) {
        self.agent = agent.into();
        self.load(ANNOUNCER);
        self.load(agent);
    }

    /// An enemy that will be heard.
    pub fn expect(&mut self, agent: &str) {
        self.load(&format!("{agent}{ENEMY}"));
    }

    fn load(&mut self, who: &str) {
        if who.is_empty() || self.voices.contains_key(who) || self.loading.contains_key(who) {
            return;
        }
        if self.missing.get(who).is_some_and(|m| self.time < *m) {
            return;
        }
        self.missing.insert(who.into(), self.time + 1.0);
        let file = file_of(&self.folder, who);
        if file.exists() {
            let slot = Arc::new(OnceLock::new());
            self.loading.insert(who.into(), slot.clone());
            std::thread::spawn(move || slot.set(read(&file)));
        }
    }

    /// Takes what finished loading; once per frame.
    pub fn update(&mut self, time: f64) {
        self.time = time;
        let voices = &mut self.voices;
        self.loading.retain(|who, slot| {
            let Some(slot) = Arc::get_mut(slot) else {
                return true;
            };
            if let Some(v) = slot.take().flatten() {
                voices.insert(who.clone(), v);
            }
            false
        });
    }

    pub fn ready(&self) -> bool {
        self.voices.contains_key(ANNOUNCER) && self.voices.contains_key(&self.agent)
    }

    fn play(
        &mut self,
        speaker: &mut dyn Speaker,
        who: Who,
        line: Arc<SoundEvent>,
        priority: i32,
        lag: f64,
    ) {
        if who == Who::Player
            && self.time < self.player.until
            && let Some(l) = &self.player.line
        {
            speaker.stop(l);
        }
        speaker.play(&line, lag as f32, false);
        if let Some(list) = &mut self.played {
            let name = match who {
                Who::Announcer => "announcer",
                Who::Player => &self.agent,
            };
            let _ = writeln!(list, "{:.6} {name} {}", self.time + lag, line.name);
        }
        let until = self.time + lag + f64::from(lasted(&line));
        let mouth = match who {
            Who::Announcer => &mut self.announcer,
            Who::Player => &mut self.player,
        };
        *mouth = Mouth {
            line: Some(line),
            until,
            priority,
        };
    }

    /// Until the announcer is done.
    fn rest(&self) -> f64 {
        (self.announcer.until - self.time).max(0.0)
    }

    /// A line of the skin of the weapon or of an ability, by the same mouth and the same rules as those of the agent.
    pub fn speak(&mut self, speaker: &mut dyn Speaker, line: Arc<SoundEvent>, how: Manner) {
        if self.time < self.player.until && !interrupts(how.priority, self.player.priority) {
            if how.patience > 0.0 {
                let until = self.time + f64::from(how.patience);
                self.waiting = Some(Waiting { line, how, until });
            }
            return;
        }
        let lag = f64::from(how.delay) + if how.waits { self.rest() } else { 0.0 };
        self.play(speaker, Who::Player, line, how.priority, lag);
    }

    /// Also once per frame: what was waiting for its turn comes with it.
    pub fn say(&mut self, speaker: &mut dyn Speaker, lines: &[VoiceLine]) {
        if let Some(w) = self.waiting.take() {
            if self.time >= self.player.until {
                let how = Manner {
                    patience: 0.0,
                    ..w.how
                };
                self.speak(speaker, w.line, how);
            } else if self.time <= w.until {
                self.waiting = Some(w);
            }
        }
        for l in lines {
            let who = if l.announcer { ANNOUNCER } else { &self.agent };
            let Some(v) = self.voices.get(who) else {
                continue;
            };
            let of = |m: &String| v.iter().find(|e| e.0.name == *m);
            let Some((line, _)) = l.moments.iter().find_map(of) else {
                continue;
            };
            let line = line.clone();
            if l.announcer || l.cuts {
                // the announcer finishes what it is saying
                let rest = if l.announcer || l.waits {
                    self.rest()
                } else {
                    0.0
                };
                let who = if l.announcer {
                    Who::Announcer
                } else {
                    Who::Player
                };
                self.play(speaker, who, line, l.priority, f64::from(l.delay) + rest);
            } else {
                let how = Manner {
                    priority: l.priority,
                    waits: l.waits,
                    delay: l.delay,
                    patience: l.patience,
                };
                self.speak(speaker, line, how);
            }
        }
    }

    pub fn death_of(&mut self, speaker: &mut dyn Speaker, agent: &str, dist: f32, side: f32) {
        let Some(v) = self.voices.get(&format!("{agent}{ENEMY}")) else {
            return;
        };
        for (e, curves) in v.iter().filter(|e| e.0.name == "death") {
            speaker.play_distant(e, curves, dist, side, &Muffle::default());
            if let Some(list) = &mut self.played {
                let _ = writeln!(list, "{:.6} enemy {agent} death", self.time);
            }
        }
    }

    pub fn silence(&mut self, speaker: &mut dyn Speaker) {
        self.waiting = None;
        for m in [&mut self.announcer, &mut self.player] {
            if let Some(l) = std::mem::take(m).line {
                speaker.stop(&l);
            }
        }
    }
}

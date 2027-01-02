//! Sounds that depend on a surface: the steps, jumps and landings of each agent, the bullets and the knives on walls. Read from the
//! installed game.
use crate::assets::reader::{FileReader, Result};
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent, read_heard};
use crate::files::read_whole;
use crate::math::clamp;
use crate::player::footsteps::Foot;
use crate::text::Reader;
use crate::weapons::penetration::TouchKind;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

const VERSION: &[u8; 4] = b"TRV2";
const LIST: &str = "TRV3";
/// MaxImpactEffectAudioDistance
const HEARD: f32 = 4000.0;
const ENEMY: &str = ".enemy";

/// One event of the game, with one sound for each surface or the same for all.
#[derive(Default)]
struct Event {
    which: Vec<i32>,
    sounds: Vec<(Arc<SoundEvent>, Curves)>,
}

#[derive(Clone)]
struct Line {
    kind: String,
    who: String,
    moment: String,
    event: String,
}

/// How a sound changes with the distance (low pass, 0 to 100, every 250 units) and behind walls (every half unit of what `path` gives).
struct Rule {
    dull: Vec<f32>,
    low: Vec<f32>,
    high: Vec<f32>,
    gain: Vec<f32>,
}

pub struct SurfaceSounds {
    /// Of a step, and the height that makes a landing heard.
    pub pace: f32,
    pub landing: f32,
    folder: PathBuf,
    lines: Arc<[Line]>,
    /// How much a wall muffles, for each 75 cm of detour.
    path: Vec<f32>,
    rules: Vec<Rule>,
    rule_of: HashMap<String, usize>,
    agent: String,
    events: HashMap<String, Event>,
    loading: HashMap<String, Arc<OnceLock<Event>>>,
    /// What was asked to play, while a test keeps it.
    pub played: Option<String>,
}

impl Default for SurfaceSounds {
    fn default() -> Self {
        Self {
            pace: 0.3,
            landing: 105.0,
            folder: PathBuf::new(),
            lines: Arc::new([]),
            path: Vec::new(),
            rules: Vec::new(),
            rule_of: HashMap::new(),
            agent: String::new(),
            events: HashMap::new(),
            loading: HashMap::new(),
            played: None,
        }
    }
}

fn numbers(text: &str) -> Vec<f32> {
    let mut r = Reader::new(text);
    std::iter::from_fn(|| r.f32()).collect()
}

fn along(c: &[f32], x: f32) -> f32 {
    let Some(last) = c.len().checked_sub(1) else {
        return 0.0;
    };
    let x = clamp(x, 0.0, last as f32);
    let k = x as usize;
    c[k] + (c[(k + 1).min(last)] - c[k]) * (x - k as f32)
}

/// The cutoff of a low pass of Wwise: straight down to 7 kHz at 30, and from there by the same ratio to 17 Hz at 100.
fn cutoff(percent: f32) -> f32 {
    if percent <= 30.0 {
        20_000.0 - 13_000.0 * percent / 30.0
    } else {
        7000.0 * (17.0f32 / 7000.0).powf((percent - 30.0) / 70.0)
    }
}

fn moment_of(foot: Foot) -> &'static str {
    match foot {
        Foot::Run => "run",
        Foot::Jump => "jump",
        _ => "land",
    }
}

/// The first wall sounds the same for every size of bullet.
fn category_of(kind: TouchKind) -> &'static str {
    match kind {
        TouchKind::First => "0",
        TouchKind::FirstStops => "3",
        TouchKind::Next => "4",
        TouchKind::NextStops => "5",
        _ => "6",
    }
}

fn read(file: &Path) -> Result<Event> {
    let b = read_whole(file).map_err(|e| e.to_string())?;
    let l = &mut FileReader::new(b.strip_prefix(VERSION).ok_or("another version")?);
    let which: Vec<i32> = l.list()?;
    let mut sounds = read_heard(l)?;
    let good = |w: &i32| (-1..sounds.len() as i32).contains(w);
    if !which.iter().all(good) {
        return Err("bad surface".into());
    }
    // the impacts of bullets: 25 at once in the game, fewer on metal and on snow
    if file.to_string_lossy().contains("Bullet_Impact") {
        for (s, w) in which.iter().enumerate() {
            let sound = usize::try_from(*w).ok().map(|w| &mut sounds[w].0);
            if let Some(sound) = sound.and_then(Arc::get_mut) {
                sound.most = match s {
                    5 => 6,
                    10 => 8,
                    _ => 25,
                };
            }
        }
    }
    Ok(Event { which, sounds })
}

impl SurfaceSounds {
    fn list_of(folder: &Path) -> Option<String> {
        let b = std::fs::read(folder.join("list.txt")).ok()?;
        let text = String::from_utf8_lossy(&b).into_owned();
        (text.lines().next() == Some(LIST)).then_some(text)
    }

    pub fn is_current(folder: &Path) -> bool {
        Self::list_of(folder).is_some()
    }

    /// False when the folder has none, or those of another version.
    pub fn open(&mut self, folder: &Path) -> bool {
        let Some(text) = Self::list_of(folder) else {
            return false;
        };
        self.folder = folder.into();
        let mut lines = Vec::new();
        self.rules.clear();
        self.rule_of.clear();
        for l in text.lines() {
            let mut parts: Vec<&str> = l.split('\t').collect();
            if parts.last() == Some(&"") {
                parts.pop();
            }
            let [kind, who, rest @ ..] = &parts[..] else {
                continue;
            };
            match *kind {
                "pace" => self.pace = Reader::new(who).f32().unwrap_or(0.0).max(0.1),
                "landing" => self.landing = Reader::new(who).f32().unwrap_or(0.0),
                "path" => {
                    self.path = numbers(who);
                    continue;
                }
                "rule" => {
                    if let [dull, low, high, gain] = rest {
                        self.rules.push(Rule {
                            dull: numbers(dull),
                            low: numbers(low),
                            high: numbers(high),
                            gain: numbers(gain),
                        });
                    }
                    continue;
                }
                "muffled" => {
                    if let [n] = rest
                        && let Some(n) = numbers(n).first()
                    {
                        self.rule_of.insert((*who).into(), *n as usize);
                    }
                    continue;
                }
                _ => {}
            }
            if let [moment, _, ..] = rest {
                lines.push(Line {
                    kind: (*kind).into(),
                    who: (*who).into(),
                    moment: (*moment).into(),
                    event: l.splitn(4, '\t').last().unwrap_or("").into(),
                });
            }
        }
        self.lines = lines.into();
        for q in self.lines.clone().iter() {
            if q.kind == "weapon" || q.kind == "impact" || q.kind == "agent" && q.who == self.agent
            {
                self.load(&q.event);
            }
        }
        true
    }

    fn of_agent(&self, agent: &str) -> Vec<String> {
        let mine = |q: &&Line| q.kind == "agent" && q.who == agent;
        let of = self.lines.iter().filter(mine);
        of.map(|q| q.event.clone()).collect()
    }

    /// By the name of its file.
    pub fn use_agent(&mut self, agent: &str) {
        self.agent = agent.into();
        for e in self.of_agent(agent) {
            self.load(&e);
        }
    }

    /// An enemy that will be heard: loads its steps.
    pub fn expect(&mut self, agent: &str) {
        for e in self.of_agent(agent) {
            self.load(&format!("{e}{ENEMY}"));
        }
    }

    pub fn expect_knife(&mut self, event: &str) {
        self.load(event);
    }

    /// A file that is missing or broken is an event without sound.
    fn load(&mut self, event: &str) {
        if event.is_empty()
            || self.folder.as_os_str().is_empty()
            || self.events.contains_key(event)
            || self.loading.contains_key(event)
        {
            return;
        }
        let slot = Arc::new(OnceLock::new());
        self.loading.insert(event.into(), slot.clone());
        let file = self.folder.join(format!("{event}.sounds"));
        std::thread::spawn(move || slot.set(read(&file).unwrap_or_default()));
    }

    /// Takes what finished loading; once per frame.
    pub fn update(&mut self) {
        let events = &mut self.events;
        self.loading.retain(|event, slot| {
            let Some(slot) = Arc::get_mut(slot) else {
                return true;
            };
            events.insert(event.clone(), slot.take().unwrap_or_default());
            false
        });
    }

    /// `heard`: from how far and from which side, and what is taken from it; nothing when it is the player's own.
    fn play(
        &mut self,
        speaker: &mut dyn Speaker,
        what: (&str, &str),
        event: &str,
        surface: i32,
        heard: Option<(f32, f32, Muffle)>,
    ) {
        let Some(e) = self.events.get(event) else {
            return;
        };
        let which = usize::try_from(surface).ok().and_then(|s| e.which.get(s));
        let Some(&w) = which else { return };
        if let Some(list) = &mut self.played {
            let end = if w < 0 { " silent" } else { "" };
            let _ = writeln!(list, "{} {} {surface} {event}{end}", what.0, what.1);
        }
        let Some((sound, curves)) = usize::try_from(w).ok().map(|w| &e.sounds[w]) else {
            return;
        };
        match heard {
            Some((dist, side, muffle)) if dist >= 0.0 => {
                speaker.play_distant(sound, curves, dist, side, &muffle)
            }
            _ => speaker.play(sound, 0.0, false),
        }
    }

    fn muffle(&self, event: &str, dist: f32, detour: f32) -> Muffle {
        let rule = self.rule_of.get(event).and_then(|k| self.rules.get(*k));
        let Some(r) = rule else {
            return Muffle::default();
        };
        let wall = along(&self.path, detour / 75.0) * 2.0;
        Muffle {
            dull: cutoff(along(&r.dull, dist / 250.0)),
            low: along(&r.low, wall),
            high: along(&r.high, wall),
            gain: along(&r.gain, wall),
        }
    }

    /// Of the weapon of an enemy.
    pub fn shot_muffle(&self, detour: f32) -> Muffle {
        self.muffle("shot", 0.0, detour)
    }

    pub fn step(&mut self, speaker: &mut dyn Speaker, foot: Foot, surface: i32, weapon: &str) {
        if foot == Foot::None {
            return;
        }
        let moment = moment_of(foot);
        for q in self.lines.clone().iter().filter(|q| q.moment == moment) {
            if q.kind == "agent" && q.who == self.agent || q.kind == "weapon" && q.who == weapon {
                self.play(speaker, (&q.kind, moment), &q.event, surface, None);
            }
        }
    }

    /// The step of an enemy, which the game records apart. `side`: from -1 (left) to 1 (right); `detour`: cm that the way around the
    /// walls is longer than the straight line, 0 for one in sight.
    #[allow(clippy::too_many_arguments)]
    pub fn step_of(
        &mut self,
        speaker: &mut dyn Speaker,
        agent: &str,
        foot: Foot,
        surface: i32,
        dist: f32,
        side: f32,
        detour: f32,
    ) {
        if foot == Foot::None {
            return;
        }
        let moment = moment_of(foot);
        for q in self
            .lines
            .clone()
            .iter()
            .filter(|q| q.kind == "agent" && q.who == agent && q.moment == moment)
        {
            let m = self.muffle(&q.event, dist, detour);
            let event = format!("{}{ENEMY}", q.event);
            let heard = Some((dist, side, m));
            self.play(speaker, (&q.kind, moment), &event, surface, heard);
        }
    }

    /// The game plays two sounds: the one of the knife and the one every knife shares, which is the one of a bullet on the first wall.
    /// `event`: the one of the knife in hand.
    pub fn knife(&mut self, speaker: &mut dyn Speaker, event: &str, surface: i32, dist: f32) {
        let heard = Some((dist, 0.0, Muffle::default()));
        self.play(speaker, ("knife", "hit"), event, surface, heard);
        self.impact(speaker, TouchKind::First, surface, dist, 0.0);
    }

    pub fn impact(
        &mut self,
        speaker: &mut dyn Speaker,
        kind: TouchKind,
        surface: i32,
        dist: f32,
        side: f32,
    ) {
        if dist > HEARD {
            return;
        }
        let category = category_of(kind);
        for q in self
            .lines
            .clone()
            .iter()
            .filter(|q| q.kind == "impact" && q.who == category)
        {
            let heard = Some((dist, side, Muffle::default()));
            self.play(speaker, (&q.kind, &q.moment), &q.event, surface, heard);
        }
    }
}

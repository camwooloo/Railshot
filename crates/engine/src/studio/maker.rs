//! Turns pieces into finished sound for a game, on a thread of its own and before they are needed.

use super::mix;
use super::piece::Piece;
use crate::sound::RATE;
use kira::Frame;
use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

/// Longer pieces take a moment and a lot of memory, so they wait until a game asks for them.
const SHORT: f32 = 15.0;
/// So much finished sound is kept, about ten minutes of it. What was needed longest ago goes first.
const MOST: usize = 600 * RATE as usize;

struct Kept {
    /// What it was made of, to notice changes.
    source: String,
    sound: Vec<StaticSoundData>,
    used: u64,
}

#[derive(Default)]
struct State {
    kept: HashMap<String, Kept>,
    jobs: VecDeque<String>,
    folder: PathBuf,
    /// Which pieces the project may have, so that asking for another sound costs nothing.
    names: Vec<String>,
    busy: String,
    clock: u64,
    over: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    news: Condvar,
}

pub struct Maker(Arc<Shared>);

impl Drop for Maker {
    fn drop(&mut self) {
        if let Ok(mut s) = self.0.state.lock() {
            s.over = true;
        }
        self.0.news.notify_all();
    }
}

impl Maker {
    pub fn new() -> Self {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::spawn(move || work(&s));
        Self(shared)
    }

    /// A game begins. `first` are the names it is known to need, such as its music. They come before all others.
    pub fn begin(&self, folder: &Path, first: &[String]) {
        let names = super::names(folder);
        let Ok(mut s) = self.0.state.lock() else {
            return;
        };
        s.folder = folder.into();
        s.jobs = first
            .iter()
            .filter(|n| names.contains(n))
            .chain(names.iter().filter(|n| !first.contains(n)))
            .cloned()
            .collect();
        // The rest is only made ahead of time when it is short. `work` decides that, and needs to know which were asked for.
        let asked: Vec<String> = s
            .jobs
            .iter()
            .take(first.iter().filter(|n| names.contains(n)).count())
            .map(|n| format!("!{n}"))
            .collect();
        s.jobs.drain(..asked.len());
        asked.into_iter().rev().for_each(|n| s.jobs.push_front(n));
        s.names = names;
        self.0.news.notify_all();
    }

    pub fn has(&self, name: &str) -> bool {
        self.0
            .state
            .lock()
            .is_ok_and(|s| s.names.iter().any(|n| n == name))
    }

    /// One of the versions, when it is ready. Otherwise it is made next.
    pub fn get(&self, name: &str, pick: usize) -> Option<(StaticSoundData, usize)> {
        let mut s = self.0.state.lock().ok()?;
        s.clock += 1;
        let now = s.clock;
        if let Some(k) = s.kept.get_mut(name) {
            k.used = now;
            return Some((
                k.sound.get(pick % k.sound.len().max(1))?.clone(),
                k.sound.len(),
            ));
        }
        let job = format!("!{name}");
        if s.busy != name && s.names.iter().any(|n| n == name) && !s.jobs.contains(&job) {
            s.jobs.push_front(job);
            self.0.news.notify_all();
        }
        None
    }
}

fn finished(piece: &Arc<Piece>, folder: &Path) -> Result<Vec<StaticSoundData>, String> {
    let samples = mix::samples(piece, folder)?;
    // Leave most of the processor to the game.
    let threads = (super::cores() / 3).clamp(1, 4);
    Ok((0..piece.versions.max(1))
        .map(|v| StaticSoundData {
            sample_rate: RATE,
            frames: mix::render(piece, v, &samples, threads)
                .data
                .into_iter()
                .map(|[left, right]| Frame { left, right })
                .collect(),
            settings: StaticSoundSettings::default(),
            slice: None,
        })
        .collect())
}

fn work(shared: &Shared) {
    loop {
        let (job, folder) = {
            let Ok(mut s) = shared.state.lock() else {
                return;
            };
            loop {
                if s.over {
                    return;
                }
                s.busy.clear();
                if let Some(j) = s.jobs.pop_front() {
                    s.busy = j.trim_start_matches('!').into();
                    break (j, s.folder.clone());
                }
                let Ok(next) = shared.news.wait(s) else {
                    return;
                };
                s = next;
            }
        };
        let (name, asked) = job.strip_prefix('!').map_or((&*job, false), |n| (n, true));
        // What can't be read isn't tried again until the next game begins.
        let give_up = |e: String| {
            eprintln!("{e}");
            if let Ok(mut s) = shared.state.lock() {
                s.names.retain(|n| n != name);
            }
        };
        let piece = match super::load(&folder, name) {
            Ok(p) => Arc::new(p),
            Err(e) => {
                give_up(e);
                continue;
            }
        };
        let source = serde_json::to_string(&*piece).unwrap_or_default();
        // A sound file that a piece uses may have changed without the piece.
        let same = !piece
            .tracks
            .iter()
            .any(|t| t.instrument.kind == super::patch::Kind::Sample);
        let known = shared
            .state
            .lock()
            .is_ok_and(|s| s.kept.get(name).is_some_and(|k| k.source == source));
        if known && same || !asked && (piece.seconds() > SHORT || piece.endless) {
            continue;
        }
        match finished(&piece, &folder) {
            Ok(sound) => {
                let Ok(mut s) = shared.state.lock() else {
                    return;
                };
                if s.folder != folder {
                    continue;
                }
                s.clock += 1;
                let used = s.clock;
                s.kept.insert(
                    name.into(),
                    Kept {
                        source,
                        sound,
                        used,
                    },
                );
                let size = |k: &Kept| k.sound.iter().map(|d| d.frames.len()).sum::<usize>();
                while s.kept.values().map(size).sum::<usize>() > MOST && s.kept.len() > 1 {
                    let Some(old) = s
                        .kept
                        .iter()
                        .min_by_key(|(_, k)| k.used)
                        .map(|(n, _)| n.clone())
                    else {
                        break;
                    };
                    s.kept.remove(&old);
                }
            }
            Err(e) => give_up(format!("{name}: {e}")),
        }
    }
}

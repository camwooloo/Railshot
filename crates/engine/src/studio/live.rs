//! Plays a piece in the studio while it is being changed. A thread of its own works a moment ahead of the speakers,
//! and only exists while the studio is open.

use super::dsp::{Pair, RATE, from_db};
use super::effects::Limiter;
use super::mix::{Mixer, Samples, TOP};
use super::piece::Piece;
use super::voice::Start;
use kira::Frame;
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Samples that are ready before they are heard: short enough for a keyboard, long enough to never run out.
const AHEAD: usize = 2300;
const STEP: usize = 480;

pub enum Tell {
    Piece(Arc<Piece>, Samples),
    /// From this sample.
    Play(usize),
    Stop,
    /// Go round between two samples.
    Round(Option<Range<usize>>),
    Gain(f32),
    Key {
        track: usize,
        pitch: u8,
        strong: f32,
        long: Option<f32>,
    },
    KeyUp {
        track: usize,
        pitch: u8,
    },
}

#[derive(Default)]
struct Shared {
    tell: Mutex<Vec<Tell>>,
    ready: Mutex<VecDeque<Pair>>,
    at: AtomicUsize,
    playing: AtomicBool,
    over: AtomicBool,
    /// Of each track, and of everything together.
    peaks: Mutex<(Vec<f32>, f32)>,
}

pub struct Live(Arc<Shared>);

impl Drop for Live {
    fn drop(&mut self) {
        self.0.over.store(true, Relaxed);
    }
}

/// What the speakers take from.
pub struct Out {
    shared: Arc<Shared>,
    from: Pair,
    to: Pair,
    between: f64,
}

impl Live {
    pub fn new(piece: Arc<Piece>, samples: Samples) -> (Self, Out) {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::spawn(move || work(&s, piece, samples));
        (
            Self(shared.clone()),
            Out {
                shared,
                from: [0.0; 2],
                to: [0.0; 2],
                between: 1.0,
            },
        )
    }
    pub fn tell(&self, t: Tell) {
        if let Ok(mut q) = self.0.tell.lock() {
            match &t {
                Tell::Play(at) => {
                    self.0.at.store(*at, Relaxed);
                    self.0.playing.store(true, Relaxed);
                }
                Tell::Stop => self.0.playing.store(false, Relaxed),
                // Only the newest state of the piece matters.
                Tell::Piece(..) => q.retain(|t| !matches!(t, Tell::Piece(..))),
                _ => {}
            }
            q.push(t);
        }
    }
    pub fn playing(&self) -> bool {
        self.0.playing.load(Relaxed)
    }
    /// The sample that is heard now.
    pub fn at(&self) -> usize {
        self.0.at.load(Relaxed)
    }
    /// The loudest moments since the last call: of each track, and of everything.
    pub fn peaks(&self) -> (Vec<f32>, f32) {
        self.0
            .peaks
            .lock()
            .map(|mut p| std::mem::take(&mut *p))
            .unwrap_or_default()
    }
}

fn work(s: &Shared, mut piece: Arc<Piece>, samples: Samples) {
    let mut mixer = Mixer::new(&piece, 0, &samples);
    let (mut at, mut round, mut limiter) = (None::<usize>, None::<Range<usize>>, Limiter::new());
    let (mut gain, mut want) = (0.5f32, 0.5f32);
    let mut seed = 1u32;
    while !s.over.load(Relaxed) {
        let told = s
            .tell
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default();
        for t in told {
            match t {
                Tell::Piece(p, samples) => {
                    piece = p;
                    mixer.set(&piece, &samples, at.unwrap_or(0));
                }
                Tell::Play(from) => {
                    mixer.silence();
                    mixer.jump(from);
                    at = Some(from);
                }
                Tell::Stop => {
                    mixer.silence();
                    at = None;
                }
                Tell::Round(r) => round = r.filter(|r| r.len() > STEP),
                Tell::Gain(db) => want = from_db(db),
                Tell::Key {
                    track,
                    pitch,
                    strong,
                    long,
                } => {
                    seed = seed.wrapping_add(0x9E37);
                    mixer.key(
                        track,
                        Start {
                            pitch,
                            strong,
                            long: long.map(|l| (l * RATE) as usize),
                            seed,
                            from: None,
                        },
                    );
                }
                Tell::KeyUp { track, pitch } => mixer.key_up(track, pitch),
            }
        }
        let waiting = s.ready.lock().map_or(AHEAD, |r| r.len());
        if waiting >= AHEAD {
            std::thread::sleep(Duration::from_millis(3));
            continue;
        }
        let end = round
            .as_ref()
            .map_or((piece.seconds() * RATE) as usize, |r| r.end);
        let n = at.map_or(STEP, |a| STEP.min(end.saturating_sub(a).max(1)));
        let mut out = vec![[0f32; 2]; n];
        // Starting helpers costs a little time too, so they only come for larger pieces.
        mixer.play(at, &mut out, if piece.tracks.len() > 8 { 3 } else { 1 });
        for o in &mut out {
            gain += (want - gain) * 0.0005;
            *o = o.map(|v| v * gain);
        }
        limiter.run(&mut out, 1.0, TOP, 0.12);
        if let Some(a) = &mut at {
            *a += n;
            if *a >= end {
                match (&round, piece.endless) {
                    (Some(r), _) => *a = r.start,
                    (None, true) => *a = 0,
                    (None, false) => {
                        // Let it ring, and go on with silence.
                        at = None;
                        s.playing.store(false, Relaxed);
                    }
                }
                mixer.jump(at.unwrap_or(0));
            }
            if let Some(a) = at {
                s.at.store(a.saturating_sub(waiting), Relaxed);
            }
        }
        if let Ok(mut p) = s.peaks.lock() {
            p.0.resize(mixer.players.len(), 0.0);
            for (p, m) in p.0.iter_mut().zip(&mut mixer.players) {
                *p = p.max(std::mem::take(&mut m.peak) * gain);
            }
            p.1 = out.iter().flatten().fold(p.1, |a, v| a.max(v.abs()));
        }
        if let Ok(mut r) = s.ready.lock() {
            r.extend(out);
        }
    }
}

impl SoundData for Out {
    type Error = std::convert::Infallible;
    type Handle = ();
    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Self::Error> {
        Ok((Box::new(self), ()))
    }
}

impl Sound for Out {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        // Never wait here: a missing moment is better than a stuck sound card.
        let Ok(mut ready) = self.shared.ready.try_lock() else {
            return out.fill(Frame::ZERO);
        };
        let step = dt * RATE as f64;
        for o in out {
            self.between += step;
            while self.between >= 1.0 {
                self.between -= 1.0;
                self.from = self.to;
                self.to = ready.pop_front().unwrap_or_default();
            }
            let k = self.between as f32;
            *o = Frame {
                left: self.from[0] + (self.to[0] - self.from[0]) * k,
                right: self.from[1] + (self.to[1] - self.from[1]) * k,
            };
        }
    }
    fn finished(&self) -> bool {
        self.shared.over.load(Relaxed)
    }
}

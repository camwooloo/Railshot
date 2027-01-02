//! Plays a piece: finds the notes, starts and ends them at the right sample, and mixes the tracks.
//! The same code works out finished sounds ahead of time and plays in the studio while someone changes the piece.

use super::dsp::{BLOCK, Pair, RATE, Random, from_db};
use super::effects::{Echoes, Limiter, Reverb, Running, placed};
use super::measure::{self, Weight};
use super::patch::{Kind, Patch};
use super::piece::{Piece, Track, read_pitch};
use super::voice::{Moved, Start, Voice};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// More notes than this at once on one track end the oldest.
const MOST_VOICES: usize = 40;
/// Threads get this much to do at a time, in samples.
const CHUNK: usize = 9600;
/// Seconds that a piece may ring after its last note.
const TAIL: f32 = 12.0;
pub const TOP: f32 = 0.891; // One decibel below the most there can be.

pub type Samples = HashMap<String, Arc<Vec<Pair>>>;

struct Event {
    at: usize,
    start: Start,
}

/// All notes of a track in the order of time.
fn events(piece: &Piece, track: &Track, number: usize, version: u32) -> Vec<Event> {
    let beat = piece.beat();
    let mut r = Random::new(
        version.wrapping_mul(7717)
            ^ track.name.bytes().fold(number as u32 + 11, |a, b| {
                a.wrapping_mul(31).wrapping_add(b as u32)
            }),
    );
    let mut all = vec![];
    let swung = |at: f32| {
        let half = (at * 2.0).round();
        if piece.swing > 0.0 && (at * 2.0 - half).abs() < 0.01 && half as i64 % 2 == 1 {
            at + piece.swing / 6.0
        } else {
            at
        }
    };
    for c in &track.clips {
        let Some(p) = track.patterns.get(&c.pattern) else {
            continue;
        };
        for time in 0..c.times {
            let from = c.at + p.beats * time as f32;
            for n in p.notes.iter().filter(|n| n.at < p.beats) {
                let mut at = swung(from + n.at) as f64 * beat;
                let mut strong = n.strong;
                if track.human > 0.0 {
                    at += (r.both() + r.both()) as f64
                        * 0.5
                        * track.human as f64
                        * 0.018
                        * RATE as f64;
                    strong *= 1.0 + r.both() * 0.22 * track.human;
                }
                if version > 0 {
                    at += r.next() as f64 * piece.vary as f64 * 0.02 * RATE as f64;
                    strong *= 1.0 + r.both() * 0.3 * piece.vary;
                }
                // A note never lasts longer than its piece does.
                let long = (n.long as f64 * beat).max(48.0) as usize;
                let start = Start {
                    pitch: n.pitch,
                    strong: strong.clamp(0.0, 1.0),
                    long: Some(long),
                    seed: (r.next() * 1e9) as u32,
                    from: None,
                };
                all.push(Event {
                    at: at.max(0.0) as usize,
                    start,
                });
            }
        }
    }
    all.sort_by_key(|e| e.at);
    all
}

pub struct Player {
    track: Track,
    patch: Arc<Patch>,
    sample: Option<Arc<Vec<Pair>>>,
    events: Vec<Event>,
    next: usize,
    voices: Vec<Voice>,
    effects: Vec<Running>,
    duck: Vec<usize>,
    /// Semitones by which this version of a sound differs.
    shift: f32,
    volume: f32,
    beat: f64,
    /// The loudest moment since someone looked.
    pub peak: f32,
    weight: Weight,
    before: Option<u8>,
    quiet: usize,
}

impl Player {
    fn new(piece: &Piece, number: usize, version: u32, samples: &Samples) -> Self {
        let track = piece.tracks[number].clone();
        let mut p = Self {
            patch: Arc::new(track.instrument.clone()),
            sample: None,
            events: vec![],
            next: 0,
            voices: vec![],
            effects: vec![],
            duck: vec![],
            shift: if version > 0 {
                Random::new(version * 101).both() * piece.vary * 2.5
            } else {
                0.0
            },
            volume: -1.0,
            beat: piece.beat(),
            peak: 0.0,
            weight: Weight::new(),
            before: None,
            quiet: 0,
            track,
        };
        p.set(piece, number, version, samples, 0);
        p
    }

    /// Take over changes while playing. Notes that sound go on.
    fn set(&mut self, piece: &Piece, number: usize, version: u32, samples: &Samples, at: usize) {
        let t = &piece.tracks[number];
        if *self.patch != t.instrument {
            self.patch = Arc::new(t.instrument.clone());
            self.voices.iter_mut().for_each(Voice::let_go);
        }
        self.sample = samples.get(&t.instrument.file).cloned();
        self.beat = piece.beat();
        self.events = events(piece, t, number, version);
        self.next = self.events.partition_point(|e| e.at < at);
        let on: Vec<_> = t.effects.iter().filter(|e| !e.off).collect();
        if on.len() == self.effects.len()
            && on.iter().zip(&self.effects).all(|(a, b)| a.kind == b.kind)
        {
            on.iter()
                .zip(&mut self.effects)
                .for_each(|(e, r)| r.change(e));
        } else {
            self.effects = on.into_iter().filter_map(Running::new).collect();
        }
        self.duck.clear();
        if let Some(d) = &t.duck
            && let Some(i) = piece.tracks.iter().position(|o| o.name == d.by)
        {
            let only = d.note.as_deref().and_then(|n| read_pitch(n).ok());
            self.duck = events(piece, &piece.tracks[i], i, version)
                .iter()
                .filter(|e| only.is_none_or(|n| n == e.start.pitch))
                .map(|e| e.at)
                .collect();
        }
        self.track = t.clone();
    }

    fn jump(&mut self, at: usize) {
        self.next = self.events.partition_point(|e| e.at < at);
    }
    fn silence(&mut self) {
        self.voices.iter_mut().for_each(Voice::let_go);
    }

    fn begin(&mut self, mut s: Start) {
        if self.patch.mono {
            if let Some(v) = self.voices.iter_mut().rev().find(|v| v.held()) {
                if self.patch.glide > 0.0 {
                    v.slide_to(s);
                    self.before = Some(s.pitch);
                    return;
                }
                v.let_go();
            }
            s.from = self.before;
            self.before = Some(s.pitch);
        }
        if self.patch.kind == Kind::Drums {
            // Closing the hat ends the sound of the open one.
            if matches!(s.pitch, 42 | 46) {
                self.voices.retain(|v| v.pitch != 46);
            }
        }
        if self.voices.len() >= MOST_VOICES {
            self.voices.remove(0);
        }
        self.voices
            .push(Voice::new(&self.patch, s, self.sample.as_ref()));
    }

    fn moved(&self, name: &str, beat: f32) -> Option<f32> {
        let points = self.track.moves.get(name).filter(|p| !p.is_empty())?;
        let i = points.partition_point(|p| p[0] <= beat);
        if i == 0 {
            return Some(points[0][1]);
        }
        let (a, Some(b)) = (points[i - 1], points.get(i)) else {
            return Some(points[i - 1][1]);
        };
        let k = (beat - a[0]) / (b[0] - a[0]).max(1e-4);
        Some(if name == "cutoff" {
            a[1] * (b[1] / a[1]).powf(k)
        } else {
            a[1] + (b[1] - a[1]) * k
        })
    }

    /// Add the next block to the mix, and to what goes into the shared room and echo.
    /// `at` is nothing while the piece stands still and only notes from a keyboard sound.
    fn play(
        &mut self,
        at: Option<usize>,
        silent: bool,
        mix: &mut [Pair],
        room: &mut [Pair],
        echo: &mut [Pair],
    ) {
        let n = mix.len();
        let mut buf = [[0f32; 2]; BLOCK];
        let buf = &mut buf[..n];
        let beat = at.map_or(0.0, |a| (a as f64 / self.beat) as f32);
        let moved = Moved {
            cutoff: self.moved("cutoff", beat),
            resonance: self.moved("resonance", beat),
            pitch: self.moved("pitch", beat).unwrap_or(0.0) + self.shift,
        };
        if let Some(at) = at {
            while let Some(e) = self.events.get(self.next).filter(|e| e.at < at + n) {
                let (from, s) = (e.at.saturating_sub(at), e.start);
                self.next += 1;
                self.begin(s);
                if let Some(v) = self.voices.last_mut().filter(|v| v.fresh()) {
                    v.play(&mut buf[from..], &moved);
                    v.done = true;
                }
            }
        }
        for v in &mut self.voices {
            // Notes that began in this block have been played already.
            if !std::mem::take(&mut v.done) {
                v.play(buf, &moved);
            }
        }
        self.voices.retain(|v| !v.finished());
        // A track that has been still for long has nothing left in its effects.
        self.quiet = if self.voices.is_empty() {
            self.quiet + n
        } else {
            0
        };
        if self.quiet > (RATE * 24.0) as usize {
            return;
        }
        for e in &mut self.effects {
            e.run(buf);
        }
        let mut want = if silent {
            0.0
        } else {
            from_db(self.track.volume + self.moved("volume", beat).unwrap_or(0.0))
        };
        if let (Some(d), Some(at)) = (&self.track.duck, at) {
            let i = self.duck.partition_point(|a| *a < at + n);
            if i > 0 {
                let t = (at + n - self.duck[i - 1]) as f32 / RATE / d.seconds;
                want *= 1.0 - d.amount * (1.0 - t.min(1.0)).powf(1.5);
            }
        }
        if self.volume < 0.0 {
            self.volume = want;
        }
        let step = (want - self.volume) * (n as f32 / RATE / 0.003).min(1.0) / n as f32;
        let pan = self.moved("pan", beat).unwrap_or(self.track.pan);
        let (to_room, to_echo) = (
            self.moved("room", beat).unwrap_or(self.track.room),
            self.moved("echo", beat).unwrap_or(self.track.echo),
        );
        for (i, b) in buf.iter().enumerate() {
            self.volume += step;
            let y = placed(b.map(|v| v * self.volume), pan);
            self.peak = self.peak.max(y[0].abs()).max(y[1].abs());
            self.weight.add(y);
            for s in 0..2 {
                mix[i][s] += y[s];
                room[i][s] += y[s] * to_room;
                echo[i][s] += y[s] * to_echo;
            }
        }
    }
}

/// Everything that plays a piece.
pub struct Mixer {
    pub players: Vec<Player>,
    room: Reverb,
    echo: Echoes,
    master: Vec<Running>,
    piece: Arc<Piece>,
    version: u32,
}

impl Mixer {
    pub fn new(piece: &Arc<Piece>, version: u32, samples: &Samples) -> Self {
        let mut m = Self {
            players: (0..piece.tracks.len())
                .map(|i| Player::new(piece, i, version, samples))
                .collect(),
            room: Reverb::new(),
            echo: Echoes::new(),
            master: vec![],
            piece: piece.clone(),
            version,
        };
        m.shared();
        m
    }
    fn shared(&mut self) {
        let p = &self.piece;
        self.room
            .set(p.room.size, p.room.seconds, p.room.bright, p.room.before);
        (self.echo.seconds, self.echo.again, self.echo.bright) =
            (p.echo.beats * 60.0 / p.tempo, p.echo.again, p.echo.bright);
        let on: Vec<_> = p.master.iter().filter(|e| !e.off).collect();
        if on.len() == self.master.len()
            && on.iter().zip(&self.master).all(|(a, b)| a.kind == b.kind)
        {
            on.iter()
                .zip(&mut self.master)
                .for_each(|(e, r)| r.change(e));
        } else {
            self.master = on.into_iter().filter_map(Running::new).collect();
        }
    }
    /// Go on with a changed piece from this sample.
    pub fn set(&mut self, piece: &Arc<Piece>, samples: &Samples, at: usize) {
        let mut old: Vec<Option<Player>> = std::mem::take(&mut self.players)
            .into_iter()
            .map(Some)
            .collect();
        for (i, t) in piece.tracks.iter().enumerate() {
            // A track is known by its name, or by its place when it was only renamed.
            let found = old
                .iter()
                .position(|p| p.as_ref().is_some_and(|p| p.track.name == t.name));
            let player = match found.and_then(|j| old[j].take()) {
                Some(mut p) => {
                    p.set(piece, i, self.version, samples, at);
                    p
                }
                None => {
                    let mut p = Player::new(piece, i, self.version, samples);
                    p.jump(at);
                    p
                }
            };
            self.players.push(player);
        }
        self.piece = piece.clone();
        self.shared();
    }
    pub fn jump(&mut self, at: usize) {
        self.players.iter_mut().for_each(|p| p.jump(at));
    }
    pub fn silence(&mut self) {
        self.players.iter_mut().for_each(Player::silence);
    }
    pub fn key(&mut self, track: usize, start: Start) {
        if let Some(p) = self.players.get_mut(track) {
            p.begin(start);
        }
    }
    pub fn key_up(&mut self, track: usize, pitch: u8) {
        if let Some(p) = self.players.get_mut(track) {
            p.voices
                .iter_mut()
                .filter(|v| v.pitch == pitch)
                .for_each(Voice::let_go);
        }
    }

    /// Work out the next samples, with `threads` helping each other. Everything in `out` is replaced.
    pub fn play(&mut self, at: Option<usize>, out: &mut [Pair], threads: usize) {
        let n = out.len();
        let solo = self.piece.tracks.iter().any(|t| t.solo);
        let next = AtomicUsize::new(0);
        let players: Vec<Mutex<&mut Player>> = self.players.iter_mut().map(Mutex::new).collect();
        let work = || {
            let mut sums = [vec![[0f32; 2]; n], vec![[0f32; 2]; n], vec![[0f32; 2]; n]];
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(p) = players.get(i) else { break };
                let Ok(mut p) = p.lock() else { break };
                let silent = p.track.mute || solo && !p.track.solo;
                let [mix, room, echo] = &mut sums;
                for from in (0..n).step_by(BLOCK) {
                    let r = from..(from + BLOCK).min(n);
                    p.play(
                        at.map(|a| a + from),
                        silent,
                        &mut mix[r.clone()],
                        &mut room[r.clone()],
                        &mut echo[r],
                    );
                }
            }
            sums
        };
        let threads = threads.clamp(1, players.len().max(1));
        let all = std::thread::scope(|s| {
            let helpers: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
            let mut all = vec![work()];
            all.extend(helpers.into_iter().filter_map(|h| h.join().ok()));
            all
        });
        let mut all = all.into_iter();
        let Some([mut mix, mut room, mut echo]) = all.next() else {
            return;
        };
        for [m, r, e] in all {
            for i in 0..n {
                for s in 0..2 {
                    mix[i][s] += m[i][s];
                    room[i][s] += r[i][s];
                    echo[i][s] += e[i][s];
                }
            }
        }
        for b in echo.chunks_mut(BLOCK) {
            self.echo.run(b);
        }
        for i in 0..n {
            // Echoes are heard in the room too.
            let y = self.room.next([
                room[i][0] + echo[i][0] * 0.25,
                room[i][1] + echo[i][1] * 0.25,
            ]);
            out[i] = [
                mix[i][0] + echo[i][0] + y[0] * 1.6,
                mix[i][1] + echo[i][1] + y[1] * 1.6,
            ];
        }
        mix.clear();
        for b in out.chunks_mut(BLOCK) {
            for e in &mut self.master {
                e.run(b);
            }
        }
    }
}

/// A finished piece.
pub struct Done {
    pub data: Vec<Pair>,
    /// What was needed to reach the loudness that the piece asks for. Decibels.
    pub gain: f32,
    /// Loudness of each track in the finished mix. Nothing for a silent one.
    pub tracks: Vec<Option<f32>>,
    /// How much the limiter had to hold back at most, in decibels.
    pub held: f32,
}

/// The sound files that a piece plays, read once and kept.
pub fn samples(piece: &Piece, folder: &Path) -> Result<Samples, String> {
    type Known = HashMap<PathBuf, (Option<SystemTime>, Arc<Vec<Pair>>)>;
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    let mut all = Samples::new();
    for t in piece
        .tracks
        .iter()
        .filter(|t| t.instrument.kind == Kind::Sample)
    {
        let name = &t.instrument.file;
        if all.contains_key(name) {
            continue;
        }
        let path = crate::audio::files(folder)
            .into_iter()
            .find(|f| f.0 == *name)
            .ok_or_else(|| {
                format!(
                    "track '{}': there is no sound file '{name}' in the sounds folder",
                    t.name
                )
            })?
            .1;
        let time = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok());
        let known = KNOWN.get_or_init(Default::default);
        let found = known
            .lock()
            .ok()
            .and_then(|k| k.get(&path).filter(|k| k.0 == time).map(|k| k.1.clone()));
        let data = match found {
            Some(d) => d,
            None => {
                let d = kira::sound::static_sound::StaticSoundData::from_file(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                let step = d.sample_rate as f64 / RATE as f64;
                let count = (d.frames.len() as f64 / step) as usize;
                let get = |i: usize| d.frames.get(i).map_or([0.0; 2], |f| [f.left, f.right]);
                let data: Vec<Pair> = (0..count)
                    .map(|i| {
                        let x = i as f64 * step;
                        let (a, b, k) = (get(x as usize), get(x as usize + 1), x.fract() as f32);
                        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
                    })
                    .collect();
                let data = Arc::new(data);
                if let Ok(mut k) = known.lock() {
                    k.insert(path, (time, data.clone()));
                }
                data
            }
        };
        all.insert(name.clone(), data);
    }
    Ok(all)
}

/// Work out a whole piece. `threads` decides how many processor cores may help.
pub fn render(piece: &Arc<Piece>, version: u32, samples: &Samples, threads: usize) -> Done {
    let mut mixer = Mixer::new(piece, version, samples);
    let body = (piece.seconds() * RATE).round().max(1.0) as usize;
    let mut data: Vec<Pair> = vec![];
    let most = body + (TAIL * RATE) as usize;
    while data.len() < most {
        let from = data.len();
        // An endless piece has to be cut exactly at its end, so chunks never cross it.
        let n = CHUNK.min(if from < body {
            body - from
        } else {
            most - from
        });
        data.resize(from + n, [0.0; 2]);
        // Notes that would start after the end belong to nothing.
        mixer.play((from < body).then_some(from), &mut data[from..], threads);
        if from >= body && data[from..].iter().flatten().all(|v| v.abs() < 2e-4) {
            break;
        }
    }
    if piece.endless {
        // What still rings at the end is heard over the beginning, where the next round starts.
        let tail = data.split_off(body);
        for (i, t) in tail.into_iter().enumerate() {
            let d = &mut data[i % body];
            *d = [d[0] + t[0], d[1] + t[1]];
        }
    }
    let now = measure::loudness(&data);
    let gain = if now > -90.0 {
        (piece.loudness - now).clamp(-40.0, 40.0)
    } else {
        0.0
    };
    let push = from_db(gain);
    let mut limiter = Limiter::new();
    let ahead = 96;
    // Run it in, so that the start of an endless piece fits its end. The limiter answers a moment late.
    let run_in = if piece.endless {
        (RATE as usize).min(body)
    } else {
        0
    };
    let before: Vec<Pair> = data[data.len() - run_in..].to_vec();
    let after: Vec<Pair> = if piece.endless {
        data[..ahead.min(body)].to_vec()
    } else {
        vec![[0.0; 2]; ahead]
    };
    let mut all = before;
    let top = data.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs())) * push;
    all.append(&mut data);
    all.extend(after);
    limiter.run(&mut all, push, TOP, 0.12);
    let mut data: Vec<Pair> = all.split_off(run_in + ahead);
    if !piece.endless {
        // Leave out the silence at the end, and never end with a click.
        let last = data
            .iter()
            .rposition(|d| d[0].abs().max(d[1].abs()) > 1e-4)
            .unwrap_or(0);
        data.truncate((last + 1).max(480));
        let n = data.len();
        for (i, d) in data.iter_mut().rev().take(480.min(n)).enumerate() {
            *d = d.map(|v| v * i as f32 / 480.0);
        }
    }
    Done {
        data,
        gain,
        tracks: mixer
            .players
            .iter()
            .map(|p| p.weight.loudness().filter(|l| *l > -70.0).map(|l| l + gain))
            .collect(),
        held: (super::dsp::to_db(top) - super::dsp::to_db(TOP)).max(0.0),
    }
}

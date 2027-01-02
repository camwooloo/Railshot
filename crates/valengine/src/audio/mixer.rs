//! Mixes the sounds, where the original uses XAudio2. `Player` is for the game and decides what plays and how loud; `Output` is for the
//! thread that feeds the sound card. They only send each other notes, so neither ever waits for the other, and everything that was made
//! for a sound is also released by the game.
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent, Variation};
use crate::math::clamp;
use crate::random::Random;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};

/// Samples per second of the mix.
pub const RATE: u32 = 48_000;
/// Sounds at once.
const MOST: usize = 160;
/// A change of volume or place takes this many samples, so that it never clicks.
const SMOOTH: usize = 480;

/// How much of left and right goes to left and right. One channel: only the first two.
type Places = [f32; 4];
/// Seconds, from any start.
pub type Seconds = Box<dyn Fn() -> f64 + Send>;

enum Pcm {
    Of(Arc<SoundEvent>, usize, usize),
    /// What the walls left of it.
    Own(Vec<i16>),
    Wave(Arc<Variation>),
}

impl Pcm {
    fn all(&self) -> &[i16] {
        match self {
            Pcm::Of(e, voice, variation) => &e.voices[*voice].variations[*variation].pcm,
            Pcm::Own(v) => v,
            Pcm::Wave(v) => &v.pcm,
        }
    }
}

/// One sound in the mix. Places in it are counted in samples, with 32 bits behind the point.
struct Running {
    id: u32,
    pcm: Pcm,
    channels: usize,
    rate: u32,
    /// Silence before it.
    lacks: u64,
    at: u64,
    step: u64,
    circles: bool,
    /// Past the limiter and the volume of everything.
    apart: bool,
    volume: f32,
    /// What it is going to.
    volume_to: f32,
    places: Places,
    places_to: Places,
    fresh: bool,
}

const ONE: u64 = 1 << 32;

fn step_of(rate: u32, ratio: f32) -> u64 {
    (f64::from(rate) / f64::from(RATE) * f64::from(ratio) * ONE as f64) as u64
}

impl Running {
    /// Adds its part. False when nothing of it is left.
    fn mix(&mut self, to: &mut [[f32; 2]]) -> bool {
        let mut first = 0;
        if self.lacks > 0 {
            let n = self.lacks.div_ceil(self.step.max(1)).min(to.len() as u64);
            first = n as usize;
            let went = n * self.step;
            if went < self.lacks {
                self.lacks -= went;
                return true;
            }
            self.at += went - self.lacks;
            self.lacks = 0;
        }
        let pcm = self.pcm.all();
        let n = (pcm.len() / self.channels) as u64;
        let length = n << 32;
        let goal = self.places_to.map(|p| p * self.volume_to / 32768.0);
        let mut now = if std::mem::take(&mut self.fresh) {
            goal
        } else {
            self.places.map(|p| p * self.volume / 32768.0)
        };
        let part = (to.len() as f32 / SMOOTH as f32).min(1.0);
        let more: Places = std::array::from_fn(|k| (goal[k] - now[k]) * part / to.len() as f32);
        let (volume, places) = (self.volume, self.places);
        self.volume = volume + (self.volume_to - volume) * part;
        self.places = std::array::from_fn(|k| places[k] + (self.places_to[k] - places[k]) * part);
        for k in 0..4 {
            now[k] += more[k] * first as f32;
        }
        let circles = self.circles;
        for o in &mut to[first..] {
            if self.at >= length {
                if !circles || n == 0 {
                    return false;
                }
                self.at %= length;
            }
            let (k, part) = (
                (self.at >> 32) as usize,
                (self.at as u32) as f32 / ONE as f32,
            );
            let next = match k + 1 {
                m if (m as u64) < n => m,
                _ if circles => 0,
                _ => k,
            };
            let at = |channel: usize| {
                let of = |k: usize| f32::from(pcm[k * self.channels + channel]);
                let a = of(k);
                a + (of(next) - a) * part
            };
            if self.channels == 1 {
                let x = at(0);
                o[0] += x * now[0];
                o[1] += x * now[1];
            } else {
                let (l, r) = (at(0), at(1));
                o[0] += l * now[0] + r * now[2];
                o[1] += l * now[1] + r * now[3];
            }
            for k in 0..4 {
                now[k] += more[k];
            }
            self.at += self.step;
        }
        circles || self.at < length
    }
}

enum Note {
    Start(Box<Running>),
    Volume(u32, f32),
    Places(u32, Places),
    Step(u32, f32),
    End(u32),
    EndAll,
    /// The volume of everything but what is apart.
    Level(f32),
}

/// The sum of the layers of a shot goes past the maximum, and without this it crackles. What comes in leaves one short block later: that
/// is how it can already be lower when the peak arrives.
struct Limiter {
    held: [[f32; 2]; Limiter::BLOCK],
    gain: f32,
    /// What the block that is held asks for.
    asks: f32,
}

impl Limiter {
    const BLOCK: usize = 64;
    /// Seconds until it lets go of most of it.
    const RELEASE: f32 = 0.08;

    fn run(&mut self, block: &mut [[f32; 2]; Limiter::BLOCK]) {
        let peak = block
            .iter()
            .flatten()
            .fold(0.0f32, |p, x| if x.abs() > p { x.abs() } else { p });
        let asks = if peak > 1.0 { 1.0 / peak } else { 1.0 };
        let back = 1.0 - (-(Self::BLOCK as f32) / (RATE as f32 * Self::RELEASE)).exp();
        let free = self.gain + (1.0 - self.gain) * back;
        let to = free.min(self.asks).min(asks);
        let from = self.gain;
        for (k, (o, h)) in block.iter_mut().zip(&mut self.held).enumerate() {
            let g = from + (to - from) * (k as f32 / Self::BLOCK as f32);
            (*o, *h) = (h.map(|x| x * g), *o);
        }
        (self.gain, self.asks) = (to, asks);
    }
}

/// Gives the sound card what it asks for.
pub struct Output {
    notes: Receiver<Note>,
    done: SyncSender<Box<Running>>,
    /// What already ended, when the game has not taken the last ones yet.
    waits: Vec<Box<Running>>,
    running: Vec<Box<Running>>,
    limiter: Limiter,
    level: f32,
    level_to: f32,
    peak: Arc<AtomicU32>,
    ready: [[f32; 2]; Limiter::BLOCK],
    given: usize,
}

impl Output {
    fn of(&mut self, id: u32) -> Option<&mut Box<Running>> {
        self.running.iter_mut().find(|r| r.id == id)
    }

    fn read_notes(&mut self) {
        while let Ok(note) = self.notes.try_recv() {
            self.take(note);
        }
        self.give_back();
    }

    fn take(&mut self, note: Note) {
        match note {
            Note::Start(r) => self.running.push(r),
            Note::Volume(id, v) => {
                if let Some(r) = self.of(id) {
                    r.volume_to = v;
                }
            }
            Note::Places(id, p) => {
                if let Some(r) = self.of(id) {
                    r.places_to = p;
                }
            }
            Note::Step(id, ratio) => {
                if let Some(r) = self.of(id) {
                    r.step = step_of(r.rate, ratio);
                }
            }
            Note::End(id) => {
                if let Some(k) = self.running.iter().position(|r| r.id == id) {
                    self.waits.push(self.running.remove(k));
                }
            }
            Note::EndAll => self.waits.append(&mut self.running),
            Note::Level(v) => self.level_to = v,
        }
    }

    fn give_back(&mut self) {
        while let Some(r) = self.waits.pop() {
            match self.done.try_send(r) {
                Ok(()) | Err(TrySendError::Disconnected(_)) => {}
                Err(TrySendError::Full(r)) => {
                    self.waits.push(r);
                    break;
                }
            }
        }
    }

    fn block(&mut self) {
        self.read_notes();
        let mut apart = [[0.0f32; 2]; Limiter::BLOCK];
        let mut all = [[0.0f32; 2]; Limiter::BLOCK];
        let mut k = 0;
        while let Some(r) = self.running.get_mut(k) {
            if r.mix(if r.apart { &mut apart } else { &mut all }) {
                k += 1;
            } else {
                let r = self.running.remove(k);
                self.waits.push(r);
            }
        }
        self.limiter.run(&mut all);
        let peak = all.iter().flatten().fold(0.0f32, |p, x| p.max(x.abs()));
        self.peak.store(peak.to_bits(), Ordering::Relaxed);
        let more = (self.level_to - self.level) / SMOOTH as f32;
        for ((o, x), a) in self.ready.iter_mut().zip(&all).zip(&apart) {
            *o = std::array::from_fn(|k| (x[k] * self.level + a[k]).clamp(-1.0, 1.0));
            self.level += more;
        }
        self.given = 0;
    }

    /// Left and right, at `RATE`.
    pub fn fill(&mut self, to: &mut [[f32; 2]]) {
        let mut to = to;
        while !to.is_empty() {
            if self.given == Limiter::BLOCK {
                self.block();
            }
            let n = to.len().min(Limiter::BLOCK - self.given);
            let (now, rest) = to.split_at_mut(n);
            now.copy_from_slice(&self.ready[self.given..self.given + n]);
            self.given += n;
            to = rest;
        }
    }
}

struct Voice {
    id: u32,
    owner: Arc<SoundEvent>,
    vanishes: f32,
    /// What the output was told last.
    set: f32,
    enters: f64,
    exits: f64,
    crosses: f32,
    volume: f32,
    recovery: bool,
    circles: bool,
    /// Of a sound that is followed: which of the voices of its event.
    layer: Option<usize>,
    /// The same, of any sound.
    part: usize,
    which: i32,
    channels: usize,
    /// The volume by distance and by shape, and the pitch it began with.
    distance: f32,
    shaped: f32,
    ratio: f32,
    /// When it is first heard, and when it was told to stop.
    born: f64,
    left: f64,
    /// Seconds of each.
    comes: f32,
    goes: f32,
}

impl Voice {
    fn stays(&self) -> bool {
        self.vanishes == 1.0 && self.left == 0.0
    }

    /// The curves of Wwise for each one.
    fn volume_at(&self, t: f64) -> f32 {
        let come = if self.comes > 0.0 {
            ((t - self.born) / f64::from(self.comes)).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let go = if self.left > 0.0 {
            ((t - self.left) / f64::from(self.goes)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        self.volume * self.distance * self.shaped * come * (3.0 - come) / 2.0
            * (1.0 - go * (1.0 + go) / 2.0)
    }

    fn end(&mut self, t: f64, quickly: f32) {
        if !self.stays() {
            return;
        }
        if self.goes > 0.0 {
            self.left = t;
        } else {
            self.vanishes = quickly;
        }
    }
}

/// A long one, which whoever started it places.
struct Wave {
    id: u32,
    channels: usize,
    gain: f32,
    side: f32,
}

struct Lap {
    owner: Arc<SoundEvent>,
    part: usize,
    gain: f32,
    when: f64,
    /// Endless without a number.
    missing: Option<i32>,
}

/// How a voice starts.
struct Start<'a> {
    gain: f32,
    side: f32,
    lag: f32,
    repeats: bool,
    apart: bool,
    muffle: &'a Muffle,
}

const CLEAR: Muffle = Muffle {
    dull: Muffle::CLEAR,
    low: Muffle::CLEAR,
    high: Muffle::CLEAR,
    gain: 0.0,
};

impl Default for Start<'_> {
    fn default() -> Self {
        Self {
            gain: 1.0,
            side: 0.0,
            lag: 0.0,
            repeats: false,
            apart: false,
            muffle: &CLEAR,
        }
    }
}

/// Each event adds several voices, and each voice rolls a variation without repeating the last.
pub struct Player {
    notes: Sender<Note>,
    done: Receiver<Box<Running>>,
    now: Seconds,
    random: Random,
    voices: Vec<Voice>,
    laps: Vec<Lap>,
    waves: Vec<Wave>,
    next: u32,
    peak: Arc<AtomicU32>,
}

fn volume_at(c: &[f32], dist: f32) -> f32 {
    let Some(last) = c.len().checked_sub(1) else {
        return 0.0;
    };
    let x = clamp(dist / 250.0, 0.0, last as f32);
    let k = x as usize;
    let n = (k + 1).min(last);
    c[k] + (c[n] - c[k]) * (x - k as f32)
}

/// From -1 (left) to 1 (right).
fn places(channels: usize, side: f32) -> Places {
    let a = (clamp(side * 0.8, -1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    let root = std::f32::consts::SQRT_2;
    let (l, r) = (a.cos() * root, a.sin() * root);
    if channels == 1 {
        [l, r, 0.0, 0.0]
    } else {
        [l, 0.0, 0.0, r]
    }
}

/// Both halves. `now`: what time it is, for the loops and for what comes and goes.
pub fn mixer(now: Seconds, seed: u32) -> (Player, Output) {
    let (notes, to_output) = channel();
    let (done, to_player) = sync_channel(MOST * 2);
    let peak = Arc::new(AtomicU32::new(0));
    let player = Player {
        notes,
        done: to_player,
        now,
        random: Random::new(seed),
        voices: Vec::new(),
        laps: Vec::new(),
        waves: Vec::new(),
        next: 0,
        peak: peak.clone(),
    };
    let output = Output {
        notes: to_output,
        done,
        waits: Vec::with_capacity(MOST * 2),
        running: Vec::with_capacity(MOST * 2),
        limiter: Limiter {
            held: [[0.0; 2]; Limiter::BLOCK],
            gain: 1.0,
            asks: 1.0,
        },
        level: 0.0,
        level_to: 0.0,
        peak,
        ready: [[0.0; 2]; Limiter::BLOCK],
        given: Limiter::BLOCK,
    };
    (player, output)
}

impl Player {
    fn tell(&self, note: Note) {
        let _ = self.notes.send(note);
    }

    fn set_volume(&mut self, k: usize, v: f32) {
        self.voices[k].set = v;
        self.tell(Note::Volume(self.voices[k].id, v));
    }

    /// True when it started; then it is the last one.
    fn voice(&mut self, e: &Arc<SoundEvent>, part: usize, s: &Start) -> bool {
        if self.voices.len() >= MOST {
            // the oldest leaves, as it is already near its end
            let old = self.voices.remove(0);
            self.tell(Note::End(old.id));
        }
        let v = &e.voices[part];
        let n = v.variations.len();
        if n == 0 {
            return false;
        }
        if e.most > 0 {
            let mut own = (0..self.voices.len()).filter(|k| Arc::ptr_eq(&self.voices[*k].owner, e));
            if let Some(oldest) = own.next()
                && own.count() + 1 >= e.most
            {
                let old = self.voices.remove(oldest);
                self.tell(Note::End(old.id));
            }
        }
        let mut i = self.random.pick(n);
        if n > 1 && i == v.last.load(Ordering::Relaxed) {
            i = (i + 1) % n;
        }
        let mut gain = s.gain;
        if v.quieter < v.louder {
            gain *= 10f32.powf(self.random.between(v.quieter, v.louder) / 20.0);
        }
        v.last.store(i, Ordering::Relaxed);
        let sound = &v.variations[i];
        let late = v.lag + s.lag;
        // what is already gone of it
        let gone = ((-late).max(0.0) * sound.rate as f32) as usize;
        if gone * sound.channels >= sound.pcm.len() {
            return false;
        }
        // the delay of the game is silence before the sound, exact to the sample
        let lacks = (clamp(late, 0.0, 60.0) * sound.rate as f32) as u64;
        let pcm = if s.muffle.is_clear() {
            Pcm::Of(e.clone(), part, i)
        } else {
            Pcm::Own(s.muffle.apply(sound))
        };
        let circles = s.repeats && v.circles();
        let volume = v.gain * gain;
        let set = if v.enters > 0.0 { 0.0 } else { volume };
        let mut ratio = 1.0;
        if v.cent_max != v.cent_min || v.cent_min != 0.0 {
            let (least, most) = (v.cent_min.min(v.cent_max), v.cent_min.max(v.cent_max));
            ratio = 2f32.powf(self.random.between(least, most + 1e-3) / 1200.0);
        }
        self.next = self.next.wrapping_add(1);
        let to = places(sound.channels, s.side);
        self.tell(Note::Start(Box::new(Running {
            id: self.next,
            pcm,
            channels: sound.channels,
            rate: sound.rate,
            lacks: lacks << 32,
            at: (gone as u64) << 32,
            step: step_of(sound.rate, ratio),
            circles,
            apart: s.apart,
            volume: set,
            volume_to: set,
            places: to,
            places_to: to,
            fresh: true,
        })));
        let t = (self.now)();
        let crosses = s.repeats && v.crosses > 0.0;
        self.voices.push(Voice {
            id: self.next,
            owner: e.clone(),
            vanishes: 1.0,
            set,
            enters: 0.0,
            exits: if crosses {
                t + f64::from(v.lag) + f64::from(s.lag) + f64::from(v.recovery)
            } else {
                0.0
            },
            crosses: if crosses { v.crosses } else { 0.0 },
            volume,
            recovery: s.repeats,
            circles,
            layer: None,
            part: 0,
            which: 0,
            channels: sound.channels,
            distance: 1.0,
            shaped: 1.0,
            ratio,
            born: t + f64::from(late.max(0.0)),
            left: 0.0,
            comes: v.enters,
            goes: e.goes,
        });
        true
    }

    /// Once per frame. `volume`: of everything but `play_apart`.
    pub fn update(&mut self, volume: f32) {
        self.tell(Note::Level(clamp(volume, 0.0, 1.0)));
        let t = (self.now)();
        let mut i = 0;
        while let Some(r) = self.laps.get(i) {
            // the next lap: another roll, without the initial delay
            if t < r.when {
                i += 1;
                continue;
            }
            let (owner, part, gain) = (r.owner.clone(), r.part, r.gain);
            let v = &owner.voices[part];
            let start = Start {
                gain,
                lag: -v.lag,
                repeats: true,
                ..Default::default()
            };
            if self.voice(&owner, part, &start) && v.crosses > 0.0 {
                let k = self.voices.len() - 1;
                self.voices[k].enters = t;
                self.set_volume(k, 0.0);
            }
            let r = &mut self.laps[i];
            r.when = (r.when + f64::from(v.recovery)).max(t);
            r.missing = r.missing.map(|n| n - 1);
            if r.missing == Some(0) {
                self.laps.remove(i);
            } else {
                i += 1;
            }
        }
        for k in 0..self.voices.len() {
            let v = &self.voices[k];
            if v.vanishes != 1.0 {
                continue;
            }
            if v.crosses > 0.0 {
                let c = f64::from(v.crosses);
                let come = if v.enters > 0.0 {
                    (t - v.enters) / c
                } else {
                    1.0
                };
                let both = come.clamp(0.0, 1.0) * (1.0 - (t - v.exits) / c).clamp(0.0, 1.0);
                self.set_volume(k, v.volume * both as f32);
            } else if v.comes > 0.0 || v.left > 0.0 {
                self.set_volume(k, v.volume_at(t));
            }
        }
        let ended: Vec<u32> = self.done.try_iter().map(|r| r.id).collect();
        self.waves.retain(|w| !ended.contains(&w.id));
        let notes = &self.notes;
        self.voices.retain_mut(|v| {
            if ended.contains(&v.id) {
                return false;
            }
            let mut gone = v.left > 0.0 && t - v.left >= f64::from(v.goes);
            if !gone && v.vanishes < 1.0 {
                v.vanishes *= 0.8;
                v.set *= 0.8;
                let _ = notes.send(Note::Volume(v.id, v.set));
                gone = v.vanishes < 0.01;
            }
            if gone {
                let _ = notes.send(Note::End(v.id));
            }
            !gone
        });
    }

    /// How many sounds there are now.
    pub fn sounding(&self) -> usize {
        self.voices.len()
    }

    /// Highest level of the last block, after the limiter.
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak.load(Ordering::Relaxed))
    }

    fn of<'a>(
        voices: &'a mut [Voice],
        e: &'a Arc<SoundEvent>,
    ) -> impl Iterator<Item = &'a mut Voice> {
        voices.iter_mut().filter(|v| Arc::ptr_eq(&v.owner, e))
    }
}

impl Speaker for Player {
    fn play_at(&mut self, e: &Arc<SoundEvent>, lag: f32, repeats: bool, gain: f32) {
        let same = |o: &Arc<SoundEvent>| Arc::ptr_eq(o, e);
        if repeats
            && (self.laps.iter().any(|r| same(&r.owner))
                || (self.voices.iter()).any(|v| same(&v.owner) && v.circles && v.stays()))
        {
            return; // already looping
        }
        for (part, v) in e.voices.iter().enumerate() {
            let r = repeats && v.recovery > 0.0;
            let start = Start {
                gain,
                lag,
                repeats: r,
                ..Default::default()
            };
            if self.voice(e, part, &start)
                && let Some(last) = self.voices.last_mut()
            {
                last.part = part;
            }
            if r && v.times != 1 && !v.circles() {
                self.laps.push(Lap {
                    owner: e.clone(),
                    part,
                    gain,
                    when: (self.now)() + f64::from(v.lag) + f64::from(lag) + f64::from(v.recovery),
                    missing: (v.times > 0).then_some(v.times - 1),
                });
            }
        }
    }

    fn shape(&mut self, e: &Arc<SoundEvent>, gains: &[f32], cents: &[f32], which: i32) {
        let t = (self.now)();
        for v in Self::of(&mut self.voices, e) {
            if v.which != which || !v.stays() {
                continue;
            }
            if let Some(g) = gains.get(v.part) {
                v.shaped = *g;
                v.set = v.volume_at(t);
                let _ = self.notes.send(Note::Volume(v.id, v.set));
            }
            if let Some(c) = cents.get(v.part) {
                let ratio = clamp(v.ratio * 2f32.powf(c / 1200.0), 0.5, 2.0);
                let _ = self.notes.send(Note::Step(v.id, ratio));
            }
        }
    }

    fn start_wave(
        &mut self,
        wave: &Arc<Variation>,
        around: bool,
        from: f32,
        ratio: f32,
        at: [f32; 2],
    ) -> u32 {
        self.next = self.next.wrapping_add(1).max(1);
        let long = (wave.pcm.len() / wave.channels) as f32;
        let to = places(wave.channels, at[1]);
        self.tell(Note::Start(Box::new(Running {
            id: self.next,
            pcm: Pcm::Wave(wave.clone()),
            channels: wave.channels,
            rate: wave.rate,
            lacks: 0,
            at: ((clamp(from, 0.0, 1.0) * long) as u64) << 32,
            step: step_of(wave.rate, clamp(ratio, 0.5, 2.0)),
            circles: around,
            apart: false,
            volume: at[0],
            volume_to: at[0],
            places: to,
            places_to: to,
            fresh: true,
        })));
        self.waves.push(Wave {
            id: self.next,
            channels: wave.channels,
            gain: at[0],
            side: at[1],
        });
        self.next
    }

    fn place_wave(&mut self, id: u32, gain: f32, side: f32) {
        let Some(w) = self.waves.iter_mut().find(|w| w.id == id) else {
            return;
        };
        if (w.gain - gain).abs() > 1e-4 {
            w.gain = gain;
            let _ = self.notes.send(Note::Volume(id, gain));
        }
        if (w.side - side).abs() > 0.01 {
            w.side = side;
            let _ = self.notes.send(Note::Places(id, places(w.channels, side)));
        }
    }

    fn is_wave_over(&self, id: u32) -> bool {
        !self.waves.iter().any(|w| w.id == id)
    }

    fn end_wave(&mut self, id: u32) {
        self.waves.retain(|w| w.id != id);
        self.tell(Note::End(id));
    }

    fn play_apart(&mut self, e: &Arc<SoundEvent>, volume: f32) {
        for part in 0..e.voices.len() {
            let start = Start {
                gain: volume,
                apart: true,
                ..Default::default()
            };
            self.voice(e, part, &start);
        }
    }

    fn stop(&mut self, e: &Arc<SoundEvent>) {
        self.laps.retain(|r| !Arc::ptr_eq(&r.owner, e));
        let t = (self.now)();
        Self::of(&mut self.voices, e).for_each(|v| v.end(t, 0.8));
    }

    fn stop_one(&mut self, e: &Arc<SoundEvent>, which: i32) {
        let t = (self.now)();
        Self::of(&mut self.voices, e)
            .filter(|v| v.which == which)
            .for_each(|v| v.end(t, 0.8));
    }

    fn stop_loops(&mut self, e: &Arc<SoundEvent>) {
        self.laps.retain(|r| !Arc::ptr_eq(&r.owner, e));
        Self::of(&mut self.voices, e)
            .filter(|v| v.recovery && v.vanishes == 1.0)
            .for_each(|v| v.vanishes = 0.97);
    }

    fn play_distant(
        &mut self,
        e: &Arc<SoundEvent>,
        curves: &Curves,
        dist: f32,
        side: f32,
        muffle: &Muffle,
    ) {
        for (part, (v, c)) in e.voices.iter().zip(curves).enumerate() {
            let gain = volume_at(c, dist);
            if gain * v.gain > 0.02 {
                let start = Start {
                    gain,
                    side,
                    muffle,
                    ..Default::default()
                };
                self.voice(e, part, &start);
            }
        }
    }

    fn play_followed(
        &mut self,
        e: &Arc<SoundEvent>,
        curves: &Curves,
        dist: f32,
        side: f32,
        from: f32,
        which: i32,
    ) {
        for part in 0..e.voices.len().min(curves.len()) {
            let start = Start {
                side,
                lag: -from,
                repeats: e.voices[part].circles(),
                ..Default::default()
            };
            if self.voice(e, part, &start)
                && let Some(last) = self.voices.last_mut()
            {
                (last.layer, last.part, last.which) = (Some(part), part, which);
            }
        }
        self.follow(e, curves, dist, side, which);
    }

    fn follow(&mut self, e: &Arc<SoundEvent>, curves: &Curves, dist: f32, side: f32, which: i32) {
        let t = (self.now)();
        for v in Self::of(&mut self.voices, e) {
            let Some(c) = v.layer.and_then(|l| curves.get(l)) else {
                continue;
            };
            if v.which != which || v.vanishes != 1.0 {
                continue;
            }
            v.distance = volume_at(c, dist);
            v.set = v.volume_at(t);
            let _ = self.notes.send(Note::Volume(v.id, v.set));
            let _ = (self.notes).send(Note::Places(v.id, places(v.channels, side)));
        }
    }

    fn mute_all(&mut self) {
        self.tell(Note::EndAll);
        self.voices.clear();
        self.laps.clear();
        self.waves.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::event::{SoundVoice, Variation};

    fn event(pcm: Vec<i16>, rate: u32, channels: usize) -> Arc<SoundEvent> {
        Arc::new(SoundEvent {
            name: "test".into(),
            voices: vec![SoundVoice {
                variations: vec![Variation {
                    channels,
                    rate,
                    pcm,
                }],
                ..Default::default()
            }],
            goes: 0.0,
            most: 0,
        })
    }

    fn start() -> (Player, Output) {
        let (mut p, mut o) = mixer(Box::new(|| 1.0), 1);
        p.update(1.0);
        o.fill(&mut vec![[0.0; 2]; 48_000]); // until the volume is there
        (p, o)
    }

    #[test]
    fn a_sound_comes_out_as_it_is_and_ends() {
        let (mut p, mut o) = start();
        let e = event((0..200).map(|k| k * 100).collect(), RATE, 1);
        p.play(&e, 10.0 / 48_000.0, false);
        let mut out = vec![[0.0; 2]; 640];
        o.fill(&mut out);
        let first = Limiter::BLOCK + 10;
        assert!(out[..first].iter().all(|x| *x == [0.0; 2]));
        for (k, x) in out[first..first + 200].iter().enumerate() {
            let want = k as f32 * 100.0 / 32768.0;
            assert!((x[0] - want).abs() < 1e-3 && x[0] == x[1], "{k}: {x:?}");
        }
        assert!(out[first + 200..].iter().all(|x| *x == [0.0; 2]));
        assert_eq!(p.sounding(), 1);
        p.update(1.0);
        assert_eq!(p.sounding(), 0);
        assert_eq!(Arc::strong_count(&e), 1);
    }

    #[test]
    fn together_they_never_go_past_the_maximum() {
        let (mut p, mut o) = start();
        let wave = |k: i32| ((k as f32 * 0.05).sin() * 32000.0) as i16;
        let e = event((0..9600).map(wave).collect(), RATE, 1);
        for _ in 0..8 {
            p.play(&e, 0.001, false);
        }
        let mut out = vec![[0.0; 2]; 9600];
        o.fill(&mut out);
        let most = out.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(most > 0.9 && most <= 1.0001, "{most}");
        // without steps, which would be heard as crackling
        let step = out.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        assert!(step.fold(0.0, f32::max) < 0.2);
    }

    #[test]
    fn the_sides_and_other_rates() {
        let (mut p, mut o) = start();
        let e = event(vec![16384; 4410], 44_100, 1);
        p.play_distant(&e, &vec![vec![1.0, 0.0]], 125.0, 1.0, &Muffle::default());
        let mut out = vec![[0.0; 2]; 5000];
        o.fill(&mut out);
        let x = out[2000];
        assert!(x[1] > 0.33 && x[0] < 0.06, "{x:?}");
        let heard = out.iter().filter(|x| x[1] > 0.1).count();
        assert!((4795..=4805).contains(&heard), "{heard}");
    }

    #[test]
    fn what_circles_has_no_gap() {
        let (mut p, mut o) = start();
        let mut e = event(vec![8192; 4800], RATE, 2);
        let v = &mut Arc::get_mut(&mut e).unwrap().voices[0];
        (v.recovery, v.times) = (0.05, 0);
        p.play(&e, 0.0, true);
        let mut out = vec![[0.0; 2]; 20_000];
        o.fill(&mut out);
        assert!(out[100..].iter().all(|x| (x[0] - 0.25).abs() < 1e-3));
        p.stop(&e);
        for _ in 0..30 {
            p.update(1.0);
            o.fill(&mut out[..480]);
        }
        assert_eq!(p.sounding(), 0);
        assert_eq!(out[400], [0.0; 2]);
    }
}

//! What a map sounds like with nobody in it: the tone of the room one is in, and what sounds in one place. The sounds and the numbers are
//! the ones of the game; how long a room takes to give way to the next one is the original's own.
use crate::app::jobs::Later;
use crate::assets::reader::{FileReader, Result};
use crate::audio::Speaker;
use crate::audio::event::Variation;
use crate::math::{Vec3, clamp, dot, length, vec3};
use crate::random::Random;
use std::path::PathBuf;
use std::sync::Arc;

/// Seconds between the tone of a room and the next.
const CHANGE: f32 = 0.8;
/// Below this, -54 dB, nothing is played.
const HEARD: f32 = 0.002;
const ROUNDS: i32 = 24;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Once,
    Around,
    /// After a pause.
    Again,
}

struct Voice {
    gain: f32,
    cents: [f32; 2],
    lag: f32,
    kind: Kind,
    pause: f32,
    longest: f32,
    waves: Vec<usize>,
    curve: Vec<f32>,
}

struct Room {
    sound: usize,
    priority: f32,
    /// A normal and a distance each.
    sides: Vec<[f32; 4]>,
}

struct Place {
    sound: usize,
    reach: f32,
    delay: f32,
    /// The ones it sounds in, once in each, this long after it begins. None: it has nothing to do with them.
    rounds: Vec<i32>,
    at: Vec<Vec3>,
}

struct Data {
    waves: Vec<Arc<Variation>>,
    sounds: Vec<Vec<Voice>>,
    rooms: Vec<Room>,
    places: Vec<Place>,
}

/// One voice of a room or of a place.
#[derive(Clone, Default)]
struct Playing {
    /// 0: silent.
    id: u32,
    again: f64,
    last: Option<usize>,
}

#[derive(Clone, Default)]
struct Source {
    sound: usize,
    /// Of a room: 0 to 1, as one comes in and leaves.
    level: f32,
    voices: Vec<Playing>,
    /// Another round began.
    stale: bool,
}

pub struct Ambience {
    reading: Later<Option<Data>>,
    data: Option<Data>,
    /// A tone for each sound of the rooms, since several rooms share it; one for each place.
    tones: Vec<Source>,
    spots: Vec<Source>,
    round: i32,
    round_at: f64,
    random: Random,
}

fn volume_at(c: &[f32], dist: f32) -> f32 {
    let last = c.len() - 1;
    let x = clamp(dist / 250.0, 0.0, last as f32);
    let (k, n) = (x as usize, (x as usize + 1).min(last));
    c[k] + (c[n] - c[k]) * (x - k as f32)
}

/// A long sound comes at a quarter of its size, as MS ADPCM: blocks with these samples and bytes for each channel.
fn unpack(data: &[u8], channels: usize) -> Vec<i16> {
    const SAMPLES: usize = 128;
    const BYTES: usize = 70;
    const PAIRS: [[i32; 2]; 7] = [
        [256, 0],
        [512, -256],
        [0, 0],
        [192, 64],
        [240, 0],
        [460, -208],
        [392, -232],
    ];
    const GROWS: [i32; 16] = [
        230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230,
    ];
    let mut all = Vec::with_capacity(data.len() / BYTES * SAMPLES);
    for b in data.chunks_exact(BYTES * channels) {
        let word = |k: usize, c: usize| {
            let at = channels + (k * channels + c) * 2;
            i32::from(i16::from_le_bytes([b[at], b[at + 1]]))
        };
        let mut of: [_; 2] = std::array::from_fn(|c| {
            let c = c.min(channels - 1);
            let pair = PAIRS[usize::from(b[c]).min(6)];
            (pair, word(0, c), word(1, c), word(2, c)) // the step, the last sample and the one before
        });
        for k in [2, 1] {
            all.extend((0..channels).map(|c| word(k, c) as i16));
        }
        let halves = b[7 * channels..].iter().flat_map(|x| [x >> 4, x & 15]);
        for (i, half) in halves.enumerate() {
            let (pair, step, last, before) = &mut of[i % channels];
            let signed = i32::from(half) - if half > 7 { 16 } else { 0 };
            let guess = (*last * pair[0] + *before * pair[1]) >> 8;
            let now = (guess + signed * *step).clamp(-32768, 32767);
            (*before, *last) = (*last, now);
            *step = ((GROWS[usize::from(half)] * *step) >> 8).max(16);
            all.push(now as i16);
        }
    }
    all
}

impl Data {
    fn read(bytes: &[u8]) -> Result<Self> {
        let mut l = FileReader::new(bytes);
        let mark = l.bytes(4)?;
        let has_rounds = match mark {
            b"TRN1" => false,
            b"TRN2" => true,
            _ => return Err("ambience from another version".into()),
        };
        let bad = || "bad ambience";
        let mut waves = Vec::new();
        for _ in 0..l.count(12)? {
            let (channels, rate) = (l.int()?, l.int()?);
            let data: Vec<u8> = l.list()?;
            if !(1..=2).contains(&channels) || !(8000..=48000).contains(&rate) || data.is_empty() {
                return Err(bad().into());
            }
            waves.push(Arc::new(Variation {
                channels: channels as usize,
                rate: rate as u32,
                pcm: unpack(&data, channels as usize),
            }));
        }
        let mut sounds = Vec::new();
        for _ in 0..l.count(4)? {
            let mut s = Vec::new();
            for _ in 0..l.count(32)? {
                let v = Voice {
                    gain: l.float()?,
                    cents: l.one()?,
                    lag: l.float()?,
                    kind: match l.int()? {
                        0 => Kind::Once,
                        1 => Kind::Around,
                        _ => Kind::Again,
                    },
                    pause: l.float()?,
                    longest: l.float()?,
                    waves: l.list::<i32>()?.iter().map(|&w| w as usize).collect(),
                    curve: l.many(41)?,
                };
                if v.waves.is_empty() || v.waves.iter().any(|&w| w >= waves.len()) {
                    return Err(bad().into());
                }
                s.push(v);
            }
            sounds.push(s);
        }
        let some = sounds.len();
        let sound = |l: &mut FileReader| -> Result<usize> {
            let s = l.int()? as usize;
            if s < some { Ok(s) } else { Err(bad().into()) }
        };
        let mut rooms = Vec::new();
        for _ in 0..l.count(12)? {
            rooms.push(Room {
                sound: sound(&mut l)?,
                priority: l.float()?,
                sides: l.list()?,
            });
        }
        let mut places = Vec::new();
        for _ in 0..l.count(12)? {
            places.push(Place {
                sound: sound(&mut l)?,
                reach: l.float()?.max(0.01),
                delay: if has_rounds { l.float()? } else { 0.0 },
                rounds: if has_rounds { l.list()? } else { Vec::new() },
                at: (l.list::<[f32; 3]>()?.iter())
                    .map(|p| vec3(p[0], p[1], p[2]))
                    .collect(),
            });
        }
        Ok(Self {
            waves,
            sounds,
            rooms,
            places,
        })
    }
}

impl Source {
    fn of(sound: usize) -> Self {
        Self {
            sound,
            ..Default::default()
        }
    }

    fn quiet(&mut self, speaker: &mut dyn Speaker) {
        for p in &mut self.voices {
            if p.id != 0 {
                speaker.end_wave(std::mem::take(&mut p.id));
            }
        }
    }

    fn step(
        &mut self,
        speaker: &mut dyn Speaker,
        d: &Data,
        random: &mut Random,
        at: [f32; 2],
        level: f32,
        time: f64,
    ) {
        const NEVER: f64 = 1e30;
        let [dist, side] = at;
        let voices = &d.sounds[self.sound];
        if self.voices.is_empty() {
            let first = |v: &Voice| Playing {
                again: time + f64::from(v.lag),
                ..Default::default()
            };
            self.voices = voices.iter().map(first).collect();
        }
        for (v, p) in voices.iter().zip(&mut self.voices) {
            let g = v.gain * volume_at(&v.curve, dist) * level;
            if p.id != 0 && (g < HEARD || speaker.is_wave_over(p.id)) {
                if g >= HEARD || v.kind != Kind::Around {
                    p.again = if v.kind == Kind::Once {
                        NEVER
                    } else {
                        time + f64::from(random.between(v.pause, v.longest + 1e-3))
                    };
                }
                speaker.end_wave(std::mem::take(&mut p.id));
            }
            if p.id != 0 {
                speaker.place_wave(p.id, g, side);
            } else if time < p.again {
            } else if g >= HEARD {
                let n = v.waves.len();
                let mut k = random.pick(n);
                if n > 1 && p.last == Some(k) {
                    k = (k + 1) % n;
                }
                p.last = Some(k);
                let (a, b) = (v.cents[0].min(v.cents[1]), v.cents[0].max(v.cents[1]));
                let cents = random.between(a, b + 1e-3);
                // what never ends starts anywhere in it, like in the game (its Seek action)
                let around = v.kind == Kind::Around;
                let from = if around {
                    random.between(0.0, 1.0)
                } else {
                    0.0
                };
                let wave = &d.waves[v.waves[k]];
                let ratio = 2f32.powf(cents / 1200.0);
                p.id = speaker.start_wave(wave, around, from, ratio, [g, side]);
            } else if v.kind == Kind::Once {
                p.again = NEVER; // it sounded far from here
            }
        }
    }
}

impl Ambience {
    pub fn new(seed: u32) -> Self {
        Self {
            reading: Later::default(),
            data: None,
            tones: Vec::new(),
            spots: Vec::new(),
            round: 0,
            round_at: 0.0,
            random: Random::new(seed),
        }
    }

    /// Reads behind the game; without the file there is silence.
    pub fn open(&mut self, file: PathBuf) {
        self.reading = Later::new(move || Data::read(&std::fs::read(file).ok()?).ok());
    }

    /// They are counted as in a match: the 25th is the first of the next one.
    pub fn start_round(&mut self, time: f64) {
        if self.round != 0 && time - self.round_at < 0.5 {
            return; // the same one: whoever restarts may ask more than once
        }
        self.round = self.round % ROUNDS + 1;
        self.round_at = time;
        for (s, p) in self
            .spots
            .iter_mut()
            .zip(self.data.iter().flat_map(|d| &d.places))
        {
            s.stale |= !p.rounds.is_empty();
        }
    }

    /// `side`: of a place, from -1 (left) to 1 (right).
    pub fn update(
        &mut self,
        speaker: &mut dyn Speaker,
        on: bool,
        ear: Vec3,
        side: impl Fn(Vec3) -> f32,
        time: f64,
        dt: f32,
    ) {
        if let Some(Some(d)) = self.reading.take(false) {
            let is_tone = |s: &usize| d.rooms.iter().any(|r| r.sound == *s);
            self.tones = (0..d.sounds.len())
                .filter(is_tone)
                .map(Source::of)
                .collect();
            self.spots = d.places.iter().map(|p| Source::of(p.sound)).collect();
            self.data = Some(d);
        }
        let Some(d) = &self.data else { return };
        if !on {
            for s in self.tones.iter_mut().chain(&mut self.spots) {
                s.quiet(speaker);
                s.level = 0.0;
            }
            return;
        }
        let has = |r: &&Room| {
            let out = |s: &[f32; 4]| s[0] * ear.x + s[1] * ear.y + s[2] * ear.z > s[3];
            !r.sides.iter().any(out)
        };
        let mut inside: Option<&Room> = None;
        for r in d.rooms.iter().filter(has) {
            if inside.is_none_or(|i| r.priority > i.priority) {
                inside = Some(r);
            }
        }
        let random = &mut self.random;
        for s in &mut self.tones {
            let wanted = f32::from(u8::from(inside.is_some_and(|r| r.sound == s.sound)));
            s.level += clamp(wanted - s.level, -dt / CHANGE, dt / CHANGE);
            // of equal power, so that nothing dips in between
            let level = (s.level * std::f32::consts::FRAC_PI_2).sin();
            s.step(speaker, d, random, [0.0, 0.0], level, time);
        }
        for (s, p) in self.spots.iter_mut().zip(&d.places) {
            if std::mem::take(&mut s.stale) {
                s.quiet(speaker);
                s.voices.clear();
            }
            let waits =
                time < self.round_at + f64::from(p.delay) || !p.rounds.contains(&self.round);
            if !p.rounds.is_empty() && waits {
                continue;
            }
            let far = |a: &Vec3| dot(*a - ear, *a - ear);
            let Some(nearest) = p.at.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else {
                continue;
            };
            let dist = length(*nearest - ear) / p.reach;
            s.step(speaker, d, random, [dist, side(*nearest)], 1.0, time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_sounds_open() {
        // a step of 16 and no guess from before: each half adds its number times the step
        let mut b = vec![2u8, 16, 0, 5, 0, 9, 0];
        b.extend([0x1F; 63]);
        let all = unpack(&b, 1);
        assert_eq!((all.len(), &all[..4]), (128, &[9, 5, 16, -16][..]));
        assert_eq!(unpack(&[b.clone(), b].concat(), 1).len(), 256);
    }
}

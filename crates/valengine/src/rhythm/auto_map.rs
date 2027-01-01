//! The first version of a new beatmap, made by listening to the song: finds the BPM and the first beat, puts taps on the beats and
//! other strong attacks, and holds on long notes, such as a voice. The person goes on from there in the editor.
use crate::audio::SoundTrack;
use crate::math::remainder64;
use crate::rhythm::beatmap::{Beatmap, Orb, OrbType};
use crate::rhythm::game::VIDEO_ASPECT;
use crate::rhythm::spectrum::PI;
use crate::rhythm::{Complex, transform};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutoMap {
    /// 0: no beat was found.
    pub bpm: f32,
    pub first_beat: f32,
    pub orbs: Vec<Orb>,
}

/// Of the attacks; the long notes use half of it.
const FRAMES: usize = 100;
const FRAMES_PER_SECOND: f64 = FRAMES as f64;
/// Seconds: an attack this close to the beat grid goes to it.
const GRID_REACH: f64 = 0.04;
/// Nothing this close to the ends of the song.
const EDGE: f64 = 0.3;
// Seconds.
const SHORTEST_HOLD: f64 = 0.4;
const LONGEST_HOLD: f64 = 2.4;
/// Fraction of the song inside holds.
const MOST_HELD: f64 = 0.4;

struct Fourier {
    turns: Vec<Complex<f32>>,
    window: Vec<f32>,
    data: Vec<Complex<f32>>,
}

impl Fourier {
    fn new(size: usize) -> Self {
        let part = |i: usize| 2.0 * PI * i as f64 / size as f64;
        Self {
            turns: (0..size / 2)
                .map(|i| Complex::turn((-2.0 * PI * i as f64 / size as f64) as f32))
                .collect(),
            window: (0..size)
                .map(|i| (0.5 - 0.5 * part(i).cos()) as f32 * 4.0 / size as f32)
                .collect(),
            data: vec![Complex::default(); size],
        }
    }

    /// Loudness of each frequency around a sample. Both channels go through one transform, as real and imaginary parts.
    fn listen(
        &mut self,
        s: &SoundTrack,
        center: usize,
        middle: &mut Vec<f32>,
        side: &mut Vec<f32>,
    ) {
        let size = self.data.len();
        for (i, (v, w)) in self.data.iter_mut().zip(&self.window).enumerate() {
            let k = (center + i).wrapping_sub(size / 2);
            *v = match (s.middle.get(k), s.side.get(k)) {
                (Some(re), Some(im)) => Complex {
                    re: re * w,
                    im: im * w,
                },
                _ => Complex::default(),
            };
        }
        transform(&mut self.data, &self.turns);
        middle.resize(size / 2, 0.0);
        side.resize(size / 2, 0.0);
        for k in 1..size / 2 {
            let (a, mut b) = (self.data[k], self.data[size - k]);
            b.im = -b.im;
            middle[k] = (a + b).size() / 2.0;
            side[k] = (a - b).size() / 2.0;
        }
    }
}

fn largest(v: &[f32]) -> f32 {
    v.iter().copied().fold(f32::NEG_INFINITY, f32::max)
}

/// Largest value up to `reach` frames away.
fn largest_around(v: &[f32], reach: usize) -> Vec<f32> {
    (0..v.len())
        .map(|i| largest(&v[i.saturating_sub(reach)..v.len().min(i + reach + 1)]))
        .collect()
}

/// How much louder each instant got, over all the frequencies: drums, plucked strings and syllables stand out.
fn find_attacks(s: &SoundTrack, level: f64) -> Vec<f32> {
    const BANDS: usize = 24;
    let mut fourier = Fourier::new(1024);
    let rate = s.rate as usize;
    let bin = f64::from(s.rate) / 1024.0;
    let frames = s.middle.len() * FRAMES / rate;
    let band: Vec<usize> = (0..512)
        .map(|k| {
            let octaves = (k as f64 * bin / 40.0).max(1.0).log2();
            (octaves * BANDS as f64 / 8.2).min(BANDS as f64 - 1.0) as usize
        })
        .collect();
    let mut attacks = vec![0.0f32; frames];
    let (mut middle, mut side) = (Vec::new(), Vec::new());
    let mut last = [[0.0f32; BANDS]; 3];
    for (f, attack) in attacks.iter_mut().enumerate() {
        fourier.listen(s, f * rate / FRAMES, &mut middle, &mut side);
        let mut now = [0.0f32; BANDS];
        for k in 1..middle.len() {
            now[band[k]] += middle[k] + side[k];
        }
        for (b, now) in now.iter_mut().enumerate() {
            *now = (f64::from(20.0 * *now) / level).ln_1p() as f32;
            // the lowest bands carry the kick drum
            *attack += (*now - last[(f + 1) % 3][b]).max(0.0) * if b < 6 { 1.6 } else { 1.0 };
        }
        last[f % 3] = now;
    }
    // without what is always there
    let mut sum = vec![0.0f64; frames + 1];
    for f in 0..frames {
        sum[f + 1] = sum[f] + f64::from(attacks[f]);
    }
    (0..frames)
        .map(|f| {
            let (a, b) = (f.saturating_sub(40), frames.min(f + 41));
            (attacks[f] - ((sum[b] - sum[a]) / (b - a) as f64) as f32).max(0.0)
        })
        .collect()
}

/// How well a steady beat of this frequency follows the attacks.
fn follows(attacks: &[f32], beats_per_second: f64) -> f64 {
    let mut sum = Complex::<f64>::default();
    let step = Complex::polar(1.0, -2.0 * PI * beats_per_second / FRAMES_PER_SECOND);
    let mut turn = Complex { re: 1.0, im: 0.0 };
    for &a in attacks {
        let a = f64::from(a);
        sum = sum
            + Complex {
                re: turn.re * a,
                im: turn.im * a,
            };
        turn = turn * step;
    }
    sum.size()
}

/// The BPM and the first beat.
fn find_beat(attacks: &[f32]) -> Option<(f32, f32)> {
    let n = attacks.len();
    let repeats = |lag: f64| {
        let k = lag as usize;
        let part = (lag - k as f64) as f32;
        (0..n.saturating_sub(k + 1))
            .map(|i| {
                f64::from(attacks[i] * (attacks[i + k] * (1.0 - part) + attacks[i + k + 1] * part))
            })
            .fold(0.0, |a, b| a + b)
    };
    let (mut best, mut bpm) = (0.0, 0.0);
    let mut b = 60.0f64;
    while b < 200.0 {
        let lag = 60.0 * FRAMES_PER_SECOND / b;
        let far = (b / 120.0).log2() / 0.75;
        let score = (repeats(lag) + 0.5 * repeats(lag * 2.0) + 0.25 * repeats(lag * 4.0))
            * (-0.5 * far * far).exp();
        if score > best {
            (best, bpm) = (score, b);
        }
        b *= 1.01;
    }
    if bpm <= 0.0 {
        return None;
    }
    // a small error adds up over the song, so the fine value comes from the whole of it
    let around = bpm;
    let step = (6.0 * FRAMES_PER_SECOND / n as f64).max(0.002);
    best = 0.0;
    b = around * 0.985;
    while b < around * 1.015 {
        let score = follows(attacks, b / 60.0);
        if score > best {
            (best, bpm) = (score, b);
        }
        b += step;
    }
    let whole = bpm.round();
    if (whole - bpm).abs() < 0.15 && follows(attacks, whole / 60.0) > best * 0.97 {
        bpm = whole;
    }

    let beat = 60.0 / bpm;
    let (mut best, mut phase, mut p) = (-1.0, 0.0, 0.0);
    while p < beat {
        let (mut score, mut t) = (0.0, p);
        while t * FRAMES_PER_SECOND < n as f64 - 1.0 {
            let at = t * FRAMES_PER_SECOND;
            let k = at as usize;
            score +=
                f64::from(attacks[k]) + f64::from(attacks[k + 1] - attacks[k]) * (at - k as f64);
            t += beat;
        }
        if score > best {
            (best, phase) = (score, p);
        }
        p += 0.005;
    }
    Some((bpm as f32, phase as f32))
}

struct Place {
    ahead: f64,
    has_beat: bool,
}

/// The beat as it is around each moment: played music and edited videos run a little ahead of the steady grid or behind it, and in
/// places have no beat at all.
struct LocalGrid {
    first: f64,
    places: Vec<Place>,
}

impl LocalGrid {
    const EVERY: usize = FRAMES / 2;
    const REACH: usize = 4 * FRAMES;

    fn new(attacks: &[f32], map: &AutoMap) -> Self {
        let first = f64::from(map.first_beat);
        let mut places = Vec::new();
        if map.bpm <= 0.0 {
            return Self { first, places };
        }
        let part = 60.0 / f64::from(map.bpm) / 4.0;
        let (mut sum, mut weight) = (Complex::<f64>::default(), 0.0);
        let mut sums = vec![(sum, weight)];
        for (f, &a) in attacks.iter().enumerate() {
            let turn = 2.0 * PI * (f as f64 / FRAMES_PER_SECOND - first) / part;
            let a = f64::from(a) * f64::from(a);
            sum = sum + Complex::polar(a, turn);
            weight += a;
            sums.push((sum, weight));
        }
        for f in (0..attacks.len()).step_by(Self::EVERY) {
            let a = sums[f.saturating_sub(Self::REACH)];
            let b = sums[attacks.len().min(f + Self::REACH)];
            let sum = b.0 - a.0;
            let mut p = Place {
                ahead: sum.im.atan2(sum.re) / (2.0 * PI) * part,
                has_beat: sum.size() > 0.4 * (b.1 - a.1) && b.1 > a.1,
            };
            if p.ahead.abs() < 0.02 {
                p.ahead = 0.0;
            }
            places.push(p);
        }
        Self { first, places }
    }

    /// The nearest line, or nothing when it is farther than `reach`.
    fn pull(&self, time: f64, step: f64, reach: f64) -> Option<f64> {
        let at = (time.max(0.0) * FRAMES_PER_SECOND / Self::EVERY as f64) as usize;
        let p = self.places.get(at).or(self.places.last())?;
        let from = self.first + p.ahead;
        let on = from + ((time - from) / step).round() * step;
        (p.has_beat && (on - time).abs() <= reach).then_some(on)
    }
}

struct LongNote {
    from: f64,
    to: f64,
    quality: f64,
}

#[derive(Clone, Copy, Default)]
struct Frame {
    pitch: usize,
    strength: f32,
    /// How far above the other pitches.
    stands: f32,
}

/// Notes that keep their pitch, mostly in the middle of the stereo, where the voice is.
fn find_long_notes(s: &SoundTrack) -> Vec<LongNote> {
    /// A quarter of a semitone each, from 150 Hz.
    const PITCHES: usize = 120;
    const HARMONICS: usize = 5;
    const STEP: f64 = 2.0 / FRAMES_PER_SECOND;
    let mut fourier = Fourier::new(2048);
    let rate = f64::from(s.rate);
    let bin = rate / 2048.0;
    let mut frames = vec![Frame::default(); (s.middle.len() as f64 / rate / STEP) as usize];
    // where each pitch and its harmonics are
    let places: Vec<(usize, f32)> = (0..PITCHES)
        .flat_map(|p| {
            let hz = 150.0 * (p as f64 / 48.0).exp2();
            (1..=HARMONICS).map(move |h| {
                let at = hz * h as f64 / bin;
                (at as usize, (at - at as usize as f64) as f32)
            })
        })
        .collect();
    let (mut middle, mut side) = (Vec::new(), Vec::new());
    for (f, frame) in frames.iter_mut().enumerate() {
        fourier.listen(s, (f as f64 * STEP * rate) as usize, &mut middle, &mut side);
        for (m, s) in middle.iter_mut().zip(&side) {
            *m = (*m - s * 0.7).max(0.0).sqrt();
        }
        let mut all = 0.0f64;
        for (pitch, places) in places.as_chunks::<HARMONICS>().0.iter().enumerate() {
            let (mut strength, mut weight) = (0.0f32, 1.0f32);
            for &(k, part) in places {
                if k + 1 < middle.len() {
                    strength += weight * (middle[k] + (middle[k + 1] - middle[k]) * part);
                }
                weight *= 0.8;
            }
            all += f64::from(strength / PITCHES as f32);
            if strength > frame.strength {
                *frame = Frame {
                    pitch,
                    strength,
                    stands: 0.0,
                };
            }
        }
        if all > 0.0 {
            frame.stands = (f64::from(frame.strength) / all) as f32;
        }
    }
    let strengths: Vec<f32> = frames.iter().map(|f| f.strength).collect();
    let loudest = largest_around(&strengths, (6.0 / STEP) as usize);
    let sings = |k: usize| frames[k].stands > 1.45 && frames[k].strength > loudest[k] * 0.5;

    let mut notes = Vec::new();
    let mut i = 0;
    while i < frames.len() {
        if !sings(i) {
            i += 1;
            continue;
        }
        let mut pitch = frames[i].pitch as f64;
        let (mut quality, mut top, mut end, mut missed) = (0.0, 0.0f32, i, 0);
        for (k, f) in frames.iter().enumerate().skip(i) {
            if missed >= 4 {
                break;
            }
            if !sings(k) || (f.pitch as f64 - pitch).abs() > 4.0 || f.strength < top * 0.6 {
                missed += 1;
                continue;
            }
            missed = 0;
            pitch += (f.pitch as f64 - pitch) * 0.15; // vibrato and slow slides
            top = top.max(f.strength);
            quality += f64::from(f.stands) * STEP;
            end = k;
        }
        if (end - i) as f64 * STEP >= SHORTEST_HOLD {
            notes.push(LongNote {
                from: i as f64 * STEP,
                to: end as f64 * STEP,
                quality,
            });
        }
        i = end + 1;
    }
    notes
}

#[derive(Clone, Copy)]
struct Attack {
    time: f64,
    weight: f64,
}

/// The attacks worth an orb, on the grid when they are close to it.
fn choose_attacks(attacks: &[f32], grid: &LocalGrid, slot: f64) -> Vec<Attack> {
    let high = attacks.len() * 98 / 100;
    let usual = *attacks
        .to_vec()
        .select_nth_unstable_by(high, f32::total_cmp)
        .1;
    let loudest = largest_around(attacks, 4 * FRAMES);
    let mut r = Vec::new();
    for f in 3..attacks.len().saturating_sub(3) {
        let a = attacks[f];
        if a < usual * 0.15 || a < loudest[f] * 0.25 || a != largest(&attacks[f - 3..f + 4]) {
            continue;
        }
        let time = f as f64 / FRAMES_PER_SECOND;
        let (time, factor) = [(1.0, 1.8), (2.0, 1.1), (4.0, 0.8)]
            .iter()
            .find_map(|(part, factor)| Some((grid.pull(time, slot / part, GRID_REACH)?, *factor)))
            .unwrap_or((time, 0.7));
        r.push(Attack {
            time,
            weight: f64::from((a / loudest[f]).sqrt()) * factor,
        });
    }
    r
}

/// A path that turns little by little, with longer steps after longer waits and no orb over the ones before it.
fn place(orbs: &mut [Orb], size: f32) {
    let size = f64::from(size);
    let aspect = f64::from(VIDEO_ASPECT);
    let margin = size + 0.08; // in heights of the video
    let (right, bottom) = (aspect - margin, 1.0 - margin);
    let (mut x, mut y) = (f64::from(VIDEO_ASPECT / 2.0), 0.5);
    let (mut heading, mut turn) = (0.6, 0.45);
    let mut random = 12345u32;
    for i in 0..orbs.len() {
        random = random.wrapping_mul(1_103_515_245).wrapping_add(12345);
        if (random >> 16).is_multiple_of(6) {
            turn = -turn;
        }
        if i > 0 {
            let wait = orbs[i].time - orbs[i - 1].end();
            // as std::clamp: the lower end wins
            let length = if wait * 0.6 < size * 2.3 {
                size * 2.3
            } else {
                (wait * 0.6).min(0.6)
            };
            let (mut best, mut way) = (-1e9, (x, y, heading));
            for n in 0..24 {
                let side = if n % 2 != 0 { 1 } else { -1 };
                let away = f64::from(side * ((n + 1) / 2)) * PI / 12.0;
                let h = heading + turn + away;
                let (nx, ny) = (x + h.cos() * length, y + h.sin() * length);
                if nx < margin || nx > right || ny < margin || ny > bottom {
                    continue;
                }
                let nearest = orbs[i.saturating_sub(4)..i]
                    .iter()
                    .map(|o| (nx - f64::from(o.x * VIDEO_ASPECT)).hypot(ny - f64::from(o.y)))
                    .fold(1e9, f64::min);
                let score = -away.abs() - 40.0 * (size * 2.2 - nearest).max(0.0);
                if score > best {
                    (best, way) = (score, (nx, ny, h));
                }
            }
            (x, y) = (way.0, way.1);
            heading = remainder64(way.2, 2.0 * PI);
        }
        orbs[i].x = (x / aspect) as f32;
        orbs[i].y = y as f32;
    }
}

/// `look`: preparation and size of the orbs. Takes a moment: call it away from the main thread.
pub fn listen_to_song(sound: &SoundTrack, look: &Beatmap) -> AutoMap {
    let mut map = AutoMap::default();
    let count = sound.middle.len() as f64;
    let power = sound
        .middle
        .iter()
        .fold(0.0, |p, &v| p + f64::from(v) * f64::from(v));
    let lasts = if sound.rate > 0 {
        count / f64::from(sound.rate)
    } else {
        0.0
    };
    let level = (power / count.max(1.0)).sqrt();
    if lasts < 2.0 || level < 1e-5 || sound.side.len() != sound.middle.len() {
        return map;
    }

    let attacks = find_attacks(sound, level);
    if let Some(beat) = find_beat(&attacks) {
        (map.bpm, map.first_beat) = beat;
    }
    // time between two orbs: a beat, or as many or as few as leave time to aim
    let mut slot = if map.bpm > 0.0 {
        60.0 / f64::from(map.bpm)
    } else {
        0.5
    };
    while slot < 0.42 {
        slot *= 2.0;
    }
    while slot >= 0.84 {
        slot /= 2.0;
    }
    let grid = LocalGrid::new(&attacks, &map);
    let strong = choose_attacks(&attacks, &grid, slot);

    // the clearest long notes first, until there are enough
    let mut notes = find_long_notes(sound);
    notes.sort_by(|a, b| b.quality.total_cmp(&a.quality));
    let rest = (slot * 0.6).max(0.3); // to let go of a hold and aim at the next orb
    let mut held = 0.0;
    for n in &notes {
        // it starts with the attack of the note, when there is one
        let (mut from, mut near) = (n.from, 0.08);
        for a in &strong {
            if (a.time - n.from).abs() < near {
                near = (a.time - n.from).abs();
                from = a.time;
            }
        }
        let to = n.to.min(from + LONGEST_HOLD);
        let to = grid.pull(to, slot / 2.0, 0.1).unwrap_or(to);
        if from < EDGE
            || to > lasts - EDGE
            || to - from < SHORTEST_HOLD
            || held + to - from > lasts * MOST_HELD
            || map
                .orbs
                .iter()
                .any(|o| from < o.end() + rest && to + rest > o.time)
        {
            continue;
        }
        held += to - from;
        map.orbs.push(Orb {
            kind: OrbType::Hold,
            time: from,
            hold: ((to - from) * 1000.0).round() as f32,
            ..Default::default()
        });
    }

    // then the strongest attacks that fit between them
    let mut chosen = strong;
    chosen.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    let gap = slot * 0.7;
    for a in &chosen {
        let taken = |o: &Orb| {
            let after = if o.kind == OrbType::Hold { rest } else { gap };
            a.time > o.time - gap && a.time < o.end() + after
        };
        if a.time < EDGE || a.time > lasts - EDGE || map.orbs.iter().any(taken) {
            continue;
        }
        map.orbs.push(Orb {
            time: a.time,
            ..Default::default()
        });
    }
    map.orbs.sort_by(|a, b| a.time.total_cmp(&b.time));
    place(&mut map.orbs, look.size);
    map
}

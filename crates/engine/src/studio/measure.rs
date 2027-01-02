//! How a sound measures: loudness as people hear it, balance of low and high, and a picture of it.
//! AI tools can't listen, so this is how they check what they made.

use super::dsp::{Biquad, Pair, RATE, spectrum, to_db};
use super::mix::Done;
use super::piece::Piece;
use serde_json::{Value, json};

/// Follows how loud something is, weighted the way ears work (ITU-R BS.1770).
pub struct Weight {
    filters: [[Biquad; 2]; 2],
    sum: f64,
    count: usize,
    /// Power of each tenth of a second.
    steps: Vec<f32>,
}

const STEP: usize = 4800;

impl Weight {
    pub fn new() -> Self {
        let mut f = [Biquad::default(); 2];
        f[0].shelf(1500.0, 4.0, true);
        f[1].cut(38.0, 0.5);
        Self {
            filters: [f; 2],
            sum: 0.0,
            count: 0,
            steps: vec![],
        }
    }
    #[inline]
    pub fn add(&mut self, x: Pair) {
        for s in 0..2 {
            let y = self.filters[s][0].run(x[s]);
            let y = self.filters[s][1].run(y);
            self.sum += (y * y) as f64;
        }
        self.count += 1;
        if self.count == STEP {
            self.steps.push((self.sum / STEP as f64) as f32);
            (self.sum, self.count) = (0.0, 0);
        }
    }
    /// Loudness of windows of 0.4 seconds.
    fn windows(&self) -> Vec<f32> {
        let mut steps = self.steps.clone();
        if self.count > 0 {
            steps.push((self.sum / STEP as f64) as f32);
        }
        steps.resize(steps.len().max(4), 0.0);
        steps
            .windows(4)
            .map(|w| w.iter().sum::<f32>() / 4.0)
            .collect()
    }
    /// In LUFS. Quiet parts don't count. Of a sound under four seconds the loudest moment counts, because it has no
    /// average. From twelve seconds on only the average counts, and in between both do.
    pub fn loudness(&self) -> Option<f32> {
        let lufs = |p: f32| 10.0 * p.max(1e-12).log10() - 0.691;
        let all = self.windows();
        let most = lufs(all.iter().copied().reduce(f32::max)?);
        let long = ((self.steps.len() as f32 - 40.0) / 80.0).clamp(0.0, 1.0);
        if long == 0.0 {
            return Some(most);
        }
        Some(most + (self.average()? - most) * long)
    }
    /// The average, without silence, as the standard for music and television measures it.
    fn average(&self) -> Option<f32> {
        let lufs = |p: f32| 10.0 * p.max(1e-12).log10() - 0.691;
        let mean = |v: &[f32]| (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32);
        let heard: Vec<f32> = self
            .windows()
            .into_iter()
            .filter(|p| lufs(*p) > -70.0)
            .collect();
        let first = lufs(mean(&heard)?);
        Some(lufs(mean(
            &heard
                .into_iter()
                .filter(|p| lufs(*p) > first - 10.0)
                .collect::<Vec<_>>(),
        )?))
    }
}

pub fn loudness(data: &[Pair]) -> f32 {
    let mut w = Weight::new();
    data.iter().for_each(|d| w.add(*d));
    w.loudness().unwrap_or(-120.0)
}

const SIZE: usize = 4096;

/// Average strength of all pitches.
fn average(data: &[Pair]) -> Vec<f32> {
    let mut sum = vec![0f32; SIZE / 2];
    let hop = (data.len() / 400).max(SIZE / 2);
    let mut count = 0;
    for at in (0..data.len().max(1)).step_by(hop) {
        let mut part: Vec<f32> = data[at..data.len().min(at + SIZE)]
            .iter()
            .map(|d| (d[0] + d[1]) * 0.5)
            .collect();
        part.resize(SIZE, 0.0);
        spectrum(&part)
            .iter()
            .zip(&mut sum)
            .for_each(|(v, s)| *s += v * v);
        count += 1;
    }
    sum.iter().map(|s| s / count.max(1) as f32).collect()
}

/// Name, and where it ends in hertz.
const BANDS: [(&str, f32); 7] = [
    ("sub (below 60 Hz)", 60.0),
    ("bass (60 to 200)", 200.0),
    ("warmth (200 to 500)", 500.0),
    ("middle (500 to 2000)", 2000.0),
    ("presence (2000 to 5000)", 5000.0),
    ("clarity (5000 to 10000)", 10_000.0),
    ("air (above 10000)", 20_000.0),
];

fn bands(data: &[Pair]) -> [f32; 7] {
    let power = average(data);
    let mut out = [0.0; 7];
    let mut from = 1;
    for (o, (_, end)) in out.iter_mut().zip(BANDS) {
        let to = (end / RATE * SIZE as f32) as usize;
        *o = power[from..to].iter().sum::<f32>();
        from = to;
    }
    let all: f32 = out.iter().sum::<f32>().max(1e-20);
    out.map(|v| 10.0 * (v / all).max(1e-9).log10())
}

/// Numbers and warnings about a finished piece.
pub fn report(piece: &Piece, done: &Done) -> Value {
    let data = &done.data;
    let seconds = data.len() as f32 / RATE;
    let loud = loudness(data);
    let peak = data.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
    let b = bands(data);
    let r1 = |v: f32| (v * 10.0).round() as f64 / 10.0;
    let (mut mid, mut side) = (0f64, 0f64);
    for d in data {
        mid += ((d[0] + d[1]) as f64).powi(2);
        side += ((d[0] - d[1]) as f64).powi(2);
    }
    let width = (side / (mid + side).max(1e-12)) as f32;
    let mut warn: Vec<String> = vec![];
    if peak < 0.001 {
        warn.push("nothing can be heard".into());
    }
    let solo = piece.tracks.iter().any(|t| t.solo);
    for (t, l) in piece.tracks.iter().zip(&done.tracks) {
        if t.mute || solo && !t.solo {
            continue;
        }
        match l {
            None => warn.push(format!(
                "the track '{}' can't be heard: it has no notes in its clips, or is far too quiet",
                t.name
            )),
            Some(l) if *l < loud - 30.0 => warn.push(format!(
                "the track '{}' is almost lost, {:.0} dB below the whole",
                t.name,
                loud - l
            )),
            _ => {}
        }
    }
    if done.held > 9.0 {
        warn.push(format!("peaks are held back by {:.0} dB to reach this loudness, which can sound flat. Lower `loudness`, or tame the loudest hits with a compressor", done.held));
    }
    if seconds > 6.0 && peak > 0.001 {
        if b[0] > -3.0 {
            warn.push("more than half of the power is below 60 Hz, which small speakers can't play. Use cut_low on tracks that don't need it".into());
        }
        if b[2] > -3.5 {
            warn.push("muddy: a lot lies between 200 and 500 Hz. Use an eq with mid -3 at 300 on pads, or spread the notes over more octaves".into());
        }
        if b[4] > -5.0 {
            warn.push("harsh: a lot lies between 2000 and 5000 Hz".into());
        }
        if b[5].max(b[6]) < -42.0 {
            warn.push("dark: there is almost nothing above 5000 Hz".into());
        }
    }
    if width > 0.6 {
        warn.push(
            "both sides cancel each other out. On one speaker much of this disappears".into(),
        );
    }
    // How the loudness goes along, in at most 24 parts.
    let parts = ((seconds / 2.0).ceil() as usize).clamp(1, 24);
    let long = data.len().div_ceil(parts).max(1);
    let part = |c: &[Pair]| {
        let mut w = Weight::new();
        c.iter().for_each(|d| w.add(*d));
        w.average().unwrap_or(-70.0)
    };
    let course: Vec<f64> = data.chunks(long).map(|c| r1(part(c).max(-70.0))).collect();
    let tracks: serde_json::Map<String, Value> = piece
        .tracks
        .iter()
        .zip(&done.tracks)
        .map(|(t, l)| (t.name.clone(), l.map_or(json!("silent"), |l| json!(r1(l)))))
        .collect();
    let mut v = json!({
        "seconds": (seconds * 100.0).round() as f64 / 100.0,
        "loudness_lufs": r1(loud),
        "peak_db": r1(to_db(peak)),
        "held_back_db": r1(done.held),
        "width": (width * 100.0).round() as f64 / 100.0,
        "balance_db": BANDS.iter().zip(b).map(|(n, v)| (n.0.to_string(), json!(r1(v)))).collect::<serde_json::Map<_, _>>(),
        "loudness_of_tracks": tracks,
        "warnings": warn,
    });
    if parts > 1 {
        v["loudness_along_the_way"] =
            json!({ "seconds_each": r1(long as f32 / RATE), "lufs": course });
    }
    v
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Red, green and blue.
    pub data: Vec<u8>,
}

/// Above the wave, below the pitches from 30 Hz (bottom) to 18 kHz (top). Thin lines mark 100, 1000 and 10000 Hz, and the bars.
pub fn picture(data: &[Pair], bar_seconds: Option<f32>) -> Picture {
    let (width, wave, tall) = (1100usize, 120usize, 420usize);
    let height = wave + tall;
    let mut out = vec![10u8; width * height * 3];
    let mut put =
        |x: usize, y: usize, c: [u8; 3]| out[(y * width + x) * 3..][..3].copy_from_slice(&c);
    let (low, high) = (30f32, 18_000f32);
    let row = |hz: f32| {
        wave + tall - 1 - ((hz / low).ln() / (high / low).ln() * (tall - 1) as f32) as usize
    };
    let lines = [row(100.0), row(1000.0), row(10_000.0)];
    let mut bars = vec![false; width];
    if let Some(b) = bar_seconds {
        let each = b * RATE / data.len().max(1) as f32 * width as f32;
        if each > 6.0 {
            (0..)
                .map(|i| (i as f32 * each) as usize)
                .take_while(|x| *x < width)
                .for_each(|x| bars[x] = true);
        }
    }
    for x in 0..width {
        let from = x * data.len() / width;
        let to = ((x + 1) * data.len() / width).max(from + 1).min(data.len());
        let part = &data[from.min(to)..to];
        let (a, b) = part
            .iter()
            .flatten()
            .fold((0f32, 0f32), |(a, b), v| (a.min(*v), b.max(*v)));
        let half = wave as f32 / 2.0 - 2.0;
        let (top, end) = ((half - b * half) as usize, (half - a * half) as usize);
        for y in 0..wave {
            put(
                x,
                y,
                if (top..=end).contains(&y) {
                    [255, 140, 60]
                } else if bars[x] {
                    [44, 44, 52]
                } else {
                    [14, 14, 17]
                },
            );
        }
        let centre = (from + to) / 2;
        let at = |size: usize| -> Vec<f32> {
            let start = centre as isize - size as isize / 2;
            let part: Vec<f32> = (0..size as isize)
                .map(|i| {
                    usize::try_from(start + i)
                        .ok()
                        .and_then(|i| data.get(i))
                        .map_or(0.0, |d| (d[0] + d[1]) * 0.5)
                })
                .collect();
            spectrum(&part)
        };
        // Long windows see low pitches well, short ones see hits well.
        let (fine, quick) = (at(8192), at(1024));
        for y in 0..tall {
            let hz = low * (high / low).powf(1.0 - y as f32 / (tall - 1) as f32);
            let read = |s: &[f32], size: f32| {
                let i = hz / RATE * size;
                let (a, b) = (s[i as usize], s[(i as usize + 1).min(s.len() - 1)]);
                a + (b - a) * i.fract()
            };
            let k = ((hz / 500.0).log2() / 3.0).clamp(0.0, 1.0);
            let v = read(&fine, 8192.0) * (1.0 - k) + read(&quick, 1024.0) * k;
            // High pitches are weaker in all sounds, so they are lifted to be seen.
            let db = to_db(v) + 3.0 * (hz / 1000.0).log2();
            let s = ((db + 78.0) / 66.0).clamp(0.0, 1.0);
            let c = [
                (s * 1.5).min(1.0) * 255.0,
                (s * 1.7 - 0.6).clamp(0.0, 1.0) * 235.0,
                ((s * 3.0).min(1.0) * 0.45 - (s - 0.5).max(0.0) * 0.8 + (s - 0.85).max(0.0) * 4.0)
                    .clamp(0.0, 1.0)
                    * 255.0,
            ]
            .map(|v| v as u8);
            let line = lines.contains(&(wave + y)) || bars[x];
            put(
                x,
                wave + y,
                if line {
                    c.map(|v| v.saturating_add(34))
                } else {
                    c
                },
            );
        }
    }
    Picture {
        width,
        height,
        data: out,
    }
}

/// A wav file with 24 bits, which every program can open.
pub fn wav(data: &[Pair]) -> Vec<u8> {
    let size = data.len() as u32 * 6;
    let mut f = Vec::with_capacity(size as usize + 44);
    f.extend(b"RIFF");
    f.extend((36 + size).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(2u16.to_le_bytes());
    f.extend((RATE as u32).to_le_bytes());
    f.extend((RATE as u32 * 6).to_le_bytes());
    f.extend(6u16.to_le_bytes());
    f.extend(24u16.to_le_bytes());
    f.extend(b"data");
    f.extend(size.to_le_bytes());
    for v in data.iter().flatten() {
        f.extend(&((v.clamp(-1.0, 1.0) * 8_388_607.0) as i32).to_le_bytes()[..3]);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_agrees_with_the_standard() {
        // A tone of 997 Hz at -20 dB on both sides measures -20 LUFS.
        let data: Vec<Pair> = (0..480_000)
            .map(|i| [(i as f32 / RATE * 997.0 * std::f32::consts::TAU).sin() * 0.1; 2])
            .collect();
        assert!((loudness(&data) + 20.0).abs() < 0.25, "{}", loudness(&data));
        // Long silence doesn't make it quieter.
        let mut more = data.clone();
        more.extend(vec![[0.0; 2]; 480_000]);
        assert!((loudness(&more) - loudness(&data)).abs() < 0.3);
        assert!(loudness(&[]) < -100.0);
    }

    #[test]
    fn a_wav_file_can_be_read_again() {
        let data: Vec<Pair> = (0..999).map(|i| [i as f32 / 1000.0, -0.5]).collect();
        let d = kira::sound::static_sound::StaticSoundData::from_cursor(std::io::Cursor::new(wav(
            &data,
        )))
        .unwrap();
        assert_eq!((d.frames.len(), d.sample_rate), (999, 48_000));
        assert!(
            (d.frames[500].left - 0.5).abs() < 1e-4 && (d.frames[500].right + 0.5).abs() < 1e-4
        );
    }
}

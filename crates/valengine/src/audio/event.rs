//! Sounds as the game makes them: each event adds several voices, and each voice rolls a variation without repeating the last.
use crate::assets::reader::{FileReader, Result};
use crate::math::clamp;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

#[derive(Clone, Debug)]
pub struct Variation {
    pub channels: usize,
    pub rate: u32,
    pub pcm: Vec<i16>,
}

#[derive(Debug)]
pub struct SoundVoice {
    pub gain: f32,
    /// Seconds.
    pub lag: f32,
    pub cent_min: f32,
    pub cent_max: f32,
    /// dB: how much the volume of each play varies.
    pub quieter: f32,
    pub louder: f32,
    /// The sound restarts by itself: how often, how much one lap crosses with the next and how many times (0: endless).
    pub recovery: f32,
    pub crosses: f32,
    pub times: i32,
    pub variations: Vec<Variation>,
    /// Seconds it takes to come in.
    pub enters: f32,
    /// The game sends it through its HRTF when it is on.
    pub hrtf: bool,
    /// The one that was played last.
    pub last: AtomicUsize,
}

impl Default for SoundVoice {
    fn default() -> Self {
        Self {
            gain: 1.0,
            lag: 0.0,
            cent_min: 0.0,
            cent_max: 0.0,
            quieter: 0.0,
            louder: 0.0,
            recovery: 0.0,
            crosses: 0.0,
            times: 1,
            variations: Vec::new(),
            enters: 0.0,
            hrtf: false,
            last: AtomicUsize::new(usize::MAX),
        }
    }
}

impl SoundVoice {
    /// Repeats end to end, with nothing to roll: the output itself goes back to the start, without a gap.
    pub fn circles(&self) -> bool {
        let [s] = &self.variations[..] else {
            return false;
        };
        let lasts = s.pcm.len() as f32 / (s.channels as u32 * s.rate).max(1) as f32;
        self.recovery > 0.0
            && self.times == 0
            && self.crosses <= 0.0
            && (lasts - self.recovery).abs() < 0.002
    }
}

#[derive(Debug, Default)]
pub struct SoundEvent {
    pub name: String,
    pub voices: Vec<SoundVoice>,
    /// Seconds it takes to go when it is stopped; 0: an instant.
    pub goes: f32,
    /// How many voices at once, and the oldest leaves; 0: any.
    pub most: usize,
}

/// Of each voice, its gain by distance, one point each 250 units.
pub type Curves = Vec<Vec<f32>>;

pub fn read_event(l: &mut FileReader) -> Result<SoundEvent> {
    let mut e = SoundEvent {
        name: l.text()?,
        ..Default::default()
    };
    for _ in 0..l.count(20)? {
        let mut z = SoundVoice {
            gain: l.float()?,
            lag: l.float()?,
            cent_min: l.float()?,
            cent_max: l.float()?,
            ..Default::default()
        };
        let mut n = l.int()?;
        if n == -1 {
            (z.recovery, z.crosses, z.times) = (l.float()?, l.float()?, l.int()?);
            if !(z.recovery > 0.05 && z.recovery < 3600.0)
                || !(z.crosses >= 0.0 && z.crosses <= z.recovery)
                || z.times < 0
            {
                return Err("bad sound loop".into());
            }
            n = l.int()?;
        }
        if n == -2 {
            z.hrtf = true;
            n = l.int()?;
        }
        if !(0..=4096).contains(&n) {
            return Err("bad count".into());
        }
        for _ in 0..n {
            let (channels, rate) = (l.int()?, l.int()?);
            let pcm = l.list()?;
            if !(1..=2).contains(&channels) || !(8000..=96000).contains(&rate) {
                return Err("bad sound".into());
            }
            z.variations.push(Variation {
                channels: channels as usize,
                rate: rate as u32,
                pcm,
            });
        }
        e.voices.push(z);
    }
    Ok(e)
}

pub fn read_events(l: &mut FileReader) -> Result<Vec<SoundEvent>> {
    (0..l.count(8)?).map(|_| read_event(l)).collect()
}

/// Sounds that are heard from a distance: how each voice varies and how it fades come after all of them.
pub fn read_heard(l: &mut FileReader) -> Result<Vec<(Arc<SoundEvent>, Curves)>> {
    const POINTS: usize = 41;
    let mut all = Vec::new();
    for mut e in read_events(l)? {
        let mut curves = Curves::new();
        for v in &mut e.voices {
            (v.quieter, v.louder) = (l.float()?, l.float()?);
            curves.push(l.many(POINTS)?);
        }
        all.push((Arc::new(e), curves));
    }
    Ok(all)
}

/// What the air and the walls take from a sound: two low passes and a high shelf. Hz and dB; from `CLEAR` up nothing is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Muffle {
    pub dull: f32,
    pub low: f32,
    pub high: f32,
    pub gain: f32,
}

impl Default for Muffle {
    fn default() -> Self {
        Self {
            dull: Self::CLEAR,
            low: Self::CLEAR,
            high: Self::CLEAR,
            gain: 0.0,
        }
    }
}

impl Muffle {
    pub const CLEAR: f32 = 18000.0;

    pub fn is_clear(&self) -> bool {
        self.dull >= Self::CLEAR
            && self.low >= Self::CLEAR
            && (self.high >= Self::CLEAR || self.gain > -0.1)
    }

    pub fn apply(&self, s: &Variation) -> Vec<i16> {
        let mut v: Vec<f32> = s.pcm.iter().map(|x| f32::from(*x)).collect();
        let rate = s.rate as f32;
        for hz in [self.dull, self.low] {
            if hz < Self::CLEAR {
                Filter::low_pass(hz, rate).run(&mut v, s.channels);
            }
        }
        if self.high < Self::CLEAR && self.gain < 0.0 {
            Filter::high_shelf(self.high, self.gain, rate).run(&mut v, s.channels);
        }
        v.iter()
            .map(|x| clamp(*x, -32768.0, 32767.0) as i16)
            .collect()
    }
}

const TURN: f32 = std::f32::consts::TAU;
const HALF_ROOT: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Second order filters, in the usual forms (Audio EQ Cookbook).
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
}

impl Filter {
    fn low_pass(hz: f32, rate: f32) -> Self {
        let w = TURN * hz.min(rate * 0.49) / rate;
        let (c, alpha) = (w.cos(), w.sin() * HALF_ROOT);
        let n = 1.0 / (1.0 + alpha);
        Self {
            b: [(1.0 - c) / 2.0 * n, (1.0 - c) * n, (1.0 - c) / 2.0 * n],
            a: [-2.0 * c * n, (1.0 - alpha) * n],
        }
    }

    fn high_shelf(hz: f32, db: f32, rate: f32) -> Self {
        let w = TURN * hz.min(rate * 0.49) / rate;
        let (c, a) = (w.cos(), 10f32.powf(db / 40.0));
        let k = 2.0 * a.sqrt() * w.sin() * HALF_ROOT;
        let n = 1.0 / ((a + 1.0) - (a - 1.0) * c + k);
        Self {
            b: [
                a * ((a + 1.0) + (a - 1.0) * c + k) * n,
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c) * n,
                a * ((a + 1.0) + (a - 1.0) * c - k) * n,
            ],
            a: [
                2.0 * ((a - 1.0) - (a + 1.0) * c) * n,
                ((a + 1.0) - (a - 1.0) * c - k) * n,
            ],
        }
    }

    fn run(&self, v: &mut [f32], channels: usize) {
        for ch in 0..channels {
            let (mut z1, mut z2) = (0.0, 0.0);
            for s in v.iter_mut().skip(ch).step_by(channels) {
                let x = *s;
                let y = self.b[0] * x + z1;
                z1 = self.b[1] * x - self.a[0] * y + z2;
                z2 = self.b[2] * x - self.a[1] * y;
                *s = y;
            }
        }
    }
}

//! How strong each range of the sound of a song is at each moment, from bass to treble, for what moves along with the music.
use crate::audio::SoundTrack;
use crate::rhythm::{Complex, transform};

const WINDOW: usize = 2048;
// Hz
const LOWEST: f64 = 45.0;
const HIGHEST: f64 = 9000.0;
/// With the digits of the original, so that the results are the same to the last bit.
#[allow(clippy::approx_constant)]
pub(super) const PI: f64 = 3.141_592_653_589_79;

pub const BANDS: usize = 32;
pub const PER_SECOND: usize = 60;
/// 0 to 1, compared to the loudest moments of the song.
pub type Levels = [f32; BANDS];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spectrum {
    pub moments: Vec<[u8; BANDS]>,
}

impl Spectrum {
    /// Zeros outside the song.
    pub fn at(&self, time: f64) -> Levels {
        let p = time * PER_SECOND as f64;
        if p < 0.0 || p >= self.moments.len() as f64 {
            return [0.0; BANDS];
        }
        let i = p as usize;
        let next = (i + 1).min(self.moments.len() - 1);
        let f = (p - i as f64) as f32;
        std::array::from_fn(|b| {
            (f32::from(self.moments[i][b]) * (1.0 - f) + f32::from(self.moments[next][b]) * f)
                / 255.0
        })
    }

    /// Takes a moment: call it away from the main thread.
    pub fn measure(sound: &SoundTrack) -> Spectrum {
        let mut result = Spectrum::default();
        if sound.rate <= 0 || sound.middle.is_empty() {
            return result;
        }
        let rate = f64::from(sound.rate);
        let size = WINDOW as f64;
        let turns: Vec<_> = (0..WINDOW / 2)
            .map(|k| Complex::turn((-2.0 * PI * k as f64 / size) as f32))
            .collect();
        let fade: Vec<f32> = (0..WINDOW)
            .map(|k| (0.5 - 0.5 * (2.0 * PI * k as f64 / size).cos()) as f32)
            .collect();
        // in lines of the transform
        let edges: [usize; BANDS + 1] = std::array::from_fn(|b| {
            (LOWEST * (HIGHEST / LOWEST).powf(b as f64 / BANDS as f64) * size / rate) as usize
        });

        let count = (sound.middle.len() as f64 / rate * PER_SECOND as f64) as usize + 1;
        let mut raw = vec![[0.0f32; BANDS]; count];
        let mut v = vec![Complex::default(); WINDOW];
        for (m, raw) in raw.iter_mut().enumerate() {
            let from = (m as f64 / PER_SECOND as f64 * rate) as i64 - (WINDOW / 2) as i64;
            for (k, v) in v.iter_mut().enumerate() {
                let at = usize::try_from(from + k as i64).ok();
                let sample = at.and_then(|i| sound.middle.get(i));
                *v = Complex {
                    re: sample.map_or(0.0, |s| s * fade[k]),
                    im: 0.0,
                };
            }
            transform(&mut v, &turns);
            for (b, raw) in raw.iter_mut().enumerate() {
                let first = edges[b];
                let last = (first + 1).max(edges[b + 1]).min(WINDOW / 2 - 1);
                let power = (first..=last)
                    .map(|k| v[k].re * v[k].re + v[k].im * v[k].im)
                    .fold(0.0, f32::max);
                *raw = power.powf(0.25);
            }
        }
        // each range against its own loud moments, so the treble moves as much as the bass
        let place = ((count - 1) as f64 * 0.985) as usize;
        let loud: Levels = std::array::from_fn(|b| {
            let mut all: Vec<f32> = raw.iter().map(|m| m[b]).collect();
            *all.select_nth_unstable_by(place, f32::total_cmp).1
        });
        let loudest = loud.iter().copied().fold(0.0, f32::max);
        if loudest <= 1e-3 {
            return result;
        }
        result.moments = raw
            .iter()
            .map(|m| {
                std::array::from_fn(|b| {
                    let level = (m[b] / loud[b].max(loudest * 0.12)).min(1.0);
                    (255.0 * level.powf(2.2)).round() as u8
                })
            })
            .collect();
        result
    }
}

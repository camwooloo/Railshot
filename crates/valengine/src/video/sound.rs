//! The sound of a video file, in memory. All of it takes a while: call it away from the main thread.
use crate::audio::SoundTrack;
use std::path::Path;

/// A piece of the sound: the second where it starts, and the samples, one of each channel after the other.
pub struct Piece<'a> {
    pub start: f64,
    pub samples: &'a [f32],
    pub channels: usize,
    pub rate: u32,
}

pub fn is_wave(file: &Path) -> bool {
    file.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
}

/// What is in the parts of a .wav file, by the name of each.
fn read_wave(file: &Path, mut take: impl FnMut(Piece)) -> Option<()> {
    let all = std::fs::read(file).ok()?;
    let mut rest = (all.get(..4)? == b"RIFF").then(|| all.get(12..))??;
    let (mut kind, mut channels, mut rate, mut bits) = (0, 0, 0, 0);
    while rest.len() >= 8 {
        let size = u32::from_le_bytes(rest[4..8].try_into().ok()?) as usize;
        let body = &rest[8..(8 + size).min(rest.len())];
        match &rest[..4] {
            b"fmt " => {
                let two = |k: usize| Some(u16::from_le_bytes(body.get(k..k + 2)?.try_into().ok()?));
                (kind, channels, bits) = (two(0)?, usize::from(two(2)?), two(14)?);
                rate = u32::from_le_bytes(body.get(4..8)?.try_into().ok()?);
                // the real kind comes later
                if kind == 0xFFFE {
                    kind = two(24)?;
                }
            }
            b"data" if channels > 0 && rate > 0 => {
                let samples: Vec<f32> = match (kind, bits) {
                    (1, 16) => (body.as_chunks().0.iter())
                        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
                        .collect(),
                    (1, 24) => (body.as_chunks::<3>().0.iter())
                        .map(|b| i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2_147_483_648.0)
                        .collect(),
                    (3, 32) => (body.as_chunks().0.iter())
                        .map(|b| f32::from_le_bytes(*b))
                        .collect(),
                    _ => return None,
                };
                // in pieces, as from a video
                for (k, samples) in samples.chunks(channels * rate as usize).enumerate() {
                    take(Piece {
                        start: k as f64,
                        samples,
                        channels,
                        rate,
                    });
                }
            }
            _ => {}
        }
        rest = rest.get(8 + size + size % 2..).unwrap_or_default();
    }
    Some(())
}

fn read_sound(file: &Path, take: impl FnMut(Piece)) {
    #[cfg(windows)]
    if !is_wave(file) {
        return super::windows::read_sound(file, take);
    }
    _ = read_wave(file, take);
}

/// Seconds. 0: it has none that can be read.
pub fn duration(file: &Path) -> f64 {
    let mut end = 0f64;
    read_sound(file, |p| {
        end = end.max(p.start + (p.samples.len() / p.channels) as f64 / f64::from(p.rate));
    });
    end
}

/// Loudest sample of each slice of the sound, from 0 to 1.
pub fn read_audio_peaks(file: &Path, slices_per_second: usize) -> Vec<f32> {
    let mut peaks: Vec<f32> = Vec::new();
    read_sound(file, |p| {
        for (i, all) in p.samples.chunks(p.channels).enumerate() {
            let at = p.start + i as f64 / f64::from(p.rate);
            let k = (at * slices_per_second as f64) as usize;
            if k >= peaks.len() {
                peaks.resize(k + 1, 0.0);
            }
            let loud = all.iter().fold(0f32, |a, s| a.max(s.abs()));
            peaks[k] = peaks[k].max(loud.min(1.0));
        }
    });
    peaks
}

/// All the sound, with about 24000 samples per second.
pub fn read_sound_track(file: &Path) -> SoundTrack {
    let mut t = SoundTrack::default();
    read_sound(file, |p| {
        let together = ((p.rate + 12000) / 24000).max(1) as usize;
        t.rate = (p.rate / together as u32) as i32;
        let first = (p.start * f64::from(p.rate)).round() as usize;
        let count = p.samples.len() / p.channels;
        let end = (first + count) / together + 1;
        if end > t.middle.len() {
            t.middle.resize(end, 0.0);
            t.side.resize(end, 0.0);
        }
        let of = (2 * together) as f32;
        for (i, all) in p.samples.chunks_exact(p.channels).enumerate() {
            let (left, right) = (all[0], *all.get(1).unwrap_or(&all[0]));
            t.middle[(first + i) / together] += (left + right) / of;
            t.side[(first + i) / together] += (left - right) / of;
        }
    });
    t
}

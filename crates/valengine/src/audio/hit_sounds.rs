//! What is heard when something is hit in time with the music: three sounds made here, and the one of the bots.
use crate::audio::Speaker;
use crate::audio::event::{SoundEvent, SoundVoice, Variation};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A tone whose pitch slides from `from` to `to` (Hz) in about `slide` seconds and fades in about `fade` seconds.
fn tone(t: f64, from: f64, to: f64, slide: f64, fade: f64) -> f64 {
    let turns = to * t + (from - to) * slide * (1.0 - (-t / slide).exp());
    (TAU * turns).sin() * (-t / fade).exp()
}

/// From -1 to 1, by the seconds.
type Wave = fn(f64) -> f64;

/// New ones go at the end: the settings store the position. None: the hit sounds of the bots.
const KINDS: [(&str, Option<Wave>); 4] = [
    ("Pop", Some(|t| tone(t, 1100.0, 380.0, 0.012, 0.028))),
    ("Tick", Some(|t| tone(t, 2400.0, 2000.0, 0.004, 0.009))),
    ("Drum", Some(|t| tone(t, 260.0, 70.0, 0.025, 0.09))),
    ("Headshot", None),
];

const RATE: u32 = 48_000;
const LASTS: f64 = 0.4;
/// Avoids a click at the start.
const ATTACK: f64 = 0.001;
/// An ok is the same sound, lower and softer.
const OK_CENTS: f32 = -500.0;
const OK_GAIN: f32 = 0.6;

fn make(name: &str, wave: Wave, cents: f32, gain: f32) -> Arc<SoundEvent> {
    let pcm = (0..(f64::from(RATE) * LASTS) as usize).map(|i| {
        let t = i as f64 / f64::from(RATE);
        let edges = (t / ATTACK).min((LASTS - t) / 0.02).min(1.0);
        ((wave(t) * edges).clamp(-1.0, 1.0) * 32000.0) as i16
    });
    let sound = Variation {
        channels: 1,
        rate: RATE,
        pcm: pcm.collect(),
    };
    let voice = SoundVoice {
        gain,
        cent_min: cents,
        cent_max: cents,
        variations: vec![sound],
        ..Default::default()
    };
    Arc::new(SoundEvent {
        name: name.into(),
        voices: vec![voice],
        ..Default::default()
    })
}

/// Of each kind, for a perfect hit and for an ok one.
pub struct HitSounds(Vec<Option<[Arc<SoundEvent>; 2]>>);

impl Default for HitSounds {
    fn default() -> Self {
        let pair = |(name, wave): &(&str, Option<Wave>)| {
            let w = (*wave)?;
            Some([make(name, w, 0.0, 1.0), make(name, w, OK_CENTS, OK_GAIN)])
        };
        Self(KINDS.iter().map(pair).collect())
    }
}

impl HitSounds {
    pub fn names() -> [&'static str; 4] {
        KINDS.map(|k| k.0)
    }

    /// `volume`: from 0 to 1, as on its slider. `game`: the body and the head hits of the bots.
    pub fn play(
        &self,
        to: &mut dyn Speaker,
        which: usize,
        perfect: bool,
        volume: f32,
        game: Option<&[Arc<SoundEvent>; 3]>,
    ) {
        if volume <= 0.0 {
            return;
        }
        let event = match (self.0.get(which.min(KINDS.len() - 1)), game) {
            (Some(Some(pair)), _) => &pair[usize::from(!perfect)],
            (_, Some(g)) => &g[usize::from(perfect)],
            _ => return,
        };
        to.play_apart(event, volume * volume);
    }
}

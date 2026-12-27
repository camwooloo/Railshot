//! Sounds, made in code for now: footsteps and landing on stone.

use crate::world::Sound;
use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame};

pub struct Audio {
    manager: AudioManager<DefaultBackend>,
    steps: Vec<StaticSoundData>,
    land: StaticSoundData,
    next: usize,
}

fn thud(seed: u32, seconds: f32, tone: f32, bright: f32) -> StaticSoundData {
    const RATE: u32 = 48_000;
    let (mut r, mut low, mut lower) = (seed | 1, 0.0f32, 0.0f32);
    let count = (RATE as f32 * seconds) as usize;
    let frames: Vec<Frame> = (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            let noise = r as f32 / u32::MAX as f32 * 2.0 - 1.0;
            low += (noise - low) * bright;
            lower += (low - lower) * 0.06;
            let body = (t * std::f32::consts::TAU * tone * (1.0 - t * 1.5)).sin() * (-t * 38.0).exp() * 0.55;
            let grit = (low - lower) * (-t * 30.0).exp() * 0.9;
            let v = (body + grit) * (t * 900.0).min(1.0) * ((seconds - t) * 60.0).min(1.0);
            Frame::from_mono(v)
        })
        .collect();
    StaticSoundData { sample_rate: RATE, frames: frames.into(), settings: StaticSoundSettings::default(), slice: None }
}

impl Audio {
    /// Returns nothing when the computer has no sound output. The game then runs silently.
    pub fn new() -> Option<Self> {
        let manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).ok()?;
        let steps = (0..5).map(|i| thud(7919 * (i + 3), 0.16, 74.0 + 5.0 * i as f32, 0.20 + 0.03 * i as f32)).collect();
        Some(Self { manager, steps, land: thud(4242, 0.3, 52.0, 0.16), next: 0 })
    }
    pub fn play(&mut self, sound: Sound) {
        let (data, strength) = match sound {
            Sound::Step(s) => {
                self.next = (self.next + 2) % self.steps.len();
                (&self.steps[self.next], s * 0.35)
            }
            Sound::Land(s) => (&self.land, s * 0.8),
        };
        let _ = self.manager.play(data.volume(Decibels(20.0 * strength.max(0.01).log10())));
    }
}

//! The sound of the game in the last three seconds before a round: a beep for each second and one when it starts.
use crate::audio::Speaker;
use crate::audio::event::{SoundEvent, SoundVoice, Variation};
use std::sync::Arc;

const SECONDS: i32 = 3;

#[derive(Default)]
pub struct Countdown {
    /// 3, 2, 1 and the start.
    beeps: Vec<Arc<SoundEvent>>,
    /// Second of the last beep; 0 when there is no countdown.
    last: i32,
}

impl Countdown {
    /// The sound of the game, with the four beeps one second apart.
    pub fn load(&mut self, whole: &SoundEvent) {
        let cut = |k: usize, v: &Variation| {
            let second = v.rate as usize * v.channels;
            let from = (k * second).min(v.pcm.len());
            Variation {
                pcm: v.pcm[from..(from + second).min(v.pcm.len())].to_vec(),
                ..*v
            }
        };
        let beep = |k: usize| SoundEvent {
            name: whole.name.clone(),
            voices: (whole.voices.iter())
                .map(|v| SoundVoice {
                    variations: v.variations.iter().map(|v| cut(k, v)).collect(),
                    last: Default::default(),
                    ..*v
                })
                .collect(),
            ..*whole
        };
        self.beeps = (0..=SECONDS as usize).map(|k| Arc::new(beep(k))).collect();
    }

    /// On every frame of the wait. `left`: seconds until the start; 0 or less after it.
    pub fn update(&mut self, sound: &mut dyn Speaker, left: f64) {
        let second = (left.ceil() as i32).max(0);
        if second > SECONDS || second == std::mem::replace(&mut self.last, second) {
            return;
        }
        if let Some(b) = self.beeps.get((SECONDS - second) as usize) {
            sound.play(b, 0.0, false);
        }
    }

    /// When the wait is interrupted.
    pub fn reset(&mut self) {
        self.last = 0;
    }
}

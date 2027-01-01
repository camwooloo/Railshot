//! Sound, as the game mixes it.
pub mod event;

use event::SoundEvent;
use std::sync::Arc;

/// The sound of a song in memory: what both speakers share and what sets them apart.
#[derive(Clone, Debug, Default)]
pub struct SoundTrack {
    /// Samples per second.
    pub rate: i32,
    /// Half the sum and half the difference of left and right; voices are usually in the middle.
    pub middle: Vec<f32>,
    pub side: Vec<f32>,
}

/// Whoever plays the sounds of a weapon.
pub trait Speaker {
    /// `repeats`: the sound's own repetition applies; whoever asks must stop it later.
    fn play(&mut self, e: &Arc<SoundEvent>, lag: f32, repeats: bool);
    /// The sound tied to an action that ended.
    fn stop(&mut self, e: &Arc<SoundEvent>);
    /// Only stops what loops; a sound that plays once finishes by itself.
    fn stop_loops(&mut self, e: &Arc<SoundEvent>);
    /// Stops everything.
    fn mute_all(&mut self);
}

/// Nobody hears it.
impl Speaker for () {
    fn play(&mut self, _: &Arc<SoundEvent>, _: f32, _: bool) {}
    fn stop(&mut self, _: &Arc<SoundEvent>) {}
    fn stop_loops(&mut self, _: &Arc<SoundEvent>) {}
    fn mute_all(&mut self) {}
}

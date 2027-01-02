//! Sound, as the game mixes it.
pub mod ambience;
pub mod event;
pub mod hit_sounds;
pub mod mixer;
pub mod narrator;
pub mod surfaces;

use event::{Curves, Muffle, SoundEvent, Variation};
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

/// Whoever plays the sounds. What plays is known by its event: the same one, not one with the same name.
pub trait Speaker {
    /// `repeats`: the sound's own repetition applies; whoever asks must stop it later.
    fn play_at(&mut self, e: &Arc<SoundEvent>, lag: f32, repeats: bool, gain: f32);
    fn play(&mut self, e: &Arc<SoundEvent>, lag: f32, repeats: bool) {
        self.play_at(e, lag, repeats, 1.0);
    }
    /// Changes what is already playing: how much of each voice of the event is heard, and its pitch in cents.
    fn shape(&mut self, e: &Arc<SoundEvent>, gains: &[f32], cents: &[f32], which: i32);
    /// With a volume of its own, that the one of everything does not change.
    fn play_apart(&mut self, e: &Arc<SoundEvent>, volume: f32);
    /// The sound tied to an action that ended.
    fn stop(&mut self, e: &Arc<SoundEvent>);
    /// Of several of the same sound, only that one.
    fn stop_one(&mut self, e: &Arc<SoundEvent>, which: i32);
    /// Only stops what loops; a sound that plays once finishes by itself.
    fn stop_loops(&mut self, e: &Arc<SoundEvent>);
    /// At a point of the map: gain of each voice by distance, and side from -1 (left) to 1 (right).
    fn play_distant(
        &mut self,
        e: &Arc<SoundEvent>,
        curves: &Curves,
        dist: f32,
        side: f32,
        muffle: &Muffle,
    );
    /// One long enough for who hears it to walk meanwhile: call `follow` on every frame. `from`: seconds of it that are already gone.
    /// `which`: of several of the same sound, each one in its place.
    fn play_followed(
        &mut self,
        e: &Arc<SoundEvent>,
        curves: &Curves,
        dist: f32,
        side: f32,
        from: f32,
        which: i32,
    );
    fn follow(&mut self, e: &Arc<SoundEvent>, curves: &Curves, dist: f32, side: f32, which: i32);
    /// A long sound, placed anew on every frame: its volume and its side. `from`: where in it, 0 to 1. Gives the number to ask for it.
    fn start_wave(
        &mut self,
        _wave: &Arc<Variation>,
        _around: bool,
        _from: f32,
        _ratio: f32,
        _at: [f32; 2],
    ) -> u32 {
        0
    }
    fn place_wave(&mut self, _id: u32, _gain: f32, _side: f32) {}
    fn is_wave_over(&self, _id: u32) -> bool {
        true
    }
    fn end_wave(&mut self, _id: u32) {}
    /// Stops everything.
    fn mute_all(&mut self);
}

/// Nobody hears it.
impl Speaker for () {
    fn play_at(&mut self, _: &Arc<SoundEvent>, _: f32, _: bool, _: f32) {}
    fn shape(&mut self, _: &Arc<SoundEvent>, _: &[f32], _: &[f32], _: i32) {}
    fn play_apart(&mut self, _: &Arc<SoundEvent>, _: f32) {}
    fn stop(&mut self, _: &Arc<SoundEvent>) {}
    fn stop_one(&mut self, _: &Arc<SoundEvent>, _: i32) {}
    fn stop_loops(&mut self, _: &Arc<SoundEvent>) {}
    fn play_distant(&mut self, _: &Arc<SoundEvent>, _: &Curves, _: f32, _: f32, _: &Muffle) {}
    #[rustfmt::skip]
    fn play_followed(&mut self, _: &Arc<SoundEvent>, _: &Curves, _: f32, _: f32, _: f32, _: i32) {}
    fn follow(&mut self, _: &Arc<SoundEvent>, _: &Curves, _: f32, _: f32, _: i32) {}
    fn mute_all(&mut self) {}
}

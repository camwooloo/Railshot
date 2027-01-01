//! Sound, as the game mixes it.
pub mod event;

/// The sound of a song in memory: what both speakers share and what sets them apart.
#[derive(Clone, Debug, Default)]
pub struct SoundTrack {
    /// Samples per second.
    pub rate: i32,
    /// Half the sum and half the difference of left and right; voices are usually in the middle.
    pub middle: Vec<f32>,
    pub side: Vec<f32>,
}

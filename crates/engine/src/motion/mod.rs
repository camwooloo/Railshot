//! Motions: what bodies do, kept apart from any one body. They come from the library, from files or from the settings of a generator,
//! and `fit` gives them to every figure with two arms and two legs. What comes out is an ordinary `rig::Clip`.

pub mod fit;
pub mod library;
pub mod make;
pub mod read;
#[cfg(test)]
mod look;

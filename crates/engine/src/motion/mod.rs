//! Motions: what bodies do, kept apart from any one body. They come from the library, from files or from the settings of a generator,
//! and `fit` gives them to every figure with two arms and two legs. What comes out is an ordinary `rig::Clip`.

pub mod bring;
pub mod fit;
pub mod give;
pub mod library;
pub mod make;
pub mod read;
pub mod tools;
pub mod usual;
#[cfg(test)]
mod look;

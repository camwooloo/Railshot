//! The motions that come along: 234 of them, packed by `tools/motion/library.py` from Ajian Motion. Each is unpacked when somebody wants it.

use super::read::{JOINTS, body, row};
use crate::rig::Clip;
use serde::Deserialize;
use std::io::Read;
use std::sync::OnceLock;

/// The notice that the MIT license asks for goes along with every copy, also in exported games.
pub const LICENSE: &str = include_str!("LICENSE-AJIAN-MOTION.txt");
static FILE: &[u8] = include_bytes!("library.bin");

#[derive(Deserialize, Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub group: String,
    frames: usize,
    pub seconds: f32,
    bytes: usize,
    /// Its steps repeat, and from this second on they do so evenly.
    pub steps: Option<f32>,
    #[serde(skip)]
    at: usize,
}

/// All of them, in the order in which they are shown.
pub fn all() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let long = u32::from_le_bytes(FILE[8..12].try_into().unwrap()) as usize;
        let mut all: Vec<Entry> = serde_json::from_slice(&FILE[12..12 + long]).expect("the library is whole");
        let mut at = 12 + long;
        for e in &mut all {
            e.at = at;
            at += e.bytes;
        }
        all
    })
}

pub fn find(name: &str) -> Option<&'static Entry> {
    all().iter().find(|e| e.name.eq_ignore_ascii_case(name.trim()))
}

/// The motion itself, for `read::body`.
pub fn clip(e: &Entry) -> Clip {
    let mut raw = vec![];
    flate2::read::ZlibDecoder::new(&FILE[e.at..e.at + e.bytes]).read_to_end(&mut raw).expect("the library is whole");
    let mut bytes = raw.into_iter();
    let mut next = || {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = bytes.next().unwrap_or(0);
            v |= ((b & 127) as u64) << shift;
            shift += 7;
            if b < 128 || shift > 56 {
                break if v & 1 == 1 { -((v >> 1) as i64) - 1 } else { (v >> 1) as i64 };
            }
        }
    };
    const WIDE: usize = 3 + JOINTS * 4;
    let mut all = vec![0.0f32; e.frames * WIDE];
    for c in 0..WIDE {
        let size = if c < 3 { 4000.0 } else { 8192.0 };
        let (mut value, mut change) = (0i64, 0i64);
        for f in 0..e.frames {
            let d = next();
            match f {
                0 => value = d,
                1 => change = d,
                _ => change += d,
            }
            if f > 0 {
                value += change;
            }
            all[f * WIDE + c] = value as f32 / size;
        }
    }
    let mut places = Vec::with_capacity(e.frames * JOINTS);
    for r in all.chunks_exact(WIDE) {
        row(&mut places, body(), r);
    }
    Clip { name: e.name.clone(), seconds: e.seconds, speed: 0.0, places }
}

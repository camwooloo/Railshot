//! Sounds. Games keep them packed, in one piece or in many that are loaded while they play.

use crate::bytes::Reader;
use crate::package::Package;
use crate::project::{Large, Project};
use crate::value::Objects;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waves {
    pub rate: u32,
    pub channels: u16,
    /// All channels of a moment after each other.
    pub samples: Vec<i16>,
}

#[derive(Clone, Debug)]
pub enum Sound {
    /// An Ogg Vorbis file as it is.
    Ogg(Vec<u8>),
    Waves(Waves),
}

impl Waves {
    /// As a wav file.
    pub fn file(&self) -> Vec<u8> {
        let size = self.samples.len() as u32 * 2;
        let mut f = Vec::with_capacity(size as usize + 44);
        f.extend(b"RIFF");
        f.extend((36 + size).to_le_bytes());
        f.extend(b"WAVEfmt \x10\0\0\0\x01\0");
        f.extend(self.channels.to_le_bytes());
        f.extend(self.rate.to_le_bytes());
        f.extend((self.rate * self.channels as u32 * 2).to_le_bytes());
        f.extend((self.channels * 2).to_le_bytes());
        f.extend(b"\x10\0data");
        f.extend(size.to_le_bytes());
        self.samples.iter().for_each(|s| f.extend(s.to_le_bytes()));
        f
    }
}

impl Sound {
    /// The file that it becomes, and its ending.
    pub fn file(&self) -> (&'static str, Vec<u8>) {
        match self {
            Self::Ogg(d) => ("ogg", d.clone()),
            Self::Waves(w) => ("wav", w.file()),
        }
    }
}

impl Project {
    /// How long a sound is, without reading it.
    pub fn sound_length(&mut self, p: &Arc<Package>, at: usize) -> Result<f64, String> {
        Ok(self.read(p, at)?.0.number("Duration").unwrap_or(0.0))
    }

    /// The packed bytes of a sound, and the name of how they are packed.
    pub fn packed_sound(&mut self, p: &Arc<Package>, at: usize) -> Result<(String, Vec<u8>), String> {
        let (s, start) = self.read(p, at)?;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        if r.u32()? & 1 == 0 {
            return Err("the sound still has its data for the editor".into());
        }
        if self.version.five(4) {
            let mut o = Objects::new(p, self.maps(), e)?;
            let n = r.count(1)?;
            o.r.seek(r.at)?;
            for _ in 0..n {
                o.settings("SoundWaveCuePoint")?;
            }
            r.at = o.r.at;
        }
        // In one piece or in many: the settings say it, but not in every version, so the way that fits counts.
        let many = s.yes("bStreaming").unwrap_or_else(|| s.text("LoadingBehavior").is_none_or(|t| !t.ends_with("ForceInline")));
        let (data, from) = (r.data, r.at);
        let parts = |many| Self::sound_parts(p, Reader { data, at: from }, many);
        let (format, parts) = parts(many).or_else(|e| parts(!many).map_err(|_| e))?;
        let mut all = vec![];
        for (part, used) in parts {
            let mut d = self.load(p, &part)?;
            d.truncate(used);
            all.append(&mut d);
        }
        if all.is_empty() {
            return Err("the sound is empty".into());
        }
        Ok((format, all))
    }

    /// Where the parts are, and how much of each is used.
    fn sound_parts(p: &Package, mut r: Reader, many: bool) -> Result<(String, Vec<(Large, usize)>), String> {
        let r = &mut r;
        let (mut name, mut parts) = (String::new(), vec![]);
        if many {
            r.skip(16)?;
            let n = r.count(12)?;
            name = crate::package::name(&p.names, r)?;
            for _ in 0..n {
                let marks = r.u32()?;
                let part = Self::large(p, r)?;
                let (_, used) = (r.u32()?, r.u32()?);
                r.skip(if marks & 2 != 0 { 4 } else { 0 })?;
                parts.push((part, used as usize));
            }
        } else {
            for i in 0..r.count(8)? {
                let format = crate::package::name(&p.names, r)?;
                let part = Self::large(p, r)?;
                if i == 0 {
                    name = format;
                    parts.push((part, usize::MAX));
                }
            }
            r.skip(16)?;
        }
        if parts.is_empty() || r.left() > 64 {
            return Err("the sound is kept in a way that Railshot doesn't know".into());
        }
        Ok((name, parts))
    }

    pub fn sound(&mut self, p: &Arc<Package>, at: usize) -> Result<Sound, String> {
        let (format, data) = self.packed_sound(p, at)?;
        unpack(&format, data)
    }
}

fn unpack(format: &str, data: Vec<u8>) -> Result<Sound, String> {
    Ok(match data.get(..4).unwrap_or_default() {
        b"OggS" => Sound::Ogg(data),
        b"ABEU" => Sound::Waves(crate::bink::unpack(&data)?),
        b"RIFF" => Sound::Waves(riff(&data)?),
        _ => return Err(format!("sounds packed as {format} can't be read yet. Choose Bink Audio, ADPCM or PCM for it in Unreal and package the game again")),
    })
}

/// A wav file, plain or packed as Microsoft's ADPCM.
fn riff(data: &[u8]) -> Result<Waves, String> {
    let damaged = || "the sound is damaged".to_string();
    let mut r = Reader::new(data);
    r.skip(12)?;
    let (mut w, mut kind, mut block, mut bits) = (Waves::default(), 0, 0, 0);
    while r.left() >= 8 {
        let (name, size) = (r.take(4)?, r.u32()? as usize);
        let part = r.take(size.min(r.left()))?;
        match name {
            b"fmt " => {
                let mut f = Reader::new(part);
                (kind, w.channels, w.rate) = (f.u16()?, f.u16()?, f.u32()?);
                f.skip(4)?;
                (block, bits) = (f.u16()? as usize, f.u16()?);
            }
            b"data" => {
                if w.channels == 0 || w.channels > 16 || w.rate == 0 {
                    return Err(damaged());
                }
                match (kind, bits) {
                    (1, 16) => w.samples = part.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(),
                    (2, _) if block >= 8 * w.channels as usize => {
                        for b in part.chunks_exact(block) {
                            four_bits(b, w.channels as usize, &mut w.samples).ok_or_else(damaged)?;
                        }
                    }
                    _ => return Err(format!("sounds of the kind {kind} with {bits} bits can't be read")),
                }
                return Ok(w);
            }
            _ => {}
        }
        r.skip((size % 2).min(r.left()))?;
    }
    Err(damaged())
}

/// One block of Microsoft's ADPCM: each sample is a guess from the last two and four bits for how wrong that is.
fn four_bits(b: &[u8], channels: usize, out: &mut Vec<i16>) -> Option<()> {
    const GUESS: [(i32, i32); 7] = [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
    const WIDER: [i32; 8] = [230, 230, 230, 230, 307, 409, 512, 614];
    let word = |i: usize| b.get(i..i + 2).map(|v| i16::from_le_bytes([v[0], v[1]]) as i32);
    struct Channel {
        guess: (i32, i32),
        step: i32,
        last: [i32; 2],
    }
    let mut all = vec![];
    for c in 0..channels {
        let n = channels;
        all.push(Channel {
            guess: *GUESS.get(*b.get(c)? as usize)?,
            step: word(n + c * 2)?,
            last: [word(n * 3 + c * 2)?, word(n * 5 + c * 2)?],
        });
    }
    out.extend(all.iter().map(|c| c.last[1] as i16));
    out.extend(all.iter().map(|c| c.last[0] as i16));
    for (i, n) in b[channels * 7..].iter().flat_map(|v| [v >> 4, v & 15]).enumerate() {
        let c = &mut all[i % channels];
        let signed = n as i32 - if n & 8 != 0 { 16 } else { 0 };
        let v = ((c.last[0] * c.guess.0 + c.last[1] * c.guess.1) / 256 + signed * c.step).clamp(-32768, 32767);
        out.push(v as i16);
        c.last = [v, c.last[0]];
        c.step = (c.step * WIDER[if signed < 0 { -signed - 1 } else { signed } as usize % 8] / 256).clamp(16, 1 << 20);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_and_packed_wav_files_are_read() {
        let w = Waves { rate: 22050, channels: 2, samples: vec![1, -2, 300, -400, 32767, -32768] };
        assert_eq!(riff(&w.file()).unwrap(), w);
        // Two channels, each with a first and a second sample, and then a step up of one and a step down of one.
        let block = [0, 0, 16, 0, 16, 0, 10, 0, 20, 0, 5, 0, 15, 0, 0x1f, 0x1f];
        let mut f = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x02\0\x02\0".to_vec();
        f.extend(22050u32.to_le_bytes());
        f.extend([0, 0, 0, 0, 16, 0, 4, 0]);
        f.extend(b"data\x10\0\0\0");
        f.extend(block);
        assert_eq!(riff(&f).unwrap().samples, [5, 15, 10, 20, 26, 4, 42, -12]);
        for i in 0..f.len() {
            let _ = riff(&f[..i]);
        }
    }
}

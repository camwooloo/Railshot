//! Bink Audio, the way in which Unreal Engine 5 packs sounds unless somebody chose another.
//! Each channel is cut into frames that reach a little into each other, and each frame is kept as its frequencies.
//! Worked out from what is publicly known about older versions and from the sounds of free games, without any of its makers' code:
//! every frame has to be used up to its last bits, and neighbours have to agree where they overlap.

use crate::bytes::Reader;
use crate::sound::Waves;

const BROKEN: &str = "the sound is damaged";

/// Where the bands end that are rounded alike, in Hertz. Ears hear them as equally far apart.
const BANDS: [u32; 25] = [
    100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500, 24500,
];
/// How many groups of eight frequencies are packed alike.
const ALIKE: [usize; 16] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 32, 64];

/// Bits, the lowest of each byte first.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: usize) -> Result<u32, String> {
        if self.at + n > self.data.len() * 8 {
            return Err(BROKEN.into());
        }
        let mut all = 0u64;
        for i in 0..5 {
            all |= (self.data.get(self.at / 8 + i).copied().unwrap_or(0) as u64) << (i * 8);
        }
        let v = all >> (self.at % 8) & ((1u64 << n) - 1);
        self.at += n;
        Ok(v as u32)
    }
    /// A number in 29 bits: how large, its digits, and its sign.
    fn float(&mut self) -> Result<f32, String> {
        let power = self.take(5)? as i32;
        let digits = self.take(23)? as f32;
        let v = digits * 2f32.powi(power - 23);
        Ok(if self.take(1)? != 0 { -v } else { v })
    }
}

struct Plan {
    size: usize,
    bands: Vec<usize>,
    /// The bits for how loud a band is.
    loud: usize,
    /// For turning frequencies into a wave, one list for each half of the size.
    halves: Vec<Vec<f32>>,
}

impl Plan {
    fn new(rate: u32, loud: usize) -> Self {
        let size = if rate >= 44100 { 2048 } else if rate >= 22050 { 1024 } else { 512 };
        let half = rate.div_ceil(2).max(1);
        let mut bands = vec![2];
        bands.extend(BANDS.iter().take_while(|b| **b < half).map(|b| (*b as usize * size / half as usize) & !1));
        bands.push(size);
        let halves = std::iter::successors(Some(size), |n| (*n > 2).then_some(n / 2))
            .map(|n| (0..n / 2).map(|i| 0.5 / ((i as f32 + 0.5) * std::f32::consts::PI / n as f32).cos()).collect())
            .collect();
        Self { size, bands, loud, halves }
    }

    fn frame(&self, b: &mut Bits) -> Result<Vec<f32>, String> {
        let mut v = vec![0.0; self.size];
        v[0] = b.float()?;
        v[1] = b.float()?;
        let loud: Vec<f32> = (1..self.bands.len()).map(|_| Ok((b.take(self.loud)?.min(95) as f32 * 0.152_891_65).exp())).collect::<Result<_, String>>()?;
        let (mut i, mut band) = (2, 0);
        while i < self.size {
            let many = if b.take(1)? != 0 { ALIKE[b.take(4)? as usize] } else { 1 };
            let end = (i + many * 8).min(self.size);
            let bits = b.take(4)? as usize;
            if bits > 0 {
                // First how much of each, then which of them point down.
                for v in &mut v[i..end] {
                    *v = b.take(bits)? as f32;
                }
                for v in v[i..end].iter_mut().filter(|v| **v != 0.0) {
                    if b.take(1)? != 0 {
                        *v = -*v;
                    }
                }
                for (i, v) in (i..end).zip(&mut v[i..end]) {
                    while band + 2 < self.bands.len() && i >= self.bands[band + 1] {
                        band += 1;
                    }
                    *v *= loud[band];
                }
            }
            i = end;
        }
        wave(&mut v, &self.halves, &mut vec![0.0; self.size]);
        let scale = 2.0 / (self.size as f32).sqrt() / 32768.0;
        v.iter_mut().for_each(|v| *v *= scale);
        Ok(v)
    }
}

/// Turns frequencies into the wave that they make: an inverse cosine transform that halves its work again and again.
fn wave(v: &mut [f32], halves: &[Vec<f32>], spare: &mut [f32]) {
    let n = v.len();
    if n < 2 {
        return;
    }
    let (even, odd) = spare.split_at_mut(n / 2);
    even[0] = v[0];
    odd[0] = v[1];
    for i in 1..n / 2 {
        even[i] = v[i * 2];
        odd[i] = v[i * 2 - 1] + v[i * 2 + 1];
    }
    let (a, b) = v.split_at_mut(n / 2);
    wave(even, &halves[1..], a);
    wave(odd, &halves[1..], b);
    for i in 0..n / 2 {
        let (x, y) = (even[i], odd[i] * halves[0][i]);
        a[i] = x + y;
        b[n / 2 - 1 - i] = x - y;
    }
}

pub(crate) fn unpack(data: &[u8]) -> Result<Waves, String> {
    let mut r = Reader::new(data);
    if r.take(4)? != b"ABEU" {
        return Err("it isn't Bink Audio as Unreal writes it".into());
    }
    let (version, channels) = (r.u8()?, r.u8()? as usize);
    r.seek(8)?;
    let (rate, samples) = (r.u32()?, r.u32()? as usize);
    r.seek(18)?;
    let newer = r.u16()? & 1 != 0;
    r.seek(24)?;
    let marks = r.u16()? as usize;
    r.seek(28 + marks * 2)?;
    if version != 1 || channels == 0 || channels > 16 || !(4000..=192_000).contains(&rate) || samples > data.len().saturating_mul(4096) {
        return Err(BROKEN.into());
    }
    let plan = Plan::new(rate, if newer { 7 } else { 8 });
    let (reach, step) = (plan.size / 16, plan.size - plan.size / 16);
    let mut out: Vec<f32> = Vec::with_capacity((samples * channels).min(1 << 26));
    let mut before: Vec<Vec<f32>> = vec![];
    while r.left() >= 4 && out.len() < samples * channels {
        let mark = r.u16()?;
        if mark == 0x4553 {
            // A list for jumping ahead: "SEEK", and how many numbers.
            r.skip(2 + 7)?;
            let n = r.u32()? as usize;
            r.skip(n.saturating_mul(2))?;
            continue;
        }
        if mark != 0x9999 {
            return Err(BROKEN.into());
        }
        let mut size = r.u16()? as usize;
        let mut kept = step;
        if size == 0xffff {
            size = r.u16()? as usize;
            kept = (r.u16()? as usize).min(step);
        }
        let mut bits = Bits { data: r.take(size)?, at: 0 };
        let mut now = vec![];
        for c in 0..channels {
            // Two channels at a time belong together.
            if c % 2 == 0 {
                bits.at = bits.at.next_multiple_of(32) + 2;
            }
            let mut v = plan.frame(&mut bits)?;
            if let Some(b) = before.get(c) {
                for i in 0..reach {
                    let f = i as f32 / reach as f32;
                    v[i] = v[i] * f + b[step + i] * (1.0 - f);
                }
            }
            now.push(v);
        }
        for i in 0..kept {
            out.extend(now.iter().map(|v| v[i]));
        }
        before = now;
    }
    out.truncate(samples * channels);
    Ok(Waves { rate, channels: channels as u16, samples: out.iter().map(|v| (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes bits the way that they are read.
    #[derive(Default)]
    struct Out(Vec<u8>, usize);
    impl Out {
        fn put(&mut self, v: u32, n: usize) {
            for i in 0..n {
                if self.1 % 8 == 0 {
                    self.0.push(0);
                }
                *self.0.last_mut().unwrap() |= ((v >> i & 1) as u8) << (self.1 % 8);
                self.1 += 1;
            }
        }
    }

    fn sound(cut: u16) -> Vec<u8> {
        // One tone: the frequency 56 with the strength 100 at the loudness 48.
        let mut b = Out::default();
        (0..3).for_each(|_| b.put(0, 20));
        for _ in 0..25 {
            b.put(48, 7);
        }
        // 48 frequencies of nothing, one group with the tone in it, and nothing for the rest.
        b.put(1, 1);
        b.put(4, 4);
        b.put(0, 4);
        b.put(0, 1);
        b.put(7, 4);
        for i in 50..58 {
            b.put(if i == 56 { 100 } else { 0 }, 7);
        }
        b.put(1, 1);
        for i in 0..4 {
            if i > 0 {
                b.put(1, 1);
            }
            b.put(15, 4);
            b.put(0, 4);
        }
        b.0.resize(b.0.len().next_multiple_of(4), 0);
        let mut d = b"ABEU\x01\x01\0\0".to_vec();
        d.extend(48000u32.to_le_bytes());
        d.extend((1920 + cut as u32).to_le_bytes());
        d.extend([0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0]);
        d.extend([0x99, 0x99]);
        d.extend((b.0.len() as u16).to_le_bytes());
        d.extend(&b.0);
        d.extend([0x99, 0x99, 0xff, 0xff]);
        d.extend((b.0.len() as u16).to_le_bytes());
        d.extend(cut.to_le_bytes());
        d.extend(&b.0);
        d
    }

    #[test]
    fn a_tone_comes_out_of_its_frequency() {
        let w = unpack(&sound(300)).unwrap();
        assert_eq!((w.rate, w.channels, w.samples.len()), (48000, 1, 2220));
        let strong = (48.0f32 * 0.152_891_65).exp() * 100.0 * 2.0 / 2048f32.sqrt();
        for (i, s) in w.samples[..1920].iter().enumerate() {
            let here = -strong * (std::f32::consts::PI * 56.0 * (i as f32 + 0.5) / 2048.0).cos();
            assert!((*s as f32 - here.clamp(-32768.0, 32767.0)).abs() < 3.0 + strong * 1e-3, "{i}: {s} isn't {here}");
        }
    }

    #[test]
    fn damaged_sounds_are_refused_quietly() {
        let d = sound(300);
        for i in 0..d.len() {
            let _ = unpack(&d[..i]);
            for v in [0, 0x55, 0xff] {
                let mut d = d.clone();
                d[i] = v;
                let _ = unpack(&d);
            }
        }
    }
}

//! Animations packed with the Animation Compression Library (ACL), which Unreal uses by itself from 5.3 on.
//! Written from the description of its format in the library's own headers, which are under the MIT licence.
//! It keeps three lists of numbers for each bone (turn, place, size). Each is left out, still, or moving, and moving
//! ones are kept in stretches of up to 32 pictures with as many bits as that stretch needs.

use crate::anim::{spread, Skeleton, Track};

const BROKEN: &str = "the animation is damaged";

/// Everything in the stream is counted from here, behind its size, check sum and general facts.
const HEAD: usize = 32;

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u8(&self, at: usize) -> Result<u32, String> {
        self.0.get(at).map(|v| *v as u32).ok_or_else(|| BROKEN.into())
    }
    fn u32(&self, at: usize) -> Result<u32, String> {
        let end = at.checked_add(4).ok_or(BROKEN)?;
        Ok(u32::from_le_bytes(self.0.get(at..end).ok_or(BROKEN)?.try_into().unwrap()))
    }
    fn f32(&self, at: usize) -> Result<f64, String> {
        Ok(f32::from_bits(self.u32(at)?) as f64)
    }
    /// A number of up to 32 bits that starts at any bit, the highest first.
    fn bits(&self, at: usize, n: u32) -> Result<u32, String> {
        let mut all = 0u64;
        for i in 0..5 {
            all = all << 8 | self.0.get(at / 8 + i).copied().unwrap_or(0) as u64;
        }
        if at + n as usize > self.0.len() * 8 {
            return Err(BROKEN.into());
        }
        Ok((all >> (40 - at as u32 % 8 - n) & ((1u64 << n) - 1)) as u32)
    }
}

/// How the numbers of one list are kept.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Out,
    Still,
    Moving,
}

/// A stretch of pictures.
struct Part {
    /// Which of its pictures are there, when some were left out.
    there: Vec<usize>,
    bits: [usize; 3],
    rates: usize,
    ranges: usize,
    data: usize,
}

/// A turn from three of its numbers. The fourth is never below zero.
fn whole(v: [f64; 3], gone: usize) -> [f64; 4] {
    let last = (1.0 - v[0] * v[0] - v[1] * v[1] - v[2] * v[2]).max(0.0).sqrt();
    let mut q = [0.0; 4];
    let mut i = 0;
    for (k, q) in q.iter_mut().enumerate() {
        if k == gone {
            *q = last;
        } else {
            *q = v[i];
            i += 1;
        }
    }
    q
}

/// The bones' tracks. `bones` says for each track whose it is, and `frames` how many pictures the animation has.
pub(crate) fn tracks(data: &[u8], bones: &[usize], frames: usize, skeleton: &Skeleton) -> Result<Vec<Track>, String> {
    let d = Bytes(data);
    let version = d.u32(12)? & 0xffff;
    let kind = d.u8(15)?;
    let (count, kept, facts) = (d.u32(16)? as usize, d.u32(20)? as usize, d.u32(28)?);
    if !(7..=13).contains(&version) || kind != 12 {
        return Err(format!("animations of ACL's version {version} and kind {kind} aren't known"));
    }
    // A track takes at least a few bits, so more of them than bytes can't be.
    if count > data.len() * 8 || count != bones.len() || kept == 0 || kept > 1 << 20 {
        return Err(BROKEN.into());
    }
    let sized = facts & 1 != 0;
    let ways = [facts >> 4 & 15, facts >> 3 & 1, facts >> 2 & 1];
    let largest = ways[0] == 5;
    if !matches!(ways[0], 2 | 3 | 5) {
        return Err(format!("turns packed by ACL in the way {} aren't known", ways[0]));
    }
    // Numbers of their full length have no rates and no ranges.
    let varied = [ways[0] != 2, ways[1] == 1, ways[2] == 1];
    let (thinned, looped) = (facts & (1 << 8 | 1 << 10) != 0, facts >> 30 & 1 != 0);
    // What is left out is as the skeleton has it, or nothing at all.
    let plain = version < 9 || facts >> 9 & 1 != 0;

    let n = |i: usize| -> Result<usize, String> {
        let v = d.u32(HEAD + i * 4)? as usize;
        if v > data.len() * 8 { Err(BROKEN.into()) } else { Ok(v) }
    };
    let parts = n(0)?;
    let moving = [n(2)?, n(3)?, n(4)?];
    let still = [n(5)?, n(6)?, n(7)?];
    let varying = n(1)?;
    let (heads, kinds, stills, ranges) = (HEAD + n(9)?, HEAD + n(10)?, HEAD + n(11)?, HEAD + n(12)?);
    if parts == 0 || parts > kept {
        return Err(BROKEN.into());
    }

    let mut stretches = vec![];
    let step = if thinned { 20 } else { 16 };
    for i in 0..parts {
        let first = if i == 0 { 0 } else { n(13 + i)? };
        let end = if i + 1 < parts { n(14 + i)? } else { kept };
        let h = heads + i * step;
        if first >= end || end > kept {
            return Err(BROKEN.into());
        }
        let mut there: Vec<usize> = (first..end).collect();
        if thinned {
            let mask = d.u32(h + 16)?;
            there.retain(|f| f - first < 32 && mask >> (31 - (f - first)) & 1 != 0);
        }
        let all = d.u32(h)? as usize;
        let (turns, places) = (d.u32(h + 4)? as usize, d.u32(h + 8)? as usize);
        let rates = HEAD + d.u32(h + 12)? as usize;
        let low = (rates + varying).next_multiple_of(2);
        let data = (low + if parts > 1 { varying * 6 } else { 0 }).next_multiple_of(4);
        stretches.push(Part { there, bits: [0, turns, turns.saturating_add(places)], rates, ranges: low, data: data * 8 });
        stretches[i].bits[0] = all;
    }
    let when: Vec<usize> = stretches.iter().flat_map(|p| p.there.iter().copied()).collect();
    if when.is_empty() {
        return Err(BROKEN.into());
    }

    let words = count.div_ceil(16);
    let mut out: Vec<Track> = bones.iter().map(|b| Track { bone: *b, ..Default::default() }).collect();
    for list in 0..if sized { 3 } else { 2 } {
        // How many bits come before this list, and where its rates and ranges start.
        let rates_before = [0, moving[0].next_multiple_of(4) * varied[0] as usize, moving[0].next_multiple_of(4) * varied[0] as usize + moving[1] * varied[1] as usize][list];
        let low_before = rates_before * 6;
        let range = ranges + 24 * [0, moving[0] * varied[0] as usize, moving[0] * varied[0] as usize + moving[1] * varied[1] as usize][list];
        let stand = stills + 12 * [0, still[0], still[0] + still[1]][list];
        let (mut s, mut m) = (0, 0);
        // How far into a picture each stretch is.
        let mut far = vec![0usize; stretches.len()];
        for t in 0..count {
            let word = d.u32(kinds + (words * list + t / 16) * 4)?;
            let kind = match word >> (30 - t % 16 * 2) & 3 {
                0 => Kind::Out,
                1 => Kind::Still,
                2 => Kind::Moving,
                _ => return Err(BROKEN.into()),
            };
            let mut keys: Vec<([f64; 3], usize)> = vec![];
            match kind {
                Kind::Out => {}
                Kind::Still => {
                    if s >= still[list] {
                        return Err(BROKEN.into());
                    }
                    let mut gone = 3;
                    let mut v = [0.0; 3];
                    for (k, v) in v.iter_mut().enumerate() {
                        // Turns stand in groups of four: all X, all Y, all Z.
                        let at = if list == 0 {
                            let wide = (still[0] - s / 4 * 4).min(4);
                            stand + s / 4 * 48 + (wide * k + s % 4) * 4
                        } else {
                            stand + (s * 3 + k) * 4
                        };
                        let mut b = d.u32(at)?;
                        if list == 0 && largest && k < 2 {
                            // Which one is missing stands in a bit that numbers up to 1 don't need.
                            if k == 0 {
                                gone = 0;
                            }
                            gone |= ((b >> 30 & 1) as usize) << k;
                            b &= !(1 << 30);
                        }
                        *v = f32::from_bits(b) as f64;
                    }
                    if list == 0 && largest {
                        gone = (gone + 3) & 3;
                    }
                    keys.push((v, gone));
                    s += 1;
                }
                Kind::Moving => {
                    if m >= moving[list] {
                        return Err(BROKEN.into());
                    }
                    let (mut low, mut wide) = ([0.0; 3], [0.0; 3]);
                    if varied[list] {
                        for k in 0..3 {
                            let (a, b) = if list == 0 {
                                let group = (moving[0] - m / 4 * 4).min(4);
                                let at = range + m / 4 * 96 + m % 4 * 4;
                                (at + group * k * 4, at + group * (k + 3) * 4)
                            } else {
                                (range + m * 24 + k * 4, range + m * 24 + 12 + k * 4)
                            };
                            low[k] = d.f32(a)?;
                            wide[k] = d.f32(b)?;
                        }
                    }
                    for (p, far) in stretches.iter().zip(&mut far) {
                        let (mut bits, mut gone) = (32, 3);
                        if varied[list] {
                            let rate = d.u8(p.rates + rates_before + m)?;
                            bits = if version < 9 { rate } else if rate & 31 == 31 { 32 } else { rate & 31 };
                            if bits > 23 && bits != 32 {
                                return Err(BROKEN.into());
                            }
                            if list == 0 && largest {
                                gone = ((rate >> 5 & 3) as usize + 3) & 3;
                            }
                        }
                        let near = |k: usize| {
                            let at = p.ranges + low_before;
                            d.u8(if list == 0 { at + m / 4 * 24 + m % 4 + k * 4 } else { at + m * 6 + k }).map(|v| v as f64)
                        };
                        let many = parts > 1 && varied[list];
                        for i in 0..p.there.len() {
                            let mut v = [0.0; 3];
                            for (k, v) in v.iter_mut().enumerate() {
                                // Still for this stretch: 16 bits instead of where it starts and how far it goes.
                                let share = if bits == 0 && many {
                                    // The high half comes first for turns, and last for the others.
                                    let (a, b) = (near(k * 2)?, near(k * 2 + 1)?);
                                    (if list == 0 { a * 256.0 + b } else { a + b * 256.0 }) / 65535.0
                                } else if bits == 0 {
                                    0.0
                                } else {
                                    let before = if list == 0 { 0 } else { p.bits[list] };
                                    let at = i.saturating_mul(p.bits[0]).saturating_add(before + p.data + *far + k * bits as usize);
                                    if at > data.len() * 8 {
                                        return Err(BROKEN.into());
                                    }
                                    let b = d.bits(at, bits)?;
                                    if bits == 32 {
                                        *v = f32::from_bits(b) as f64;
                                        continue;
                                    }
                                    let b = b as f64 / ((1u32 << bits) - 1) as f64;
                                    if many { (b * near(k + 3)? + near(k)?) / 255.0 } else { b }
                                };
                                *v = share * wide[k] + low[k];
                            }
                            keys.push((v, gone));
                        }
                        *far += bits as usize * 3;
                    }
                    m += 1;
                }
            }
            if keys.iter().flat_map(|k| k.0).any(|v| !v.is_finite()) {
                return Err(BROKEN.into());
            }
            let rest = skeleton.bones.get(bones[t]).filter(|_| !plain);
            let times = (keys.len() > 1).then(|| {
                let mut when = when.clone();
                if looped {
                    // The end is the start again and isn't kept twice.
                    when.push(kept);
                    keys.push(keys[0]);
                }
                when
            });
            let track = &mut out[t];
            match list {
                0 if keys.is_empty() => track.turn = vec![rest.map_or([0.0, 0.0, 0.0, 1.0], |b| b.turn)],
                0 => track.turn = spread(keys.into_iter().map(|(v, gone)| whole(v, gone)).collect(), times, frames)?,
                1 if keys.is_empty() => track.at = vec![rest.map_or([0.0; 3], |b| b.at)],
                1 => track.at = spread(keys.into_iter().map(|k| k.0).collect(), times, frames)?,
                _ if keys.is_empty() => {}
                _ => track.scale = spread(keys.into_iter().map(|k| k.0).collect(), times, frames)?,
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file was made with the library itself, from the same movements as here.
    #[test]
    fn packed_movements_are_as_they_were() {
        let data = include_bytes!("../tests/movement.acl");
        let bones = Skeleton::default();
        let all = tracks(data, &[0, 1, 2, 3, 4, 5], 70, &bones).unwrap();
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.02, "{a} isn't {b}");
        for f in 0..70 {
            let s = f as f64 / 30.0;
            for (i, t) in all.iter().enumerate() {
                let k = i as f64;
                let half = match i {
                    2 => 0.0,
                    3 => 0.35,
                    _ => (s * 2.0 + k).sin() * (0.3 + k * 0.2) / 2.0,
                };
                let long = (5.0 + k * k).sqrt();
                let turn = [half.sin() / long, half.sin() * k / long, half.sin() * 2.0 / long, half.cos()];
                let q = t.turn[f.min(t.turn.len() - 1)];
                let same: f64 = q.iter().zip(&turn).map(|(a, b)| a * b).sum();
                near(same.abs(), 1.0);
                let at = match i {
                    0 | 1 | 5 => [(s * 3.0).sin() * 10.0, k, (s + k).cos() * 4.0],
                    3 => [1.0, -2.0, 3.5],
                    _ => [0.0; 3],
                };
                let size = match i {
                    4 => [1.0 + 0.5 * (s * 4.0).sin(), 1.0, 2.0],
                    5 => [0.5; 3],
                    _ => [1.0; 3],
                };
                let (a, z) = (t.at[f.min(t.at.len() - 1)], t.scale.get(f.min(t.scale.len().max(1) - 1)).copied().unwrap_or([1.0; 3]));
                (0..3).for_each(|n| { near(a[n], at[n]); near(z[n], size[n]); });
            }
        }
    }

    #[test]
    fn damaged_movements_are_refused_quietly() {
        let data = include_bytes!("../tests/movement.acl").to_vec();
        for i in 0..data.len() {
            let _ = tracks(&data[..i], &[0; 6], 70, &Skeleton::default());
            for v in [0, 0x7f, 0xff] {
                let mut d = data.clone();
                d[i] = v;
                let _ = tracks(&d, &[0; 6], 70, &Skeleton::default());
            }
        }
    }
}

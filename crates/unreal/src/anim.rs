//! Animations, which Unreal calls sequences, and the skeletons that they are made for.

use std::sync::Arc;

use crate::bytes::Reader;
use crate::mesh::{Bone, bones};
use crate::package::{Package, name};
use crate::project::{Place, Project};
use crate::value::Value;

/// How the places of a bone are taken over by a body with other measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fit {
    /// As the animation has them.
    #[default]
    Animation,
    /// The body's own, and only the turns come from the animation.
    Body,
    /// As the animation has them, but longer or shorter.
    Scaled,
    /// The body's own, moved as far as the animation moves it.
    Moved,
}

/// The bones that several models and animations share.
#[derive(Clone, Debug, Default)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub fits: Vec<Fit>,
    /// How other bodies stand that animations were made on, by name.
    poses: Vec<(String, Vec<Bone>)>,
}

/// What one bone does. Each list has one entry when nothing changes, or one for each picture of the animation.
#[derive(Clone, Debug, Default)]
pub struct Track {
    /// Its place in the skeleton.
    pub bone: usize,
    pub at: Vec<[f64; 3]>,
    pub turn: Vec<[f64; 4]>,
    pub scale: Vec<[f64; 3]>,
}

#[derive(Clone, Debug, Default)]
pub struct Movement {
    pub name: String,
    pub seconds: f64,
    /// How many pictures it has.
    pub frames: usize,
    pub tracks: Vec<Track>,
    /// Where each bone of the skeleton is on the body that the animation was made on.
    pub body: Vec<Bone>,
}

/// What can be said about an animation without unpacking it.
#[derive(Clone, Debug, Default)]
pub struct About {
    pub seconds: f64,
    pub skeleton: Option<Place>,
    /// It is only added to another animation, such as aiming higher.
    pub added: bool,
}

/// Three or four numbers of one moment.
pub(crate) trait Key: Copy {
    fn between(a: Self, b: Self, t: f64) -> Self;
}
impl Key for [f64; 3] {
    fn between(a: Self, b: Self, t: f64) -> Self {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }
}
impl Key for [f64; 4] {
    fn between(a: Self, b: Self, t: f64) -> Self {
        let side = if a.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>() < 0.0 { -1.0 } else { 1.0 };
        let v: Self = std::array::from_fn(|i| a[i] + (b[i] * side - a[i]) * t);
        let long = v.iter().map(|v| v * v).sum::<f64>().sqrt();
        if long > 1e-9 { v.map(|v| v / long) } else { a }
    }
}

/// The ways in which numbers are packed, by the numbers that Unreal gives them.
const PLAIN: u32 = 0;
const FLOATS: u32 = 1;
const SIXTEEN: u32 = 2;
const WITHIN: u32 = 3;
const ELEVEN: u32 = 4;
const SMALL: u32 = 5;
const NOTHING: u32 = 6;

fn full(v: [f64; 3]) -> [f64; 4] {
    let w = 1.0 - v.iter().map(|v| v * v).sum::<f64>();
    [v[0], v[1], v[2], w.max(0.0).sqrt()]
}
fn floats(r: &mut Reader) -> Result<[f64; 3], String> {
    Ok([r.f32()? as f64, r.f32()? as f64, r.f32()? as f64])
}
/// Three numbers from -1 to 1 in 32 bits, the last with the fewest.
fn eleven(r: &mut Reader) -> Result<[f64; 3], String> {
    let v = r.u32()?;
    Ok([((v >> 21) as f64 - 1023.0) / 1023.0, ((v >> 10 & 0x7ff) as f64 - 1023.0) / 1023.0, ((v & 0x3ff) as f64 - 511.0) / 511.0])
}
/// Very small floating point numbers with three bits for their power.
fn small(r: &mut Reader) -> Result<[f64; 3], String> {
    let v = r.u32()?;
    let one = |bits: u32, rest: u32| {
        let sign = if bits >> (rest + 3) & 1 != 0 { -1.0 } else { 1.0 };
        sign * (1.0 + (bits & ((1 << rest) - 1)) as f64 / (1 << rest) as f64) * 2f64.powi((bits >> rest & 7) as i32 - 4)
    };
    Ok([one(v >> 21, 7), one(v >> 10 & 0x7ff, 7), one(v & 0x3ff, 6)])
}
fn within(v: [f64; 3], low: [f64; 3], wide: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| v[i] * wide[i] + low[i])
}

fn turn(r: &mut Reader, kind: u32, parts: u32, low: [f64; 3], wide: [f64; 3]) -> Result<[f64; 4], String> {
    Ok(match kind {
        FLOATS => full(floats(r)?),
        SIXTEEN => {
            let mut v = [0.0; 3];
            for (i, v) in v.iter_mut().enumerate().filter(|(i, _)| parts >> i & 1 != 0) {
                let _ = i;
                *v = (r.u16()? as f64 - 32767.0) / 32767.0;
            }
            full(v)
        }
        WITHIN => full(within(eleven(r)?, low, wide)),
        ELEVEN => full(eleven(r)?),
        SMALL => full(small(r)?),
        NOTHING => [0.0, 0.0, 0.0, 1.0],
        n => return Err(format!("turns packed in the way {n} aren't known")),
    })
}
/// Places and sizes have their fewest bits in the first number instead of the last.
fn place_within(r: &mut Reader, low: [f64; 3], wide: [f64; 3]) -> Result<[f64; 3], String> {
    let v = r.u32()?;
    Ok(within([((v & 0x3ff) as f64 - 511.0) / 511.0, ((v >> 10 & 0x7ff) as f64 - 1023.0) / 1023.0, ((v >> 21) as f64 - 1023.0) / 1023.0], low, wide))
}

/// Spreads keys over all pictures of an animation. Without times, they stand equally far apart.
pub(crate) fn spread<K: Key>(keys: Vec<K>, times: Option<Vec<usize>>, frames: usize) -> Result<Vec<K>, String> {
    if keys.len() <= 1 || keys.len() == frames && times.is_none() {
        return Ok(keys);
    }
    let last = (frames.max(2) - 1) as f64;
    let n = keys.len();
    let when = |i: usize| times.as_ref().map_or(i as f64 * last / (n - 1) as f64, |t| t[i] as f64);
    let mut k = 0;
    Ok((0..frames.max(1)).map(|f| {
        while k + 2 < n && when(k + 1) <= f as f64 {
            k += 1;
        }
        let (a, b) = (when(k), when(k + 1));
        K::between(keys[k], keys[k + 1], if b > a { ((f as f64 - a) / (b - a)).clamp(0.0, 1.0) } else { 1.0 })
    }).collect())
}

fn times(r: &mut Reader, n: usize, frames: usize) -> Result<Vec<usize>, String> {
    r.seek(r.at.next_multiple_of(4).min(r.data.len()))?;
    (0..n).map(|_| Ok(if frames > 255 { r.u16()? as usize } else { r.u8()? as usize })).collect()
}

/// Packed as Unreal itself does it.
struct Packed<'a> {
    frames: usize,
    /// How the keys are kept: equally far apart, with times, or each track in its own way.
    form: u8,
    /// The ways for places, turns and sizes, unless each track has its own.
    kinds: [u32; 3],
    /// Where the tracks are, and the sizes.
    at: Vec<i32>,
    sizes: Vec<i32>,
    /// How many numbers there are for the size of each bone.
    each: usize,
    data: &'a [u8],
}

impl Packed<'_> {
    fn at(&self, at: i32) -> Result<Reader<'_>, String> {
        let mut r = Reader::new(self.data);
        r.seek(usize::try_from(at).map_err(|_| "the animation is damaged")?)?;
        Ok(r)
    }
    /// The keys behind one head that says how they are packed.
    fn own<K: Key>(&self, at: i32, one: impl Fn(&mut Reader, u32, u32, [f64; 3], [f64; 3]) -> Result<K, String>) -> Result<Vec<K>, String> {
        let mut r = self.at(at)?;
        let head = r.u32()?;
        let (kind, parts, n) = (head >> 28, head >> 24 & 15, (head & 0xff_ffff) as usize);
        let (mut low, mut wide) = ([0.0; 3], [0.0; 3]);
        if kind == WITHIN {
            for i in (0..3).filter(|i| parts >> i & 1 != 0) {
                (low[i], wide[i]) = (r.f32()? as f64, r.f32()? as f64);
            }
        }
        self.keys(&mut r, n, parts & 8 != 0, |r| one(r, kind, parts & 7, low, wide))
    }
    /// The keys of one track where all are packed alike. A single one is never packed.
    fn alike<K: Key>(&self, at: i32, n: i32, kind: u32, one: impl Fn(&mut Reader, u32, [f64; 3], [f64; 3]) -> Result<K, String>) -> Result<Vec<K>, String> {
        let mut r = self.at(at)?;
        let (mut low, mut wide) = ([0.0; 3], [0.0; 3]);
        let kind = if n == 1 { FLOATS } else { kind };
        if kind == WITHIN {
            (low, wide) = (floats(&mut r)?, floats(&mut r)?);
        }
        self.keys(&mut r, n.max(0) as usize, self.form == 1, |r| one(r, kind, low, wide))
    }
    fn keys<K: Key>(&self, r: &mut Reader, n: usize, timed: bool, mut one: impl FnMut(&mut Reader) -> Result<K, String>) -> Result<Vec<K>, String> {
        if n > self.frames.max(1) {
            return Err("the animation has too many keys".into());
        }
        let keys = (0..n).map(|_| one(r)).collect::<Result<Vec<_>, _>>()?;
        let when = if timed && n > 1 { Some(times(r, n, self.frames)?) } else { None };
        spread(keys, when, self.frames)
    }

    fn track(&self, i: usize, bone: usize) -> Result<Track, String> {
        let gone = "the animation is damaged";
        let mut t = Track { bone, at: vec![], turn: vec![], scale: vec![] };
        if self.form == 2 {
            let spot = |r: &mut Reader, kind: u32, parts: u32, low: [f64; 3], wide: [f64; 3]| -> Result<[f64; 3], String> {
                let mut v = [0.0; 3];
                match kind {
                    PLAIN | FLOATS if parts == 0 => v = floats(r)?,
                    PLAIN | FLOATS => {
                        for i in (0..3).filter(|i| parts >> i & 1 != 0) {
                            v[i] = r.f32()? as f64;
                        }
                    }
                    SIXTEEN => {
                        for i in (0..3).filter(|i| parts >> i & 1 != 0) {
                            v[i] = r.u16()? as f64 - 255.0;
                        }
                    }
                    WITHIN => v = place_within(r, low, wide)?,
                    NOTHING => {}
                    n => return Err(format!("places packed in the way {n} aren't known")),
                }
                Ok(v)
            };
            let (a, b) = (*self.at.get(i * 2).ok_or(gone)?, *self.at.get(i * 2 + 1).ok_or(gone)?);
            t.at = if a == -1 { vec![[0.0; 3]] } else { self.own(a, spot)? };
            t.turn = if b == -1 { vec![[0.0, 0.0, 0.0, 1.0]] } else { self.own(b, |r, kind, parts, low, wide| turn(r, kind.max(FLOATS), parts, low, wide))? };
            if let Some(s) = self.sizes.get(i * self.each.max(1)).filter(|s| **s != -1) {
                t.scale = self.own(*s, spot)?;
            }
            return Ok(t);
        }
        let spot = |r: &mut Reader, kind: u32, low: [f64; 3], wide: [f64; 3]| -> Result<[f64; 3], String> {
            Ok(match kind {
                PLAIN | FLOATS => floats(r)?,
                SIXTEEN => [r.u16()?, r.u16()?, r.u16()?].map(|v| (v as f64 - 32767.0) / 32767.0 * 128.0),
                WITHIN => place_within(r, low, wide)?,
                NOTHING => [0.0; 3],
                n => return Err(format!("places packed in the way {n} aren't known")),
            })
        };
        let [a, many_a, b, many_b] = *self.at.get(i * 4..i * 4 + 4).ok_or(gone)? else { return Err(gone.into()) };
        if many_a > 0 {
            t.at = self.alike(a, many_a, self.kinds[0], spot)?;
        }
        if many_b > 0 {
            t.turn = self.alike(b, many_b, self.kinds[1], |r, kind, low, wide| {
                if kind == PLAIN { Ok([r.f32()? as f64, r.f32()? as f64, r.f32()? as f64, r.f32()? as f64]) } else { turn(r, kind, 7, low, wide) }
            })?;
        }
        if let Some([s, n]) = self.sizes.get(i * 2..i * 2 + 2).filter(|s| s[1] > 0 && s[0] >= 0) {
            t.scale = self.alike(*s, *n, self.kinds[2], spot)?;
        }
        Ok(t)
    }
}

impl Project {
    /// The bones that models and animations of one kind of body share.
    pub fn skeleton(&mut self, p: &Arc<Package>, at: usize) -> Result<Skeleton, String> {
        let (s, start) = self.read(p, at)?;
        let exact = p.files.1 >= 1004;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        let bones = bones(p, &mut r, exact)?;
        let mut fits = vec![Fit::Animation; bones.len()];
        if let Some(Value::List(all)) = s.get("BoneTree") {
            for (f, v) in fits.iter_mut().zip(all) {
                let Value::Struct(v) = v else { continue };
                *f = match v.text("TranslationRetargetingMode").unwrap_or_default() {
                    "Skeleton" => Fit::Body,
                    "AnimationScaled" | "OrientAndScale" => Fit::Scaled,
                    "AnimationRelative" => Fit::Moved,
                    _ => Fit::Animation,
                };
            }
        }
        let mut poses = vec![];
        let mut more = || -> Result<(), String> {
            for _ in 0..r.count(20)? {
                let called = name(&p.names, &mut r)?;
                name(&p.names, &mut r)?;
                let mut body = bones.clone();
                for i in 0..r.count(40)? {
                    let mut ten = [0.0; 10];
                    for v in &mut ten {
                        *v = if exact { r.f64()? } else { r.f32()? as f64 };
                    }
                    if let Some(b) = body.get_mut(i) {
                        b.turn.copy_from_slice(&ten[..4]);
                        b.at.copy_from_slice(&ten[4..7]);
                        b.scale.copy_from_slice(&ten[7..]);
                    }
                }
                poses.push((called, body));
            }
            Ok(())
        };
        // Without these, animations for other bodies fit a little less well.
        if more().is_err() {
            poses.clear();
        }
        Ok(Skeleton { bones, fits, poses })
    }

    /// The skeleton that a model with bones or an animation is made for.
    pub fn skeleton_of(&mut self, p: &Arc<Package>, at: usize) -> Result<Option<Place>, String> {
        let (s, _) = self.read(p, at)?;
        Ok(s.object("Skeleton").and_then(|i| self.locate(p, i)).map(|f| Self::place(&f)))
    }

    pub fn about_movement(&mut self, p: &Arc<Package>, at: usize) -> Result<About, String> {
        let (s, _) = self.read(p, at)?;
        Ok(About {
            seconds: s.number("SequenceLength").unwrap_or(0.0),
            skeleton: s.object("Skeleton").and_then(|i| self.locate(p, i)).map(|f| Self::place(&f)),
            added: s.text("AdditiveAnimType").is_some_and(|t| t != "AAT_None"),
        })
    }

    /// An animation with its keys unpacked, one for each picture that it has.
    pub fn movement(&mut self, p: &Arc<Package>, at: usize, skeleton: &Skeleton) -> Result<Movement, String> {
        let (s, start) = self.read(p, at)?;
        let v = self.version;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        let r = &mut r;
        if !v.four(25) {
            return Err("animations can be read from Unreal 4.25 on".into());
        }
        // The number of the skeleton, and which parts were left out.
        r.skip(16)?;
        let gone = r.u8()?;
        r.skip(1)?;
        if gone & 1 == 0 {
            return Err("the animation still has its data for the editor".into());
        }
        if !r.flag()? {
            return Err("its keys aren't in the game's files".into());
        }
        r.skip(4)?;
        let bones: Vec<usize> = (0..r.count(4)?).map(|_| r.i32().map(|v| v.max(0) as usize)).collect::<Result<_, _>>()?;
        let curves = r.count(8)?;
        r.skip(curves * 8)?;
        let size = r.i32()?.max(0) as usize;
        let apart = r.flag()?;
        let data = if apart { self.bulk(p, r)? } else { r.take(size)?.to_vec() };
        r.string()?;
        r.string()?;
        let n = r.count(1)?;
        r.skip(n)?;
        let frames = r.u32()? as usize;
        if frames > 1 << 20 {
            return Err("the animation is damaged".into());
        }
        let seconds = s.number("SequenceLength").unwrap_or(0.0).max(0.0);
        let tracks = if data.get(8..12) == Some(&0xac11_ac11u32.to_le_bytes()) {
            crate::acl::tracks(&data, &bones, frames, skeleton)?
        } else {
            let (form, kinds) = (r.u8()?, [r.u8()? as u32, r.u8()? as u32, r.u8()? as u32]);
            if form > 2 {
                return Err(format!("animations packed in the way {form} aren't known"));
            }
            let (_, places, sizes, each) = (r.u32()?, r.u32()? as usize, r.u32()? as usize, r.u32()? as usize);
            let mut d = Reader::new(&data);
            if places.max(sizes) > data.len() || (places + sizes) * 4 > data.len() {
                return Err("the animation is damaged".into());
            }
            let at = (0..places).map(|_| d.i32()).collect::<Result<_, _>>()?;
            let sizes = (0..sizes).map(|_| d.i32()).collect::<Result<_, _>>()?;
            let packed = Packed { frames, form, kinds, at, sizes, each, data: &data[d.at..] };
            bones.iter().enumerate().map(|(i, b)| packed.track(i, *b)).collect::<Result<Vec<_>, _>>()?
        };
        let mut body = skeleton.bones.clone();
        let named = s.text("RetargetSource").and_then(|n| skeleton.poses.iter().find(|p| p.0.eq_ignore_ascii_case(n)));
        if let Some(Value::List(all)) = s.get("RetargetSourceAssetReferencePose") {
            for (b, v) in body.iter_mut().zip(all) {
                let Value::Struct(v) = v else { continue };
                b.at = v.numbers("Translation").unwrap_or(b.at);
                b.turn = v.numbers("Rotation").unwrap_or(b.turn);
            }
        } else if let Some((_, pose)) = named {
            body.clone_from(pose);
        }
        Ok(Movement { name: e.name.clone(), seconds, frames, tracks: tracks.into_iter().filter(|t| t.bone < skeleton.bones.len()).collect(), body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_spread_over_all_pictures() {
        let keys = vec![[0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]];
        let all = spread(keys.clone(), None, 5).unwrap();
        assert_eq!(all.iter().map(|v| v[0]).collect::<Vec<_>>(), [0.0, 5.0, 10.0, 15.0, 20.0]);
        let all = spread(keys, Some(vec![0, 1, 4]), 5).unwrap();
        assert_eq!(all.iter().map(|v| (v[0] * 3.0).round() as i32).collect::<Vec<_>>(), [0, 30, 40, 50, 60]);
    }

    #[test]
    fn packed_turns_are_unpacked() {
        // Half a turn around X, in each way that keeps three numbers in 32 bits.
        let v = 2046u32 << 21 | 1023 << 10 | 511;
        let t = turn(&mut Reader::new(&v.to_le_bytes()), ELEVEN, 7, [0.0; 3], [0.0; 3]).unwrap();
        assert_eq!(t, [1.0, 0.0, 0.0, 0.0]);
        let t = turn(&mut Reader::new(&v.to_le_bytes()), WITHIN, 7, [0.1, 0.2, 0.3], [0.5, 1.0, 1.0]).unwrap();
        assert!((t[0] - 0.6).abs() < 1e-9 && (t[1] - 0.2).abs() < 1e-9 && (t[2] - 0.3).abs() < 1e-9);
        // Only the numbers that aren't nothing are written.
        let t = turn(&mut Reader::new(&65534u16.to_le_bytes()), SIXTEEN, 2, [0.0; 3], [0.0; 3]).unwrap();
        assert_eq!(t, [0.0, 1.0, 0.0, 0.0]);
    }
}

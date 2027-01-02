//! Turns Unreal's animations into ours, for a body that may have other measures than the one they were made on.

use std::collections::HashMap;

use glam::Quat;
use railshot_unreal::anim::{Fit, Movement, Skeleton};

use super::{place, sizes, turn};
use crate::rig::{Clip, LONGEST, Place, RATE, Raw};

/// As many animations a character gets when nobody has picked any.
pub const USUAL: usize = 24;
/// What characters need most, in this order.
const WORDS: [&str; 16] = ["idle", "walk", "run", "jog", "jump", "fall", "land", "sprint", "crouch", "attack", "turn", "hit", "death", "dance", "wave", "swim"];

/// The value of a track between two of its pictures. One entry stands for all of them.
fn at<T: Copy>(all: &[T], when: f64, between: impl Fn(T, T, f32) -> T) -> Option<T> {
    let last = all.len().checked_sub(1)?;
    let i = (when as usize).min(last);
    Some(between(all[i], all[(i + 1).min(last)], (when - i as f64).clamp(0.0, 1.0) as f32))
}

/// An animation for the body `raw`. Bones are found by their names, and those that it says nothing about stay as they are.
pub fn clip(name: &str, m: &Movement, s: &Skeleton, raw: &Raw) -> Option<Clip> {
    let whole = m.seconds.max(1.0 / RATE as f64);
    let seconds = whole.min(LONGEST as f64);
    // There may be more pictures in a second than are needed, and some are very long.
    let pictures = m.frames.min((whole * RATE as f64).round() as usize + 1).max(2);
    let count = (((pictures - 1) as f64 * seconds / whole).round() as usize + 1).max(2);
    let named: HashMap<String, usize> = raw.bones.iter().enumerate().rev().map(|(i, b)| (b.name.to_lowercase(), i)).collect();
    let mut pairs = vec![];
    for t in &m.tracks {
        let Some(own) = s.bones.get(t.bone).and_then(|b| named.get(&b.name.to_lowercase())) else { continue };
        let was = m.body.get(t.bone).or(s.bones.get(t.bone))?;
        pairs.push((t, *own, Place::new(place(was.at), turn(was.turn), sizes(was.scale)), s.fits.get(t.bone).copied().unwrap_or_default()));
    }
    if pairs.is_empty() {
        return None;
    }
    let mut places = Vec::with_capacity(count * raw.rest.len());
    for k in 0..count {
        // Over all pictures of the original, as far as it is taken along.
        let when = k as f64 / (count - 1) as f64 * (m.frames.saturating_sub(1)) as f64 * seconds / whole;
        let from = places.len();
        places.extend_from_slice(&raw.rest);
        for (t, own, was, fit) in &pairs {
            let rest = raw.rest[*own];
            let p = &mut places[from + own];
            if let Some(q) = at(&t.turn, when, |a, b, t| blend(a, b, t)) {
                let q = turn(q);
                p.turn = match fit {
                    Fit::Moved => (q * was.turned().inverse() * rest.turned()).normalize(),
                    _ => q,
                }.to_array();
            }
            if let Some(v) = at(&t.at, when, |a, b, t| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t as f64)) {
                let v = place(v);
                p.at = match fit {
                    Fit::Animation => v,
                    Fit::Body => rest.at,
                    Fit::Scaled if was.at.length() > 1e-5 => v * (rest.at.length() / was.at.length()),
                    Fit::Scaled => v,
                    Fit::Moved => rest.at + v - was.at,
                };
            }
            if let Some(v) = at(&t.scale, when, |a, b, t| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t as f64)) {
                p.size = sizes(v);
            }
        }
    }
    places.iter().all(|p| p.matrix().is_finite()).then(|| Clip { name: name.chars().take(60).collect(), seconds: seconds as f32, speed: 0.0, places })
}

fn blend(a: [f64; 4], b: [f64; 4], t: f32) -> [f64; 4] {
    let q = |v: [f64; 4]| Quat::from_array(v.map(|v| v as f32));
    let (a, b) = (q(a), q(b));
    a.lerp(b, t).to_array().map(|v| v as f64)
}

/// The most useful ones of many, by their names: some of each kind before many of one.
pub fn useful(names: &[&str]) -> Vec<usize> {
    let mut seen = [0; WORDS.len() + 1];
    let mut all: Vec<usize> = (0..names.len()).collect();
    // Short names are the plain ones, such as Walk before Walk_Backwards_Hurt.
    all.sort_by_key(|i| (names[*i].len(), names[*i]));
    let mut order: Vec<(usize, usize, usize)> = all.into_iter().map(|i| {
        let low = names[i].to_lowercase();
        let kind = WORDS.iter().position(|w| low.contains(w)).unwrap_or(WORDS.len());
        seen[kind] += 1;
        (if kind == WORDS.len() { seen[kind] + 2 } else { seen[kind] }, kind, i)
    }).collect();
    order.sort();
    order.into_iter().map(|o| o.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Bone;
    use glam::Vec3;
    use railshot_unreal::anim::Track;
    use railshot_unreal::mesh::Bone as Theirs;

    #[test]
    fn a_body_keeps_its_own_measures() {
        let bone = |name: &str, parent: i32, at: [f64; 3]| Theirs { name: name.into(), parent, at, turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
        let body = vec![bone("root", -1, [0.0; 3]), bone("Hips", 0, [0.0, 0.0, 100.0]), bone("leg", 1, [0.0, 10.0, 0.0]), bone("extra", 1, [0.0; 3])];
        let mut s = Skeleton::default();
        s.bones = body.clone();
        s.fits = vec![Fit::Animation, Fit::Scaled, Fit::Body, Fit::Animation];
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let m = Movement {
            name: "Walk".into(),
            seconds: 1.0,
            frames: 61,
            tracks: vec![
                Track { bone: 1, at: (0..61).map(|i| [0.0, 0.0, 100.0 + i as f64]).collect(), ..Default::default() },
                Track { bone: 2, at: vec![[0.0, 99.0, 0.0]], turn: vec![[0.0, 0.0, half, half]], ..Default::default() },
                Track { bone: 3, at: vec![[5.0; 3]], ..Default::default() },
            ],
            body,
        };
        // Twice as tall, with other bones in another order.
        let mut raw = Raw::default();
        for (name, parent, at) in [("root", None, Vec3::ZERO), ("tail", Some(0), Vec3::X), ("hips", Some(0), Vec3::Y * 2.0), ("leg", Some(2), Vec3::Z * 0.2)] {
            raw.bones.push(Bone { name: name.into(), parent });
            raw.rest.push(Place::new(at, Quat::IDENTITY, Vec3::ONE));
        }
        let c = clip("Walk", &m, &s, &raw).unwrap();
        assert_eq!((c.places.len(), c.seconds), (31 * 4, 1.0));
        assert_eq!(c.places[1], raw.rest[1]);
        assert!(c.places[30 * 4 + 2].at.abs_diff_eq(Vec3::Y * 3.2, 1e-4), "{}", c.places[30 * 4 + 2].at);
        assert!(c.places[3].at.abs_diff_eq(Vec3::Z * 0.2, 1e-5));
        // A quarter turn around their Z goes from their X to their Y, which is our Z.
        assert!((c.places[3].turned() * Vec3::X).abs_diff_eq(Vec3::Z, 1e-4));
        assert!(clip("Walk", &m, &s, &Raw::default()).is_none());
    }

    #[test]
    fn the_plain_ones_come_first() {
        let names = ["MM_Walk_Back_Left", "Talk", "MM_Idle", "MM_Walk", "MM_Run_Fwd", "Zoo"];
        let order = useful(&names);
        assert_eq!(order[..4], [2, 3, 4, 0]);
        assert_eq!(order.len(), 6);
    }
}

//! Movements that were made with `tools/motion` and lie beside a figure as a GLB without any shape.

use crate::rig::{Clip, Place, RATE};
use glam::*;

/// The animations of a file for these bones, found by their names. Bones that the file doesn't know stay as they are at rest, and how far the
/// hips go follows from how high they are, so that a smaller figure takes smaller steps.
pub fn read(file: &[u8], bones: &[(String, Option<u16>, Vec3)]) -> Result<Vec<Clip>, String> {
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(file).map_err(|e| format!("movements: {e}"))?;
    let blob = blob.ok_or("movements: nothing inside")?;
    let rest: Vec<Place> = bones.iter().map(|(_, parent, at)| Place::new(*at - parent.map_or(Vec3::ZERO, |p| bones[p as usize].2), Quat::IDENTITY, Vec3::ONE)).collect();
    let mut all = vec![];
    for a in document.animations() {
        let name = a.name().unwrap_or_default().to_string();
        let wrong = || format!("movements: {name} is damaged");
        let mut tracks = vec![];
        let mut seconds = 0.0f32;
        for c in a.channels() {
            let node = c.target().node();
            let Some(bone) = bones.iter().position(|b| Some(b.0.as_str()) == node.name()) else { continue };
            let r = c.reader(|b| (b.index() == 0).then_some(&blob[..]));
            let times: Vec<f32> = r.read_inputs().ok_or_else(wrong)?.collect();
            use gltf::animation::util::ReadOutputs as O;
            let (turns, values): (bool, Vec<Vec4>) = match r.read_outputs().ok_or_else(wrong)? {
                O::Rotations(v) => (true, v.into_f32().map(Vec4::from).collect()),
                O::Translations(v) => {
                    let from = Vec3::from(node.transform().decomposed().0);
                    let k = if from.y.abs() > 0.1 { rest[bone].at.y / from.y } else { 1.0 };
                    (false, v.map(|v| (rest[bone].at + (Vec3::from(v) - from) * k).extend(0.0)).collect())
                }
                _ => continue,
            };
            if times.is_empty() || times.len() != values.len() || values.iter().any(|v| !v.is_finite()) {
                return Err(wrong());
            }
            seconds = seconds.max(times[times.len() - 1]);
            tracks.push((bone, turns, times, values));
        }
        if !(0.01..=120.0).contains(&seconds) {
            return Err(wrong());
        }
        let frames = (seconds * RATE).round().max(1.0) as usize;
        let mut places = Vec::with_capacity((frames + 1) * bones.len());
        for f in 0..=frames {
            let t = f as f32 / frames as f32 * seconds;
            let from = places.len();
            places.extend_from_slice(&rest);
            for (bone, turns, times, values) in &tracks {
                let i = times.partition_point(|x| *x <= t).clamp(1, times.len().max(2) - 1);
                let (a, b) = (values[i - 1], values[i.min(values.len() - 1)]);
                let k = if times.len() > 1 { ((t - times[i - 1]) / (times[i] - times[i - 1]).max(1e-6)).clamp(0.0, 1.0) } else { 0.0 };
                let p: &mut Place = &mut places[from + bone];
                if *turns {
                    p.turn = Quat::from_vec4(a).slerp(Quat::from_vec4(b), k).normalize().to_array();
                } else {
                    p.at = a.lerp(b, k).truncate();
                }
            }
        }
        all.push(Clip { name, seconds, speed: 0.0, places });
    }
    Ok(all)
}

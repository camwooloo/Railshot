//! Motions from files: the JSON of Ajian Motion (https://github.com/Ajian-Motion/ajian-motion, MIT license).

use super::fit::Body;
use crate::rig::{Bone, Clip, Place};
use glam::{Quat, Vec3};
use serde::Deserialize;
use std::sync::OnceLock;

/// The joints of an Ajian motion in the order of its numbers: name, parent, and the way from there in metres, with the left side at -X.
pub const JOINTS: usize = 51;
fn joints() -> Vec<(String, Option<u16>, Vec3)> {
    let mut all: Vec<(String, Option<u16>, Vec3)> = vec![];
    let mut joint = |name: String, parent: Option<usize>, x: f32, y: f32, z: f32| {
        // Our left is at +X.
        all.push((name, parent.map(|p| p as u16), Vec3::new(-x, y, z)));
        all.len() - 1
    };
    let hips = joint("Hips".into(), None, 0.0, 0.91, 0.0);
    let spine = joint("Spine".into(), Some(hips), 0.0, 0.155, 0.008);
    let chest = joint("Chest".into(), Some(spine), 0.0, 0.13, 0.009);
    let neck = joint("Neck".into(), Some(chest), 0.0, 0.148, 0.0);
    joint("Head".into(), Some(neck), 0.0, 0.105, 0.0);
    for (s, side) in [(-1.0, "Left"), (1.0, "Right")] {
        let shoulder = joint(format!("{side}Shoulder"), Some(chest), s * 0.024, 0.115, 0.0);
        let upper = joint(format!("{side}UpperArm"), Some(shoulder), s * 0.092, -0.029, 0.0);
        let lower = joint(format!("{side}LowerArm"), Some(upper), s * 0.108, -0.207, 0.0);
        let hand = joint(format!("{side}Hand"), Some(lower), s * 0.13, -0.155, 0.002);
        for (f, finger) in ["Index", "Middle", "Ring", "Little"].into_iter().enumerate() {
            let one = joint(format!("{side}{finger}Proximal"), Some(hand), s * 0.044, -0.051, 0.029 - 0.017 * f as f32);
            let two = joint(format!("{side}{finger}Intermediate"), Some(one), s * 0.025, -0.032, 0.002);
            joint(format!("{side}{finger}Distal"), Some(two), s * 0.015, -0.018, 0.002);
        }
        let one = joint(format!("{side}ThumbMetacarpal"), Some(hand), s * 0.002, -0.032, 0.03);
        let two = joint(format!("{side}ThumbProximal"), Some(one), s * 0.017, -0.026, 0.019);
        joint(format!("{side}ThumbDistal"), Some(two), s * 0.012, -0.018, 0.011);
    }
    for (s, side) in [(-1.0, "Left"), (1.0, "Right")] {
        let thigh = joint(format!("{side}UpperLeg"), Some(hips), s * 0.078, 0.0, 0.01);
        let shin = joint(format!("{side}LowerLeg"), Some(thigh), s * 0.007, -0.415, 0.028);
        let foot = joint(format!("{side}Foot"), Some(shin), s * 0.005, -0.42, -0.038);
        joint(format!("{side}Toes"), Some(foot), s * 0.006, -0.05, 0.104);
    }
    all
}

/// The body that these motions are made for.
pub fn body() -> &'static Body {
    static BODY: OnceLock<Body> = OnceLock::new();
    BODY.get_or_init(|| {
        let all = joints();
        let rest = all.iter().map(|j| Place::new(j.2, Quat::IDENTITY, Vec3::ONE)).collect();
        Body::new(all.into_iter().map(|(name, parent, _)| Bone { name, parent }).collect(), rest).expect("it has arms and legs")
    })
}

/// One row of numbers: where the hips are, and how every joint is turned in the one it hangs on.
pub fn row(all: &mut Vec<Place>, body: &Body, row: &[f32]) {
    for (i, rest) in body.rest.iter().enumerate() {
        let q = &row[3 + i * 4..][..4];
        // Seen in a mirror, because there +X is the right side.
        let turn = Quat::from_xyzw(q[0], -q[1], -q[2], q[3]).normalize();
        let at = if i == 0 { Vec3::new(-row[0], row[1], row[2]) } else { rest.at };
        all.push(Place::new(at, turn, Vec3::ONE));
    }
}

#[derive(Deserialize)]
struct File {
    duration: f32,
    poses: Vec<Vec<f32>>,
}

/// A motion in the JSON of Ajian Motion.
pub fn json(name: &str, text: &str) -> Result<Clip, String> {
    let f: File = serde_json::from_str(text).map_err(|e| format!("{name} is not a motion: {e}"))?;
    if !(0.05..=crate::rig::LONGEST).contains(&f.duration) || f.poses.len() < 2 {
        return Err(format!("{name} is too short or too long"));
    }
    let mut places = Vec::with_capacity(f.poses.len() * JOINTS);
    for p in &f.poses {
        if p.len() != 3 + JOINTS * 4 || p.iter().any(|v| !v.is_finite()) {
            return Err(format!("{name} is damaged"));
        }
        row(&mut places, body(), p);
    }
    Ok(Clip { name: name.into(), seconds: f.duration, speed: 0.0, places })
}

/// Our own file for imported motions: this line, and then for each picture the numbers of `row`, squeezed.
const MAGIC: &[u8] = b"railshot motion 1\n";

pub fn pack(c: &Clip) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut numbers: Vec<f32> = vec![c.seconds];
    for p in c.places.chunks_exact(JOINTS) {
        numbers.extend([-p[0].at.x, p[0].at.y, p[0].at.z]);
        numbers.extend(p.iter().flat_map(|p| [p.turn[0], -p.turn[1], -p.turn[2], p.turn[3]]));
    }
    let mut out = flate2::write::ZlibEncoder::new(MAGIC.to_vec(), flate2::Compression::default());
    out.write_all(bytemuck::cast_slice(&numbers)).map_err(|e| e.to_string())?;
    out.finish().map_err(|e| e.to_string())
}

pub fn packed(name: &str, bytes: &[u8]) -> Result<Clip, String> {
    use std::io::Read;
    let wrong = || format!("the motion {name} is damaged");
    let mut all = vec![];
    flate2::read::ZlibDecoder::new(bytes.strip_prefix(MAGIC).ok_or_else(wrong)?).take(200_000_000).read_to_end(&mut all).map_err(|_| wrong())?;
    let all: Vec<f32> = bytemuck::pod_collect_to_vec(all.get(..all.len() / 4 * 4).ok_or_else(wrong)?);
    let wide = 3 + JOINTS * 4;
    if all.len() < 1 + wide * 2 || (all.len() - 1) % wide != 0 || all.iter().any(|v| !v.is_finite()) || !(0.05..=crate::rig::LONGEST).contains(&all[0]) {
        return Err(wrong());
    }
    let mut places = vec![];
    all[1..].chunks_exact(wide).for_each(|r| row(&mut places, body(), r));
    Ok(Clip { name: name.into(), seconds: all[0], speed: 0.0, places })
}

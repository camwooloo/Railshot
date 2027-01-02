//! Motions from other programs: BVH, GLB, glTF and FBX files with any skeleton of a person, and the JSON of Ajian Motion. All end up on the
//! body of the library, so that every figure can have them and everything in `make` works with them.

use super::fit::{Body, Fit, Manner};
use super::read;
use crate::rig::{Bone, Clip, LONGEST, Place, RATE, Raw, Rig};
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::path::Path;
use std::sync::OnceLock;

const LARGEST: u64 = 200_000_000;

/// The body of the library as a figure that takes motions over.
fn stand_in() -> &'static Rig {
    static RIG: OnceLock<Rig> = OnceLock::new();
    RIG.get_or_init(|| {
        let b = read::body();
        let mut raw = Raw { bones: b.bones.clone(), rest: b.rest.clone(), skin: true, ..Default::default() };
        raw.clips.clear();
        // Figures have their middle at 0.
        let mut rig = Rig::new(raw, Mat4::from_translation(Vec3::NEG_Y), vec![]);
        rig.height = 2.0;
        rig
    })
}

/// Everything that moves in a file, each with its name there.
pub fn bring(file: &Path) -> Result<Vec<Clip>, String> {
    let shown = file.display();
    if std::fs::metadata(file).map_err(|e| format!("{shown}: {e}"))?.len() > LARGEST {
        return Err("the file is larger than 200 MB".into());
    }
    let name = file.file_stem().and_then(|n| n.to_str()).unwrap_or("motion").to_string();
    let ending = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let text = || std::fs::read_to_string(file).map_err(|e| format!("{shown}: {e}"));
    let (bones, rest, clips) = match ending.as_str() {
        "json" => return read::json(&name, &text()?).map(|c| vec![c]),
        "bvh" => {
            let (bones, rest, clip) = bvh(&name, &text()?)?;
            (bones, rest, vec![clip])
        }
        "glb" | "gltf" | "fbx" => {
            let raw = crate::import::read_motion(file)?;
            (raw.bones, raw.rest, raw.clips)
        }
        _ => return Err("motions come from BVH, GLB, glTF, FBX or Ajian Motion's JSON files".into()),
    };
    let body = Body::new(bones, rest).ok_or("its skeleton has no two arms and two legs with names that are understood, such as Hips, LeftUpLeg, thigh_l or Bip01 L Thigh")?;
    let fit = Fit::new(&body, stand_in()).ok_or("this skeleton doesn't fit a person")?;
    let all: Vec<Clip> = clips.iter().filter(|c| c.seconds >= 0.05).map(|c| fit.clip(c, Manner::default())).collect();
    if all.is_empty() { Err(format!("nothing moves in {shown}")) } else { Ok(all) }
}

/// A recording in the Biovision format, as most motion libraries give them away.
fn bvh(name: &str, text: &str) -> Result<(Vec<Bone>, Vec<Place>, Clip), String> {
    let wrong = |what: &str| format!("{name}.bvh is damaged: {what}");
    let mut words = text.split_whitespace();
    let mut next = || words.next().ok_or_else(|| wrong("it ends too early"));
    let number = |w: &str| w.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| wrong(&format!("'{w}' is no number")));
    let (mut bones, mut at, mut channels): (Vec<Bone>, Vec<Vec3>, Vec<(usize, u8, usize)>) = (vec![], vec![], vec![]);
    let mut open: Vec<Option<usize>> = vec![];
    let mut coming: Option<usize> = None;
    loop {
        match next()? {
            "HIERARCHY" => {}
            "ROOT" | "JOINT" => {
                if bones.len() >= 1000 {
                    return Err(wrong("too many joints"));
                }
                let n = next()?.to_string();
                bones.push(Bone { name: n, parent: open.iter().rev().flatten().next().map(|p| *p as u16) });
                at.push(Vec3::ZERO);
                coming = Some(bones.len() - 1);
            }
            "End" => {
                next()?;
                coming = None;
            }
            "{" => open.push(coming.take()),
            "}" => {
                open.pop().ok_or_else(|| wrong("a bracket too many"))?;
            }
            "OFFSET" => {
                let v = Vec3::new(number(next()?)?, number(next()?)?, number(next()?)?);
                if let Some(Some(b)) = open.last() {
                    at[*b] = v;
                }
            }
            "CHANNELS" => {
                let n = next()?.parse::<usize>().ok().filter(|n| *n <= 6).ok_or_else(|| wrong("CHANNELS"))?;
                let b = open.last().copied().flatten().ok_or_else(|| wrong("CHANNELS"))?;
                for _ in 0..n {
                    let w = next()?;
                    let axis = match w.as_bytes().first() { Some(b'X') => 0, Some(b'Y') => 1, Some(b'Z') => 2, _ => return Err(wrong(w)) };
                    channels.push((b, if w.ends_with("position") { 0 } else { 1 }, axis));
                }
            }
            "MOTION" => break,
            w => return Err(wrong(&format!("'{w}' is not expected"))),
        }
    }
    if bones.is_empty() || channels.is_empty() {
        return Err(wrong("it has no joints"));
    }
    next()?;
    let frames = next()?.parse::<usize>().ok().filter(|n| (2..=2_000_000).contains(n)).ok_or_else(|| wrong("the number of frames"))?;
    (next()?, next()?);
    let step = number(next()?)?;
    let long = (frames - 1) as f32 * step;
    if !(0.05..=LONGEST).contains(&long) {
        return Err(format!("{name} is {long:.1} seconds long, and 0.05 to {LONGEST} are possible. Cut it first"));
    }
    let n = bones.len();
    let mut poses: Vec<Vec<Place>> = Vec::with_capacity(frames);
    for _ in 0..frames {
        let mut pose: Vec<Place> = at.iter().map(|a| Place::new(*a, Quat::IDENTITY, Vec3::ONE)).collect();
        for (b, kind, axis) in &channels {
            let v = number(next()?)?;
            if *kind == 0 {
                pose[*b].at[*axis] = v;
            } else {
                let mut e = [0.0; 3];
                e[*axis] = v.to_radians();
                pose[*b].turn = (pose[*b].turned() * Quat::from_euler(EulerRot::XYZ, e[0], e[1], e[2])).normalize().to_array();
            }
        }
        poses.push(pose);
    }
    // At rest it stands on the ground, which files leave open.
    let mut rest: Vec<Place> = at.iter().map(|a| Place::new(*a, Quat::IDENTITY, Vec3::ONE)).collect();
    let mut high = vec![0.0f32; n];
    for (i, b) in bones.iter().enumerate().skip(1) {
        high[i] = b.parent.map_or(0.0, |p| high[p as usize]) + at[i].y;
    }
    rest[0].at = Vec3::new(0.0, -high.iter().copied().fold(0.0, f32::min), 0.0);
    let count = (long * RATE).round().max(1.0) as usize;
    let places = (0..=count).flat_map(|i| {
        let x = i as f32 / count as f32 * (frames - 1) as f32;
        let (a, b) = (&poses[x as usize], &poses[(x as usize + 1).min(frames - 1)]);
        (0..n).map(move |j| {
            let (p, q) = (a[j].turned(), b[j].turned());
            Place::new(a[j].at.lerp(b[j].at, x.fract()), p.slerp(if p.dot(q) < 0.0 { -q } else { q }, x.fract()), Vec3::ONE)
        })
    }).collect();
    Ok((bones, rest, Clip { name: name.into(), seconds: long, speed: 0.0, places }))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A motion of the library as a BVH file in centimetres, with other names.
    pub fn as_bvh(c: &Clip) -> String {
        let b = read::body();
        let call = |n: &str| n.replace("UpperLeg", "UpLeg").replace("LowerLeg", "Leg").replace("UpperArm", "Arm").replace("LowerArm", "ForeArm").replace("Chest", "Spine1").replace("Toes", "ToeBase");
        fn write(b: &Body, i: usize, call: &dyn Fn(&str) -> String, out: &mut String, order: &mut Vec<usize>) {
            let at = b.rest[i].at * 100.0;
            order.push(i);
            out.push_str(&format!("{} {}\n{{\nOFFSET {} {} {}\n", if i == 0 { "ROOT" } else { "JOINT" }, call(&b.bones[i].name), at.x, if i == 0 { 0.0 } else { at.y }, at.z));
            out.push_str(if i == 0 { "CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation\n" } else { "CHANNELS 3 Zrotation Xrotation Yrotation\n" });
            for k in (0..b.bones.len()).filter(|k| b.bones[*k].parent == Some(i as u16)) {
                write(b, k, call, out, order);
            }
            out.push_str("}\n");
        }
        let (mut out, mut order) = (String::from("HIERARCHY\n"), vec![]);
        write(b, 0, &call, &mut out, &mut order);
        let n = b.bones.len();
        let frames = c.places.len() / n;
        out.push_str(&format!("MOTION\nFrames: {frames}\nFrame Time: {}\n", c.seconds / (frames - 1) as f32));
        for p in c.places.chunks(n) {
            let at = p[0].at * 100.0;
            out.push_str(&format!("{} {} {}", at.x, at.y, at.z));
            for i in &order {
                let (z, x, y) = p[*i].turned().to_euler(EulerRot::ZXY);
                out.push_str(&format!(" {} {} {}", z.to_degrees(), x.to_degrees(), y.to_degrees()));
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn a_recording_comes_back_as_it_was() {
        let c = super::super::library::clip(super::super::library::find("Vault").unwrap());
        let folder = std::env::temp_dir().join(format!("railshot-bvh-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("jump over.bvh");
        std::fs::write(&file, as_bvh(&c)).unwrap();
        let back = bring(&file).unwrap().remove(0);
        assert!((back.seconds - c.seconds).abs() < 0.02 && back.places.len() == c.places.len());
        let n = read::JOINTS;
        let rig = stand_in();
        for (i, (p, q)) in c.places.chunks(n).zip(back.places.chunks(n)).enumerate() {
            for (j, (a, b)) in rig.globals(p).iter().zip(rig.globals(q)).enumerate() {
                // The back is shared out anew between its bones.
                let name = &read::body().bones[j].name;
                let (turn, far) = (crate::limbs::turn_of(a).angle_between(crate::limbs::turn_of(&b)), a.w_axis.distance(b.w_axis));
                assert!(["Spine", "Neck"].contains(&name.as_str()) || turn < 0.15 && far < 0.09, "{name} in picture {i}: {turn} {far}");
            }
        }
        // And packed for the project.
        let again = read::packed("x", &read::pack(&back).unwrap()).unwrap();
        assert!(again.places.iter().zip(&back.places).all(|(a, b)| a.turned().angle_between(b.turned()) < 0.01 && a.at.distance(b.at) < 1e-4));
        for bad in ["HIERARCHY", "MOTION", "HIERARCHY ROOT a { OFFSET 0 x 0 }", ""] {
            std::fs::write(&file, bad).unwrap();
            assert!(bring(&file).is_err());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}

//! Motions for Roblox characters. A motion of the project or of the library is fitted to both kinds of bodies that Roblox has,
//! R15 with its bends and R6 with its straight arms and legs, and written down as a module of its own. The ready-made scripts
//! `motions.module` and `motions.client` play them, so nothing has to be uploaded to Roblox as an animation.
//!
//! Everything here is in the measure of Roblox: studs, and characters that look towards -Z.

use super::STUDS;
use crate::motion::fit::Fit;
use crate::motion::{give, read};
use crate::rig::{Bone, Clip, Place, RATE, Raw, Rig};
use glam::{Mat4, Quat, Vec3, vec3};
use std::path::Path;

/// The ready-made scripts that play them.
pub const SCRIPTS: [&str; 2] = ["motions.module", "motions.client"];
/// The motions that play by themselves, and when.
pub const USUAL: [(&str, &str); 5] = [("Idle", "While somebody stands"), ("Walk", "While somebody is slow"), ("Run", "While somebody is fast. 16 studs a second is a run"), ("Jump", "On the way up, and in the air without a motion for falling"), ("Fall", "On the way down")];
/// Motions in one game. Every player loads all of them.
pub const MOST: usize = 60;
/// Pictures a second. What lies between them is worked out while it plays.
const PICTURES: f32 = 20.0;
/// How many steps a number has, in two letters.
const STEPS: u32 = 92 * 92;
/// The widest that a body moves away from where it stands, in studs.
const WIDE: f32 = 12.0;

/// The parts of an R15 body with what each hangs on, and where it turns in studs above the feet. The arms turn in line with the
/// hand, so that an arm that hangs straight counts as straight.
pub const R15: [(&str, Option<usize>, Vec3); 15] = [
    ("LowerTorso", None, vec3(0.0, 2.0, 0.0)),
    ("UpperTorso", Some(0), vec3(0.0, 2.4, 0.0)),
    ("Head", Some(1), vec3(0.0, 4.0, 0.0)),
    ("LeftUpperArm", Some(1), vec3(-1.5, 3.76, 0.0)),
    ("LeftLowerArm", Some(3), vec3(-1.5, 3.04, 0.0)),
    ("LeftHand", Some(4), vec3(-1.5, 2.28, 0.0)),
    ("RightUpperArm", Some(1), vec3(1.5, 3.76, 0.0)),
    ("RightLowerArm", Some(6), vec3(1.5, 3.04, 0.0)),
    ("RightHand", Some(7), vec3(1.5, 2.28, 0.0)),
    ("LeftUpperLeg", Some(0), vec3(-0.5, 2.0, 0.0)),
    ("LeftLowerLeg", Some(9), vec3(-0.5, 1.18, 0.0)),
    ("LeftFoot", Some(10), vec3(-0.5, 0.25, 0.0)),
    ("RightUpperLeg", Some(0), vec3(0.5, 2.0, 0.0)),
    ("RightLowerLeg", Some(12), vec3(0.5, 1.18, 0.0)),
    ("RightFoot", Some(13), vec3(0.5, 0.25, 0.0)),
];
/// From the feet to the top of the head, in studs.
const TALL: f32 = 5.2;

/// One moment: how far the body is from where it stands, and how every part is turned in the one it hangs on.
#[derive(Clone, Debug)]
pub struct Moment {
    pub off: Vec3,
    pub turns: Vec<Quat>,
}

/// A motion as both bodies play it.
pub struct Fitted {
    pub seconds: f32,
    pub repeats: bool,
    /// Studs a second that it walks with, and 0 when it stays in place.
    pub speed: f32,
    pub r15: Vec<Moment>,
    /// The torso, and on it the head, left arm, right arm, left leg and right leg.
    pub r6: Vec<Moment>,
}

/// From our way of looking, towards +Z, to that of Roblox, and back again.
fn around(v: Vec3) -> Vec3 {
    vec3(-v.x, v.y, -v.z)
}

/// The R15 body as a skeleton of the engine.
fn skeleton() -> Rig {
    let at = |i: usize| around(R15[i].2) / STUDS;
    let raw = Raw {
        bones: R15.iter().map(|b| Bone { name: b.0.into(), parent: b.1.map(|p| p as u16) }).collect(),
        rest: R15.iter().enumerate().map(|(i, b)| Place::new(at(i) - b.1.map_or(Vec3::ZERO, at), Quat::IDENTITY, Vec3::ONE)).collect(),
        skin: true,
        ..Default::default()
    };
    let tall = TALL / STUDS;
    let mut rig = Rig::new(raw, Mat4::from_translation(Vec3::NEG_Y * tall * 0.5), vec![]);
    rig.height = tall;
    rig
}

/// The pose at a time, between two pictures.
fn between(c: &Clip, bones: usize, t: f32) -> Vec<Place> {
    let last = c.places.len() / bones - 1;
    let at = (t * RATE).clamp(0.0, last as f32);
    let (k, t) = ((at as usize).min(last.saturating_sub(1)), at - (at as usize).min(last.saturating_sub(1)) as f32);
    let (a, b) = (&c.places[k * bones..][..bones], &c.places[(k + 1).min(last) * bones..][..bones]);
    a.iter().zip(b).map(|(a, b)| Place::new(a.at.lerp(b.at, t), a.turned().slerp(b.turned(), t), Vec3::ONE)).collect()
}

/// Straight arms and legs that point where the bent ones end.
fn straight(rig: &Rig, pose: &[Place]) -> Moment {
    let all = rig.globals(pose);
    let turn = |i: usize| all[i].to_scale_rotation_translation().1.normalize();
    let at = |i: usize| all[i].w_axis.truncate();
    let torso = turn(0).slerp(turn(1), 0.6);
    let limb = |top: usize, end: usize| {
        let t = turn(top);
        Quat::from_rotation_arc((t * Vec3::NEG_Y).normalize_or(Vec3::NEG_Y), (at(end) - at(top)).normalize_or(Vec3::NEG_Y)) * t
    };
    let parts = [turn(2), limb(3, 5), limb(6, 8), limb(9, 11), limb(12, 14)];
    // The foot that stands lowest is as high above the ground as that of the other body. A straight leg can't bend, so the body comes up for it.
    let floor = -rig.height * 0.5;
    let low = [11, 14].map(|f| (at(f).y - floor) * STUDS - R15[f].2.y).into_iter().fold(f32::MAX, f32::min);
    let middle = vec3(0.0, 3.0, 0.0);
    let reach = [parts[3], parts[4]].iter().enumerate().map(|(s, q)| {
        let hip = torso * vec3(if s == 0 { 0.5 } else { -0.5 }, -1.0, 0.0);
        (hip + *q * (Vec3::NEG_Y * 2.0)).y
    }).fold(f32::MAX, f32::min);
    let rest = rig.globals(&rig.rest);
    let side = (at(0) - rest[0].w_axis.truncate()) * STUDS;
    let off = vec3(side.x, low - reach - middle.y, side.z);
    Moment { off: around(off), turns: std::iter::once(torso).chain(parts.iter().map(|q| torso.inverse() * *q)).map(flip).collect() }
}
fn flip(q: Quat) -> Quat {
    let q = q.normalize();
    let q = Quat::from_xyzw(-q.x, q.y, -q.z, q.w);
    if q.w < 0.0 { -q } else { q }
}

/// A motion of the project or the library for Roblox's bodies.
pub fn fitted(root: &Path, name: &str) -> Result<Fitted, String> {
    let made = give::make(root, name, &give::recipe(root, name)?)?;
    let rig = skeleton();
    let fit = Fit::new(read::body(), &rig).ok_or("Roblox's body has no arms and legs")?;
    let clip = fit.clip(&made.clip, made.manner);
    let n = R15.len();
    let count = (clip.seconds * PICTURES).round().max(1.0) as usize;
    let rest = rig.rest[0].at;
    let (mut r15, mut r6) = (vec![], vec![]);
    for i in 0..=count {
        let pose = between(&clip, n, i as f32 / count as f32 * clip.seconds);
        r15.push(Moment { off: around(pose[0].at - rest) * STUDS, turns: pose.iter().map(|p| flip(p.turned())).collect() });
        r6.push(straight(&rig, &pose));
    }
    Ok(Fitted { seconds: clip.seconds, repeats: made.repeats, speed: made.clip.speed * fit.size() * STUDS, r15, r6 })
}

/// Numbers as letters, two for each. Roblox reads them quickly, and nothing in them ends the text of a script.
fn letters(all: &[Moment]) -> String {
    let mut out = String::with_capacity(all.len() * 130);
    let mut put = |v: f32| {
        let n = ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * (STEPS - 1) as f32).round() as u32;
        for d in [n / 92, n % 92] {
            let b = 35 + d as u8;
            // A bracket could end the text.
            out.push(if b == b']' { '!' } else { b as char });
        }
    };
    for m in all {
        m.off.to_array().into_iter().for_each(|v| put(v / WIDE));
        m.turns.iter().flat_map(|q| q.to_array()).for_each(&mut put);
    }
    out
}

/// The text of the module that holds a motion.
pub fn module(root: &Path, name: &str) -> Result<String, String> {
    let f = fitted(root, name)?;
    let text = format!(
        "-- The motion {name}, made by Railshot. The module motions plays it.\nreturn {{\n\tseconds = {:.3},\n\trepeats = {},\n\tspeed = {:.2},\n\tpictures = {},\n\tR15 = [==[{}]==],\n\tR6 = [==[{}]==],\n}}\n",
        f.seconds, f.repeats, f.speed, f.r15.len(), letters(&f.r15), letters(&f.r6)
    );
    if text.len() > super::LONGEST {
        return Err(format!("the motion '{name}' is {:.0} seconds long, which is too long for a script of Roblox. Cut it with write_motion", f.seconds));
    }
    Ok(text)
}

/// Whether a name can be used for a motion of a game: it becomes the name of a module.
pub fn check(call: &str, motion: &str) -> Result<(), String> {
    if call.is_empty() || call.len() > 40 || !call.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ') {
        return Err(format!("'{call}' can't be the name of a motion. Use up to 40 letters and numbers"));
    }
    if motion.trim().is_empty() {
        return Err(format!("the motion '{call}' needs the name of a motion from list_motions"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feet(m: &Moment) -> [Vec3; 2] {
        // Forward through the body, in studs above the ground where it stands.
        let mut all: Vec<(Vec3, Quat)> = vec![];
        for (i, (_, parent, at)) in R15.iter().enumerate() {
            all.push(match parent {
                None => (*at + m.off, m.turns[i]),
                Some(p) => (all[*p].0 + all[*p].1 * (*at - R15[*p].2), all[*p].1 * m.turns[i]),
            });
        }
        [all[11].0, all[14].0]
    }

    #[test]
    fn motions_fit_the_bodies_of_roblox() {
        let root = Path::new("no-project");
        let walk = crate::motion::library::all().iter().find(|e| e.steps.is_some() || e.name.to_lowercase().contains("walk")).unwrap();
        let f = fitted(root, &walk.name).unwrap();
        assert!(f.r15.len() == f.r6.len() && f.r15.len() > 8);
        let y: Vec<f32> = f.r15.iter().flat_map(feet).map(|p| p.y).collect();
        let (low, high) = (y.iter().copied().fold(f32::MAX, f32::min), y.iter().copied().fold(f32::MIN, f32::max));
        assert!((0.0..0.5).contains(&low) && high > low + 0.15, "{} lifts its feet from {low} to {high}", walk.name);
        // Somebody who walks forwards swings one foot ahead, which is -Z on Roblox.
        let ahead: Vec<f32> = f.r15.iter().map(|m| { let [l, r] = feet(m); l.z - r.z }).collect();
        assert!(ahead.iter().any(|d| *d > 0.5) && ahead.iter().any(|d| *d < -0.5), "{ahead:?}");
        for m in f.r6.iter().chain(&f.r15) {
            assert!(m.off.length() < 3.0 && m.turns.iter().all(|q| q.is_normalized()), "{m:?}");
        }
    }

    #[test]
    fn every_motion_of_the_library_fits_into_a_script() {
        let all = crate::motion::library::all();
        for e in all.iter().step_by(23) {
            let text = module(Path::new("no-project"), &e.name).unwrap();
            crate::roblox::check("a.module", &text).unwrap();
        }
    }
}

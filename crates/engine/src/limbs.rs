//! Arms and legs in a skeleton, found by the names of its bones, and feet that fit the ground they stand on.

use crate::rig::{Bone, Going, Place, Rig};
use crate::world::STEP;
use glam::{Mat3, Mat4, Quat, Vec3};

/// The bones of somebody with two arms and two legs. The left side comes first.
#[derive(Clone, Debug, PartialEq)]
pub struct Limbs {
    pub hips: usize,
    /// What both arms hang on.
    pub chest: usize,
    pub head: usize,
    pub arms: [[usize; 3]; 2],
    /// Thigh, shin and foot.
    pub legs: [[usize; 3]; 2],
    pub toes: [Option<usize>; 2],
}

/// Which side a bone is on, and its name without that: `mixamorig:LeftUpLeg`, `thigh_l`, `DEF-thigh.L` and `J_Bip_L_UpperLeg` are all alike.
fn sided(name: &str) -> (Option<usize>, String) {
    let name = name.rsplit([':', '|']).next().unwrap_or("").to_lowercase();
    let mut side = None;
    let mut rest = String::new();
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        match word {
            "l" => side = Some(0),
            "r" => side = Some(1),
            w => rest += w,
        }
    }
    for (i, w) in ["left", "right"].into_iter().enumerate() {
        if side.is_none() && rest.contains(w) {
            (side, rest) = (Some(i), rest.replacen(w, "", 1));
        }
    }
    (
        side,
        rest.trim_end_matches(|c: char| c.is_ascii_digit())
            .to_string(),
    )
}

impl Limbs {
    /// Nothing for animals, machines and skeletons with names that say nothing.
    pub fn find(bones: &[Bone]) -> Option<Self> {
        let names: Vec<_> = bones.iter().map(|b| sided(&b.name)).collect();
        let above = |mut i: usize| {
            let mut all = vec![i];
            while let Some(p) = bones[i].parent {
                i = p as usize;
                all.push(i);
            }
            all
        };
        // The first word that fits wins, so that the plain `leg` only means the shin when nothing else does.
        let bone = |side: Option<usize>, words: &[&str], under: Option<usize>| {
            words.iter().find_map(|w| {
                (0..bones.len()).find(|i| {
                    names[*i].0 == side
                        && names[*i].1.ends_with(w)
                        && under.is_none_or(|u| *i != u && above(*i).contains(&u))
                })
            })
        };
        let leg = |s| {
            let thigh = bone(Some(s), &["upperleg", "upleg", "thigh"], None)?;
            let shin = bone(
                Some(s),
                &["lowerleg", "calf", "shin", "knee", "leg"],
                Some(thigh),
            )?;
            Some([thigh, shin, bone(Some(s), &["foot", "ankle"], Some(shin))?])
        };
        let arm = |s| {
            let lower = bone(Some(s), &["forearm", "lowerarm", "elbow"], None)?;
            let upper = above(lower)
                .into_iter()
                .skip(1)
                .find(|i| names[*i].0 == Some(s) && names[*i].1.ends_with("arm"))?;
            Some([
                upper,
                lower,
                bone(Some(s), &["hand", "wrist"], Some(lower))?,
            ])
        };
        let (legs, arms) = ([leg(0)?, leg(1)?], [arm(0)?, arm(1)?]);
        let shared = |a: usize, b: usize| {
            let b = above(b);
            above(a).into_iter().find(|i| b.contains(i))
        };
        let toes = [0, 1].map(|s| {
            (0..bones.len()).find(|i| {
                names[*i].0 == Some(s)
                    && (names[*i].1.contains("toe") || names[*i].1.ends_with("ball"))
                    && above(*i).contains(&legs[s][2])
            })
        });
        let (hips, chest) = (
            shared(legs[0][0], legs[1][0])?,
            shared(arms[0][0], arms[1][0])?,
        );
        let head = bone(None, &["head"], Some(chest))?;
        (above(chest).contains(&hips) && chest != hips).then_some(Self {
            hips,
            chest,
            head,
            arms,
            legs,
            toes,
        })
    }
}

/// How the ground lies under one foot, compared with the flat ground that animations are made for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Under {
    /// Metres at the model's own size.
    lift: f32,
    /// Seen from the figure.
    normal: Vec3,
}

const FLAT: Under = Under {
    lift: 0.0,
    normal: Vec3::Y,
};
/// Rays are cast only in one of so many steps.
const EVERY: u32 = 4;
/// Nobody sees feet from further away. Metres for somebody of usual size.
const SEEN: f32 = 30.0;

/// Sets feet down on stairs and slopes.
#[derive(Clone, Debug)]
pub struct Feet {
    now: [Under; 2],
    old: [Under; 2],
    goal: [Under; 2],
    wait: u32,
}

impl Default for Feet {
    fn default() -> Self {
        Self {
            now: [FLAT; 2],
            old: [FLAT; 2],
            goal: [FLAT; 2],
            wait: 0,
        }
    }
}

/// The ground below a point: how far down it is, and which way it faces.
pub type Below<'a> = &'a dyn Fn(Vec3, f32) -> Option<(f32, Vec3)>;

impl Feet {
    /// Look at the ground under both feet. Returns whether something changes.
    pub fn step(&mut self, rig: &Rig, pose: &[Place], g: &Going, eye: Vec3, below: Below) -> bool {
        let Some(limbs) = &rig.limbs else {
            return false;
        };
        self.old = self.now;
        self.wait += 1;
        let upright = (g.turn * Vec3::Y).y > 0.97;
        let on =
            g.air.is_none() && upright && g.at.distance_squared(eye) < (SEEN * g.scale).powi(2);
        if !on {
            self.goal = [FLAT; 2];
        } else if (self.wait + g.seed).is_multiple_of(EVERY) {
            let floor = -rig.height * 0.5;
            let back = g.turn.inverse();
            let rest = rig.at(&rig.rest, limbs.hips).w_axis.y - floor;
            let hips = rig.at(pose, limbs.hips).w_axis.y - floor;
            // Somebody who sits or lies doesn't stand on their feet.
            let stands = ((hips / rest.max(1e-3) - 0.45) / 0.2).clamp(0.0, 1.0);
            for (side, [thigh, shin, foot]) in limbs.legs.into_iter().enumerate() {
                let [hip, knee, ankle] =
                    [thigh, shin, foot].map(|b| rig.at(&rig.rest, b).w_axis.truncate());
                let long = hip.distance(knee) + knee.distance(ankle);
                let sole = limbs.toes[side].map_or(foot, |t| t);
                let at = (rig.at(pose, foot).w_axis.truncate()
                    + rig.at(pose, sole).w_axis.truncate())
                    * 0.5;
                let (up, down) = (long * 0.5, long * 0.42);
                let from = g.at + g.turn * (Vec3::new(at.x, floor + up, at.z) * g.scale);
                let hit = if stands > 0.0 {
                    below(from, (up + down) * g.scale)
                } else {
                    None
                };
                self.goal[side] = hit.filter(|h| h.0 > 1e-3).map_or(FLAT, |(far, normal)| {
                    let lift = (up - far / g.scale) * stands;
                    // A steep side under the toes is not what the foot stands on.
                    let normal = if normal.y > 0.6 {
                        Vec3::Y.lerp(back * normal, stands).normalize_or(Vec3::Y)
                    } else {
                        Vec3::Y
                    };
                    Under {
                        lift: if lift.abs() < 0.004 { 0.0 } else { lift },
                        normal,
                    }
                });
            }
        }
        let k = 1.0 - (-STEP * 15.0).exp();
        for (n, g) in self.now.iter_mut().zip(&self.goal) {
            let (lift, normal) = (g.lift - n.lift, g.normal - n.normal);
            if lift.abs() < 2e-4 && normal.length_squared() < 1e-6 {
                *n = *g;
            } else {
                *n = Under {
                    lift: n.lift + lift * k,
                    normal: (n.normal + normal * k).normalize_or(Vec3::Y),
                };
            }
        }
        self.now != self.old
    }

    /// Bend the legs of a pose, so that the feet are where the ground is. `t` goes from the last step (0) to this one (1).
    pub fn apply(&self, rig: &Rig, pose: &mut [Place], t: f32) {
        let Some(limbs) = &rig.limbs else { return };
        if self.old == [FLAT; 2] && self.now == [FLAT; 2] {
            return;
        }
        let under = [0, 1].map(|i| {
            let (a, b) = (self.old[i], self.now[i]);
            Under {
                lift: a.lift + (b.lift - a.lift) * t,
                normal: a.normal.lerp(b.normal, t).normalize_or(Vec3::Y),
            }
        });
        let floor = -rig.height * 0.5;
        let feet = limbs.legs.map(|l| rig.at(pose, l[2]));
        // The hips come down until the lower foot can reach the ground.
        let drop = under[0].lift.min(under[1].lift).min(0.0);
        if drop < 0.0 {
            let way = rig
                .above(pose, limbs.hips)
                .inverse()
                .transform_vector3(Vec3::Y * drop);
            pose[limbs.hips].at += way;
        }
        for (side, leg) in limbs.legs.into_iter().enumerate() {
            let old = feet[side];
            let ankle = old.w_axis.truncate();
            let high = (ankle.y - floor - (rig.at(&rig.rest, leg[2]).w_axis.y - floor)).max(0.0)
                / (rig.height * 0.1);
            let toe =
                limbs.toes[side].map_or(Vec3::Z, |t| rig.at(pose, t).w_axis.truncate() - ankle);
            reach(
                rig,
                pose,
                leg,
                ankle + Vec3::Y * under[side].lift,
                Vec3::new(toe.x, 0.0, toe.z),
            );
            // In the air a foot hangs as the animation has it. On the ground it lies flat on it.
            let tilt = Quat::IDENTITY.slerp(
                Quat::from_rotation_arc(Vec3::Y, under[side].normal),
                1.0 - high.clamp(0.0, 1.0),
            );
            set_turn(rig, pose, leg[2], tilt * turn_of(&old));
        }
    }
}

pub fn turn_of(m: &Mat4) -> Quat {
    let m = Mat3::from_mat4(*m);
    Quat::from_mat3(&Mat3::from_cols(
        m.x_axis.normalize_or(Vec3::X),
        m.y_axis.normalize_or(Vec3::Y),
        m.z_axis.normalize_or(Vec3::Z),
    ))
}

/// Turn a bone so that it points this way in the figure, wherever its parents are.
pub fn set_turn(rig: &Rig, pose: &mut [Place], bone: usize, turn: Quat) {
    pose[bone].turn = (turn_of(&rig.above(pose, bone)).inverse() * turn)
        .normalize()
        .to_array();
}

/// Bend an arm or a leg so that it ends at a place. It keeps the side to which it is bent, or bends towards `ahead`.
pub fn reach(
    rig: &Rig,
    pose: &mut [Place],
    [upper, lower, end]: [usize; 3],
    to: Vec3,
    ahead: Vec3,
) {
    let now = [upper, lower, end].map(|b| rig.at(pose, b));
    let [a, b, c] = now.map(|m| m.w_axis.truncate());
    if c.distance_squared(to) < 1e-10 {
        return;
    }
    let (one, two) = (a.distance(b), b.distance(c));
    let Some(way) = (to - a).try_normalize() else {
        return;
    };
    let far = (to - a)
        .length()
        .clamp((one - two).abs() + 1e-4, (one + two) * 0.9995);
    let straight = (c - a).normalize_or(way);
    let side = (b - a).reject_from_normalized(straight) + ahead.normalize_or_zero() * one * 0.02;
    let side = (Quat::from_rotation_arc(straight, way) * side)
        .reject_from_normalized(way)
        .normalize_or(way.any_orthonormal_vector());
    let along = (one * one + far * far - two * two) / (2.0 * far);
    let knee = a + way * along + side * (one * one - along * along).max(0.0).sqrt();
    let first = Quat::from_rotation_arc((b - a).normalize_or(way), (knee - a).normalize_or(way));
    let second = Quat::from_rotation_arc(
        (c - b).normalize_or(way),
        (a + way * far - knee).normalize_or(way),
    );
    set_turn(rig, pose, upper, first * turn_of(&now[0]));
    set_turn(rig, pose, lower, second * turn_of(&now[1]));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bones(names: &[(&str, Option<u16>)]) -> Vec<Bone> {
        names
            .iter()
            .map(|(n, p)| Bone {
                name: n.to_string(),
                parent: *p,
            })
            .collect()
    }

    #[test]
    fn skeletons_from_different_programs_are_understood() {
        let tree = [
            None,
            Some(0),
            Some(1),
            Some(2),
            Some(2),
            Some(4),
            Some(5),
            Some(2),
            Some(7),
            Some(8),
            Some(0),
            Some(10),
            Some(11),
            Some(12),
            Some(0),
            Some(14),
            Some(15),
        ];
        let mixamo = [
            "Hips",
            "Spine",
            "Spine2",
            "Head",
            "LeftArm",
            "LeftForeArm",
            "LeftHand",
            "RightArm",
            "RightForeArm",
            "RightHand",
            "LeftUpLeg",
            "LeftLeg",
            "LeftFoot",
            "LeftToeBase",
            "RightUpLeg",
            "RightLeg",
            "RightFoot",
        ];
        let unreal = [
            "pelvis",
            "spine_01",
            "spine_03",
            "head",
            "upperarm_l",
            "lowerarm_l",
            "hand_l",
            "upperarm_r",
            "lowerarm_r",
            "hand_r",
            "thigh_l",
            "calf_l",
            "foot_l",
            "ball_l",
            "thigh_r",
            "calf_r",
            "foot_r",
        ];
        let blender = [
            "DEF-hips",
            "DEF-spine",
            "DEF-chest",
            "DEF-head",
            "DEF-upper_arm.L",
            "DEF-forearm.L",
            "DEF-hand.L",
            "DEF-upper_arm.R",
            "DEF-forearm.R",
            "DEF-hand.R",
            "DEF-thigh.L",
            "DEF-shin.L",
            "DEF-foot.L",
            "DEF-toe.L",
            "DEF-thigh.R",
            "DEF-shin.R",
            "DEF-foot.R",
        ];
        for names in [mixamo, unreal, blender] {
            let all: Vec<_> = names.into_iter().zip(tree).collect();
            let l = Limbs::find(&bones(&all)).unwrap_or_else(|| panic!("{names:?}"));
            assert_eq!(
                l,
                Limbs {
                    hips: 0,
                    chest: 2,
                    head: 3,
                    arms: [[4, 5, 6], [7, 8, 9]],
                    legs: [[10, 11, 12], [14, 15, 16]],
                    toes: [Some(13), None]
                }
            );
        }
        assert!(Limbs::find(&bones(&[("Root", None), ("Blade", Some(0))])).is_none());
    }

    /// The soles of the anime figure, in metres above the floor of its box.
    fn heights(rig: &Rig, pose: &[Place]) -> [f32; 2] {
        rig.limbs
            .as_ref()
            .unwrap()
            .legs
            .map(|l| rig.at(pose, l[2]).w_axis.y + rig.height * 0.5)
    }

    #[test]
    fn feet_stand_on_a_stair_and_on_a_slope() {
        let model = crate::character::Character::default().make().unwrap();
        let rig = model.rig.unwrap();
        let g = Going {
            scale: 1.0,
            at: Vec3::Y * rig.height * 0.5,
            ..Default::default()
        };
        let usual = heights(&rig, &rig.rest);
        let run = |below: Below| {
            let (mut feet, mut pose) = (Feet::default(), rig.rest.clone());
            (0..120).for_each(|_| _ = feet.step(&rig, &rig.rest, &g, Vec3::ZERO, below));
            feet.apply(&rig, &mut pose, 1.0);
            (pose, feet)
        };
        let flat = run(&|p, _| Some((p.y, Vec3::Y)));
        assert!(flat.0 == rig.rest, "flat ground changes nothing");
        // The left foot is on a step of 20 cm.
        let (pose, mut feet) =
            run(&|p, _| Some((p.y - if p.x > 0.0 { 0.2 } else { 0.0 }, Vec3::Y)));
        let now = heights(&rig, &pose);
        assert!(
            (now[0] - usual[0] - 0.2).abs() < 0.01 && (now[1] - usual[1]).abs() < 0.01,
            "{usual:?} {now:?}"
        );
        // The ground lies 15 cm lower on one side, so the hips come down and the other knee bends.
        let (pose, _) = run(&|p, _| Some((p.y + if p.x > 0.0 { 0.15 } else { 0.0 }, Vec3::Y)));
        let now = heights(&rig, &pose);
        assert!(
            (now[0] - usual[0] + 0.15).abs() < 0.01 && (now[1] - usual[1]).abs() < 0.01,
            "{usual:?} {now:?}"
        );
        let knee = |p: &[Place]| rig.at(p, rig.limbs.as_ref().unwrap().legs[1][1]).w_axis.z;
        assert!(
            knee(&pose) > knee(&rig.rest) + 0.05,
            "the knee bends to the front"
        );
        // On a slope, the soles lie flat.
        let normal = Vec3::new(0.0, 1.0, -0.4).normalize();
        let (pose, _) = run(&|p, _| Some((p.y - p.z * 0.4, normal)));
        let foot = rig.limbs.as_ref().unwrap().legs[0][2];
        let up =
            turn_of(&rig.at(&pose, foot)) * turn_of(&rig.at(&rig.rest, foot)).inverse() * Vec3::Y;
        assert!(up.angle_between(normal) < 0.03, "{up}");
        // Off the ground everything is as the animation has it again.
        let air = Going {
            air: Some(1.0),
            ..g
        };
        (0..240).for_each(|_| {
            _ = feet.step(&rig, &rig.rest, &air, Vec3::ZERO, &|_, _| {
                panic!("nobody looks for the ground in the air")
            })
        });
        let mut pose = rig.rest.clone();
        feet.apply(&rig, &mut pose, 1.0);
        assert!(pose == rig.rest);
    }
}

//! Bodies that fall by themselves: physics takes over the bones of a character, each limb with its weight and
//! with joints that only bend as far as those of people.

use crate::limbs::{Limbs, set_turn, turn_of};
use crate::rig::{Place, Rig};
use crate::world::STEP;
use glam::{Mat3, Mat4, Quat, Vec3};
use rapier3d::prelude::{
    ColliderBuilder, GenericJointBuilder, Group, InteractionGroups, JointAxesMask, JointAxis,
    PhysicsWorld, Pose, RigidBodyBuilder, RigidBodyHandle,
};

/// Limbs of fallen bodies. They don't push each other, and players can walk through them.
const LIMP: Group = Group::GROUP_32;

pub fn groups() -> InteractionGroups {
    InteractionGroups::new(LIMP, Group::ALL & !LIMP, Default::default())
}
/// For whoever goes through them.
pub fn not_in_the_way() -> InteractionGroups {
    InteractionGroups::new(Group::ALL, Group::ALL & !LIMP, Default::default())
}

struct Part {
    bone: usize,
    body: RigidBodyHandle,
}

/// Somebody whose bones physics moves.
pub struct Limp {
    /// Parents come before what hangs on them, so the hips are the first.
    parts: Vec<Part>,
    /// How the small bones were at the start. They go along.
    pose: Vec<Place>,
    /// Keeps the figure turned as it was, because its bones turn instead.
    pub turn: Quat,
    pub scale: f32,
    /// Seconds since the fall or the last push, and for how long it has hardly moved.
    age: f32,
    still: f32,
}

/// How a limb may move against what it hangs on.
enum Joint {
    /// As knees and elbows: towards one side, up to an angle.
    Hinge { to: Vec3, far: f32 },
    /// As hips and shoulders: around a middle direction, by so much forwards, sideways and around itself.
    Ball { middle: Vec3, far: [f32; 3] },
}

struct Plan {
    bone: usize,
    /// On which part it hangs.
    on: usize,
    /// From here to there, in the world.
    ends: (Vec3, Vec3),
    thick: f32,
    joint: Joint,
}

/// A frame with X along a limb and Z across it, to the side.
fn frame(along: Vec3) -> Quat {
    let x = along.normalize_or(Vec3::NEG_Y);
    let z = x.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

fn plans(l: &Limbs, rig: &Rig, at: &dyn Fn(usize) -> Mat4, unit: f32) -> Vec<Plan> {
    let p = |b: usize| at(b).w_axis.truncate();
    let rest = |b: usize| rig.at(&rig.rest, b).w_axis.truncate();
    // A direction that the resting figure has in itself, in the world of now.
    let now = |b: usize, v: Vec3| turn_of(&at(b)) * turn_of(&rig.at(&rig.rest, b)).inverse() * v;
    let (hips, chest, head) = (p(l.hips), p(l.chest), p(l.head));
    let legs = (p(l.legs[0][0]) + p(l.legs[1][0])) * 0.5;
    let up = rest(l.head)
        .with_x(0.0)
        .with_z(0.0)
        .distance(Vec3::Y * rig.height * 0.5)
        .clamp(0.1 * rig.height, 0.3 * rig.height);
    let skull = head + now(l.head, Vec3::Y) * up * 0.45 * unit;
    let u = l.legs[0]
        .windows(2)
        .map(|w| rest(w[0]).distance(rest(w[1])))
        .sum::<f32>()
        * unit;
    let mut all = vec![
        Plan {
            bone: l.hips,
            on: 0,
            ends: (legs, hips.lerp(chest, 0.6)),
            thick: 0.125 * u,
            joint: Joint::Ball {
                middle: Vec3::Y,
                far: [0.0; 3],
            },
        },
        Plan {
            bone: l.chest,
            on: 0,
            ends: (chest, chest.lerp(head, 0.6)),
            thick: 0.125 * u,
            joint: Joint::Ball {
                middle: rest(l.head) - rest(l.chest),
                far: [0.55, 0.35, 0.4],
            },
        },
        Plan {
            bone: l.head,
            on: 1,
            ends: (skull, skull + now(l.head, Vec3::Y) * 0.01 * u),
            thick: 0.13 * u,
            joint: Joint::Ball {
                middle: Vec3::Y,
                far: [0.6, 0.45, 0.7],
            },
        },
    ];
    for s in 0..2 {
        let side = if rest(l.legs[s][0]).x >= rest(l.hips).x {
            1.0
        } else {
            -1.0
        };
        let [upper, lower, hand] = l.arms[s];
        let on = all.len();
        all.push(Plan {
            bone: upper,
            on: 1,
            ends: (p(upper), p(lower)),
            thick: 0.05 * u,
            joint: Joint::Ball {
                middle: Vec3::new(side * 0.6, -0.65, 0.45),
                far: [1.25, 1.1, 0.8],
            },
        });
        let out = p(hand) + (p(hand) - p(lower)) * 0.35;
        all.push(Plan {
            bone: lower,
            on,
            ends: (p(lower), out),
            thick: 0.042 * u,
            joint: Joint::Hinge {
                to: Vec3::Z,
                far: 2.4,
            },
        });
        let [thigh, shin, foot] = l.legs[s];
        let on = all.len();
        all.push(Plan {
            bone: thigh,
            on: 0,
            ends: (p(thigh), p(shin)),
            thick: 0.075 * u,
            joint: Joint::Ball {
                middle: Vec3::new(side * 0.15, -0.85, 0.5),
                far: [0.95, 0.45, 0.4],
            },
        });
        all.push(Plan {
            bone: shin,
            on,
            ends: (p(shin), p(foot)),
            thick: 0.055 * u,
            joint: Joint::Hinge {
                to: Vec3::NEG_Z,
                far: 2.3,
            },
        });
        let toes = l.toes[s].map_or_else(|| p(foot) + now(foot, Vec3::Z) * 0.16 * u, p);
        all.push(Plan {
            bone: foot,
            on: on + 1,
            ends: (p(foot), toes),
            thick: 0.035 * u,
            joint: Joint::Ball {
                middle: Vec3::new(0.0, -0.4, 1.0),
                far: [0.5, 0.2, 0.2],
            },
        });
    }
    all
}

impl Limp {
    /// `before` and `now` are the poses of the last two steps with the way from the figure to the world, for the speed of every limb.
    /// `push` is how fast the body is thrown, in metres a second. `id` is the object that rays find in it.
    pub fn new(
        physics: &mut PhysicsWorld,
        rig: &Rig,
        before: (&[Place], Mat4),
        now: (&[Place], Mat4),
        push: Vec3,
        id: u32,
    ) -> Option<Self> {
        let limbs = rig.limbs.as_ref()?;
        let (scale, turn, middle) = now.1.to_scale_rotation_translation();
        let scale = scale.y;
        let at = |b: usize| now.1 * rig.at(now.0, b);
        let was = |b: usize| (before.1 * rig.at(before.0, b)).w_axis.truncate();
        let rest = |b: usize| turn_of(&rig.at(&rig.rest, b));
        let (low, tall) = (middle.y - rig.height * 0.5 * scale, rig.height * scale);
        // Nobody falls perfectly straight down.
        let lean = turn
            * Vec3::new(
                ((id * 7) % 5) as f32 * 0.1 - 0.2,
                0.0,
                if id.is_multiple_of(3) { 0.5 } else { -0.5 },
            );
        let push = if push.length_squared() < 0.01 {
            lean
        } else {
            push
        };
        let mut parts: Vec<Part> = vec![];
        for p in plans(limbs, rig, &at, scale) {
            let m = at(p.bone);
            let (from, own) = (m.w_axis.truncate(), turn_of(&m));
            let back = own.inverse();
            let speed = ((from - was(p.bone)) / STEP).clamp_length_max(12.0);
            let high = ((p.ends.0.lerp(p.ends.1, 0.5).y - low) / tall).clamp(0.0, 1.0);
            let body = RigidBodyBuilder::dynamic()
                .pose(Pose::from_parts(from, own))
                .linvel(speed + push * (0.55 + 0.75 * high))
                .angular_damping(0.8)
                .linear_damping(0.05);
            let shape = ColliderBuilder::capsule_from_endpoints(
                back * (p.ends.0 - from),
                back * (p.ends.1 - from),
                p.thick,
            );
            let shape = shape
                .density(900.0)
                .friction(0.9)
                .restitution(0.02)
                .user_data(id as u128)
                .collision_groups(groups());
            let (body, _) = physics.insert(body, shape);
            if let Some(on) = parts.get(p.on) {
                let above = at(on.bone);
                let (above_at, above_turn) = (above.w_axis.truncate(), turn_of(&above));
                let hang = above_turn.inverse() * (from - above_at);
                // Both frames are the same when the limb points to the middle of what it can do.
                let child = rest(p.bone);
                let end = limbs_end(limbs, rig, p.bone);
                let (axes, one, two, limits) = match p.joint {
                    Joint::Hinge { to, far } => {
                        let axis =
                            Quat::from_rotation_arc(Vec3::X, end.cross(to).normalize_or(Vec3::X));
                        (
                            JointAxesMask::LOCKED_REVOLUTE_AXES,
                            axis,
                            axis,
                            vec![(JointAxis::AngX, [-0.03, far])],
                        )
                    }
                    Joint::Ball { middle, far } => {
                        let [ahead, side, around] = far.map(|f| [-f, f]);
                        (
                            JointAxesMask::LOCKED_SPHERICAL_AXES,
                            frame(middle),
                            frame(end),
                            vec![
                                (JointAxis::AngZ, ahead),
                                (JointAxis::AngY, side),
                                (JointAxis::AngX, around),
                            ],
                        )
                    }
                };
                let mut joint = GenericJointBuilder::new(axes)
                    .contacts_enabled(false)
                    .local_frame1(Pose::from_parts(hang, rest(on.bone).inverse() * one))
                    .local_frame2(Pose::from_parts(Vec3::ZERO, child.inverse() * two));
                for (axis, limit) in limits {
                    // Muscles and skin slow every joint down a little.
                    joint = joint.limits(axis, limit).motor_velocity(axis, 0.0, 5.0);
                }
                physics.insert_impulse_joint(on.body, body, joint.build());
            }
            parts.push(Part { bone: p.bone, body });
        }
        Some(Self {
            parts,
            pose: now.0.to_vec(),
            turn,
            scale,
            age: 0.0,
            still: 0.0,
        })
    }

    pub fn remove(self, physics: &mut PhysicsWorld) {
        for p in self.parts {
            physics.remove_body(p.body);
        }
    }

    pub fn hips(&self, physics: &PhysicsWorld) -> (Vec3, Vec3) {
        physics
            .bodies
            .get(self.parts[0].body)
            .map_or((Vec3::ZERO, Vec3::ZERO), |b| (b.translation(), b.linvel()))
    }
    pub fn rests(&self, physics: &PhysicsWorld) -> bool {
        self.parts
            .iter()
            .all(|p| physics.bodies.get(p.body).is_none_or(|b| b.is_sleeping()))
    }
    /// Once in every step. Joints that pull against the ground can twitch for a long time, so whoever hardly moves comes to rest.
    /// The longer the fall is ago, the more counts as hardly.
    pub fn calm(&mut self, physics: &mut PhysicsWorld) {
        if self.rests(physics) {
            return;
        }
        self.age += STEP;
        let slow = 0.12 + (self.age - 2.0).clamp(0.0, 8.0) * 0.05;
        let quiet = self
            .parts
            .iter()
            .filter_map(|p| physics.bodies.get(p.body))
            .all(|b| b.linvel().length() < slow && b.angvel().length() < slow * 8.0);
        self.still = if quiet { self.still + STEP } else { 0.0 };
        if self.still > 0.5 {
            for p in &self.parts {
                if let Some(b) = physics.bodies.get_mut(p.body) {
                    b.set_linvel(Vec3::ZERO, false);
                    b.set_angvel(Vec3::ZERO, false);
                    b.sleep();
                }
            }
            self.still = 0.0;
        }
    }
    /// Another push, harder for what is near the place. In metres a second.
    pub fn push(&mut self, physics: &mut PhysicsWorld, push: Vec3) {
        (self.age, self.still) = (0.0, 0.0);
        for p in &self.parts {
            if let Some(b) = physics.bodies.get_mut(p.body) {
                b.set_linvel(b.linvel() + push, true);
            }
        }
    }

    /// The pose of the figure, when it stands here in the world.
    pub fn pose(&self, physics: &PhysicsWorld, rig: &Rig, at: Vec3, turn: Quat) -> Vec<Place> {
        let mut pose = self.pose.clone();
        let back =
            Mat4::from_scale_rotation_translation(Vec3::splat(self.scale), turn, at).inverse();
        for (i, p) in self.parts.iter().enumerate() {
            let Some(b) = physics.bodies.get(p.body) else {
                continue;
            };
            if i == 0 {
                pose[p.bone].at = rig
                    .above(&pose, p.bone)
                    .inverse()
                    .transform_point3(back.transform_point3(b.translation()));
            }
            set_turn(rig, &mut pose, p.bone, turn.inverse() * *b.rotation());
        }
        pose
    }

    /// Which way somebody looks who gets up from here: to where the feet are after lying on the back, and to the head otherwise.
    pub fn ahead(&self, physics: &PhysicsWorld, rig: &Rig) -> f32 {
        let of = |i: usize, v: Vec3| {
            let p: &Part = &self.parts[i];
            physics.bodies.get(p.body).map_or(v, |b| {
                *b.rotation() * turn_of(&rig.at(&rig.rest, p.bone)).inverse() * v
            })
        };
        let (front, up) = (of(0, Vec3::Z), of(0, Vec3::Y));
        let way = if front.y > 0.5 {
            -up
        } else if front.y < -0.5 {
            up
        } else {
            front
        };
        way.x.atan2(way.z)
    }
}

/// Where a limb points at rest, seen from the figure.
fn limbs_end(l: &Limbs, rig: &Rig, bone: usize) -> Vec3 {
    let rest = |b: usize| rig.at(&rig.rest, b).w_axis.truncate();
    let to = l
        .arms
        .iter()
        .chain(&l.legs)
        .flat_map(|a| a.windows(2))
        .find(|w| w[0] == bone)
        .map(|w| rest(w[1]));
    let toes = (0..2)
        .find(|s| l.legs[*s][2] == bone)
        .map(|s| l.toes[s].map_or(rest(bone) + Vec3::new(0.0, -0.4, 1.0), rest));
    let to = to.or(toes).unwrap_or(if bone == l.chest {
        rest(l.head)
    } else {
        rest(bone) + Vec3::Y
    });
    (to - rest(bone)).normalize_or(Vec3::NEG_Y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Library;
    use crate::scene::{Object, Scene, Shape};
    use crate::world::World;
    use std::rc::Rc;

    fn hall(people: u32) -> World {
        let model = crate::character::Character::default().make().unwrap();
        let size = model.size;
        let mut library = Library::default();
        library.models.push(("someone".into(), model));
        let floor = Object {
            id: 100,
            position: [0.0, -0.5, 0.0],
            size: [60.0, 1.0, 60.0],
            ..Default::default()
        };
        let who = |i: u32| Object {
            id: i + 1,
            shape: Shape::Model,
            model: Some("someone".into()),
            position: [i as f32 * 2.0 - 6.0, size.y * 0.5, 0.0],
            rotation: [0.0, i as f32 * 50.0, 0.0],
            size: size.to_array(),
            ..Default::default()
        };
        let objects = (0..people).map(who).chain([floor]).collect();
        World::new(
            &Scene {
                objects,
                ..Default::default()
            },
            Rc::new(library),
        )
    }
    fn steps(w: &mut World, n: usize) {
        for _ in 0..n {
            w.begin_step();
            w.physics_step();
            w.animate(
                (Vec3::ZERO, true),
                (Vec3::Y * 1000.0, Quat::IDENTITY),
                Vec3::ZERO,
            );
        }
    }
    /// Where every bone of somebody is in the world.
    fn bones(w: &World, id: u32) -> Vec<Vec3> {
        let t = &w.things[w.at(id).unwrap()];
        let m = t.mover.as_ref().unwrap();
        let pose = m.motion.standing(&m.rig, 1.0);
        (0..pose.len())
            .map(|b| t.new.0 + t.new.1 * m.rig.at(&pose, b).w_axis.truncate())
            .collect()
    }

    /// However they fall, nobody goes on twitching.
    #[test]
    fn every_fall_ends() {
        let mut late = vec![];
        for round in 0..4u32 {
            let mut w = hall(8);
            steps(&mut w, 5);
            for id in 1..=8 {
                let k = (round * 8 + id) as f32;
                w.fall(
                    id,
                    Vec3::new(
                        (k * 2.4).sin() * 7.0,
                        (k * 1.7).sin() * 3.0,
                        (k * 3.1).cos() * 7.0,
                    ),
                )
                .unwrap();
            }
            steps(&mut w, 120 * 7);
            late.extend(
                (0..8)
                    .filter(|i| !w.things[*i].rests(&w))
                    .map(|i| (round, i + 1)),
            );
        }
        assert!(late.is_empty(), "still moving: {late:?}");
    }

    #[test]
    fn bodies_fall_come_to_rest_and_get_up() {
        let mut w = hall(6);
        steps(&mut w, 30);
        let upright: Vec<_> = (1..=6).map(|id| bones(&w, id)).collect();
        for (id, push) in [
            (1, Vec3::ZERO),
            (2, Vec3::Z * 4.0),
            (3, Vec3::X * 7.0),
            (4, Vec3::new(0.0, 5.0, -9.0)),
            (5, Vec3::NEG_Z * 2.0),
            (6, Vec3::Y * 3.0),
        ] {
            w.fall(id, push).unwrap();
        }
        steps(&mut w, 1);
        for id in 1..=6 {
            let far = bones(&w, id)
                .iter()
                .zip(&upright[id as usize - 1])
                .map(|(a, b)| a.distance(*b))
                .fold(0.0, f32::max);
            assert!(far < 0.25, "{id} jumps {far} m when the fall starts");
        }
        steps(&mut w, 120 * 7);
        let l = w.things[0]
            .mover
            .as_ref()
            .unwrap()
            .rig
            .limbs
            .clone()
            .unwrap();
        let mut told = vec![];
        for id in 1..=6u32 {
            let (now, was) = (bones(&w, id), &upright[id as usize - 1]);
            let low = l
                .arms
                .iter()
                .chain(&l.legs)
                .flatten()
                .map(|b| now[*b].y)
                .fold(9.0, f32::min);
            told.push((id, now[l.hips], now[l.head].y, low));
            for a in l.arms.iter().chain(&l.legs) {
                for p in a.windows(2) {
                    let (new, old) = (now[p[0]].distance(now[p[1]]), was[p[0]].distance(was[p[1]]));
                    assert!(
                        (new - old).abs() < 0.04,
                        "{id}: a limb of {old} m is {new} m now"
                    );
                }
            }
        }
        for (id, hips, head, low) in &told {
            assert!(
                hips.y < 0.35 && *head < 0.6 && *low > -0.12,
                "{id} doesn't lie on the floor: hips {hips}, head {head}, lowest {low}"
            );
        }
        for t in &told {
            eprintln!("{t:?}");
        }
        let awake = (0..6).filter(|i| !w.things[*i].rests(&w)).count();
        assert_eq!(awake, 0, "they come to rest");
        for id in 1..=6 {
            let before = bones(&w, id);
            let takes = w.get_up(id).unwrap();
            assert!((0.5..3.0).contains(&takes));
            let far = bones(&w, id)
                .iter()
                .zip(&before)
                .map(|(a, b)| a.distance(*b))
                .fold(0.0, f32::max);
            assert!(far < 0.05, "{id} jumps {far} m when getting up");
        }
        steps(&mut w, 120 * 3);
        for id in 1..=6 {
            let now = bones(&w, id);
            assert!(
                !w.has_fallen(id) && now[l.head].y > 1.1,
                "{id} stands again, {}",
                now[l.head].y
            );
        }
        assert!(w.fall(100, Vec3::ZERO).unwrap_err().contains("can't fall"));
    }
}

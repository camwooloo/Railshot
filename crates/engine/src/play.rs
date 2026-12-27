//! Walking around: physics for loose objects and a player who can walk, run and jump.

use crate::assets::Library;
use crate::mesh::Mesh;
use crate::scene::{Object, Scene, Shape};
use glam::{Quat, Vec2, Vec3};
use rapier3d::control::{CharacterAutostep, CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;
use std::collections::HashMap;

/// Physics runs at a fixed rate. Frames in between are blended, so movement stays smooth at any FPS.
const STEP: f32 = 1.0 / 120.0;
const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.8;
const EYE: f32 = 1.65;
const WALK: f32 = 5.0;
const RUN: f32 = 7.8;
const GRAVITY: f32 = 17.0;
const JUMP: f32 = 6.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// x: right, y: forward.
    pub walk: Vec2,
    pub run: bool,
    pub jump: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Step(f32),
    Land(f32),
}

pub struct Play {
    world: PhysicsWorld,
    loose: Vec<Loose>,
    body: RigidBodyHandle,
    controller: KinematicCharacterController,
    spare: f32,
    /// Centre of the player's body.
    pos: Vec3,
    old_pos: Vec3,
    velocity: Vec3,
    grounded: bool,
    air_time: f32,
    jump_wish: f32,
    stride: f32,
    /// How many steps in a row something has been in the way.
    blocked: u32,
    /// Smooths the view when stepping up.
    lift: f32,
    spawn: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// True when loose objects have moved since the last time they were drawn.
    pub moved: bool,
    pub sounds: Vec<Sound>,
}

struct Loose {
    id: u32,
    body: RigidBodyHandle,
    old: (Vec3, Quat),
    new: (Vec3, Quat),
}

fn collider(o: &Object, library: &Library) -> Option<ColliderBuilder> {
    let s = o.scale();
    let h = s * 0.5;
    let hull = |shape| {
        let points: Vec<Vector> = Mesh::of(shape).vertices.iter().map(|v| Vec3::from(v.pos) * s).collect();
        ColliderBuilder::convex_hull(&points).unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z))
    };
    let round = |a: f32, b: f32| (a - b).abs() < 0.02 * a.max(b);
    Some(match o.shape {
        Shape::None => return None,
        Shape::Box => ColliderBuilder::cuboid(h.x, h.y, h.z),
        Shape::Sphere if round(s.x, s.y) && round(s.y, s.z) => ColliderBuilder::ball(h.x),
        Shape::Cylinder if round(s.x, s.z) => ColliderBuilder::cylinder(h.y, h.x),
        Shape::Model => {
            let model = &library.models[library.find(o.model.as_deref()?)?].1;
            if o.dynamic {
                ColliderBuilder::cuboid(h.x, h.y, h.z)
            } else {
                let points = model.mesh.vertices.iter().map(|v| Vec3::from(v.pos) * s).collect();
                let triangles = model.mesh.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
                ColliderBuilder::trimesh(points, triangles).unwrap_or_else(|_| ColliderBuilder::cuboid(h.x, h.y, h.z))
            }
        }
        other => hull(other),
    })
}

impl Play {
    pub fn new(scene: &Scene, library: &Library) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vec3::new(0.0, -9.81, 0.0);
        world.integration_parameters.dt = STEP;
        let mut loose = vec![];
        for o in scene.objects.iter().filter(|o| o.solid) {
            let Some(c) = collider(o, library) else { continue };
            let pose = Pose::from_parts(o.pos(), o.quat());
            if o.dynamic {
                let c = c.density(350.0).friction(0.7).restitution(0.1);
                let (body, _) = world.insert(RigidBodyBuilder::dynamic().pose(pose).angular_damping(0.4), c);
                let at = (o.pos(), o.quat());
                loose.push(Loose { id: o.id, body, old: at, new: at });
            } else {
                world.insert_collider(c.position(pose).friction(0.8), None);
            }
        }
        let spawn = Vec3::from(scene.spawn) + Vec3::Y * (HEIGHT * 0.5 + 0.02);
        let (body, _) = world.insert(
            RigidBodyBuilder::kinematic_position_based().translation(spawn),
            ColliderBuilder::capsule_y(HEIGHT * 0.5 - RADIUS, RADIUS),
        );
        world.step();
        Self {
            world,
            loose,
            body,
            controller: KinematicCharacterController {
                offset: CharacterLength::Absolute(0.02),
                autostep: Some(CharacterAutostep {
                    max_height: CharacterLength::Absolute(0.45),
                    min_width: CharacterLength::Absolute(0.2),
                    include_dynamic_bodies: false,
                }),
                snap_to_ground: Some(CharacterLength::Absolute(0.25)),
                ..Default::default()
            },
            spare: 0.0,
            pos: spawn,
            old_pos: spawn,
            velocity: Vec3::ZERO,
            grounded: true,
            air_time: 0.0,
            jump_wish: 0.0,
            stride: 0.0,
            blocked: 0,
            lift: 0.0,
            spawn,
            yaw: scene.spawn_yaw.to_radians(),
            pitch: 0.0,
            moved: false,
            sounds: vec![],
        }
    }

    /// Start again from a changed scene without moving the player.
    pub fn rebuild(&mut self, scene: &Scene, library: &Library) {
        let mut new = Play::new(scene, library);
        (new.pos, new.old_pos, new.velocity) = (self.pos, self.pos, self.velocity);
        (new.yaw, new.pitch, new.moved) = (self.yaw, self.pitch, true);
        *self = new;
    }

    pub fn look(&mut self, right: f32, down: f32) {
        self.yaw = (self.yaw - right).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - down).clamp(-1.55, 1.55);
    }

    pub fn place(&mut self, feet: Vec3) {
        self.pos = feet + Vec3::Y * (HEIGHT * 0.5 + 0.02);
        self.old_pos = self.pos;
        self.velocity = Vec3::ZERO;
    }

    pub fn feet(&self) -> Vec3 {
        self.pos - Vec3::Y * (HEIGHT * 0.5)
    }
    pub fn grounded(&self) -> bool {
        self.grounded
    }
    pub fn speed(&self) -> f32 {
        Vec2::new(self.velocity.x, self.velocity.z).length()
    }

    pub fn update(&mut self, dt: f32, input: Input) {
        if input.jump {
            self.jump_wish = 0.12;
        }
        // After a long hitch, slow down rather than try to catch up.
        self.spare = (self.spare + dt).min(STEP * 12.0);
        while self.spare >= STEP {
            self.spare -= STEP;
            self.step(input);
        }
    }

    fn step(&mut self, input: Input) {
        self.old_pos = self.pos;
        let turn = Quat::from_rotation_y(self.yaw);
        let wish = turn * Vec3::new(input.walk.x, 0.0, -input.walk.y).clamp_length_max(1.0) * if input.run { RUN } else { WALK };
        // Quick to start and stop on the ground, gentler in the air.
        let grip = 1.0 - (-STEP * if self.grounded { 14.0 } else { 2.5 }).exp();
        self.velocity.x += (wish.x - self.velocity.x) * grip;
        self.velocity.z += (wish.z - self.velocity.z) * grip;
        self.jump_wish -= STEP;
        if self.jump_wish > 0.0 && self.air_time < 0.1 {
            (self.velocity.y, self.jump_wish, self.air_time) = (JUMP, 0.0, 1.0);
            self.grounded = false;
        }
        // Standing on something, the snap to the ground below does the work of gravity.
        if !self.grounded {
            self.velocity.y -= GRAVITY * STEP;
        }
        let rising = self.velocity.y > 0.0;

        let capsule = rapier3d::parry::shape::Capsule::new_y(HEIGHT * 0.5 - RADIUS, RADIUS);
        let pose = Pose::from_parts(self.pos, Quat::IDENTITY);
        let filter = QueryFilter::default().exclude_rigid_body(self.body);
        let controller =
            KinematicCharacterController { snap_to_ground: self.controller.snap_to_ground.filter(|_| !rising), ..self.controller };
        let mut hits: Vec<CharacterCollision> = vec![];
        let queries = self.world.query_pipeline_with_filter(filter);
        let done = controller.move_shape(STEP, &queries, &capsule, &pose, self.velocity * STEP, |c| hits.push(c));
        if !hits.is_empty() && !self.loose.is_empty() {
            let w = &mut self.world;
            let mut queries = w.broad_phase.as_query_pipeline_mut(
                w.narrow_phase.query_dispatcher(),
                &mut w.bodies,
                &mut w.colliders,
                QueryFilter::default().exclude_rigid_body(self.body),
            );
            controller.solve_character_collision_impulses(STEP, &mut queries, &capsule, 80.0, &hits);
        }
        let moved = done.translation;
        self.pos += moved;
        let climbed = moved.y - self.velocity.y.max(0.0) * STEP;
        if done.grounded && !rising && climbed.abs() > 0.01 {
            self.lift -= climbed;
        }
        self.lift *= (-STEP * 16.0).exp();

        let was = self.grounded;
        self.grounded = done.grounded && !rising;
        if self.grounded {
            if !was && self.velocity.y < -2.5 {
                self.sounds.push(Sound::Land((-self.velocity.y / 9.0).min(1.0)));
            }
            (self.velocity.y, self.air_time) = (0.0, 0.0);
            self.stride += Vec2::new(moved.x, moved.z).length();
            if self.stride > if input.run { 2.5 } else { 1.9 } {
                self.stride = 0.0;
                self.sounds.push(Sound::Step(if input.run { 1.0 } else { 0.7 }));
            }
        } else {
            self.air_time += STEP;
            if rising && moved.y < self.velocity.y * STEP * 0.2 {
                self.velocity.y = 0.0; // Hit the ceiling.
            }
        }
        // Lose speed that a wall has stopped.
        let real = moved / STEP;
        let blocked = Vec2::new(real.x, real.z).length() < self.speed() * 0.5;
        self.blocked = if blocked { self.blocked + 1 } else { 0 };
        if self.blocked > 4 {
            (self.velocity.x, self.velocity.z) = (real.x, real.z);
        }
        if self.pos.y < -40.0 {
            (self.pos, self.old_pos, self.velocity) = (self.spawn, self.spawn, Vec3::ZERO);
        }

        if let Some(b) = self.world.bodies.get_mut(self.body) {
            b.set_next_kinematic_translation(self.pos);
        }
        self.world.step();
        for l in &mut self.loose {
            l.old = l.new;
            let b = &self.world.bodies[l.body];
            if !b.is_sleeping() || l.old != l.new {
                l.new = (b.translation(), *b.rotation());
            }
            self.moved |= l.new.0.distance_squared(l.old.0) > 1e-10 || l.new.1.dot(l.old.1).abs() < 0.999_999_9;
        }
    }

    /// Where the player's eye is right now.
    pub fn eye(&self) -> Vec3 {
        let t = self.spare / STEP;
        self.old_pos.lerp(self.pos, t) + Vec3::Y * (EYE - HEIGHT * 0.5 + self.lift)
    }
    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }
    /// Places of loose objects, by object id.
    pub fn poses(&self) -> HashMap<u32, (Vec3, Quat)> {
        let t = self.spare / STEP;
        self.loose.iter().map(|l| (l.id, (l.old.0.lerp(l.new.0, t), l.old.1.slerp(l.new.1, t)))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::default_room;

    fn run(p: &mut Play, seconds: f32, input: Input) {
        for _ in 0..(seconds * 240.0) as usize {
            p.update(1.0 / 240.0, input);
        }
    }

    #[test]
    fn walks_and_is_stopped_by_walls() {
        let mut p = Play::new(&default_room(), &Library::default());
        run(&mut p, 0.5, Input::default());
        assert!(p.grounded() && p.feet().y.abs() < 0.1, "stands on the floor: {:?}", p.feet());
        let start = p.feet();
        run(&mut p, 1.0, Input { walk: Vec2::X, ..Default::default() });
        let went = p.feet().x - start.x;
        assert!((4.0..5.2).contains(&went), "walked {went} m in a second");
        run(&mut p, 4.0, Input { walk: Vec2::X, run: true, ..Default::default() });
        assert!(p.feet().x < 7.0, "went through the wall: {:?}", p.feet());
    }

    #[test]
    fn jumps_and_climbs_steps() {
        let mut p = Play::new(&default_room(), &Library::default());
        run(&mut p, 0.3, Input::default());
        p.update(STEP, Input { jump: true, ..Default::default() });
        let mut top = 0.0f32;
        for _ in 0..60 {
            p.update(STEP, Input::default());
            top = top.max(p.feet().y);
        }
        assert!((0.8..1.4).contains(&top), "jumped {top} m");
        p.place(Vec3::new(-5.4, 0.05, 4.8));
        p.yaw = std::f32::consts::PI; // Towards the steps, which rise to the south.
        run(&mut p, 1.0, Input { walk: Vec2::Y, ..Default::default() });
        assert!(p.feet().y > 0.7, "climbed to {:?}", p.feet());
    }

    #[test]
    fn loose_things_come_to_rest() {
        let mut p = Play::new(&default_room(), &Library::default());
        run(&mut p, 6.0, Input::default());
        p.moved = false;
        run(&mut p, 0.5, Input::default());
        assert!(!p.moved, "something keeps moving, which would redraw shadows for ever");
    }
}

//! Players and cameras to choose from. Which one a scene uses is a setting of the scene.

use crate::render::View;
use crate::scene::{PlayerKind, PlayerSettings, Scene};
use crate::world::{PLAYER, STEP, Sound, World};
use glam::{Quat, Vec2, Vec3};
use rapier3d::control::{CharacterAutostep, CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::{ColliderBuilder, Pose, QueryFilter, RigidBodyBuilder, RigidBodyHandle};

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// x: right, y: forward.
    pub walk: Vec2,
    pub run: bool,
    pub jump: bool,
}

pub struct Player {
    pub settings: PlayerSettings,
    /// Nothing in scenes without a player.
    body: Option<RigidBodyHandle>,
    controller: KinematicCharacterController,
    radius: f32,
    /// Centre of the player's body.
    pos: Vec3,
    old_pos: Vec3,
    pub velocity: Vec3,
    grounded: bool,
    air_time: f32,
    jump_wish: f32,
    stride: f32,
    /// How many steps in a row something has been in the way.
    blocked: u32,
    /// Smooths the view when stepping up.
    lift: f32,
    spawn: Vec3,
    /// Where the camera looks.
    pub yaw: f32,
    pub pitch: f32,
    /// Where the body faces.
    pub facing: f32,
    old_facing: f32,
    /// Scripts can stop the player from moving, for example in a menu.
    pub enabled: bool,
}

fn short_way(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Player {
    pub fn new(world: &mut World, scene: &Scene) -> Self {
        let settings = scene.player.clone();
        let (height, exists) = (settings.height, settings.kind != PlayerKind::None);
        let radius = (height * 0.195).min(height * 0.49);
        let spawn = Vec3::from(scene.spawn) + Vec3::Y * (height * 0.5 + 0.02);
        let body = exists.then(|| {
            let shape = ColliderBuilder::capsule_y(height * 0.5 - radius, radius).user_data(PLAYER);
            world.physics.insert(RigidBodyBuilder::kinematic_position_based().translation(spawn), shape).0
        });
        let size = height / 1.8;
        let yaw = scene.spawn_yaw.to_radians();
        Self {
            body,
            controller: KinematicCharacterController {
                offset: CharacterLength::Absolute(0.02),
                autostep: Some(CharacterAutostep {
                    max_height: CharacterLength::Absolute(0.45 * size),
                    min_width: CharacterLength::Absolute(0.2 * size),
                    include_dynamic_bodies: false,
                }),
                snap_to_ground: Some(CharacterLength::Absolute(0.25 * size)),
                ..Default::default()
            },
            radius,
            pos: spawn,
            old_pos: spawn,
            velocity: Vec3::ZERO,
            grounded: exists,
            air_time: 0.0,
            jump_wish: 0.0,
            stride: 0.0,
            blocked: 0,
            lift: 0.0,
            spawn,
            yaw,
            pitch: if settings.kind == PlayerKind::ThirdPerson { -0.22 } else { 0.0 },
            facing: yaw,
            old_facing: yaw,
            enabled: true,
            settings,
        }
    }

    pub fn exists(&self) -> bool {
        self.body.is_some()
    }
    /// Whether the player's own body is in the picture.
    pub fn seen(&self) -> bool {
        self.exists() && self.settings.kind != PlayerKind::FirstPerson
    }

    /// Take over place and direction from an earlier player, after the scene has changed.
    pub fn resume(&mut self, old: &Player) {
        if self.settings.kind == old.settings.kind && self.settings.height == old.settings.height {
            (self.pos, self.old_pos, self.velocity) = (old.pos, old.pos, old.velocity);
            (self.yaw, self.pitch, self.facing, self.old_facing) = (old.yaw, old.pitch, old.facing, old.facing);
        }
    }

    pub fn look(&mut self, right: f32, down: f32) {
        if self.settings.kind.mouse_look() && self.enabled {
            self.turn(self.yaw - right, self.pitch - down);
        }
    }
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        self.yaw = yaw.rem_euclid(std::f32::consts::TAU);
        self.pitch = pitch.clamp(-1.55, 1.55);
    }

    pub fn place(&mut self, feet: Vec3) {
        self.pos = feet + Vec3::Y * (self.settings.height * 0.5 + 0.02);
        self.old_pos = self.pos;
        self.velocity = Vec3::ZERO;
    }

    pub fn feet(&self) -> Vec3 {
        self.pos - Vec3::Y * (self.settings.height * 0.5)
    }
    pub fn grounded(&self) -> bool {
        self.grounded
    }
    pub fn speed(&self) -> f32 {
        Vec2::new(self.velocity.x, self.velocity.z).length()
    }
    pub fn jump(&mut self) {
        self.jump_wish = 0.12;
    }

    /// Send the player flying, for jump pads and the like.
    pub fn launch(&mut self, velocity: Vec3) {
        self.velocity = velocity;
        if velocity.y > 0.0 {
            (self.grounded, self.air_time) = (false, 1.0);
        }
    }

    pub fn step(&mut self, world: &mut World, mut input: Input) {
        self.old_pos = self.pos;
        self.old_facing = self.facing;
        let Some(body) = self.body else { return };
        if !self.enabled {
            input = Input::default();
        }
        let s = &self.settings;
        let (turn, walk) = match s.kind {
            PlayerKind::SideView => (0.0, Vec2::new(input.walk.x, 0.0)),
            _ => (self.yaw, input.walk),
        };
        let speed = if input.run { s.run_speed } else { s.walk_speed };
        let wish = Quat::from_rotation_y(turn) * Vec3::new(walk.x, 0.0, -walk.y).clamp_length_max(1.0) * speed;
        // Quick to start and stop on the ground, gentler in the air.
        let grip = 1.0 - (-STEP * if self.grounded { 14.0 } else { 2.5 }).exp();
        self.velocity.x += (wish.x - self.velocity.x) * grip;
        self.velocity.z += (wish.z - self.velocity.z) * grip;
        match s.kind {
            PlayerKind::FirstPerson => self.facing = self.yaw,
            _ if wish.length_squared() > 0.01 => {
                let to = (-wish.x).atan2(-wish.z);
                self.facing += short_way(self.facing, to) * (1.0 - (-STEP * 14.0).exp());
            }
            _ => {}
        }
        self.jump_wish -= STEP;
        if self.jump_wish > 0.0 && self.air_time < 0.1 && s.jump_height > 0.0 {
            (self.velocity.y, self.jump_wish, self.air_time) = ((2.0 * s.gravity * s.jump_height).sqrt(), 0.0, 1.0);
            self.grounded = false;
        }
        // Standing on something, the snap to the ground below does the work of gravity.
        if !self.grounded {
            self.velocity.y -= s.gravity * STEP;
        }
        let rising = self.velocity.y > 0.0;

        // Lifts and moving floors take the player along.
        let mut carried = Vec3::ZERO;
        if self.grounded && world.moving {
            let below = world.ray(self.pos, Vec3::NEG_Y, s.height * 0.5 + 0.3, |d| d == PLAYER);
            if let Some(i) = below.and_then(|h| h.object).and_then(|id| world.at(id)) {
                let t = &world.things[i];
                if t.body.is_none() {
                    carried = t.new.0 - t.old.0;
                }
            }
        }

        let capsule = rapier3d::parry::shape::Capsule::new_y(s.height * 0.5 - self.radius, self.radius);
        let pose = Pose::from_parts(self.pos + carried, Quat::IDENTITY);
        let filter = QueryFilter::default().exclude_rigid_body(body);
        let controller =
            KinematicCharacterController { snap_to_ground: self.controller.snap_to_ground.filter(|_| !rising), ..self.controller };
        let mut hits: Vec<CharacterCollision> = vec![];
        let queries = world.physics.query_pipeline_with_filter(filter);
        let done = controller.move_shape(STEP, &queries, &capsule, &pose, self.velocity * STEP, |c| hits.push(c));
        if !hits.is_empty() && !world.physics.bodies.is_empty() {
            let w = &mut world.physics;
            let mut queries =
                w.broad_phase.as_query_pipeline_mut(w.narrow_phase.query_dispatcher(), &mut w.bodies, &mut w.colliders, filter);
            controller.solve_character_collision_impulses(STEP, &mut queries, &capsule, 80.0, &hits);
        }
        let mut moved = done.translation;
        if s.kind == PlayerKind::SideView {
            moved.z = self.spawn.z - self.pos.z;
        }
        self.pos += carried + moved;
        let climbed = moved.y - self.velocity.y.max(0.0) * STEP;
        if done.grounded && !rising && climbed.abs() > 0.01 {
            self.lift -= climbed;
        }
        self.lift *= (-STEP * 16.0).exp();

        let was = self.grounded;
        self.grounded = done.grounded && !rising;
        if self.grounded {
            if !was && self.velocity.y < -2.5 {
                world.sounds.push(Sound::Land((-self.velocity.y / 9.0).min(1.0)));
            }
            (self.velocity.y, self.air_time) = (0.0, 0.0);
            self.stride += Vec2::new(moved.x, moved.z).length();
            if self.stride > if input.run { 2.5 } else { 1.9 } {
                self.stride = 0.0;
                world.sounds.push(Sound::Step(if input.run { 1.0 } else { 0.7 }));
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
        if let Some(b) = world.physics.bodies.get_mut(body) {
            b.set_next_kinematic_translation(self.pos);
        }
        if self.seen() {
            world.moving |= self.pos.distance_squared(self.old_pos) > 1e-10 || (self.facing - self.old_facing).abs() > 1e-5;
        }
    }

    fn centre(&self, t: f32) -> Vec3 {
        self.old_pos.lerp(self.pos, t) + Vec3::Y * self.lift
    }

    /// The middle and direction of the body, for drawing it.
    pub fn body(&self, t: f32) -> (Vec3, Quat) {
        let facing = self.old_facing + (self.facing - self.old_facing) * t;
        (self.centre(t), Quat::from_rotation_y(facing))
    }
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// What the player sees. `t` goes from the last step (0) to this one (1).
    pub fn view(&self, world: &World, t: f32) -> View {
        let s = &self.settings;
        let eyes = self.centre(t) + Vec3::Y * (s.height * 0.4167);
        let look = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch);
        let (eye, rot) = match s.kind {
            PlayerKind::FirstPerson | PlayerKind::None => (eyes, look),
            PlayerKind::ThirdPerson => {
                let shoulder = eyes + Quat::from_rotation_y(self.yaw) * Vec3::X * (0.22 * s.height);
                let back = look * Vec3::Z;
                // Come closer when a wall is in the way.
                let free = world.ray(shoulder, back, s.camera_distance + 0.3, |d| {
                    d == PLAYER || u32::try_from(d).ok().and_then(|id| world.object(id)).is_some_and(|o| o.dynamic)
                });
                let far = free.map_or(s.camera_distance, |h| (h.distance - 0.3).max(0.2));
                (shoulder + back * far, look)
            }
            PlayerKind::TopDown => {
                let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-s.camera_tilt.to_radians().min(1.5707));
                (self.centre(t) + rot * Vec3::Z * s.camera_distance, rot)
            }
            PlayerKind::SideView => (self.centre(t) + Vec3::new(0.0, s.height * 0.5, s.camera_distance), Quat::from_rotation_x(-0.06)),
        };
        View { eye, rot, fov: s.fov.to_radians() }
    }
}

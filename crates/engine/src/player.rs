//! Players and cameras to choose from. Which one a scene uses is a setting of the scene.

pub use agile::{Act, Leap};

mod agile;

use crate::render::View;
use crate::scene::{PlayerKind, PlayerSettings, Scene};
use crate::world::{PLAYER, STEP, Sound, World};
use glam::{Quat, Vec2, Vec3};
use rapier3d::control::{CharacterAutostep, CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::{ColliderBuilder, Pose as Place, QueryFilter, RigidBodyBuilder, RigidBodyHandle};

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// x: right, y: forward.
    pub walk: Vec2,
    pub run: bool,
    pub jump: bool,
    /// The jump key is not held any more, which makes a short jump.
    pub let_go: bool,
    /// The jump key is held, which climbs over ledges.
    pub hold: bool,
    /// Only for players with fast movement.
    pub crouch: bool,
    /// The dash key was pressed.
    pub dash: bool,
}

/// Small movements of the camera that make walking, running and landing feel right.
#[derive(Clone, Copy, Debug, Default)]
struct Feel {
    /// Where a camera behind or above the player has got to. It follows them softly.
    follow: Vec3,
    /// How far such a camera is away, when walls push it closer.
    far: f32,
    /// To the right and up, in metres.
    sway: Vec2,
    dip: f32,
    lean: f32,
    /// Degrees added to the field of view.
    wide: f32,
    shake: f32,
    /// The walking figure. Two steps are one full turn of `cycle`.
    cycle: f32,
    /// From standing (0) over walking (1) to running (more).
    swing: f32,
    air: f32,
    rise: f32,
    /// Where the head turns, compared with the body.
    head: f32,
    /// How far the camera and the figure are down, from standing (0) to crouching (1).
    low: f32,
    /// The view tilts to the side, in radians.
    roll: f32,
    /// The body leans to the side, away from a wall it runs along.
    aside: f32,
}

/// What the walking figure does right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub cycle: f32,
    pub swing: f32,
    pub air: f32,
    /// Up or down in the air, from 1 to -1.
    pub rise: f32,
    pub head: f32,
    /// How far the knees give way after landing.
    pub dip: f32,
    /// What an agile player does, and how low they are.
    pub act: Act,
    pub low: f32,
}

impl Feel {
    fn blend(&self, to: &Feel, t: f32) -> Feel {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Feel {
            follow: self.follow.lerp(to.follow, t),
            far: f(self.far, to.far),
            sway: self.sway.lerp(to.sway, t),
            dip: f(self.dip, to.dip),
            lean: f(self.lean, to.lean),
            wide: f(self.wide, to.wide),
            shake: f(self.shake, to.shake),
            cycle: f(self.cycle, to.cycle),
            swing: f(self.swing, to.swing),
            air: f(self.air, to.air),
            rise: f(self.rise, to.rise),
            head: f(self.head, to.head),
            low: f(self.low, to.low),
            roll: f(self.roll, to.roll),
            aside: f(self.aside, to.aside),
        }
    }
}

/// Part of the way to a goal in one step. Higher is quicker.
fn soon(rate: f32) -> f32 {
    1.0 - (-STEP * rate).exp()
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
    /// Whether the body looks where the view does, however it walks. Scripts turn it on while somebody aims.
    pub strafes: bool,
    old_facing: f32,
    old_feel: Feel,
    feel: Feel,
    dip_speed: f32,
    /// Which foot is next, and how much the view bobs right now.
    left_foot: bool,
    bobbing: f32,
    /// How often the player has jumped since they last stood.
    jumped: u32,
    /// This is a jump, and not a fall or a throw, so it can be cut short.
    jumping: bool,
    clock: f32,
    moves: agile::State,
    /// The shape that others bump into is the small one.
    shrunk: bool,
    /// Scripts can stop the player from moving, for example in a menu.
    pub enabled: bool,
    /// How fast they walk and run, as a share of the settings.
    pub pace: f32,
    /// Nobody sees the figure, such as while it waits to be back.
    pub hidden: bool,
    /// Below this height the player comes back to the start.
    pub lowest: f32,
    /// The camera stands right behind the player and not at the shoulder.
    pub centred: bool,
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
            let shape = ColliderBuilder::capsule_y(height * 0.5 - radius, radius).user_data(PLAYER).collision_groups(crate::limp::not_in_the_way());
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
            strafes: false,
            old_facing: yaw,
            enabled: true,
            pace: 1.0,
            hidden: false,
            lowest: scene.roblox.as_ref().map_or(-40.0, |r| r.lowest / crate::roblox::STUDS - 40.0),
            centred: scene.roblox.is_some(),
            old_feel: Feel { follow: spawn, far: settings.camera_distance, ..Default::default() },
            feel: Feel { follow: spawn, far: settings.camera_distance, ..Default::default() },
            dip_speed: 0.0,
            left_foot: false,
            bobbing: 0.0,
            jumped: 0,
            jumping: false,
            clock: 0.0,
            moves: agile::State::new(settings.agile.as_ref().map_or(0.0, |a| a.stamina)),
            shrunk: false,
            settings,
        }
    }

    pub fn exists(&self) -> bool {
        self.body.is_some()
    }
    /// Whether the player's own body is in the picture.
    pub fn seen(&self) -> bool {
        self.exists() && !self.hidden && self.settings.kind != PlayerKind::FirstPerson
    }

    /// Take over place and direction from an earlier player, after the scene has changed.
    pub fn resume(&mut self, old: &Player) {
        if self.settings.kind == old.settings.kind && self.settings.height == old.settings.height {
            (self.pos, self.old_pos, self.velocity) = (old.pos, old.pos, old.velocity);
            (self.yaw, self.pitch, self.facing, self.old_facing) = (old.yaw, old.pitch, old.facing, old.facing);
            (self.feel, self.old_feel) = (old.feel, old.feel);
            self.moves.low = old.moves.low;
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

    /// Turn the body, the short way round.
    pub fn face(&mut self, yaw: f32) {
        self.facing += short_way(self.facing, yaw);
    }

    pub fn place(&mut self, feet: Vec3) {
        self.pos = feet + Vec3::Y * (self.settings.height * 0.5 + 0.02);
        self.old_pos = self.pos;
        self.velocity = Vec3::ZERO;
        self.stop_moves();
        self.jump_camera();
    }
    /// Stand again at the place of the own body, without a jump of the camera.
    pub fn get_up(&mut self, feet: Vec3, ahead: Vec3) {
        self.pos = feet + Vec3::Y * (self.settings.height * 0.5 + 0.02);
        self.facing = (-ahead.x).atan2(-ahead.z);
        (self.old_pos, self.old_facing, self.velocity) = (self.pos, self.facing, Vec3::ZERO);
    }
    /// Go along with the own body after it has fallen. The camera follows softly.
    pub fn carry(&mut self, world: &mut World, to: Vec3) {
        (self.old_pos, self.old_facing) = (self.pos, self.facing);
        (self.pos, self.velocity, self.grounded, self.air_time) = (to, Vec3::ZERO, true, 0.0);
        self.stop_moves();
        self.move_camera(world, false);
        if let Some(b) = self.body.and_then(|b| world.physics.bodies.get_mut(b)) {
            b.set_next_kinematic_translation(to);
        }
    }
    /// Carry on from a saved game, exactly where it was and as fast.
    pub fn go_on(&mut self, feet: Vec3, velocity: Vec3) {
        self.place(feet - Vec3::Y * 0.02);
        if velocity.is_finite() {
            self.velocity = velocity;
        }
        (self.facing, self.old_facing) = (self.yaw, self.yaw);
    }
    /// The camera is there at once, without a flight from the old place.
    fn jump_camera(&mut self) {
        self.feel.follow = self.pos;
        self.old_feel.follow = self.pos;
    }

    /// Shake the view, from 0.1 for a bump to 1 for an explosion.
    pub fn shake(&mut self, strength: f32) {
        self.feel.shake = self.feel.shake.max(strength);
    }
    /// How the view is turned by shaking right now.
    pub fn shaking(&self, t: f32) -> Quat {
        let k = self.old_feel.shake + (self.feel.shake - self.old_feel.shake) * t;
        if k < 0.002 {
            return Quat::IDENTITY;
        }
        let c = self.clock + STEP * t;
        let wave = |a: f32, b: f32| ((c * a).sin() + 0.6 * (c * b + a).sin()) * k.min(1.5) * 0.022;
        Quat::from_euler(glam::EulerRot::YXZ, wave(61.0, 97.0), wave(71.0, 113.0), wave(53.0, 83.0) * 0.8)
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
        self.stop_moves();
        if velocity.y > 0.0 {
            (self.grounded, self.air_time, self.jumping) = (false, 1.0, false);
        }
    }

    fn sound(&self, world: &mut World, what: &str, volume: f32) {
        if world.scene.sound.movement {
            let name = if what == "jump" { what.into() } else { format!("{what}/{}", world.ground(self.pos, self.settings.height * 0.5 + 0.6)) };
            // Small players have lighter steps.
            let pitch = (1.8 / self.settings.height).powf(0.3).clamp(0.6, 1.6);
            world.play(Sound { pitch, ..Sound::once(name, volume, self.feet()) });
        }
    }

    /// Move the speed towards what the player wants.
    fn steer(&mut self, wish: Vec3, top: f32) {
        let now = Vec3::new(self.velocity.x, 0.0, self.velocity.z);
        let (still, change) = (wish.length_squared() < 0.01, wish - now);
        let rate = if self.grounded {
            // To full speed in about a tenth of a second, and quicker still to stop or turn around.
            top * if still { 11.0 } else if now.dot(wish) < 0.0 { 15.0 } else { 9.5 }
        } else {
            // In the air a player keeps their speed, and also what a jump pad has given them.
            let fast = now.length() > wish.length() + 0.5;
            top * 9.5 * self.settings.air_control * if still { 0.25 } else if fast && now.dot(wish) > 0.0 { 0.3 } else { 1.0 }
        };
        // The last bit is softer, so that speed doesn't change with a jerk.
        let step = change.clamp_length_max(rate * STEP).lerp(change * soon(22.0), if self.grounded { 0.35 } else { 0.0 });
        self.velocity += step;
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
        let agile = self.agile();
        let speed = self.pace * if input.run { s.run_speed } else { s.walk_speed };
        let wish = Quat::from_rotation_y(turn) * Vec3::new(walk.x, 0.0, -walk.y).clamp_length_max(1.0) * speed;
        let led = (agile.is_some() || self.act() == Act::Ride) && self.led(world, &input);
        match &agile {
            _ if led => {}
            Some(a) => self.quick(world, a, &input, if self.act() == Act::Crouch { wish * (a.crouch_speed / speed.max(0.1)).min(1.0) } else { wish }),
            None => self.steer(wish, speed.max(1.0)),
        }
        let s = &self.settings;
        match s.kind {
            PlayerKind::FirstPerson => self.facing = self.yaw,
            _ if matches!(self.moves.act, Act::Dash | Act::AirDash | Act::Slide | Act::Ride | Act::Climb | Act::Run | Act::Roll | Act::Grapple) => {
                // Along with the movement, and not where somebody would like to walk.
                if self.speed() > 0.5 {
                    self.facing += short_way(self.facing, (-self.velocity.x).atan2(-self.velocity.z)) * soon(18.0);
                }
            }
            _ if self.strafes => self.facing += short_way(self.facing, self.yaw) * (1.0 - (-STEP * 18.0).exp()),
            _ if wish.length_squared() > 0.01 => {
                let to = (-wish.x).atan2(-wish.z);
                self.facing += short_way(self.facing, to) * (1.0 - (-STEP * 14.0).exp());
            }
            _ => {}
        }
        if agile.is_none() {
            self.jump_wish -= STEP;
        }
        // Just after walking off an edge a jump still counts, and one just before landing is kept.
        let first = self.air_time < 0.1;
        if agile.is_none() && self.jump_wish > 0.0 && s.jump_height > 0.0 && s.jumps > 0 && (first || self.jumped.max(1) < s.jumps) {
            self.jumped = if first { 1 } else { self.jumped.max(1) + 1 };
            self.moves.leaps(if first { Leap::Ground } else { Leap::Air });
            (self.velocity.y, self.jump_wish, self.air_time) = ((2.0 * s.gravity * s.jump_height).sqrt(), 0.0, 1.0);
            (self.grounded, self.jumping) = (false, true);
            self.dip_speed -= 0.35;
            self.sound(world, "jump", 0.5);
        }
        let s = &self.settings;
        // Standing on something, the snap to the ground below does the work of gravity.
        if !self.grounded && !led {
            // Falling is quicker than rising, and letting go of the key makes a small jump.
            let plain = agile.is_none() && self.jumping;
            let short = plain && input.let_go && self.velocity.y > 0.0;
            let light = match self.moves.act {
                Act::AirDash => 0.25,
                // These say themselves how fast the player falls.
                Act::Run | Act::Glide | Act::Grapple => 0.0,
                _ => 1.0,
            };
            self.velocity.y -= s.gravity * STEP * light * if short { 2.6 } else if plain && self.velocity.y < 0.0 { 1.3 } else { 1.0 };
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

        let (half, down) = self.shape(self.moves.low);
        let capsule = rapier3d::parry::shape::Capsule::new_y(half, self.radius);
        let pose = Place::from_parts(self.pos + carried - Vec3::Y * down, Quat::IDENTITY);
        let filter = QueryFilter::default().exclude_rigid_body(body).groups(crate::limp::not_in_the_way());
        // Whoever runs along a wall doesn't come to stand on what sticks out of it.
        let wall = self.moves.act == Act::Run;
        let controller = KinematicCharacterController {
            snap_to_ground: self.controller.snap_to_ground.filter(|_| !rising && !wall),
            autostep: self.controller.autostep.filter(|_| !wall),
            ..self.controller
        };
        let mut hits: Vec<CharacterCollision> = vec![];
        let queries = world.physics.query_pipeline_with_filter(filter);
        // A cable or a ledge has already brought the player on.
        let go = if led { Vec3::ZERO } else { (self.velocity - Vec3::Y * if self.grounded { self.moves.sinks } else { 0.0 }) * STEP };
        let done = controller.move_shape(STEP, &queries, &capsule, &pose, go, |c| hits.push(c));
        if !hits.is_empty() && !world.physics.bodies.is_empty() {
            let w = &mut world.physics;
            let mut queries =
                w.broad_phase.as_query_pipeline_mut(w.narrow_phase.query_dispatcher(), &mut w.bodies, &mut w.colliders, filter);
            controller.solve_character_collision_impulses(STEP, &mut queries, &capsule, 80.0, &hits);
        }
        let mut moved = if led { Vec3::ZERO } else { done.translation };
        if s.kind == PlayerKind::SideView {
            moved.z = self.spawn.z - self.pos.z;
        }
        self.pos += carried + moved;
        // The land ends somewhere, and nobody should fall off it.
        if let Some(l) = &world.scene.land {
            let end = l.size() * 0.5 - 0.6;
            (self.pos.x, self.pos.z) = (self.pos.x.clamp(-end, end), self.pos.z.clamp(-end, end));
        }
        let climbed = moved.y - self.velocity.y.max(0.0) * STEP;
        if done.grounded && !rising && !led && climbed.abs() > 0.01 {
            self.lift -= climbed;
        }
        self.lift *= (-STEP * 16.0).exp();

        let was = self.grounded;
        if !led {
            self.grounded = done.grounded && !rising && !(wall && self.high(world));
        }
        if self.grounded {
            if !was && self.velocity.y < -2.5 {
                let hard = (-self.velocity.y / 9.0).min(1.6);
                self.sound(world, "land", 0.25 + 0.55 * hard.min(1.0));
                self.dip_speed -= hard * 1.5;
                self.stride = 0.0;
            }
            (self.velocity.y, self.air_time, self.jumped, self.jumping) = (0.0, 0.0, 0, false);
            if self.moves.act != Act::Slide {
                self.stride += Vec2::new(moved.x, moved.z).length();
            }
            if self.stride > self.pace() {
                (self.stride, self.left_foot) = (0.0, !self.left_foot);
                self.sound(world, "step", (0.13 + 0.03 * self.speed()).min(0.42));
            } else if self.speed() < 0.3 {
                // The first step comes soon after setting off.
                self.stride = self.pace() * 0.55;
            }
        } else {
            self.air_time += STEP;
            if rising && !led && moved.y < self.velocity.y * STEP * 0.2 {
                self.velocity.y = 0.0; // Hit the ceiling.
            }
        }
        // Lose speed that a wall has stopped.
        let real = moved / STEP;
        let blocked = !led && Vec2::new(real.x, real.z).length() < self.speed() * 0.5;
        self.blocked = if blocked { self.blocked + 1 } else { 0 };
        if self.blocked > 4 {
            (self.velocity.x, self.velocity.z) = (real.x, real.z);
        }
        if self.pos.y < self.lowest && world.scene.land.as_ref().is_none_or(|l| self.pos.y < l.bounds()[0] - 40.0) {
            (self.pos, self.old_pos, self.velocity) = (self.spawn, self.spawn, Vec3::ZERO);
            self.jump_camera();
        }
        self.move_camera(world, input.run);
        if let Some(b) = world.physics.bodies.get_mut(body) {
            b.set_next_kinematic_translation(self.pos);
            if self.shrunk != self.moves.low {
                self.shrunk = self.moves.low;
                let (half, down) = self.shape(self.shrunk);
                let c = b.colliders().first().copied();
                if let Some(c) = c.and_then(|c| world.physics.colliders.get_mut(c)) {
                    c.set_shape(rapier3d::prelude::SharedShape::capsule_y(half, self.radius));
                    c.set_position_wrt_parent(Place::from_parts(Vec3::NEG_Y * down, Quat::IDENTITY));
                }
            }
        }
        if self.seen() {
            let (a, b) = (&self.old_feel, &self.feel);
            let still = [a.swing - b.swing, a.air - b.air, a.head - b.head, a.dip - b.dip, a.low - b.low, a.aside - b.aside].iter().all(|d| d.abs() < 1e-5);
            world.moving |= !still || self.pos.distance_squared(self.old_pos) > 1e-10 || (self.facing - self.old_facing).abs() > 1e-5;
        }
    }

    /// How far one step goes. Faster players take longer steps.
    fn pace(&self) -> f32 {
        (1.15 + 0.17 * self.speed()) * (self.settings.height / 1.8).sqrt()
    }

    fn move_camera(&mut self, world: &World, run: bool) {
        self.old_feel = self.feel;
        self.clock += STEP;
        let (s, speed) = (&self.settings, self.speed());
        let size = s.height / 1.8;
        // The head is lowest when a foot comes down, and leans from one foot to the other.
        let goal = if self.grounded && self.moves.act != Act::Slide { (speed / s.walk_speed.max(0.5)).min(1.4) } else { 0.0 };
        self.bobbing += (goal - self.bobbing) * soon(9.0);
        let half = (self.stride / self.pace()).min(1.0) * std::f32::consts::PI;
        let side = if self.left_foot { -1.0 } else { 1.0 };
        let mut f = self.feel;
        let sway = Vec2::new(half.sin() * side * 0.013, (half.sin() - 0.6) * 0.026) * self.bobbing * size;
        f.sway += (sway - f.sway) * soon(26.0);
        // A spring that landing pushes down.
        self.dip_speed += (-f.dip * 210.0 - self.dip_speed * 22.0) * STEP;
        f.dip = (f.dip + self.dip_speed * STEP).clamp(-0.3, 0.12);
        let across = self.velocity.dot(Quat::from_rotation_y(self.yaw) * Vec3::X) / s.run_speed.max(1.0);
        f.lean += (across.clamp(-1.0, 1.0) * -0.011 - f.lean) * soon(9.0);
        let fast = run && s.run_speed > s.walk_speed && speed > s.walk_speed * 1.05;
        let (low, tilt) = if self.settings.agile.is_some() || self.act() != Act::None { self.bend() } else { (0.0, Vec2::ZERO) };
        f.wide += (if fast && s.agile.is_none() { 5.0 } else { 0.0 } + tilt.y - f.wide) * soon(7.0);
        f.shake *= (-STEP * 5.5).exp();
        // The figure's feet move exactly as fast as the ground.
        let step = 2.0 * self.pace();
        f.cycle += speed * STEP / step * std::f32::consts::TAU;
        if f.cycle > 100.0 * std::f32::consts::TAU {
            f.cycle -= 100.0 * std::f32::consts::TAU;
            self.old_feel.cycle -= 100.0 * std::f32::consts::TAU;
        }
        // Quite at rest in the end, so that nothing has to be drawn again.
        let near = |now: f32, goal: f32, rate: f32| if (goal - now).abs() < 1e-4 { goal } else { now + (goal - now) * soon(rate) };
        f.swing = near(f.swing, if speed > 0.2 { (speed / (5.0 * size.sqrt())).min(1.7) } else { 0.0 }, 11.0);
        f.low = near(f.low, low, 15.0);
        f.roll = near(f.roll, tilt.x, 10.0);
        f.aside = near(f.aside, self.aside(), 12.0);
        let stands = self.grounded || self.moves.act == Act::Run;
        f.air = near(f.air, if stands { 0.0 } else { 1.0 }, if stands { 18.0 } else { 9.0 });
        f.rise = near(f.rise, if self.grounded { 0.0 } else { (self.velocity.y / 5.0).clamp(-1.0, 1.0) }, 14.0);
        let aside = if s.kind == PlayerKind::ThirdPerson { short_way(self.facing, self.yaw) } else { 0.0 };
        f.head = near(f.head, if aside.abs() < 1.9 { aside.clamp(-1.0, 1.0) } else { 0.0 }, 8.0);
        if f.dip.abs() < 1e-4 && self.dip_speed.abs() < 1e-3 {
            (f.dip, self.dip_speed) = (0.0, 0.0);
        }
        // Cameras outside the player follow softly, and look a little ahead of where they go.
        let (ahead, quick, up) = match s.kind {
            PlayerKind::TopDown => (0.22, 7.0, 7.0),
            PlayerKind::SideView => (0.38, 6.5, if self.grounded { 7.0 } else { 4.0 }),
            // A dash runs ahead of the camera for a moment.
            _ if self.moves.act == Act::Dash => (0.0, 10.0, 13.0),
            _ => (0.0, 22.0, 13.0),
        };
        let mut to = self.pos + Vec3::new(self.velocity.x, 0.0, self.velocity.z) * ahead;
        if s.kind == PlayerKind::SideView {
            to.z = self.pos.z;
        }
        f.follow.x += (to.x - f.follow.x) * soon(quick);
        f.follow.z += (to.z - f.follow.z) * soon(quick);
        // A fall must never leave the picture.
        let behind = to.y - f.follow.y;
        f.follow.y += behind * soon(up * (1.0 + behind.abs()));
        if s.kind == PlayerKind::ThirdPerson {
            let far = self.free(world, self.eyes(f.follow));
            // At once when a wall comes in between, and gently back again.
            f.far = if far < f.far { far } else { f.far + (far - f.far) * soon(4.0) };
        }
        self.feel = f;
    }

    /// The point that a camera behind the player looks past.
    fn eyes(&self, centre: Vec3) -> Vec3 {
        let h = self.settings.height;
        // Fast players are seen from a little higher and further to the side, so that the way ahead is free.
        let (up, side) = if self.settings.agile.is_some() { (0.69, 0.47) } else { (0.4167, 0.22) };
        centre + Vec3::Y * (h * up) + Quat::from_rotation_y(self.yaw) * Vec3::X * if self.centred { 0.0 } else { side * h }
    }
    /// How far back a camera behind the player can go.
    fn free(&self, world: &World, from: Vec3) -> f32 {
        let far = self.settings.camera_distance;
        let back = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch) * Vec3::Z;
        // Neither loose things nor people who walk by push the camera.
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id) || world.object(id).is_some_and(|o| o.dynamic));
        world.ray(from, back, far + 0.3, skip).map_or(far, |h| (h.distance - 0.3).max(0.2))
    }

    fn centre(&self, t: f32) -> Vec3 {
        self.old_pos.lerp(self.pos, t) + Vec3::Y * self.lift
    }

    /// The middle and direction of the body, for drawing it.
    pub fn body(&self, t: f32) -> (Vec3, Quat) {
        let facing = self.old_facing + (self.facing - self.old_facing) * t;
        let (a, b) = (self.old_feel.aside, self.feel.aside);
        let turn = Quat::from_rotation_y(facing);
        (self.centre(t), if a == 0.0 && b == 0.0 { turn } else { turn * Quat::from_rotation_z(a + (b - a) * t) })
    }
    /// How the walking figure holds itself.
    pub fn pose(&self, t: f32) -> Pose {
        let f = self.old_feel.blend(&self.feel, t);
        Pose { cycle: f.cycle, swing: f.swing, air: f.air, rise: f.rise, head: f.head, dip: (-f.dip).max(0.0), act: self.moves.act, low: f.low }
    }
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// What the player sees. `t` goes from the last step (0) to this one (1).
    pub fn view(&self, world: &World, t: f32) -> View {
        let s = &self.settings;
        let m = s.camera_motion;
        let f = self.old_feel.blend(&self.feel, t);
        let look = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch);
        // With no motion at all, cameras are fixed to the player.
        let down = Vec3::Y * (f.low * s.height * 0.3);
        let follow = self.centre(t).lerp(f.follow, m.min(1.0)) - down * if s.agile.is_some() { 1.43 } else { 0.6 };
        let (eye, rot) = match s.kind {
            PlayerKind::FirstPerson | PlayerKind::None => {
                let move_by = Quat::from_rotation_y(self.yaw) * Vec3::X * f.sway.x + Vec3::Y * (f.sway.y + f.dip);
                (self.centre(t) + Vec3::Y * (s.height * 0.4167) - down + move_by * m, look * Quat::from_rotation_z((f.lean + f.roll) * m))
            }
            PlayerKind::ThirdPerson => {
                let shoulder = self.eyes(follow + Vec3::Y * f.dip * m * 0.6);
                let far = f.far.min(self.free(world, shoulder));
                (shoulder + look * Vec3::Z * far, look * Quat::from_rotation_z(f.roll * 0.5 * m))
            }
            PlayerKind::TopDown => {
                let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-s.camera_tilt.to_radians().min(1.5707));
                (follow + rot * Vec3::Z * s.camera_distance, rot)
            }
            PlayerKind::SideView => (follow + Vec3::new(0.0, s.height * 0.5, s.camera_distance), Quat::from_rotation_x(-0.06)),
        };
        View { eye, rot: rot * self.shaking(t), fov: (s.fov + f.wide * m).to_radians() }
    }
}

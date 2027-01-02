//! Fast movement: dashes, slides, jumps off walls, climbing over ledges, diving and riding along cables.
//! Only for players whose `agile` setting is on. `step` in `player.rs` asks it how fast the player goes, and then moves them as usual.

use super::{Input, Player, soon};
use crate::scene::{Agile, PlayerKind};
use crate::world::{PLAYER, STEP, World};
use glam::{Quat, Vec2, Vec3};
use rapier3d::prelude::{Pose as Place, QueryFilter, SharedShape};

/// What the player does apart from walking and jumping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Act {
    #[default]
    None,
    Dash,
    Slide,
    Crouch,
    Climb,
    /// Sliding down a wall.
    Wall,
    Ride,
    Dive,
    /// Running along a wall.
    Run,
    Roll,
    Glide,
    /// Pulled by a rope.
    Grapple,
}

impl Act {
    pub const ALL: [(Act, &str); 12] = [
        (Act::None, "none"), (Act::Dash, "dash"), (Act::Slide, "slide"), (Act::Crouch, "crouch"), (Act::Climb, "climb"), (Act::Wall, "wall"), (Act::Ride, "ride"), (Act::Dive, "dive"),
        (Act::Run, "wall_run"), (Act::Roll, "roll"), (Act::Glide, "glide"), (Act::Grapple, "grapple"),
    ];
    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|a| a.0 == self).map_or("none", |a| a.1)
    }
}

/// On the way up and over a ledge.
#[derive(Clone, Copy, Debug)]
struct Climb {
    from: Vec3,
    to: Vec3,
    way: Vec3,
    /// How fast it goes on at the top.
    speed: f32,
    time: f32,
    seconds: f32,
}

/// Along a cable.
#[derive(Clone, Copy, Debug)]
struct Ride {
    from: Vec3,
    to: Vec3,
    /// Metres from the start.
    at: f32,
    speed: f32,
    top: f32,
}

/// On a rope to a place.
#[derive(Clone, Copy, Debug)]
struct Rope {
    to: Vec3,
    speed: f32,
    time: f32,
    /// For how long nothing came nearer, because something is in the way.
    stuck: f32,
}

#[derive(Clone, Copy, Debug)]
struct Dash {
    way: Vec3,
    /// What the player had across the dash, which is not lost.
    across: Vec3,
    /// How fast they went this way already. A dash never slows anybody down.
    keep: f32,
    time: f32,
    air: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    pub act: Act,
    /// How many bars are left.
    pub stamina: f32,
    dash_wish: f32,
    dash: Option<Dash>,
    climb: Option<Climb>,
    ride: Option<Ride>,
    air_dashes: u32,
    wall_jumps: u32,
    /// The crouch button was down a step ago, and when it was last pressed in the air.
    held: bool,
    tapped: f32,
    /// The player is small: crouching, sliding, or under something low.
    pub low: bool,
    /// Seconds since the last slide began, so that nobody gets faster by starting again and again.
    since_slide: f32,
    /// Another cable can't be taken at once.
    since_ride: f32,
    diving: bool,
    rope: Option<Rope>,
    /// Seconds left of a roll, and its direction with its speed.
    roll: f32,
    rolls: Vec3,
    /// How fast the player fell a step ago.
    fell: f32,
    /// How long the player has run along this wall, and which way it looks.
    ran: f32,
    wall: Vec3,
}

impl State {
    pub fn new(stamina: f32) -> Self {
        Self { stamina, since_slide: 10.0, since_ride: 10.0, ..Default::default() }
    }
}

/// From standing to crouching.
pub const LOW: f32 = 0.58;
/// A jump in this part of a dash becomes a long one.
const DASH_JUMP_FROM: f32 = 0.3;
/// Two presses in so many seconds are one double press.
const TWICE: f32 = 0.32;
/// How long a roll takes.
const ROLL: f32 = 0.5;

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}
/// Turn a direction along the ground towards another one, by at most so many radians.
fn turned(from: Vec3, to: Vec3, most: f32) -> Vec3 {
    let (a, b) = (from.x.atan2(from.z), to.x.atan2(to.z));
    Quat::from_rotation_y(super::short_way(a, b).clamp(-most, most)) * from
}

impl Player {
    pub(super) fn agile(&self) -> Option<Agile> {
        self.settings.agile.as_deref().copied()
    }
    pub fn act(&self) -> Act {
        self.moves.act
    }
    /// Bars of stamina that are left, and how many there can be.
    pub fn stamina(&self) -> (f32, f32) {
        self.agile().map_or((0.0, 0.0), |a| (self.moves.stamina.min(a.stamina), a.stamina))
    }
    pub fn set_stamina(&mut self, bars: f32) {
        let most = self.agile().map_or(0.0, |a| a.stamina);
        self.moves.stamina = bars.clamp(0.0, most);
    }
    pub fn dash(&mut self) {
        self.moves.dash_wish = 0.14;
    }
    /// Take hold of a cable from one place to another. Returns whether the player rides now.
    pub fn ride(&mut self, from: Vec3, to: Vec3, top: f32) -> bool {
        let (long, way) = (from.distance(to), (to - from).normalize_or_zero());
        if !self.exists() || long < 1.0 || self.moves.ride.is_some() || self.moves.since_ride < 0.45 || !(0.5..=200.0).contains(&top) {
            return false;
        }
        let at = (self.hands() - from).dot(way).clamp(0.0, long);
        // Whoever comes in fast goes on fast.
        let speed = self.velocity.dot(way).clamp(top * 0.35, top);
        self.stop_moves();
        self.moves.ride = Some(Ride { from, to, at, speed, top });
        (self.moves.act, self.grounded) = (Act::Ride, false);
        true
    }
    /// Be pulled to a place by a rope, with the speed of it afterwards. Returns whether the rope holds.
    pub fn grapple(&mut self, to: Vec3, speed: f32) -> bool {
        if !self.exists() || self.agile().is_none() || !to.is_finite() || !(1.0..=200.0).contains(&speed) || self.pos.distance(to) < 1.5 {
            return false;
        }
        self.stop_moves();
        self.moves.rope = Some(Rope { to, speed, time: 0.0, stuck: 0.0 });
        self.moves.act = Act::Grapple;
        if self.grounded {
            // Off the ground first, or the feet drag along it.
            self.velocity.y = self.velocity.y.max(3.0);
            (self.grounded, self.air_time, self.jumped) = (false, 1.0, 1);
        }
        true
    }
    pub fn let_go(&mut self) {
        if self.moves.rope.take().is_some() {
            self.moves.act = Act::None;
        }
        if self.moves.ride.take().is_some() {
            (self.moves.act, self.moves.since_ride, self.air_time) = (Act::None, 0.0, 1.0);
        }
    }
    /// Where the hands are above the head.
    fn hands(&self) -> Vec3 {
        self.pos + Vec3::Y * (self.settings.height * 0.62)
    }
    /// Something else takes over, such as a script that puts the player somewhere.
    pub(super) fn stop_moves(&mut self) {
        let s = &mut self.moves;
        (s.dash, s.climb, s.ride, s.rope, s.diving, s.act) = (None, None, None, None, false, Act::None);
        (s.roll, s.fell) = (0.0, 0.0);
    }

    fn pay(&mut self, a: &Agile, bars: f32) -> bool {
        // 0 bars in the settings means that nothing costs anything.
        if a.stamina <= 0.0 {
            return true;
        }
        let enough = self.moves.stamina + 1e-3 >= bars;
        if enough {
            self.moves.stamina = (self.moves.stamina - bars).max(0.0);
        }
        enough
    }
    fn whoosh(&self, world: &mut World, pitch: f32, volume: f32) {
        if world.scene.sound.movement {
            world.play(crate::world::Sound { pitch, ..crate::world::Sound::once("whoosh", volume, self.feet()) });
        }
    }

    /// Cables and ledges lead the player along a way of their own. Returns whether they did in this step.
    pub(super) fn led(&mut self, world: &mut World, input: &Input) -> bool {
        self.moves.since_ride += STEP;
        if let Some(mut r) = self.moves.ride {
            let (long, way) = (r.from.distance(r.to), (r.to - r.from).normalize_or_zero());
            let crouch = input.crouch && !self.moves.held;
            self.moves.held = input.crouch;
            r.speed = (r.speed + r.top * 1.6 * STEP).min(r.top);
            r.at += r.speed * STEP;
            self.velocity = way * r.speed;
            let hang = r.from + way * r.at.min(long) - Vec3::Y * (self.settings.height * 0.62);
            self.pos += (hang - self.pos) * soon(20.0);
            (self.grounded, self.air_time, self.jumped) = (false, 1.0, 1);
            self.moves.ride = Some(r);
            self.moves.air_dashes = 0;
            if self.jump_wish > 0.0 {
                self.let_go();
                self.velocity.y = self.velocity.y.max(0.0) + (2.0 * self.settings.gravity * self.settings.jump_height).sqrt();
                (self.jump_wish, self.jumping) = (0.0, true);
                self.sound(world, "jump", 0.5);
            } else if crouch || r.at >= long {
                self.let_go();
            }
            return true;
        }
        if let Some(mut c) = self.moves.climb {
            c.time += STEP;
            let t = (c.time / c.seconds).min(1.0);
            // Up first, and then over the edge.
            let (up, over) = ((t / 0.72).min(1.0), ((t - 0.45) / 0.55).max(0.0));
            let up = 1.0 - (1.0 - up) * (1.0 - up);
            self.pos = Vec3::new(c.from.x + (c.to.x - c.from.x) * over, c.from.y + (c.to.y - c.from.y) * up, c.from.z + (c.to.z - c.from.z) * over);
            self.velocity = Vec3::ZERO;
            (self.grounded, self.air_time) = (false, 0.0);
            self.moves.climb = Some(c);
            if t >= 1.0 {
                (self.moves.climb, self.moves.act) = (None, Act::None);
                // Whoever crouches on the way over slides on, and a little faster.
                let speed = if input.crouch { (c.speed * 1.1).max(self.settings.run_speed * 1.25) } else { c.speed };
                self.velocity = c.way * speed;
                (self.grounded, self.jumped) = (true, 0);
                self.touch_down();
            }
            self.moves.held = input.crouch;
            return true;
        }
        false
    }

    fn touch_down(&mut self) {
        let s = &mut self.moves;
        (s.air_dashes, s.wall_jumps, s.diving, s.tapped) = (0, 0, false, 0.0);
        (s.ran, s.wall) = (0.0, Vec3::ZERO);
    }

    /// The speed for this step, with everything an agile player can do.
    pub(super) fn quick(&mut self, world: &mut World, a: &Agile, input: &Input, wish: Vec3, top: f32) {
        let press = input.crouch && !self.moves.held;
        self.moves.held = input.crouch;
        self.moves.dash_wish -= STEP;
        self.moves.tapped -= STEP;
        self.moves.since_slide += STEP;
        self.moves.stamina = (self.moves.stamina + STEP / a.stamina_back).min(a.stamina);
        if self.grounded {
            self.touch_down();
        }
        let ahead = Quat::from_rotation_y(if self.settings.kind.mouse_look() { self.yaw } else { self.facing }) * Vec3::NEG_Z;
        let to = flat(wish).normalize_or_zero();
        let fell = std::mem::replace(&mut self.moves.fell, if self.grounded { 0.0 } else { -self.velocity.y });
        if self.pulled(press) {
            self.moves.low = self.moves.low && !self.has_room(world);
            return;
        }
        if a.roll > 0.0 && self.grounded && input.crouch && fell >= a.roll {
            let way = flat(self.velocity).normalize_or(if to == Vec3::ZERO { ahead } else { to });
            // A part of the fall goes on as speed.
            let speed = (self.speed() + (fell - a.roll) * 0.25).max(self.settings.run_speed * 1.25);
            (self.moves.roll, self.moves.rolls, self.moves.dash) = (ROLL, way * speed, None);
            self.whoosh(world, 0.9, 0.35);
        }

        if self.moves.dash_wish > 0.0 && a.dash > 0.0 && self.moves.dash.is_none() {
            let air = !self.grounded;
            if (!air || (self.moves.air_dashes as f32) < a.air_dashes) && self.pay(a, 1.0) {
                let way = if to == Vec3::ZERO { ahead } else { to };
                let now = flat(self.velocity);
                let across = if air { (now - way * now.dot(way)) * 0.6 } else { Vec3::ZERO };
                self.moves.dash = Some(Dash { way, across, keep: now.dot(way).min(a.top_speed), time: 0.0, air });
                (self.moves.dash_wish, self.moves.diving) = (0.0, false);
                if air {
                    self.moves.air_dashes += 1;
                    self.velocity.y = self.velocity.y.max(0.0) * 0.25;
                }
                self.dip_speed -= if air { 0.1 } else { 0.5 };
                self.whoosh(world, if air { 1.25 } else { 1.0 }, 0.45);
            }
        }
        if let Some(mut d) = self.moves.dash {
            d.time += STEP;
            let part = d.time / a.dash_seconds;
            // Quick at first, and on average as far as the setting says. In the air a little shorter, but it ends faster.
            let share = if d.air { (1.1 - 0.2 * part) * 0.85 } else { 1.3 - 0.6 * part };
            if !d.air && to != Vec3::ZERO {
                d.way = turned(d.way, to, 1.2 * STEP);
            }
            let speed = (a.dash / a.dash_seconds * share).max(d.keep);
            let go = d.way * speed + d.across;
            (self.velocity.x, self.velocity.z) = (go.x, go.z);
            self.moves.dash = Some(d).filter(|_| part < 1.0 && (d.air || input.crouch || !self.moves.low));
        } else if self.moves.roll <= 0.0 {
            self.glide(a, wish, top);
        }
        if self.moves.roll > 0.0 && self.grounded && self.moves.dash.is_none() {
            self.moves.roll -= STEP;
            self.moves.low = true;
            if to != Vec3::ZERO {
                self.moves.rolls = turned(self.moves.rolls, to, 2.5 * STEP);
            }
            (self.velocity.x, self.velocity.z) = (self.moves.rolls.x, self.moves.rolls.z);
        } else {
            self.moves.roll = 0.0;
            self.slide_or_crouch(world, a, input, to);
        }
        if !self.grounded {
            self.in_the_air(world, a, input, press, to);
        }
        self.jump_wish -= STEP;
        if self.jump_wish > 0.0 && self.settings.jump_height > 0.0 {
            self.spring(world, a, to);
        }
        let most = a.top_speed.max(self.settings.run_speed);
        let now = flat(self.velocity).clamp_length_max(most);
        (self.velocity.x, self.velocity.z) = (now.x, now.z);
        let falling = !self.grounded;
        let s = &self.moves;
        let act = match () {
            _ if s.dash.is_some() && !(s.low && !falling) => Act::Dash,
            _ if s.roll > 0.0 && !falling => Act::Roll,
            _ if s.diving && falling => Act::Dive,
            _ if matches!(s.act, Act::Run | Act::Glide) && falling => s.act,
            _ if s.act == Act::Slide && s.low && !falling => Act::Slide,
            _ if s.act == Act::Wall && falling => Act::Wall,
            _ if s.low && !falling => Act::Crouch,
            _ => Act::None,
        };
        self.moves.act = act;
    }

    /// On a rope: ever faster towards its end, and off with that speed. Returns whether it pulls.
    fn pulled(&mut self, press: bool) -> bool {
        let Some(mut r) = self.moves.rope else { return false };
        let gap = r.to - self.pos;
        let way = gap.normalize_or_zero();
        r.time += STEP;
        r.stuck = if self.velocity.dot(way) < r.speed * 0.15 && r.time > 0.3 { r.stuck + STEP } else { 0.0 };
        self.jump_wish -= STEP;
        if self.jump_wish > 0.0 || press || gap.length() < 1.6 || r.stuck > 0.25 || r.time > 6.0 {
            let jump = self.jump_wish > 0.0;
            self.let_go();
            // A small lift at the end, so that an edge is within reach.
            self.velocity.y = (self.velocity.y * 0.7).max(if jump { (2.0 * self.settings.gravity * self.settings.jump_height).sqrt() } else { 3.5 });
            (self.jump_wish, self.jumping) = (0.0, jump);
            return false;
        }
        self.velocity += (way * r.speed - self.velocity) * soon(7.0);
        (self.moves.rope, self.moves.act, self.moves.air_dashes) = (Some(r), Act::Grapple, 0);
        true
    }

    /// Runs along a wall beside the player. Returns whether they do.
    fn run_on_wall(&mut self, world: &mut World, a: &Agile, to: Vec3) -> bool {
        if a.wall_run <= 0.0 || self.velocity.y > 4.5 || self.speed() < self.settings.walk_speed * 0.9 {
            return false;
        }
        let way = flat(self.velocity).normalize_or_zero();
        let side = way.cross(Vec3::Y);
        let Some((n, gap)) = [side, -side].into_iter().find_map(|d| self.beside(world, d)) else { return false };
        // A little away from it, or the feet catch on everything that sticks out.
        let gap = gap - self.radius - 0.1;
        // Another wall is a new run. Corners and round walls are still the same one.
        if n.dot(self.moves.wall) < 0.5 {
            self.moves.ran = 0.0;
        }
        let along = (to - n * to.dot(n)).normalize_or_zero();
        if self.moves.ran >= a.wall_run || to.dot(along) < 0.6 || way.dot(along) < 0.7 || !self.high(world) {
            return false;
        }
        (self.moves.ran, self.moves.wall) = (self.moves.ran + STEP, n);
        let go = along * self.speed().max(self.settings.run_speed) - n * (gap * 9.0).clamp(-1.2, 1.5);
        (self.velocity.x, self.velocity.z) = (go.x, go.z);
        // Up a little at first, and then down more and more.
        let goal = 1.4 - 3.4 * self.moves.ran / a.wall_run;
        self.velocity.y += (goal - self.velocity.y) * soon(12.0);
        self.moves.act = Act::Run;
        self.stride += self.speed() * STEP;
        if self.stride > self.pace() {
            (self.stride, self.left_foot) = (0.0, !self.left_foot);
            self.sound(world, "step", 0.34);
        }
        true
    }
    /// Far enough above the ground to run on a wall.
    pub(super) fn high(&self, world: &World) -> bool {
        world.ray(self.pos, Vec3::NEG_Y, self.settings.height * 0.5 + 0.45, |d| d == PLAYER).is_none()
    }

    /// Like walking, but what is faster than running fades instead of stopping short.
    fn glide(&mut self, a: &Agile, wish: Vec3, top: f32) {
        if self.moves.act == Act::Slide && self.grounded {
            return;
        }
        let now = flat(self.velocity);
        let speed = now.length();
        let to = wish.normalize_or_zero();
        if self.grounded {
            if speed <= wish.length().max(1.0) + 0.4 || now.dot(to) <= 0.0 {
                return self.steer(wish, top);
            }
            let slower = (speed - a.fade * STEP).max(wish.length());
            let go = turned(now / speed, to, 7.0 * STEP) * slower;
            (self.velocity.x, self.velocity.z) = (go.x, go.z);
        } else if to != Vec3::ZERO {
            // In the air the direction changes, and speed is only won up to that of running.
            let go = (now + to * (top * 9.5 * self.settings.air_control * STEP)).clamp_length_max(speed.max(wish.length()));
            (self.velocity.x, self.velocity.z) = (go.x, go.z);
        }
    }

    fn slide_or_crouch(&mut self, world: &mut World, a: &Agile, input: &Input, to: Vec3) {
        let sliding = self.moves.act == Act::Slide;
        if !self.grounded {
            // Small only where there is no room to stand.
            self.moves.low = self.moves.low && !self.has_room(world);
            return;
        }
        let now = flat(self.velocity);
        let speed = now.length();
        if !input.crouch {
            self.moves.low = self.moves.low && !self.has_room(world);
            if sliding {
                self.moves.act = Act::None;
            }
            return;
        }
        self.moves.low = true;
        if a.slide_from <= 0.0 {
            return;
        }
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id));
        let normal = world.ray(self.pos, Vec3::NEG_Y, self.settings.height * 0.5 + 0.5, skip).map_or(Vec3::Y, |h| h.normal);
        // Downhill along the ground, in metres a second squared.
        let down = if normal.y > 0.3 { flat(normal) * normal.y * self.settings.gravity } else { Vec3::ZERO };
        let steep = down.length() > self.settings.gravity * 0.17;
        if !sliding {
            if speed < a.slide_from && !steep {
                // Only crouching, and quickly down to that speed.
                let most = a.crouch_speed.max(speed - 22.0 * STEP);
                let go = now.clamp_length_max(most);
                (self.velocity.x, self.velocity.z) = (go.x, go.z);
                return;
            }
            self.moves.dash = None;
            if self.moves.since_slide > 1.0 && speed > 0.1 {
                let go = now * ((speed + 1.2) / speed);
                (self.velocity.x, self.velocity.z) = (go.x, go.z);
            }
            (self.moves.act, self.moves.since_slide) = (Act::Slide, 0.0);
            self.whoosh(world, 0.72, 0.3);
        }
        let mut go = flat(self.velocity) + down * STEP;
        let speed = go.length();
        if speed > 0.05 {
            let way = if to == Vec3::ZERO { go / speed } else { turned(go / speed, to, 1.9 * STEP) };
            go = way * (speed - a.slide_drag * STEP).max(0.0);
        }
        if go.length() < a.crouch_speed && !steep {
            self.moves.act = Act::Crouch;
        }
        (self.velocity.x, self.velocity.z) = (go.x, go.z);
    }

    fn in_the_air(&mut self, world: &mut World, a: &Agile, input: &Input, press: bool, to: Vec3) {
        if press {
            if self.moves.tapped > 0.0 && a.dive > 0.0 && !self.moves.diving && self.pay(a, 0.5) {
                self.moves.dash = None;
                self.moves.diving = true;
                self.velocity = flat(self.velocity) * 0.7 + Vec3::Y * self.velocity.y.min(-a.dive);
                self.whoosh(world, 0.85, 0.4);
            }
            self.moves.tapped = TWICE;
        }
        self.moves.act = Act::None;
        // Slow and soft, and it can be steered as always.
        if a.glide > 0.0 && input.hold && !self.moves.diving && self.velocity.y < -a.glide * 0.6 {
            let fast = self.velocity.y < -a.glide;
            self.velocity.y = if fast { self.velocity.y + (-a.glide - self.velocity.y) * soon(10.0) } else { (self.velocity.y - self.settings.gravity * STEP).max(-a.glide) };
            self.moves.act = Act::Glide;
        }
        if to == Vec3::ZERO {
            return;
        }
        if input.hold && a.mantle > 0.0 && self.air_time > 0.05 && self.velocity.y < 7.0 && self.climb(world, a, to) {
            return;
        }
        if !input.crouch && !self.moves.diving && self.moves.dash.is_none() && self.run_on_wall(world, a, to) {
            return;
        }
        // Whoever pushes against a wall slides down it slowly.
        if a.wall_slide > 0.0 && self.velocity.y < 0.0 && !self.moves.diving && self.wall(world, to).is_some_and(|n| n.dot(to) < -0.5) {
            self.velocity.y = self.velocity.y.max(-a.wall_slide);
            self.moves.act = Act::Wall;
        }
    }

    /// Every kind of jump: off the ground, out of a dash, off a wall, and once more in the air.
    fn spring(&mut self, world: &mut World, a: &Agile, to: Vec3) {
        let s = self.settings.clone();
        let up = |height: f32| (2.0 * s.gravity * height).sqrt();
        let first = self.grounded || self.air_time < 0.1 && !self.jumping;
        let leave = |p: &mut Self, speed: f32| {
            (p.velocity.y, p.jump_wish, p.air_time) = (speed, 0.0, 1.0);
            (p.grounded, p.jumping, p.moves.diving, p.moves.tapped) = (false, true, false, 0.0);
            p.dip_speed -= 0.35;
        };
        if first && s.jumps > 0 {
            if let Some(d) = self.moves.dash.filter(|d| !d.air) {
                let part = d.time / a.dash_seconds;
                if a.dash_jump > 0.0 && part < DASH_JUMP_FROM {
                    // A little early. It is kept until the moment comes.
                    self.jump_wish = self.jump_wish.max(STEP * 1.5);
                    return;
                }
                self.moves.dash = None;
                if a.dash_jump > 0.0 && self.pay(a, 1.0) {
                    let speed = (a.dash / a.dash_seconds * 0.82 * a.dash_jump.sqrt()).max(self.speed());
                    self.jumped = 1;
                    leave(self, up(s.jump_height * a.dash_jump));
                    (self.velocity.x, self.velocity.z) = (d.way.x * speed, d.way.z * speed);
                    self.sound(world, "jump", 0.5);
                    self.whoosh(world, 1.4, 0.4);
                    return;
                }
            }
            self.jumped = 1;
            (self.moves.act, self.moves.roll) = (Act::None, 0.0);
            leave(self, up(s.jump_height));
            self.sound(world, "jump", 0.5);
            return;
        }
        if a.wall_jump > 0.0
            && let Some(n) = self.nearest_wall(world, to)
        {
            let free = self.moves.wall_jumps == 0;
            if free || self.pay(a, 0.5) {
                // Each one in a row gets lower.
                let high = a.wall_jump * 0.7f32.powi(self.moves.wall_jumps.min(12) as i32);
                self.moves.wall_jumps += 1;
                let now = flat(self.velocity);
                let along = now - n * now.dot(n);
                let out = n * a.wall_push + along + (to - n * to.dot(n)) * (a.wall_push * 0.25);
                self.moves.dash = None;
                leave(self, up(high));
                (self.velocity.x, self.velocity.z) = (out.x, out.z);
                self.sound(world, "jump", 0.55);
                self.sound(world, "step", 0.4);
                return;
            }
        }
        if self.jumped.max(1) < s.jumps && self.pay(a, 1.0) {
            self.jumped = self.jumped.max(1) + 1;
            self.moves.dash = None;
            // The direction can be changed with it, but speed isn't lost.
            if to != Vec3::ZERO {
                let speed = self.speed();
                let go = flat(self.velocity).lerp(to * speed.max(s.walk_speed), 0.6).normalize_or(to) * speed.max(s.walk_speed);
                (self.velocity.x, self.velocity.z) = (go.x, go.z);
            }
            leave(self, up(s.jump_height));
            self.sound(world, "jump", 0.5);
        }
    }

    /// The direction out of a wall that is close on this side.
    fn wall(&self, world: &World, side: Vec3) -> Option<Vec3> {
        self.beside(world, side).map(|(n, _)| n)
    }
    /// The same with how far it is from the middle of the player.
    fn beside(&self, world: &World, side: Vec3) -> Option<(Vec3, f32)> {
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id) || world.object(id).is_some_and(|o| o.dynamic));
        let far = self.radius + 0.3 * self.settings.height / 1.8;
        world.ray(self.pos, side, far, skip).filter(|h| h.normal.y.abs() < 0.35).map(|h| (flat(h.normal).normalize_or_zero(), h.distance))
    }
    fn nearest_wall(&self, world: &World, to: Vec3) -> Option<Vec3> {
        let first = [to, flat(self.velocity).normalize_or_zero()];
        let around = (0..8).map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X);
        let flat_only = self.settings.kind == PlayerKind::SideView;
        first.into_iter().chain(around).filter(|d| *d != Vec3::ZERO && (!flat_only || d.z.abs() < 0.01)).find_map(|d| self.wall(world, d))
    }

    /// Begin to climb over an edge in front, if there is one in reach with room on top.
    fn climb(&mut self, world: &mut World, a: &Agile, to: Vec3) -> bool {
        let s = &self.settings;
        let size = s.height / 1.8;
        let feet = self.feet();
        let reach = self.radius + 0.35 * size;
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id) || world.object(id).is_some_and(|o| o.dynamic));
        let high = feet + Vec3::Y * (a.mantle + 0.05);
        // Free above the edge, and a flat place a step further.
        let over = high + to * (reach + 0.12 * size);
        if world.ray(high, to, reach + 0.15 * size, skip).is_some() {
            return false;
        }
        let Some(top) = world.ray(over, Vec3::NEG_Y, a.mantle - 0.35 * size, skip).filter(|h| h.normal.y > 0.7) else { return false };
        // Something in front that is climbed, and not only a far step down.
        let below = Vec3::new(self.pos.x, top.position.y - 0.12 * size, self.pos.z);
        if world.ray(below, to, reach + 0.12 * size, skip).is_none() {
            return false;
        }
        let end = top.position + to * (self.radius * 0.6) + Vec3::Y * (s.height * 0.5 + 0.03);
        let (fits, low) = (self.fits(world, end, false), self.fits(world, end, true));
        let up = Vec3::new(self.pos.x, end.y, self.pos.z);
        if !(fits || low) || !self.fits(world, up, true) {
            return false;
        }
        let rise = top.position.y - feet.y;
        let speed = flat(self.velocity).dot(to).max(s.walk_speed * 0.8);
        self.moves.low = !fits;
        self.moves.dash = None;
        self.moves.climb = Some(Climb { from: self.pos, to: end, way: to, speed, time: 0.0, seconds: 0.14 + 0.13 * rise / size });
        (self.moves.act, self.jump_wish, self.jumping) = (Act::Climb, 0.0, false);
        self.facing = self.facing + super::short_way(self.facing, (-to.x).atan2(-to.z));
        self.sound(world, "step", 0.45);
        self.whoosh(world, 0.9, 0.2);
        true
    }

    /// The body's shape, and how far its middle is below that of somebody who stands.
    pub(super) fn shape(&self, low: bool) -> (f32, f32) {
        let tall = self.settings.height * if low { LOW } else { 1.0 };
        ((tall * 0.5 - self.radius).max(0.01), (self.settings.height - tall) * 0.5)
    }
    fn fits(&self, world: &World, at: Vec3, low: bool) -> bool {
        let (half, down) = self.shape(low);
        let r = self.radius - 0.03;
        let Some(body) = self.body else { return true };
        let shape = SharedShape::capsule_y((half - 0.02).max(0.01), r);
        let filter = QueryFilter::default().exclude_rigid_body(body).exclude_sensors().groups(crate::limp::not_in_the_way());
        world.physics.intersect_shape(Place::from_parts(at - Vec3::Y * (down - 0.03), Quat::IDENTITY), &*shape, filter).next().is_none()
    }
    fn has_room(&self, world: &World) -> bool {
        self.fits(world, self.pos, false)
    }

    /// How the camera and the figure feel about it: lower, to the side, and wider: three goals.
    /// How far the body leans away from the wall that it runs along.
    pub(super) fn aside(&self) -> f32 {
        if self.moves.act == Act::Run { self.moves.wall.dot(Quat::from_rotation_y(self.facing) * Vec3::X) * -0.28 } else { 0.0 }
    }

    /// How low the camera is, how it rolls, and how much more it sees.
    pub(super) fn bend(&self) -> (f32, Vec2) {
        let low = if self.moves.low { 1.0 } else { 0.0 };
        let across = self.velocity.dot(Quat::from_rotation_y(self.yaw) * Vec3::X) / self.settings.run_speed.max(1.0);
        let wide = ((self.speed() - self.settings.run_speed) / self.settings.run_speed.max(1.0)).clamp(0.0, 1.5) * 9.0;
        let roll = match self.moves.act {
            Act::Slide => 0.045 - across.clamp(-1.0, 1.0) * 0.04,
            // Away from the wall.
            Act::Run => self.moves.wall.dot(Quat::from_rotation_y(self.yaw) * Vec3::X) * -0.16,
            Act::Dash | Act::Ride | Act::Grapple | Act::Glide => across.clamp(-1.5, 1.5) * -0.035,
            _ => 0.0,
        };
        (low, Vec2::new(roll, wide))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Play;
    use crate::scene::{Object, Scene};
    use std::path::Path;
    use std::rc::Rc;

    /// A wide floor with whatever else is needed, and a player who looks towards -Z.
    fn field(more: &[(Vec3, Vec3, f32)], change: impl Fn(&mut Agile)) -> Play {
        let mut s = Scene::default();
        s.player.kind = PlayerKind::ThirdPerson;
        s.player.jumps = 2;
        s.player.air_control = 0.5;
        let mut a = Agile::default();
        change(&mut a);
        s.player.agile = Some(Box::new(a));
        s.add(Object { name: "Floor".into(), position: [0.0, -0.5, 0.0], size: [400.0, 1.0, 400.0], ..Default::default() });
        for (at, size, tilt) in more {
            s.add(Object { name: "Block".into(), position: at.to_array(), size: size.to_array(), rotation: [*tilt, 0.0, 0.0], ..Default::default() });
        }
        s.check().unwrap();
        let mut p = Play::new(&s, Rc::default(), Path::new("no-scripts"));
        go(&mut p, 0.3, Input::default());
        p
    }
    const AHEAD: Input = Input { walk: Vec2::Y, run: true, jump: false, let_go: false, hold: false, crouch: false, dash: false };
    fn go(p: &mut Play, seconds: f32, input: Input) {
        for i in 0..(seconds / STEP).round() as usize {
            // Presses only count once.
            p.update(STEP, Input { jump: input.jump && i == 0, dash: input.dash && i == 0, ..input });
        }
    }
    fn feet(p: &Play) -> Vec3 {
        p.game().player.feet()
    }
    fn speed(p: &Play) -> f32 {
        p.game().player.speed()
    }
    /// Goes on until something is so, and tells how long that took.
    fn until(p: &mut Play, input: Input, what: impl Fn(&Player) -> bool) -> f32 {
        for i in 0..600 {
            if what(&p.game().player) {
                return i as f32 * STEP;
            }
            p.update(STEP, Input { jump: input.jump && i == 0, dash: input.dash && i == 0, ..input });
        }
        panic!("never, at {} with {:?}", p.game().player.feet(), p.game().player.velocity);
    }

    #[test]
    fn a_dash_goes_as_far_as_it_says_and_costs_stamina() {
        let mut p = field(&[], |_| {});
        let from = feet(&p);
        go(&mut p, 0.55, Input { dash: true, ..Default::default() });
        let went = from.z - feet(&p).z;
        assert!((8.3..9.7).contains(&went), "{went} m");
        assert!((p.game().player.stamina().0 - 2.12).abs() < 0.05, "{:?}", p.game().player.stamina());
        go(&mut p, 1.0, AHEAD);
        assert!((speed(&p) - 7.8).abs() < 0.3, "back to running: {}", speed(&p));
        for _ in 0..3 {
            go(&mut p, 0.6, Input { dash: true, ..AHEAD });
        }
        let empty = p.game().player.stamina().0;
        go(&mut p, 0.1, Input { dash: true, ..AHEAD });
        assert!(empty < 1.0 && p.game().player.act() == Act::None, "{empty}");
    }

    #[test]
    fn a_jump_out_of_a_dash_goes_far() {
        let far = |early: f32| {
            let mut p = field(&[], |_| {});
            go(&mut p, 1.0, AHEAD);
            let from = feet(&p).z;
            if early > 0.0 {
                go(&mut p, early, Input { dash: true, ..AHEAD });
            }
            go(&mut p, 0.2, Input { jump: true, ..AHEAD });
            let time = until(&mut p, AHEAD, Player::grounded);
            (from - feet(&p).z, time, p.game().player.stamina().0)
        };
        let (plain, long) = (far(0.0), far(0.25));
        assert!(long.0 > plain.0 + 6.0 && long.1 > plain.1, "{plain:?} {long:?}");
        assert!(long.2 < 1.4, "costs two bars: {long:?}");
        // A little too early still counts.
        assert!(far(0.1).0 > plain.0 + 5.0, "{:?}", far(0.1));
    }

    #[test]
    fn slides_keep_speed_downhill_and_lose_it_on_the_flat() {
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.05, Input { crouch: true, ..AHEAD });
        let first = speed(&p);
        assert!(p.game().player.act() == Act::Slide && first > 8.5, "{first}");
        go(&mut p, 1.0, Input { crouch: true, ..AHEAD });
        assert!((first - 4.0..first - 2.0).contains(&speed(&p)), "{first} to {}", speed(&p));
        go(&mut p, 2.5, Input { crouch: true, ..AHEAD });
        assert!(p.game().player.act() == Act::Crouch && (speed(&p) - 2.8).abs() < 0.4, "{}", speed(&p));
        // A ramp of 20 degrees that goes down ahead.
        let ramp = (Vec3::new(0.0, 10.0, -20.0), Vec3::new(10.0, 1.0, 60.0), -20.0);
        let mut p = field(&[ramp], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 19.0, 0.0));
        let top = until(&mut p, Input::default(), Player::grounded);
        let high = feet(&p).y;
        go(&mut p, 1.5, Input { crouch: true, ..Default::default() });
        assert!(speed(&p) > 2.0 && p.game().player.grounded() && (feet(&p).y - high).abs() > 1.0, "after {top}: {} m/s, {high} to {}", speed(&p), feet(&p));
    }

    #[test]
    fn a_jump_keeps_the_speed_of_a_slide() {
        let mut p = field(&[], |_| {});
        go(&mut p, 0.25, Input { dash: true, ..AHEAD });
        go(&mut p, 0.1, Input { crouch: true, ..AHEAD });
        let before = speed(&p);
        go(&mut p, 0.1, Input { jump: true, ..AHEAD });
        assert!(before > 13.0 && speed(&p) > before - 0.7, "{before} to {}", speed(&p));
        until(&mut p, Input { crouch: true, ..AHEAD }, Player::grounded);
        go(&mut p, 0.05, Input { crouch: true, ..AHEAD });
        assert!(p.game().player.act() == Act::Slide && speed(&p) > before - 1.5, "slides on after landing with {}", speed(&p));
    }

    #[test]
    fn air_dashes_and_second_jumps_come_back_on_the_ground() {
        let mut p = field(&[], |a| a.stamina = 0.0);
        go(&mut p, 0.25, Input { jump: true, ..AHEAD });
        let high = feet(&p).y;
        go(&mut p, 0.3, Input { dash: true, ..AHEAD });
        assert!(p.game().player.act() == Act::Dash && feet(&p).y > high - 0.3 && speed(&p) > 12.0, "{} {}", feet(&p), speed(&p));
        go(&mut p, 0.25, AHEAD);
        go(&mut p, 0.05, Input { dash: true, ..AHEAD });
        assert!(p.game().player.act() != Act::Dash, "only one in the air");
        until(&mut p, AHEAD, Player::grounded);
        go(&mut p, 0.05, Input { dash: true, ..AHEAD });
        assert!(p.game().player.act() == Act::Dash);
    }

    #[test]
    fn jumps_off_walls_get_lower_and_climb_between_two() {
        // Two walls three metres apart.
        let wall = |x: f32| (Vec3::new(x, 10.0, 0.0), Vec3::new(1.0, 20.0, 20.0), 0.0);
        let mut p = field(&[wall(-2.0), wall(2.0)], |_| {});
        go(&mut p, 0.2, Input { jump: true, walk: Vec2::X, ..Default::default() });
        let (mut tops, mut high) = (vec![], 0.0f32);
        let mut side = 1.0;
        for _ in 0..4 {
            until(&mut p, Input { walk: Vec2::X * side, let_go: true, ..Default::default() }, |p| p.feet().x * side > 1.0 || p.grounded());
            go(&mut p, 0.1, Input { jump: true, walk: Vec2::X * side, ..Default::default() });
            side = -side;
            tops.push(p.game().player.velocity.y);
            high = high.max(feet(&p).y);
        }
        assert!(high > 2.0 && tops.windows(2).all(|t| t[1] < t[0]), "{high} {tops:?}");
        let left = p.game().player.stamina().0;
        assert!((1.4..2.1).contains(&left), "the first was free: {left}");
    }

    #[test]
    fn climbs_over_ledges_and_only_with_jump_held() {
        let block = (Vec3::new(0.0, 1.5, -6.0), Vec3::new(6.0, 3.0, 4.0), 0.0);
        let mut p = field(&[block], |_| {});
        let hold = Input { hold: true, ..AHEAD };
        go(&mut p, 0.6, AHEAD);
        go(&mut p, 1.4, Input { jump: true, ..hold });
        assert!(feet(&p).y > 2.9 || feet(&p).z < -8.0, "{}", feet(&p));
        let mut p = field(&[block], |_| {});
        go(&mut p, 0.6, AHEAD);
        go(&mut p, 1.4, Input { jump: true, ..AHEAD });
        assert!(feet(&p).y < 0.2 && feet(&p).z > -4.0, "{}", feet(&p));
        // Nothing to climb where there is no room on top.
        let lid = (Vec3::new(0.0, 4.2, -6.0), Vec3::new(6.0, 2.0, 4.0), 0.0);
        let mut p = field(&[block, lid], |_| {});
        go(&mut p, 0.6, AHEAD);
        go(&mut p, 1.4, Input { jump: true, ..hold });
        assert!(feet(&p).y < 0.2, "{}", feet(&p));
    }

    #[test]
    fn slides_under_what_is_too_low_to_stand() {
        // A gap of 1.2 metres, eight metres long.
        let low = (Vec3::new(0.0, 2.7, -12.0), Vec3::new(8.0, 3.0, 8.0), 0.0);
        let mut p = field(&[low], |_| {});
        go(&mut p, 1.6, AHEAD);
        assert!(feet(&p).z > -8.0, "nobody walks through: {}", feet(&p));
        let mut p = field(&[low], |_| {});
        go(&mut p, 0.6, AHEAD);
        go(&mut p, 0.55, Input { crouch: true, ..AHEAD });
        assert!(feet(&p).z < -8.5, "{}", feet(&p));
        // The button is let go under it, and there is no room yet.
        go(&mut p, 0.1, AHEAD);
        assert!(p.game().player.moves.low);
        go(&mut p, 3.0, AHEAD);
        assert!(!p.game().player.moves.low && feet(&p).z < -16.0, "{}", feet(&p));
    }

    #[test]
    fn dives_when_crouch_is_pressed_twice() {
        let mut p = field(&[], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 30.0, 0.0));
        go(&mut p, 0.1, Input::default());
        for _ in 0..2 {
            go(&mut p, 0.05, Input { crouch: true, ..Default::default() });
            go(&mut p, 0.05, Input::default());
        }
        let g = p.game();
        assert!(g.player.act() == Act::Dive && g.player.velocity.y < -23.0, "{:?} {}", g.player.act(), g.player.velocity);
    }

    #[test]
    fn rides_along_a_cable_and_jumps_off_with_its_speed() {
        let mut p = field(&[], |_| {});
        let (from, to) = (Vec3::new(0.0, 12.0, 0.0), Vec3::new(0.0, 8.0, -60.0));
        p.game_mut().player.place(Vec3::new(0.0, 9.5, 0.0));
        assert!(p.game_mut().player.ride(from, to, 18.0) && !p.game_mut().player.ride(from, to, 18.0));
        go(&mut p, 1.0, Input::default());
        assert!(p.game().player.act() == Act::Ride && feet(&p).z < -8.0 && feet(&p).y > 7.5, "{}", feet(&p));
        go(&mut p, 0.1, Input { jump: true, ..Default::default() });
        assert!(p.game().player.act() != Act::Ride && speed(&p) > 16.0 && p.game().player.velocity.y > 3.0, "{}", p.game().player.velocity);
    }

    #[test]
    fn runs_along_walls_once_and_jumps_off() {
        let wall = (Vec3::new(1.0, 10.0, -30.0), Vec3::new(1.0, 20.0, 80.0), 0.0);
        let mut p = field(&[wall], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.3, Input { jump: true, ..AHEAD });
        go(&mut p, 0.3, AHEAD);
        assert_eq!(p.game().player.act(), Act::Run);
        let (from, high) = (feet(&p), feet(&p).y);
        go(&mut p, 0.7, AHEAD);
        assert!(p.game().player.act() == Act::Run && from.z - feet(&p).z > 5.0 && (feet(&p).y - high).abs() < 1.0, "{from} to {}", feet(&p));
        let mut q = field(&[wall], |_| {});
        go(&mut q, 1.0, AHEAD);
        go(&mut q, 0.6, Input { jump: true, ..AHEAD });
        go(&mut q, 0.1, Input { jump: true, ..AHEAD });
        assert!(q.game().player.velocity.x < -4.0 && q.game().player.velocity.y > 3.0, "away from the wall: {}", q.game().player.velocity);
        // It ends by itself, and so it does without the setting.
        until(&mut p, AHEAD, Player::grounded);
        let mut p = field(&[wall], |a| a.wall_run = 0.0);
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.6, Input { jump: true, ..AHEAD });
        assert_ne!(p.game().player.act(), Act::Run);
    }

    #[test]
    fn a_roll_turns_a_fall_into_speed() {
        let crouch = Input { crouch: true, ..AHEAD };
        let fall = |high: f32, input: Input| {
            let mut p = field(&[], |_| {});
            p.game_mut().player.place(Vec3::new(0.0, high, 0.0));
            go(&mut p, 0.1, AHEAD);
            until(&mut p, input, Player::grounded);
            go(&mut p, 0.1, input);
            p
        };
        let mut p = fall(12.0, crouch);
        let fast = speed(&p);
        assert!(p.game().player.act() == Act::Roll && fast > 9.0, "{:?} {fast}", p.game().player.act());
        go(&mut p, 0.6, crouch);
        assert_eq!(p.game().player.act(), Act::Slide, "and on into a slide");
        assert_ne!(fall(12.0, AHEAD).game().player.act(), Act::Roll);
        assert_ne!(fall(1.5, crouch).game().player.act(), Act::Roll);
    }

    #[test]
    fn glides_only_where_it_is_on() {
        let sinks = |glide: f32, hold: bool| {
            let mut p = field(&[], |a| a.glide = glide);
            p.game_mut().player.place(Vec3::new(0.0, 60.0, 0.0));
            go(&mut p, 1.5, Input { hold, ..AHEAD });
            (-p.game().player.velocity.y, p.game().player.act())
        };
        let (slow, act) = sinks(2.5, true);
        assert!((2.3..2.8).contains(&slow) && act == Act::Glide, "{slow} {act:?}");
        assert!(sinks(2.5, false).0 > 15.0 && sinks(0.0, true).0 > 15.0);
    }

    #[test]
    fn a_rope_pulls_up_to_a_place_and_lets_go_with_speed() {
        let mut p = field(&[], |_| {});
        let to = Vec3::new(0.0, 15.0, -25.0);
        assert!(p.game_mut().player.grapple(to, 24.0));
        go(&mut p, 0.5, Input::default());
        assert!(p.game().player.act() == Act::Grapple && p.game().player.velocity.length() > 20.0, "{}", p.game().player.velocity);
        let time = until(&mut p, Input::default(), |p| p.act() != Act::Grapple);
        assert!(time < 1.5 && feet(&p).distance(to) < 3.5 && speed(&p) > 12.0, "{time} s, {}", feet(&p));
        // Something in the way ends it, and so does a jump.
        let mut p = field(&[(Vec3::new(0.0, 10.0, -5.0), Vec3::new(20.0, 20.0, 1.0), 0.0)], |_| {});
        assert!(p.game_mut().player.grapple(Vec3::new(0.0, 5.0, -25.0), 24.0));
        until(&mut p, Input::default(), |p| p.act() != Act::Grapple);
        let mut p = field(&[], |_| {});
        p.game_mut().player.grapple(to, 24.0);
        go(&mut p, 0.3, Input::default());
        go(&mut p, 0.05, Input { jump: true, ..Default::default() });
        assert!(p.game().player.act() != Act::Grapple && p.game().player.velocity.y > 5.0);
    }

    #[test]
    fn every_setting_can_be_read_and_has_its_limits() {
        for s in crate::scene::AGILE {
            let mut a = Agile::default();
            assert!(!s.about.is_empty() && (s.range.0..=s.range.1).contains((s.of)(&mut a)), "{}", s.name);
            let v: Agile = serde_json::from_value(serde_json::json!({ s.name: s.range.1 })).unwrap();
            assert_eq!(*(s.of)(&mut { v }), s.range.1);
            let mut scene = Scene::default();
            *(s.of)(&mut a) = f32::NAN;
            scene.player.agile = Some(Box::new(a));
            assert!(scene.check().is_err(), "{}", s.name);
        }
    }
}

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
    /// Along the ground, low and over the shoulder.
    Dash,
    AirDash,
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

/// The kinds of jumps, for those who look at them. `Player::leapt` counts them, so that two alike in a row are seen as two.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Leap {
    #[default]
    Ground,
    /// Another one in the air.
    Air,
    /// The long one out of a dash.
    Dash,
    Wall,
}

impl Act {
    pub const ALL: [(Act, &str); 13] = [
        (Act::None, "none"), (Act::Dash, "dash"), (Act::AirDash, "air_dash"), (Act::Slide, "slide"), (Act::Crouch, "crouch"), (Act::Climb, "climb"), (Act::Wall, "wall"), (Act::Ride, "ride"), (Act::Dive, "dive"),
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
    /// How long the way up takes. The way over the edge comes after it.
    up: f32,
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
    /// What the player had before, a part of which is left at the end in the air.
    before: Vec3,
    /// How fast they went this way already. A dash never slows anybody down.
    keep: f32,
    time: f32,
    air: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    pub act: Act,
    leapt: (u8, Leap),
    /// How many bars are left.
    pub stamina: f32,
    dash_wish: f32,
    dash: Option<Dash>,
    climb: Option<Climb>,
    ride: Option<Ride>,
    air_dashes: u32,
    wall_jumps: u32,
    /// Seconds since the last jump off a wall, and which way that wall looks.
    since_wall: f32,
    off: Vec3,
    since_jump: f32,
    /// For how long a jump out of a dash steers better.
    nimble: f32,
    /// For how long stamina comes back more slowly.
    tired: f32,
    /// What a jump in the air has just cost. It comes back when a ledge or a cable follows at once.
    paid: (f32, f32),
    /// Seconds of this slide, how many of them are nearly free, and how quickly it gets slower in them.
    slid: f32,
    free: (f32, f32),
    /// Seconds left in which a jump out of a slide that had already run out is slowed down on the flat, and how much.
    leap: (f32, f32),
    /// Seconds since getting up from a slide.
    risen: f32,
    /// Seconds since climbing over a ledge, and the way it went. A slide that starts now is a fast one.
    topped: f32,
    over: Vec3,
    /// Seconds since a dash in the air. Whoever lands with its swing slides more easily.
    since_air: f32,
    /// For how long the air takes no speed, after dropping off a cable.
    smooth: f32,
    /// How fast the ground below goes down, for somebody who is fast.
    pub sinks: f32,
    dived: bool,
    /// Went over an edge while sliding, and goes on with it below as long as crouch is held.
    stored: bool,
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
    pub fn leaps(&mut self, kind: Leap) {
        self.leapt = (self.leapt.0.wrapping_add(1), kind);
    }
    pub fn new(stamina: f32) -> Self {
        Self { stamina, since_slide: 10.0, since_ride: 10.0, since_wall: 10.0, since_jump: 10.0, risen: 10.0, topped: 10.0, since_air: 10.0, ..Default::default() }
    }
}

/// From standing to crouching.
pub const LOW: f32 = 0.58;
/// A jump in this part of a dash becomes a long one. Earlier or later it is a miss, and slow.
const DASH_JUMP: std::ops::RangeInclusive<f32> = 0.44..=0.81;
const MISSED: f32 = 6.35;
/// A jump counts for so long after walking off an edge, and the next one comes no sooner.
pub(super) const LATE: f32 = 0.15;
/// Below the first speed the ground slows everybody like at that speed, and below the second they set off like at that one.
const STOPS: f32 = 2.54;
const STARTS: f32 = 10.16;
/// How fast steering in the air works, and how much speed the air takes each second.
const AIR_PUSH: f32 = 10.0;
const AIR_DRAG: f32 = 0.2;
/// From this speed on there is less steering in the air.
const FAST: f32 = 11.43;
/// A jump in the air goes up with this part of a usual one, and changes the direction by so many metres a second.
const AGAIN: f32 = 0.75;
const AGAIN_TURN: f32 = 5.08;
/// A slide goes on down to this part of the speed that starts one.
const SLIDES_ON: f32 = 0.486;
/// So soon after a dash in the air this speed is enough for a slide.
const AIR_SLIDE: (f32, f32) = (0.7, 6.35);
/// Crouching so soon after a ledge still makes the fast slide off it.
const TOP_SLIDE: f32 = 0.25;
/// Whoever drops off a cable keeps all speed for so long.
const SMOOTH: f32 = 2.0;
/// This part of the speed that an air dash adds is left at its end.
const AIR_DASH_LEFT: f32 = 0.2;
/// Slopes from so many degrees on let anybody slide, and steeper ones push more, up to 45 degrees.
const SLOPE: f32 = 8.0;
/// This part of the push goes up at the upper edge of a wall.
const EDGE: f32 = 0.8;
/// Seconds until a wall gives its full push again.
const WALL_REST: f32 = 1.25;
const WALL_TIRED: f32 = 0.2;
/// For so long a player can't steer back to the wall they jumped off.
const WALL_AWAY: f32 = 0.95;
/// Getting over an edge, after the way up.
const OVER: f32 = 0.2;
/// Two presses in so many seconds are one double press.
const TWICE: f32 = 0.32;
/// How long a roll takes.
const ROLL: f32 = 0.5;

/// Where a number is between two others, from 0 to 1.
fn part(v: f32, from: f32, to: f32) -> f32 {
    ((v - from) / (to - from)).clamp(0.0, 1.0)
}
/// A curve through 0 and 1 that is at `middle` halfway.
fn bend(x: f32, middle: f32) -> f32 {
    x.powf(middle.log(0.5))
}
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
        self.refund(0.2);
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

    /// How long the act takes that the player is at, for those with a fixed time. An animation fits itself to it.
    pub fn act_seconds(&self) -> f32 {
        let a = self.agile().unwrap_or_default();
        match (self.moves.act, self.moves.climb) {
            (Act::Dash, _) => a.dash_seconds,
            (Act::AirDash, _) => a.air_dash_seconds,
            (Act::Climb, Some(c)) => c.up + OVER,
            _ => 0.0,
        }
    }
    /// A ledge or a cable right after a jump in the air makes that jump free.
    fn refund(&mut self, within: f32) {
        let (bars, ago) = std::mem::take(&mut self.moves.paid);
        if bars > 0.0 && ago <= within {
            self.set_stamina(self.moves.stamina + bars);
        }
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
            self.touch_down();
            if self.jump_wish > 0.0 {
                self.let_go();
                self.velocity.y = self.velocity.y.max(0.0) + (2.0 * self.settings.gravity * self.settings.jump_height).sqrt();
                (self.jump_wish, self.jumping) = (0.0, true);
                self.sound(world, "jump", 0.5);
            } else if crouch || r.at >= long {
                self.let_go();
                if crouch {
                    self.moves.smooth = SMOOTH;
                }
            }
            return true;
        }
        if let Some(mut c) = self.moves.climb {
            c.time += STEP;
            // Up first, and then over the edge.
            let (up, over) = ((c.time / c.up).min(1.0), ((c.time - c.up) / OVER).clamp(0.0, 1.0));
            self.pos = Vec3::new(c.from.x + (c.to.x - c.from.x) * over, c.from.y + (c.to.y - c.from.y) * up, c.from.z + (c.to.z - c.from.z) * over);
            self.velocity = Vec3::ZERO;
            (self.grounded, self.air_time) = (false, 0.0);
            // What is pressed just before the top still counts there.
            self.jump_wish -= STEP;
            self.moves.dash_wish -= STEP;
            self.moves.climb = Some(c);
            if over >= 1.0 {
                (self.moves.climb, self.moves.act) = (None, Act::None);
                self.velocity = c.way * c.speed;
                (self.grounded, self.jumped) = (true, 0);
                self.touch_down();
                (self.moves.topped, self.moves.over) = (0.0, c.way);
                // Whoever crouches on the way over shoots on into a slide.
                if let Some(a) = self.agile().filter(|_| input.crouch) {
                    self.slide_off_ledge(world, &a);
                }
            }
            self.moves.held = input.crouch;
            return true;
        }
        false
    }

    /// A slide with the swing of climbing over an edge. Returns whether there is one.
    fn slide_off_ledge(&mut self, world: &mut World, a: &Agile) -> bool {
        if a.mantle_slide <= 0.0 || a.slide_from <= 0.0 {
            return false;
        }
        self.velocity = self.moves.over * a.mantle_slide.max(self.speed());
        let m = &mut self.moves;
        (m.act, m.low, m.since_slide, m.slid, m.free, m.topped) = (Act::Slide, true, 0.0, 0.0, (a.slide_seconds * 1.25, 0.2), 10.0);
        self.whoosh(world, 0.72, 0.4);
        true
    }

    fn touch_down(&mut self) {
        let s = &mut self.moves;
        (s.air_dashes, s.wall_jumps, s.diving, s.tapped) = (0, 0, false, 0.0);
        (s.ran, s.wall) = (0.0, Vec3::ZERO);
        (s.since_wall, s.dived, s.nimble, s.smooth) = (10.0, false, 0.0, 0.0);
    }

    /// The speed for this step, with everything an agile player can do.
    pub(super) fn quick(&mut self, world: &mut World, a: &Agile, input: &Input, wish: Vec3) {
        let press = input.crouch && !self.moves.held;
        self.moves.held = input.crouch;
        self.moves.dash_wish -= STEP;
        self.moves.tapped -= STEP;
        let m = &mut self.moves;
        for since in [&mut m.since_slide, &mut m.since_wall, &mut m.since_jump, &mut m.risen, &mut m.topped, &mut m.since_air, &mut m.paid.1] {
            *since += STEP;
        }
        for left in [&mut m.nimble, &mut m.tired, &mut m.leap.0, &mut m.smooth] {
            *left = (*left - STEP).max(0.0);
        }
        m.stamina = (m.stamina + STEP / a.stamina_back * if m.tired > 0.0 { 0.75 } else { 1.0 }).min(a.stamina);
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

        let air = !self.grounded;
        if self.moves.dash_wish > 0.0 && if air { a.air_dash } else { a.dash } > 0.0 && self.moves.dash.is_none_or(|d| air && !d.air) {
            if (!air || (self.moves.air_dashes as f32) < a.air_dashes) && self.pay(a, 1.0) {
                let way = if to == Vec3::ZERO { ahead } else { to };
                // What goes against it is gone, and what goes across it stays in the air.
                let before = flat(self.velocity);
                let before = before - way * before.dot(way).min(0.0);
                self.moves.dash = Some(Dash { way, before, keep: before.dot(way).min(a.top_speed), time: 0.0, air });
                (self.moves.dash_wish, self.moves.diving, self.moves.risen, self.moves.act) = (0.0, false, 10.0, Act::None);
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
            let (long, seconds) = if d.air { (a.air_dash, a.air_dash_seconds) } else { (a.dash, a.dash_seconds) };
            if !d.air && to != Vec3::ZERO {
                d.way = turned(d.way, to, 1.2 * STEP);
            }
            // As fast at its end as at its start.
            let mut go = d.way * (long / seconds).max(d.keep);
            if d.air {
                go += d.before - d.way * d.before.dot(d.way);
            }
            let on = d.time < seconds + STEP * 0.5 && (d.air || input.crouch || !self.moves.low || self.has_room(world));
            if !on && d.air && self.moves.smooth <= 0.0 {
                go = d.before + (go - d.before) * AIR_DASH_LEFT;
            }
            (self.velocity.x, self.velocity.z) = (go.x, go.z);
            if d.air {
                self.moves.since_air = 0.0;
            }
            self.moves.dash = Some(d).filter(|_| on);
        } else if self.moves.roll <= 0.0 {
            self.go(a, wish);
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
            self.slide_or_crouch(world, a, input, to, press, if self.grounded { fell } else { 0.0 });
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
        // Fast down a hill, the feet have to go down with it, or the player flies off.
        self.moves.sinks = 0.0;
        if self.grounded && now.length() > 10.0 {
            let (down, slope) = self.slope(world);
            self.moves.sinks = now.dot(down).max(0.0) * slope.to_radians().tan();
        }
        let falling = !self.grounded;
        let s = &self.moves;
        let act = match () {
            _ if s.climb.is_some() => Act::Climb,
            _ if s.dash.is_some_and(|d| d.air) => Act::AirDash,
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
        let Some((n, gap)) = [side, -side].into_iter().find_map(|d| self.beside(world, d, 0.9 * self.settings.height / 1.8)) else { return false };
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

    /// Running and steering. The ground slows down what is fast, more the faster it is, and pushes towards where the player wants to go.
    fn go(&mut self, a: &Agile, wish: Vec3) {
        if self.moves.act == Act::Slide && self.grounded {
            return;
        }
        let (now, mut to, mut want) = (flat(self.velocity), wish.normalize_or_zero(), wish.length());
        let speed = now.length();
        let (mut go, most, push);
        if self.grounded {
            // Getting up from a slide takes a moment.
            want *= 1.0 - 0.2 * (1.0 - part(self.moves.risen, 0.65, 0.75));
            go = if speed > 1e-3 { now * ((speed - speed.max(STOPS) * a.grip * STEP).max(0.0) / speed) } else { Vec3::ZERO };
            (most, push) = (want, a.grip * want.max(STARTS));
        } else {
            let m = &self.moves;
            let drag = if m.smooth > 0.0 { 0.0 } else { AIR_DRAG } + if m.leap.0 > 0.0 { m.leap.1 } else { 0.0 };
            go = now * (-drag * STEP).exp();
            if m.since_wall < WALL_AWAY && to.dot(m.off) < 0.0 {
                to = (to - m.off * to.dot(m.off)).normalize_or_zero();
            }
            // Only so much speed can be won this way, but across the movement there is none yet. So turning while steering to the side keeps the speed.
            most = want.min(a.air_steer * if speed > FAST { 0.625 } else { 1.0 } * if m.nimble > 0.0 { 1.3 } else { 1.0 });
            push = AIR_PUSH * want;
        }
        go += to * (most - go.dot(to)).clamp(0.0, push * STEP);
        (self.velocity.x, self.velocity.z) = (go.x, go.z);
    }

    fn slide_or_crouch(&mut self, world: &mut World, a: &Agile, input: &Input, to: Vec3, press: bool, fell: f32) {
        let sliding = self.moves.act == Act::Slide;
        self.moves.stored = input.crouch && (self.moves.stored || sliding && !self.grounded);
        if !self.grounded {
            // Small only where there is no room to stand.
            self.moves.low = self.moves.low && !self.has_room(world);
            return;
        }
        if !input.crouch {
            self.moves.low = self.moves.low && !self.has_room(world);
            if sliding {
                (self.moves.act, self.moves.risen) = (Act::None, 0.0);
            }
            return;
        }
        // Whoever dashes out of a slide with crouch still held dashes first, and slides on out of its second half.
        if !press && self.moves.dash.is_some_and(|d| !d.air && d.time < a.dash_seconds * DASH_JUMP.start()) {
            self.moves.low = self.moves.low && !self.has_room(world);
            return;
        }
        // Jump and crouch together in the right moment of a dash are a long jump, and the slide waits for its end.
        if self.jump_wish > STEP && a.dash_jump > 0.0 && self.moves.dash.is_some_and(|d| !d.air && DASH_JUMP.contains(&(d.time / a.dash_seconds))) {
            return;
        }
        self.moves.low = true;
        if a.slide_from <= 0.0 || press && self.moves.topped < TOP_SLIDE && self.slide_off_ledge(world, a) {
            return;
        }
        let now = flat(self.velocity);
        let speed = now.length();
        let (down, slope) = self.slope(world);
        // Nobody starts to slide up a hill by standing on it.
        let hill = slope >= SLOPE && now.dot(down) > -0.5;
        if !sliding {
            let dash = self.moves.dash.filter(|d| !d.air);
            let again = self.moves.since_slide < 0.85 && fell <= 0.0;
            let least = if std::mem::take(&mut self.moves.stored) {
                a.slide_from * SLIDES_ON
            } else if self.moves.since_air < AIR_SLIDE.0 { a.slide_from.min(AIR_SLIDE.1) } else { a.slide_from };
            if speed < least && !hill || again {
                // Only crouching. The ground slows down to that speed.
                return;
            }
            let (mut fast, mut free) = (speed, (a.slide_seconds, 0.2));
            if let Some(d) = dash {
                // Out of the second half of a dash it goes furthest.
                let good = d.time / a.dash_seconds >= *DASH_JUMP.start();
                fast = d.keep.max(a.dash / a.dash_seconds * if good { 1.123 } else { 0.777 });
                free = (a.slide_seconds / 0.6, 0.7);
            } else if fell > 0.0 {
                free.0 *= 1.25;
                // A hill turns a fall into speed.
                fast += (2.54 + 12.7 * part(fell, 7.62, 17.78)) * part(fell, 5.0, 7.62) * bend(part(slope, 0.0, 45.0), 0.6) * (slope >= SLOPE) as u32 as f32;
            }
            let go = now.normalize_or(if hill { down } else { to }) * fast;
            (self.velocity.x, self.velocity.z) = (go.x, go.z);
            let m = &mut self.moves;
            (m.dash, m.act, m.since_slide, m.slid, m.free) = (None, Act::Slide, 0.0, 0.0, free);
            self.whoosh(world, 0.72, 0.3);
        }
        self.moves.slid += STEP;
        let mut go = flat(self.velocity);
        let along = go.normalize_or_zero().dot(down);
        let steep = part(slope, 5.0, 45.0);
        let level = slope.to_radians().cos();
        let drag = if slope < 5.0 {
            if self.moves.slid < self.moves.free.0 { self.moves.free.1 } else { a.slide_drag }
        } else if along < -0.1 {
            a.slide_drag * (1.25 + 0.625 * steep)
        } else {
            a.slide_drag * 0.1875
        };
        go *= (-drag * STEP).exp();
        if slope >= 5.0 {
            // Downhill along the ground. A hill never makes it faster than it can, and never slows down who is faster.
            let most = (30.5 + 7.6 * steep) * level;
            let push = a.slide_hill * (0.59 + 0.41 * steep) * (0.5 + 0.5 * part(slope, 5.0, 15.0)) * level;
            go += down * (most - go.dot(down)).clamp(0.0, push * STEP);
        }
        let speed = go.length();
        if speed > 0.05 && to != Vec3::ZERO {
            go = turned(go / speed, to, 1.57 * STEP) * speed;
        }
        if speed < a.slide_from * SLIDES_ON && !hill {
            self.moves.act = Act::Crouch;
        }
        (self.velocity.x, self.velocity.z) = (go.x, go.z);
    }
    /// The way down along the ground below, without its height, and how steep it is in degrees.
    fn slope(&self, world: &World) -> (Vec3, f32) {
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id));
        let normal = world.ray(self.pos, Vec3::NEG_Y, self.settings.height * 0.5 + 0.7, skip).map_or(Vec3::Y, |h| h.normal);
        if normal.y < 0.3 { (Vec3::ZERO, 0.0) } else { (flat(normal).normalize_or_zero(), normal.y.min(1.0).acos().to_degrees()) }
    }

    fn in_the_air(&mut self, world: &mut World, a: &Agile, input: &Input, press: bool, to: Vec3) {
        if press {
            if self.moves.tapped > 0.0 && a.dive > 0.0 && !self.moves.dived && self.pay(a, 0.5) {
                self.moves.dash = None;
                (self.moves.diving, self.moves.dived) = (true, true);
                self.velocity.y = self.velocity.y.min(-a.dive);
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
        if input.hold && a.mantle > 0.0 && self.air_time > 0.05 && !(self.moves.nimble > 0.05) && self.climb(world, a, to) {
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
        if self.moves.since_jump < LATE {
            return;
        }
        let s = self.settings.clone();
        let up = |height: f32| (2.0 * s.gravity * height).sqrt();
        // A dash that has gone over an edge is still one on the ground.
        let dash = self.moves.dash.filter(|d| !d.air);
        let first = self.grounded || self.air_time < LATE && !self.jumping || dash.is_some();
        let leave = |p: &mut Self, speed: f32| {
            (p.velocity.y, p.jump_wish, p.air_time) = (speed, 0.0, 1.0);
            (p.grounded, p.jumping, p.moves.diving, p.moves.tapped) = (false, true, false, 0.0);
            (p.moves.dash, p.moves.since_jump, p.moves.roll) = (None, 0.0, 0.0);
            p.dip_speed -= 0.35;
        };
        if first && s.jumps > 0 {
            self.jumped = 1;
            if self.moves.act == Act::Slide || self.moves.risen < 0.5 {
                // Out of a slide, or just after one. A fresh one gives all its speed to the jump. From one that
                // has run out the air takes some on the flat, and nothing on a hill.
                let worn = self.moves.slid >= self.moves.free.0;
                self.moves.leap = (0.5, if worn { 2.0 * (1.0 - part(self.slope(world).1, 0.0, 2.0)) } else { 0.0 });
            }
            let good = dash.filter(|d| DASH_JUMP.contains(&(d.time / a.dash_seconds)));
            if a.dash_jump > 0.0
                && let Some(d) = good
                && self.pay(a, 1.0)
            {
                leave(self, up(a.dash_jump));
                let go = d.way * a.dash_jump_speed.max(self.speed());
                (self.velocity.x, self.velocity.z, self.moves.nimble) = (go.x, go.z, 0.25);
                self.moves.leaps(Leap::Dash);
                self.whoosh(world, 1.4, 0.4);
            } else {
                leave(self, up(s.jump_height));
                self.moves.leaps(Leap::Ground);
                if dash.is_some() && a.dash_jump > 0.0 {
                    // Too early or too late.
                    let go = flat(self.velocity).clamp_length_max(MISSED);
                    (self.velocity.x, self.velocity.z) = (go.x, go.z);
                }
            }
            self.moves.act = Act::None;
            self.sound(world, "jump", 0.5);
            return;
        }
        if a.wall_jump > 0.0
            && let Some((n, tilt)) = self.nearest_wall(world, to)
        {
            let free = self.moves.wall_jumps == 0;
            if free || self.pay(a, 0.5) {
                // Right after another one a wall gives little, and then more again.
                let power = WALL_TIRED + (1.0 - WALL_TIRED) * bend(part(self.moves.since_wall, 0.0, WALL_REST), 0.2);
                self.moves.wall_jumps += 1;
                let now = flat(self.velocity);
                let along = now - n * now.dot(n);
                let side = to - n * to.dot(n);
                // Pushing away from the wall goes further out, and who is slow along it can choose a side.
                let out = n * (a.wall_push * (0.863 + 0.137 * to.dot(n))) + along + side * (a.wall_push * 0.322 * (1.0 - part(along.length(), 6.35, 13.97)));
                // At its upper edge the round body pushes off upwards more than outwards.
                let (high, far) = tilt.sin_cos();
                let out = out * far;
                leave(self, (up(a.wall_jump) * power + a.wall_push * high * EDGE).max(self.velocity.y));
                (self.moves.since_wall, self.moves.off, self.moves.tired) = (0.0, n, 5.0);
                (self.velocity.x, self.velocity.z) = (out.x, out.z);
                self.moves.leaps(Leap::Wall);
                self.sound(world, "jump", 0.55);
                self.sound(world, "step", 0.4);
                return;
            }
        }
        if self.jumped.max(1) < s.jumps && self.pay(a, 1.0) {
            self.jumped = self.jumped.max(1) + 1;
            (self.moves.paid, self.moves.tired) = ((1.0, 0.0), 5.0);
            // The direction can be changed with it, but only so much at once.
            if to != Vec3::ZERO {
                let now = flat(self.velocity);
                let go = now + (to * now.length().max(s.run_speed) - now).clamp_length_max(AGAIN_TURN);
                (self.velocity.x, self.velocity.z) = (go.x, go.z);
            }
            leave(self, up(s.jump_height) * AGAIN);
            self.moves.leaps(Leap::Air);
            self.sound(world, "jump", 0.5);
        }
    }

    /// How many jumps there were, and what the last one was.
    pub fn leapt(&self) -> (u8, Leap) {
        self.moves.leapt
    }

    /// The direction out of a wall that is close on this side.
    fn wall(&self, world: &World, side: Vec3) -> Option<Vec3> {
        // Whoever is fast reaches a wall from a little further away.
        let size = self.settings.height / 1.8;
        self.beside(world, side, size * (0.3 + 0.46 * part(self.speed(), 7.62, 15.24))).map(|(n, _)| n)
    }
    /// The same with how far it is from the middle of the player.
    fn beside(&self, world: &World, side: Vec3, reach: f32) -> Option<(Vec3, f32)> {
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id) || world.object(id).is_some_and(|o| o.dynamic));
        let far = self.radius + reach;
        world.ray(self.pos, side, far, skip).filter(|h| h.normal.y.abs() < 0.35).map(|h| (flat(h.normal).normalize_or_zero(), h.distance))
    }
    /// A wall to jump off, and how far up its push goes, in radians: 0 from a plain wall, and more from its upper edge.
    fn nearest_wall(&self, world: &World, to: Vec3) -> Option<(Vec3, f32)> {
        let first = [to, flat(self.velocity).normalize_or_zero()];
        let around = (0..8).map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X);
        let flat_only = self.settings.kind == PlayerKind::SideView;
        let sides: Vec<Vec3> = first.into_iter().chain(around).filter(|d| *d != Vec3::ZERO && (!flat_only || d.z.abs() < 0.01)).collect();
        sides.iter().find_map(|d| self.wall(world, *d).map(|n| (n, 0.0))).or_else(|| sides.iter().find_map(|d| self.edge(world, *d)))
    }
    /// The same for a wall that ends somewhere between the feet and the middle.
    fn edge(&self, world: &World, side: Vec3) -> Option<(Vec3, f32)> {
        let skip = |d| d == PLAYER || u32::try_from(d).is_ok_and(|id| world.walks(id) || world.object(id).is_some_and(|o| o.dynamic));
        let (feet, far) = (self.feet().y, self.radius + 0.3 * self.settings.height / 1.8);
        let low = Vec3::new(self.pos.x, feet + 0.05, self.pos.z);
        let hit = world.ray(low, side, far, skip).filter(|h| h.normal.y.abs() < 0.35)?;
        let above = Vec3::new(hit.position.x, self.pos.y, hit.position.z) + side * 0.06;
        let top = world.ray(above, Vec3::NEG_Y, self.pos.y - feet, skip).filter(|h| h.normal.y > 0.7)?;
        let tilt = (1.0 - (top.position.y - feet) / self.radius).clamp(0.0, 0.87).asin();
        Some((flat(hit.normal).normalize_or_zero(), tilt))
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
        let speed = flat(self.velocity).dot(to).clamp(s.walk_speed * 0.8, s.run_speed.max(s.walk_speed * 0.8));
        self.moves.low = !fits;
        self.moves.dash = None;
        self.moves.climb = Some(Climb { from: self.pos, to: end, way: to, speed, time: 0.0, up: (0.1 + 0.123 * rise / size).max(0.1) });
        self.refund(0.1);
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

    /// How far the body leans away from the wall that it runs along.
    pub(super) fn aside(&self) -> f32 {
        if self.moves.act == Act::Run { self.moves.wall.dot(Quat::from_rotation_y(self.facing) * Vec3::X) * -0.28 } else { 0.0 }
    }

    /// How low the camera is, how it rolls, and how much more it sees.
    pub(super) fn bend(&self) -> (f32, Vec2) {
        let low = if self.moves.low { 1.0 } else { 0.0 };
        let wide = match self.moves.act {
            Act::AirDash => -3.5,
            Act::Slide => 3.5,
            _ => 0.0,
        };
        let roll = match self.moves.act {
            // Away from the wall.
            Act::Run => self.moves.wall.dot(Quat::from_rotation_y(self.yaw) * Vec3::X) * -0.16,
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
        s.player.quicken(true);
        change(s.player.agile.as_mut().unwrap());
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

    /// Nearly the same, by at most so much.
    #[track_caller]
    fn near(is: f32, should: f32, by: f32, what: &str) {
        assert!((is - should).abs() <= by, "{what}: {is}, and should be {should}");
    }

    #[test]
    fn runs_up_and_stops_in_half_a_second() {
        let mut p = field(&[], |_| {});
        let up = until(&mut p, AHEAD, |p| p.speed() > 8.7);
        near(up, 0.49, 0.05, "seconds to full speed");
        go(&mut p, 1.0, AHEAD);
        near(speed(&p), 8.8, 0.02, "running");
        near(until(&mut p, Input::default(), |p| p.speed() < 0.01), 0.56, 0.05, "seconds to stop");
        // Crouching is slower.
        go(&mut p, 1.5, Input { crouch: true, ..AHEAD });
        near(speed(&p), 4.75, 0.02, "crouching");
    }

    #[test]
    fn jumps_are_the_same_however_long_the_key_is_held() {
        for let_go in [false, true] {
            let mut p = field(&[], |_| {});
            let from = feet(&p).y;
            let input = Input { let_go, ..Default::default() };
            let up = until(&mut p, Input { jump: true, ..input }, |p| p.velocity.y < 0.0 && !p.grounded());
            near(feet(&p).y - from, 1.43, 0.05, "height");
            near(up + until(&mut p, input, Player::grounded), 0.75, 0.04, "seconds in the air");
        }
    }

    #[test]
    fn a_dash_goes_as_far_as_it_says_and_costs_stamina() {
        let mut p = field(&[], |_| {});
        let from = feet(&p);
        go(&mut p, 0.68, Input { dash: true, ..Default::default() });
        near(from.z - feet(&p).z, 10.0, 0.2, "metres");
        near(p.game().player.stamina().0, 2.0 + 0.68 / 4.5, 0.03, "stamina");
        go(&mut p, 0.4, AHEAD);
        near(speed(&p), 8.8, 0.2, "back to running");
        for _ in 0..3 {
            go(&mut p, 0.7, Input { dash: true, ..AHEAD });
        }
        let empty = p.game().player.stamina().0;
        go(&mut p, 0.1, Input { dash: true, ..AHEAD });
        assert!(empty < 1.0 && p.game().player.act() == Act::None, "{empty}");
    }

    #[test]
    fn a_dash_in_the_air_goes_eight_metres_and_leaves_a_little_speed() {
        let mut p = field(&[], |a| a.stamina = 0.0);
        go(&mut p, 0.8, AHEAD);
        go(&mut p, 0.25, Input { jump: true, ..AHEAD });
        let (from, before) = (feet(&p), speed(&p));
        go(&mut p, 0.2, Input { dash: true, ..AHEAD });
        assert_eq!(p.game().player.act(), Act::AirDash);
        until(&mut p, AHEAD, |p| p.act() != Act::AirDash);
        near(from.z - feet(&p).z, 8.0, 0.25, "metres");
        near(speed(&p), before + 0.2 * (17.0 - before), 0.3, "speed after it");
        // Only one until the next landing, and it doesn't use up the second jump.
        go(&mut p, 0.05, Input { dash: true, ..AHEAD });
        assert_ne!(p.game().player.act(), Act::AirDash);
        until(&mut p, AHEAD, Player::grounded);
        go(&mut p, 0.05, Input { dash: true, ..AHEAD });
        assert_eq!(p.game().player.act(), Act::Dash);
        let mut p = field(&[], |_| {});
        go(&mut p, 0.2, Input { jump: true, ..AHEAD });
        go(&mut p, 0.1, Input { dash: true, ..AHEAD });
        go(&mut p, 0.05, Input { jump: true, ..AHEAD });
        assert!(p.game().player.velocity.y > 4.0 && p.game().player.act() == Act::None);
    }

    #[test]
    fn a_second_jump_is_lower_and_turns_only_so_much() {
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.3, Input { jump: true, ..AHEAD });
        let before = p.game().player.velocity;
        let back = Input { walk: -Vec2::Y, jump: true, ..AHEAD };
        go(&mut p, STEP, back);
        let after = p.game().player.velocity;
        near(after.y, 7.62 * 0.75, 0.2, "up");
        near(after.z - before.z, 5.08 + 0.73, 0.15, "turned around");
        near(p.game().player.stamina().0, 2.0, 0.02, "stamina");
        go(&mut p, 0.2, back);
        assert!(p.game().player.velocity.y < 2.0, "only once");
    }

    #[test]
    fn a_jump_out_of_a_dash_goes_far_at_the_right_moment_only() {
        let far = |wait: f32| {
            let mut p = field(&[], |_| {});
            go(&mut p, 1.0, AHEAD);
            if wait > 0.0 {
                go(&mut p, wait, Input { dash: true, ..AHEAD });
            }
            let from = feet(&p);
            go(&mut p, STEP, Input { jump: true, ..AHEAD });
            let fast = speed(&p);
            go(&mut p, 0.1, AHEAD);
            let mut high = 0.0f32;
            while !p.game().player.grounded() {
                go(&mut p, STEP, AHEAD);
                high = high.max(feet(&p).y - from.y);
            }
            (from.z - feet(&p).z, high, fast, p.game().player.stamina().0)
        };
        let good = far(0.4);
        near(good.1, 2.87, 0.08, "height");
        near(good.2, 20.6, 0.2, "speed");
        assert!((17.5..22.0).contains(&good.0) && good.3 < 1.4, "{good:?}");
        for wait in [0.2, 0.6] {
            let miss = far(wait);
            near(miss.1, 1.43, 0.06, "height of a miss");
            near(miss.2, 6.35, 0.1, "speed of a miss");
            assert!(miss.3 > 2.0, "a miss costs nothing more: {miss:?}");
        }
        assert!(far(0.32).2 > 20.0 && far(0.53).2 > 20.0);
    }

    /// Runs, dashes for a while, and crouches.
    fn slid(dash: f32) -> Play {
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, dash, Input { dash: true, ..AHEAD });
        go(&mut p, 0.05, Input { crouch: true, ..AHEAD });
        p
    }
    #[test]
    fn slides_out_of_dashes_go_far_and_then_slow_down() {
        // Running alone is a little too slow for it.
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.1, Input { crouch: true, ..AHEAD });
        assert_eq!(p.game().player.act(), Act::Crouch);
        near(speed(&slid(0.2)), 11.4, 0.5, "out of the first part of a dash");
        let mut p = slid(0.4);
        assert_eq!(p.game().player.act(), Act::Slide);
        near(speed(&p), 16.5, 0.6, "out of the second");
        let down = Input { crouch: true, ..AHEAD };
        go(&mut p, 0.9, down);
        near(speed(&p), 16.5 * (-0.7f32 * 0.95).exp(), 0.4, "after nearly a second");
        let more = until(&mut p, down, |p| p.act() == Act::Crouch);
        near(more, 0.27, 0.15, "seconds until it ends");
        near(p.game().player.stamina().0, 2.0 + 1.5 / 4.5, 0.15, "costs nothing itself");
    }

    #[test]
    fn hills_speed_slides_up() {
        // A ramp of 20 degrees that goes down ahead.
        let ramp = (Vec3::new(0.0, 20.0, -50.0), Vec3::new(20.0, 1.0, 160.0), -20.0);
        let mut p = field(&[ramp], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 39.5, 0.0));
        until(&mut p, Input::default(), Player::grounded);
        let down = Input { crouch: true, ..Default::default() };
        // A moment to fall onto it, and a second of sliding.
        go(&mut p, 1.25, down);
        let (act, one) = (p.game().player.act(), speed(&p));
        assert!(act == Act::Slide && (10.0..17.0).contains(&one), "{act:?} {one}");
        go(&mut p, 1.0, down);
        assert!(p.game().player.grounded() && speed(&p) > one + 5.5, "{one} to {}", speed(&p));
        // Falling onto it gives speed at once.
        let mut p = field(&[ramp], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 49.0, 0.0));
        go(&mut p, 0.1, down);
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(speed(&p) > 5.0, "{}", speed(&p));
    }

    #[test]
    fn dashes_start_out_of_slides() {
        let mut p = slid(0.4);
        let down = Input { crouch: true, ..AHEAD };
        go(&mut p, 0.5, down);
        go(&mut p, 0.25, Input { dash: true, ..down });
        assert_eq!(p.game().player.act(), Act::Dash, "with crouch held");
        go(&mut p, 0.1, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 16.0, "{:?} {}", p.game().player.act(), speed(&p));
        let mut p = slid(0.4);
        go(&mut p, 0.1, Input { dash: true, ..AHEAD });
        assert_eq!(p.game().player.act(), Act::Dash, "and without");
    }

    #[test]
    fn a_jump_keeps_most_of_the_speed_of_a_slide() {
        let mut p = slid(0.4);
        let before = speed(&p);
        go(&mut p, STEP * 2.0, Input { jump: true, ..AHEAD });
        near(speed(&p), before, 0.6, "at the jump");
        let down = Input { crouch: true, ..AHEAD };
        until(&mut p, down, Player::grounded);
        near(speed(&p), before * (-0.15f32).exp(), 0.6, "at the landing");
        // When the slide has already run out, the air takes a part of it in the first half second.
        let mut p = slid(0.4);
        go(&mut p, 1.05, down);
        assert_eq!(p.game().player.act(), Act::Slide);
        let before = speed(&p);
        go(&mut p, 0.5, Input { jump: true, ..AHEAD });
        assert!(speed(&p) < before * 0.5, "{before} to {}", speed(&p));
    }

    #[test]
    fn turning_while_steering_to_the_side_keeps_speed_in_the_air() {
        let mut p = field(&[], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 30.0, 0.0));
        go(&mut p, STEP, Input::default());
        p.game_mut().player.velocity = Vec3::NEG_Z * 10.0;
        for _ in 0..60 {
            // A quarter turn to the left in half a second.
            p.game_mut().player.yaw += std::f32::consts::FRAC_PI_2 / 60.0;
            p.update(STEP, Input { walk: -Vec2::X, ..AHEAD });
        }
        let v = p.game().player.velocity;
        assert!(v.x < -8.0 && speed(&p) > 9.5, "{v}");
        // Straight ahead nothing is won, and letting go of the keys changes nothing.
        let mut p = field(&[], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 30.0, 0.0));
        go(&mut p, STEP, Input::default());
        p.game_mut().player.velocity = Vec3::NEG_Z * 10.0;
        go(&mut p, 0.5, AHEAD);
        near(speed(&p), 10.0 * (-0.1f32).exp(), 0.1, "straight on");
    }

    #[test]
    fn walls_give_a_full_push_again_after_a_moment() {
        // Two walls three metres apart.
        let wall = |x: f32| (Vec3::new(x, 15.0, 0.0), Vec3::new(1.0, 30.0, 20.0), 0.0);
        let mut p = field(&[wall(-2.0), wall(2.0)], |a| a.mantle = 0.0);
        let to = |side: f32| Input { walk: Vec2::X * side, ..Default::default() };
        go(&mut p, 0.25, Input { jump: true, ..to(1.0) });
        until(&mut p, to(1.0), |p| p.feet().x > 0.9);
        go(&mut p, STEP, Input { jump: true, ..to(-1.0) });
        let v = p.game().player.velocity;
        near(v.y, 13.37, 0.3, "up");
        near(v.x, -7.9, 0.2, "out");
        assert!(p.game().player.stamina().0 > 2.95, "the first is free");
        // The other wall comes soon, and gives much less.
        until(&mut p, to(-1.0), |p| p.feet().x < -0.9);
        go(&mut p, 0.1, to(-1.0));
        go(&mut p, STEP, Input { jump: true, ..to(1.0) });
        near(p.game().player.stamina().0, 2.5, 0.1, "the second costs half a bar");
        assert!(p.game().player.velocity.x > 5.0);
        // After a second and a quarter it is as strong as the first.
        let mut p = field(&[wall(-2.0), wall(2.0)], |a| a.mantle = 0.0);
        p.game_mut().player.place(Vec3::new(1.0, 20.0, 0.0));
        go(&mut p, 0.2, to(1.0));
        go(&mut p, STEP, Input { jump: true, ..to(1.0) });
        near(-p.game().player.velocity.x, 5.74, 0.2, "out while pushing against it");
        go(&mut p, 1.3, to(-1.0));
        go(&mut p, STEP, Input { jump: true, ..to(1.0) });
        near(p.game().player.velocity.y, 13.37, 0.3, "up again");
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
        go(&mut p, 0.3, AHEAD);
        go(&mut p, 0.35, Input { dash: true, ..AHEAD });
        go(&mut p, 0.25, Input { crouch: true, ..AHEAD });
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
        assert!(g.player.act() == Act::Dive && g.player.velocity.y < -12.6, "{:?} {}", g.player.act(), g.player.velocity);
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
        let mut p = field(&[wall], |a| a.wall_run = 1.3);
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.3, Input { jump: true, ..AHEAD });
        go(&mut p, 0.3, AHEAD);
        assert_eq!(p.game().player.act(), Act::Run);
        let (from, high) = (feet(&p), feet(&p).y);
        go(&mut p, 0.7, AHEAD);
        assert!(p.game().player.act() == Act::Run && from.z - feet(&p).z > 5.0 && (feet(&p).y - high).abs() < 1.0, "{from} to {}", feet(&p));
        let mut q = field(&[wall], |a| a.wall_run = 1.3);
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
            let mut p = field(&[], |a| a.roll = 11.0);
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

    // How the moves flow into each other.

    /// Climbs over an edge three metres up and holds `after` from the moment it takes hold. Stops at the top.
    fn over_a_ledge(after: Input) -> Play {
        let block = (Vec3::new(0.0, 1.5, -26.0), Vec3::new(6.0, 3.0, 44.0), 0.0);
        let mut p = field(&[block], |_| {});
        go(&mut p, 0.3, AHEAD);
        let hold = Input { hold: true, ..AHEAD };
        go(&mut p, STEP, Input { jump: true, ..hold });
        until(&mut p, hold, |p| p.act() == Act::Climb);
        until(&mut p, after, |p| p.act() != Act::Climb);
        p
    }
    #[test]
    fn a_ledge_flows_into_slides_jumps_and_dashes() {
        let down = Input { crouch: true, ..AHEAD };
        // Crouch held at the top.
        let mut p = over_a_ledge(down);
        assert_eq!(p.game().player.act(), Act::Slide);
        near(speed(&p), 13.97, 0.1, "off the ledge");
        let from = feet(&p);
        go(&mut p, 0.7, down);
        assert!(p.game().player.act() == Act::Slide && from.z - feet(&p).z > 8.5, "{}", from.z - feet(&p).z);
        assert!(p.game().player.stamina().0 > 2.99, "it is free");
        // Pressed just after it, and too late.
        for (wait, fast) in [(0.15, true), (0.4, false)] {
            let mut p = over_a_ledge(AHEAD);
            assert!(speed(&p) < 8.9, "without crouch nobody is faster than running: {}", speed(&p));
            go(&mut p, wait, AHEAD);
            go(&mut p, 0.05, down);
            assert_eq!((p.game().player.act() == Act::Slide, speed(&p) > 13.0), (fast, fast), "after {wait}");
        }
        // And on with a jump, which keeps the speed, and into the next slide.
        let mut p = over_a_ledge(down);
        go(&mut p, 0.1, down);
        go(&mut p, 0.1, Input { jump: true, ..down });
        assert!(!p.game().player.grounded() && speed(&p) > 13.0);
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 11.0, "{}", speed(&p));
        // A dash at the top.
        let mut p = over_a_ledge(AHEAD);
        go(&mut p, 0.05, Input { dash: true, ..AHEAD });
        assert_eq!(p.game().player.act(), Act::Dash);
        // Buttons pressed just before the top count there, older ones don't.
        for (early, jumps) in [(0.08, true), (0.3, false)] {
            let mut p = over_a_ledge(AHEAD);
            p.game_mut().player.moves.climb = None;
            let (at, up) = (p.game().player.pos, 0.4);
            p.game_mut().player.moves.climb = Some(Climb { from: at, to: at, way: Vec3::NEG_Z, speed: 5.0, time: 0.0, up });
            go(&mut p, up + OVER - early, AHEAD);
            go(&mut p, early + 0.06, Input { jump: true, ..AHEAD });
            assert_eq!(p.game().player.velocity.y > 3.0, jumps, "{early}");
        }
    }

    #[test]
    fn slides_start_at_landings_and_go_on_after_jumps() {
        let down = Input { crouch: true, ..AHEAD };
        // Jump out of a dash, and down into a slide.
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.4, Input { dash: true, ..AHEAD });
        go(&mut p, 0.1, Input { jump: true, ..down });
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 16.0, "{}", speed(&p));
        // Hop after hop, each a little slower, and free.
        let bars = p.game().player.stamina().0;
        for _ in 0..3 {
            let before = speed(&p);
            go(&mut p, 0.1, Input { jump: true, ..down });
            until(&mut p, down, Player::grounded);
            go(&mut p, 0.05, down);
            assert!(p.game().player.act() == Act::Slide && speed(&p) > before * 0.8, "{before} to {}", speed(&p));
        }
        assert!(p.game().player.stamina().0 >= bars);
        // A dash in the air that lands goes on as a slide too.
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.55, Input { jump: true, ..AHEAD });
        go(&mut p, 0.05, Input { dash: true, ..down });
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 8.9, "{}", speed(&p));
        // Over an edge, and on below it.
        let block = (Vec3::new(0.0, 0.5, -5.0), Vec3::new(6.0, 1.0, 30.0), 0.0);
        let mut p = field(&[block], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 2.0, 0.0));
        go(&mut p, 0.9, AHEAD);
        go(&mut p, 0.4, Input { dash: true, ..AHEAD });
        go(&mut p, 0.1, down);
        until(&mut p, down, |p| !p.grounded());
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 8.0, "{}", speed(&p));
        // Diving onto a hill.
        let ramp = (Vec3::new(0.0, 20.0, -50.0), Vec3::new(20.0, 1.0, 160.0), -20.0);
        let mut p = field(&[ramp], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 52.0, 0.0));
        go(&mut p, 0.05, Input::default());
        go(&mut p, 0.05, down);
        go(&mut p, 0.05, AHEAD);
        go(&mut p, 0.05, down);
        assert_eq!(p.game().player.act(), Act::Dive);
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 7.0, "{}", speed(&p));
    }

    #[test]
    fn a_dash_over_an_edge_still_makes_a_long_jump() {
        let block = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(6.0, 4.0, 4.0), 0.0);
        let mut p = field(&[block], |_| {});
        p.game_mut().player.place(Vec3::new(0.0, 5.0, 0.0));
        until(&mut p, Input::default(), Player::grounded);
        go(&mut p, 0.4, Input { dash: true, ..AHEAD });
        assert!(!p.game().player.grounded());
        go(&mut p, 0.05, Input { jump: true, ..AHEAD });
        assert!(speed(&p) > 20.0, "{}", speed(&p));
        // The second jump in the air is still there.
        go(&mut p, 0.3, AHEAD);
        let before = p.game().player.velocity.y;
        go(&mut p, 0.02, Input { jump: true, ..AHEAD });
        assert!(p.game().player.velocity.y > before + 0.5 || before > 5.7);
        assert!(p.game().player.stamina().0 < 1.0);
    }

    #[test]
    fn dashes_in_the_air_start_right_after_jumps_and_keep_what_goes_across() {
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.02, Input { jump: true, ..AHEAD });
        go(&mut p, 0.05, Input { dash: true, ..AHEAD });
        assert!(p.game().player.act() == Act::AirDash && feet(&p).y > 0.05);
        // To the side: the way ahead goes on.
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.1, Input { jump: true, ..AHEAD });
        go(&mut p, 0.1, Input { dash: true, walk: Vec2::X, ..AHEAD });
        let v = p.game().player.velocity;
        near(v.x, 17.0, 0.1, "across");
        assert!(v.z < -8.0, "{v}");
        // Back: nothing of the way ahead comes again.
        let mut p = field(&[], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.1, Input { jump: true, ..AHEAD });
        go(&mut p, 0.5, Input { dash: true, walk: -Vec2::Y, ..AHEAD });
        near(p.game().player.velocity.z, 3.4, 0.6, "after a dash back");
    }

    #[test]
    fn walls_flow_out_of_dashes_and_into_them_and_into_ledges() {
        let wall = (Vec3::new(1.0, 10.0, -30.0), Vec3::new(1.0, 20.0, 80.0), 0.0);
        // Out of a dash in the air, with all its speed along the wall.
        let mut p = field(&[wall], |_| {});
        go(&mut p, 1.0, AHEAD);
        go(&mut p, 0.1, Input { jump: true, ..AHEAD });
        go(&mut p, 0.2, Input { dash: true, ..AHEAD });
        go(&mut p, 0.02, Input { jump: true, ..AHEAD });
        let v = p.game().player.velocity;
        assert!(v.x < -5.0 && v.y > 11.0 && v.z < -16.0, "{v}");
        // And from there a dash in the air, which this jump didn't use up a second time.
        let mut p = field(&[wall], |_| {});
        go(&mut p, 0.3, Input { jump: true, ..AHEAD });
        go(&mut p, 0.2, Input { jump: true, ..AHEAD });
        go(&mut p, 0.1, Input { dash: true, ..AHEAD });
        assert_eq!(p.game().player.act(), Act::AirDash);
        // Off a wall and over the edge of the one across from it.
        let (wall, block) = ((Vec3::new(2.0, 10.0, 0.0), Vec3::new(1.0, 20.0, 20.0), 0.0), (Vec3::new(-5.0, 4.0, 0.0), Vec3::new(6.0, 8.0, 20.0), 0.0));
        let mut p = field(&[wall, block], |_| {});
        let to = |side: f32| Input { walk: Vec2::X * side, run: true, hold: true, ..Default::default() };
        go(&mut p, 0.1, Input { jump: true, ..to(1.0) });
        until(&mut p, to(1.0), |p| p.feet().x > 0.9);
        go(&mut p, STEP, Input { jump: true, ..to(-1.0) });
        until(&mut p, to(-1.0), |p| p.act() == Act::Climb);
        until(&mut p, to(-1.0), Player::grounded);
        assert!(feet(&p).y > 7.9, "{}", feet(&p));
    }

    #[test]
    fn the_upper_edge_of_a_wall_pushes_up() {
        let block = (Vec3::new(0.0, 1.0, -4.0), Vec3::new(6.0, 2.0, 4.0), 0.0);
        // The feet are so far below the top.
        let off = |below: f32| {
            let mut p = field(&[block], |a| a.mantle = 0.0);
            p.game_mut().player.place(Vec3::new(0.0, 2.0 - below, -1.5));
            (p.game_mut().player.grounded, p.game_mut().player.air_time) = (false, 1.0);
            go(&mut p, STEP, Input { jump: true, ..Default::default() });
            p.game().player.velocity
        };
        let (plain, edge) = (off(1.6), off(0.12));
        assert!(plain.z > 6.5 && edge.y > plain.y + 2.0 && edge.z < plain.z * 0.9, "{plain} {edge}");
    }

    #[test]
    fn a_second_jump_onto_a_ledge_is_given_back() {
        let block = (Vec3::new(0.0, 2.5, -6.0), Vec3::new(6.0, 5.0, 4.0), 0.0);
        let mut p = field(&[block], |_| {});
        go(&mut p, 0.25, AHEAD);
        let hold = Input { hold: true, ..AHEAD };
        go(&mut p, 0.33, Input { jump: true, ..hold });
        go(&mut p, STEP, Input { jump: true, ..hold });
        near(p.game().player.stamina().0, 2.0, 0.02, "paid");
        until(&mut p, hold, |p| p.act() == Act::Climb);
        assert!(p.game().player.stamina().0 > 2.9, "{}", p.game().player.stamina().0);
    }

    #[test]
    fn dropping_off_a_cable_keeps_its_speed_and_makes_dashes_faster() {
        let ride = || {
            let mut p = field(&[], |_| {});
            p.game_mut().player.place(Vec3::new(0.0, 59.5, 0.0));
            assert!(p.game_mut().player.ride(Vec3::new(0.0, 62.0, 0.0), Vec3::new(0.0, 62.0, -90.0), 18.0));
            go(&mut p, 1.0, Input::default());
            p
        };
        let mut p = ride();
        go(&mut p, 0.02, Input { crouch: true, ..AHEAD });
        assert!(p.game().player.act() != Act::Ride && p.game().player.velocity.y < 0.5);
        go(&mut p, 1.0, AHEAD);
        near(speed(&p), 18.0, 0.1, "after a second");
        // A dash to the side adds all of its speed.
        let mut p = ride();
        go(&mut p, 0.02, Input { crouch: true, ..AHEAD });
        go(&mut p, 0.6, Input { dash: true, walk: Vec2::X, ..AHEAD });
        assert!(speed(&p) > 23.0, "{}", speed(&p));
        // A jump off it goes up instead, and the air takes speed as always.
        let mut p = ride();
        go(&mut p, 1.0, Input { jump: true, ..AHEAD });
        assert!(speed(&p) < 15.5, "{}", speed(&p));
        // And down into a slide.
        let mut p = ride();
        go(&mut p, 0.02, Input { crouch: true, ..AHEAD });
        let down = Input { crouch: true, ..AHEAD };
        until(&mut p, down, Player::grounded);
        go(&mut p, 0.05, down);
        assert!(p.game().player.act() == Act::Slide && speed(&p) > 15.0, "{}", speed(&p));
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

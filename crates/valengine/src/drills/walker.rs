//! How the bots of the drills go along a path.
use crate::bots::Bot;
use crate::drills::plan::{DrillSpot, OpenWay};
use crate::drills::spike_routes::SpikeRoutes;
use crate::maps::file::Portal;
use crate::maps::map_use::MapUse;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, MovementSettings, STEP, step_movement};
use std::sync::Arc;

/// Seconds of a jump.
pub(crate) const AIR: f32 = 0.675;
/// Height of who looks out.
pub(crate) const EYES: f32 = 165.0;

/// cm until it stops.
pub(crate) fn braking(speed: f32) -> f32 {
    speed * speed / (2.0 * (3000.0 + 2.4 * speed))
}

/// What a bot on a path keeps its aim on: the place it was told to look at from the end. It looks there from a little before the path
/// comes out to it, walking sideways or backwards if it has to; until then it just runs ahead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Watched {
    pub at: Vec3,
    /// cm of the path, walked, when it starts looking there.
    pub from: f32,
}

/// Each leg of the path: from where, to where.
fn legs(s: &DrillSpot) -> impl Iterator<Item = (Vec3, Vec3)> {
    let from = std::iter::once(s.pos).chain(s.path.iter().copied());
    from.zip(s.path.iter().copied())
}

/// `start`: where the player holds, which says how far away the place is. Never where the player is now.
pub fn watched(s: &DrillSpot, start: Vec3, world: &World) -> Watched {
    const LEAST: f32 = 300.0; // cm
    const SOONER: f32 = 450.0; // how long before coming out it is already aiming
    const EACH: f32 = 40.0;
    let end = s.looks_from() + up(EYES);
    let until = start + up(EYES);
    let reach = LEAST.max(flat(end, until));
    let at = end + vec3(s.yaw.cos() * reach, s.yaw.sin() * reach, until.z - end.z);
    let wall = world.raycast(end, at, false);
    let mut w = Watched {
        at: if wall.found {
            end + (at - end) * (wall.t - 20.0 / reach).max(0.0)
        } else {
            at
        },
        from: 0.0,
    };
    // as close as the end itself, the angle would turn too much on the way
    if flat(w.at, end) < LEAST {
        w.at = vec3(
            end.x + s.yaw.cos() * LEAST,
            end.y + s.yaw.sin() * LEAST,
            w.at.z,
        );
    }
    let mut walked = 0.0;
    for (a, b) in legs(s) {
        let leg = flat(a, b);
        let mut d = 0.0;
        while d < leg {
            if !world
                .raycast(a + (b - a) * (d / leg) + up(EYES), w.at, false)
                .found
            {
                w.from = (walked + d - SOONER).max(0.0);
                return w;
            }
            d += EACH;
        }
        walked += leg;
    }
    w.from = (walked - SOONER).max(0.0);
    w
}

/// A bot going along its path, up to the end. Whatever is in the way it jumps over, or gives up.
#[derive(Clone, Debug)]
pub struct Walker {
    /// Point of the path it is going to.
    pub next: usize,
    pub there: bool,
    /// Could not go on, and stays where it is.
    pub stuck: bool,
    nearest: f32,
    /// Seconds without getting any closer, and until another jump.
    since: f32,
    rest: f32,
    jumped: bool,
    /// Where it was in the last step.
    seen: Option<Vec3>,
}

impl Default for Walker {
    fn default() -> Self {
        Self {
            next: 0,
            there: false,
            stuck: false,
            nearest: 1e9,
            since: 0.0,
            rest: 0.0,
            jumped: false,
            seen: None,
        }
    }
}

impl Walker {
    /// Already at what it was told to.
    fn aims(&self, s: &DrillSpot, watch: &Watched, pos: Vec3) -> bool {
        if self.there || self.next >= s.path.len() {
            return true;
        }
        let mut walked = -flat(pos, s.path[self.next]);
        for (a, b) in legs(s).take(self.next + 1) {
            walked += flat(a, b);
        }
        walked >= watch.from
    }

    /// How far up or down it looks, from `pos`.
    pub fn nods(&self, s: &DrillSpot, watch: &Watched, pos: Vec3) -> f32 {
        if self.aims(s, watch, pos) {
            (watch.at.z - pos.z - EYES).atan2(flat(watch.at, pos).max(100.0))
        } else {
            0.0
        }
    }

    /// Where it looks, from `pos`.
    pub fn faces(&self, s: &DrillSpot, watch: &Watched, pos: Vec3) -> f32 {
        if self.there || self.next >= s.path.len() {
            return s.yaw;
        }
        if self.aims(s, watch, pos) {
            return (watch.at.y - pos.y).atan2(watch.at.x - pos.x);
        }
        let from = if self.next > 0 {
            s.path[self.next - 1]
        } else {
            s.pos
        };
        let to = s.path[self.next];
        (to.y - from.y).atan2(to.x - from.x)
    }

    pub fn walk(&mut self, s: &DrillSpot, b: &Bot, dt: f32) -> Command {
        let mut c = Command {
            yaw: b.yaw,
            ..Default::default()
        };
        if self.next >= s.path.len() {
            self.there = true;
        }
        if self.there {
            c.crouch = s.crouched;
            return c;
        }
        // a portal took it: on from there
        const TAKEN: f32 = 300.0;
        let at = b.j.pos;
        if (self.seen.replace(at)).is_some_and(|before| length(at - before) > TAKEN) {
            let off = |i: &usize| flat(s.path[*i], at) + (s.path[*i].z - at.z).abs();
            let ahead = self.next..s.path.len().min(self.next + 3);
            let near = ahead.min_by(|a, b| off(a).total_cmp(&off(b)));
            self.next = near.unwrap_or(self.next);
            (self.nearest, self.since) = (1e9, 0.0);
        }
        let last = self.next + 1 == s.path.len();
        let jumps = last && s.way == OpenWay::Jump;
        let to = s.path[self.next];
        let left = flat(to, b.j.pos);
        let speed = b.j.horizontal_speed();
        // cm: on another floor, where only a rope takes it
        const HIGHER: f32 = 150.0;
        const LOWER: f32 = 500.0;
        let rises = to.z - b.j.pos.z;
        let level = rises < HIGHER && (rises > -LOWER || !b.j.on_ground) && b.j.rope.is_none();
        const PASSES: f32 = 40.0; // cm: around a corner without stopping
        if jumps && self.jumped && b.j.on_ground {
            self.there = true;
        } else if !last && left < PASSES && level {
            self.next += 1;
            self.nearest = 1e9;
            self.since = 0.0;
            return self.walk(s, b, dt);
        } else if last && !jumps && left <= braking(speed) + 6.0 && level {
            self.there = true;
        }
        if self.there {
            return c;
        }

        c.to = Some(to);
        let way = (to.y - b.j.pos.y).atan2(to.x - b.j.pos.x);
        if !(self.jumped && left < 30.0) {
            c.forward = (way - b.yaw).cos();
            c.side = (way - b.yaw).sin();
        }
        c.walk = s.way == OpenWay::Walk;
        if jumps && !b.j.on_ground && self.rest <= 0.0 {
            self.jumped = true;
        }
        if jumps && b.j.on_ground && speed > 100.0 && left - braking(speed) <= speed * AIR {
            c.jump = true;
            self.rest = 0.0;
            return c;
        }
        // no closer than before: something is in the way
        const TRIES: f32 = 0.3;
        const GIVES_UP: f32 = 3.5;
        const AGAIN: f32 = 0.9;
        self.rest = (self.rest - dt).max(0.0);
        if left < self.nearest - 3.0 || b.busy {
            self.nearest = left;
            self.since = 0.0;
        } else {
            self.since += dt;
        }
        if self.since > TRIES && self.rest <= 0.0 && b.j.on_ground {
            c.jump = true;
            self.rest = AGAIN;
        }
        if self.since > GIVES_UP {
            self.there = true;
            self.stuck = true;
        }
        c
    }
}

/// The point of the path nobody gets to on foot; `None` when all of it can be walked. It walks the path: not for every frame.
pub fn blocked_at(spot: &DrillSpot, world: &World, portals: &Arc<Vec<Portal>>) -> Option<usize> {
    let mut uses = MapUse::new(portals.clone());
    let mut b = Bot::default();
    b.j.pos = spot.pos + up(2.0);
    let mut w = Walker::default();
    let mov = MovementSettings::default();
    let mut length = 0.0;
    for (from, to) in legs(spot) {
        length += flat(from, to);
    }
    // no slower than this, with everything that can hold it back
    let mut t = 0.0;
    while t < 8.0 + length / 100.0 && !w.there {
        let before = b.j.pos.z;
        let mut c = w.walk(spot, &b, STEP);
        let did = uses.step(0, (&mut b.j, &mut b.yaw), &mut c, world, None, true, STEP);
        b.busy = did.busy;
        step_movement(&mut b.j, &c, &mov, world, STEP, &[]);
        if b.j.pos.z < before - 200.0 || b.j.pos.z < spot.pos.z - 5000.0 {
            return Some(w.next);
        }
        t += STEP;
    }
    const FLOOR: f32 = 120.0; // on another floor, over or under it
    let another = |end: &Vec3| (b.j.pos.z - end.z).abs() > FLOOR;
    (w.stuck || !w.there || spot.path.last().is_some_and(another)).then_some(w.next)
}

/// A bot that left its place, for the spike or for the player.
#[derive(Clone, Debug, Default)]
pub struct SpikeRun {
    walker: Walker,
    way: DrillSpot,
}

impl SpikeRun {
    /// cm per second, with some to spare.
    pub const SPEED: f32 = 480.0;

    /// `None`: there is no way.
    pub fn to_spike(routes: &SpikeRoutes, world: &World, from: Vec3) -> Option<Self> {
        let path = routes.from(world, from);
        let end = *path.last()?;
        let before = if path.len() > 1 {
            path[path.len() - 2]
        } else {
            from
        };
        Some(Self {
            walker: Walker::default(),
            way: DrillSpot {
                pos: from,
                path,
                yaw: (end.y - before.y).atan2(end.x - before.x),
                ..Default::default()
            },
        })
    }

    /// To somewhere else, looking there to that side.
    pub fn along(path: Vec<Vec3>, yaw: f32) -> Option<Self> {
        Some(Self {
            walker: Walker::default(),
            way: DrillSpot {
                pos: *path.first()?,
                path,
                yaw,
                ..Default::default()
            },
        })
    }

    pub fn there(&self) -> bool {
        self.walker.there
    }
    pub fn stuck(&self) -> bool {
        self.walker.stuck
    }
    pub fn walk(&mut self, b: &Bot, dt: f32) -> Command {
        self.walker.walk(&self.way, b, dt)
    }

    /// Ahead.
    pub fn faces(&self, pos: Vec3) -> f32 {
        if self.walker.there || self.walker.next >= self.way.path.len() {
            return self.way.yaw;
        }
        let to = self.way.path[self.walker.next];
        if flat(to, pos) < 60.0 {
            self.way.yaw
        } else {
            (to.y - pos.y).atan2(to.x - pos.x)
        }
    }
}

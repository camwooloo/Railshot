//! How bots go along a path.
use crate::bots::Bot;
use crate::math::*;
use crate::player::movement::Command;

/// cm until it stops.
pub(crate) fn braking(speed: f32) -> f32 {
    speed * speed / (2.0 * (3000.0 + 2.4 * speed))
}

/// Where it goes, one point after the other, and where it looks at the last one.
#[derive(Clone, Debug, Default)]
struct Path {
    path: Vec<Vec3>,
    yaw: f32,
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
            seen: None,
        }
    }
}

impl Walker {
    fn walk(&mut self, s: &Path, b: &Bot, dt: f32) -> Command {
        let mut c = Command {
            yaw: b.yaw,
            ..Default::default()
        };
        if self.next >= s.path.len() {
            self.there = true;
        }
        if self.there {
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
        let to = s.path[self.next];
        let left = flat(to, b.j.pos);
        let speed = b.j.horizontal_speed();
        // cm: on another floor, where only a rope takes it
        const HIGHER: f32 = 150.0;
        const LOWER: f32 = 500.0;
        let rises = to.z - b.j.pos.z;
        let level = rises < HIGHER && (rises > -LOWER || !b.j.on_ground) && b.j.rope.is_none();
        const PASSES: f32 = 40.0; // cm: around a corner without stopping
        if !last && left < PASSES && level {
            self.next += 1;
            self.nearest = 1e9;
            self.since = 0.0;
            return self.walk(s, b, dt);
        } else if last && left <= braking(speed) + 6.0 && level {
            self.there = true;
        }
        if self.there {
            return c;
        }

        c.to = Some(to);
        let way = (to.y - b.j.pos.y).atan2(to.x - b.j.pos.x);
        c.forward = (way - b.yaw).cos();
        c.side = (way - b.yaw).sin();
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

/// A bot that left its place, for the player.
#[derive(Clone, Debug, Default)]
pub struct SpikeRun {
    walker: Walker,
    way: Path,
}

impl SpikeRun {
    /// cm per second, with some to spare.
    pub const SPEED: f32 = 480.0;

    /// `None`: there is no way. At its end it looks to that side.
    pub fn along(path: Vec<Vec3>, yaw: f32) -> Option<Self> {
        (!path.is_empty()).then(|| Self {
            walker: Walker::default(),
            way: Path { path, yaw },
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

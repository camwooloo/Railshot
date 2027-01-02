//! What a bot of the deathmatch knows of the others before it sees them: who it hears running or shooting, where they would come out, and
//! the corners it checks when it knows nothing. How well, by rank, is a choice of the original. It never knows of who walks and does not
//! shoot.
use crate::bots::Bot;
use crate::drills::instincts::{comes_out, head_level, towards};
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::random::Random;

/// The last noise of each fighter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Noise {
    /// Its feet.
    pub at: Vec3,
    /// cm from which it is heard.
    pub reach: f32,
    /// Seconds.
    pub left: f32,
}

impl Noise {
    pub const STEPS: f32 = 2500.0;
    pub const SHOT: f32 = 4500.0;
    /// cm per second: walking is slower with any weapon.
    pub const RUNS: f32 = 400.0;
}

#[derive(Clone, Copy, Debug)]
pub struct SenseSkill {
    /// Times the reach.
    pub hears: f32,
    /// Share of the noises it takes notice of, except the closest ones.
    pub heeds: f32,
    /// Seconds to take notice; cm of error.
    pub reacts: f32,
    pub blurs: f32,
    /// Seconds between the corners it checks as it runs.
    pub every: f32,
    /// Seconds.
    pub remembers: f32,
    /// Share of the noises it goes after; and of those, walking when it gets close.
    pub hunts: f32,
    pub sneaks: f32,
}

impl SenseSkill {
    pub fn of(rank: i32) -> Self {
        let t = (rank as f32 / 8.0).clamp(0.0, 1.0);
        let mix = |iron: f32, radiant: f32| iron + (radiant - iron) * t;
        Self {
            hears: mix(0.5, 1.0),
            heeds: mix(0.35, 0.97),
            reacts: mix(0.9, 0.22),
            blurs: mix(450.0, 60.0),
            every: mix(3.2, 1.0),
            remembers: mix(1.5, 4.5),
            hunts: mix(0.2, 0.5),
            sneaks: mix(0.0, 0.45),
        }
    }
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.y - from.y).atan2(to.x - from.x)
}

/// The place itself when it can be seen; otherwise the nearest point of the way from there to here that can.
fn coming_from(world: &World, ways: &Ways, eyes: Vec3, feet: Vec3) -> Vec3 {
    const FAR: f32 = 5000.0; // cm
    const TOO_CLOSE: f32 = 200.0;
    let high = up(Senses::EYES);
    if let Some(beside) = comes_out(world, eyes, feet + high) {
        return beside;
    }
    let (from, to) = (ways.nearest(feet), ways.nearest(eyes - high));
    if from >= 0 && to >= 0 {
        for i in ways.route(from, to, FAR) {
            let p = ways.at(i) + high;
            if length(p - eyes) > TOO_CLOSE && !world.raycast(eyes, p, false).found {
                return p;
            }
        }
    }
    towards(world, eyes, feet + high)
}

#[derive(Clone, Debug)]
pub struct Senses {
    /// Fighters: who it pays attention to, and who it is about to.
    who: i32,
    pending: i32,
    at: Vec3,
    off: Vec3,
    /// Where they would come out, and from and for which places that was worked out.
    opens: Vec3,
    opened_from: Vec3,
    opened_for: Vec3,
    age: f32,
    notice_in: f32,
    news: bool,
    ignores: bool,
    open: bool,
    /// Of the corner it checks: where, for how long, and until the next one.
    yaw: f32,
    pitch: f32,
    left: f32,
    next: f32,
    side: f32,
    step: u32,
}

impl Default for Senses {
    fn default() -> Self {
        Self {
            who: Bot::NOBODY,
            pending: Bot::NOBODY,
            at: Vec3::default(),
            off: Vec3::default(),
            opens: Vec3::default(),
            opened_from: Vec3::default(),
            opened_for: Vec3::default(),
            age: 0.0,
            notice_in: 0.0,
            news: false,
            ignores: false,
            open: false,
            yaw: 0.0,
            pitch: 0.0,
            left: 0.0,
            next: 1.0,
            side: 1.0,
            step: 0,
        }
    }
}

impl Senses {
    pub const EYES: f32 = 165.0;
    /// cm: closer than this it keeps its aim where they would come out.
    pub const NEAR: f32 = 2000.0;

    pub fn new(rng: &mut Random) -> Self {
        Self {
            step: rng.bits() % 24,
            next: rng.between(0.2, 1.2),
            side: rng.side(),
            ..Default::default()
        }
    }

    /// The last one it took notice of, once.
    pub fn take_news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }
    pub fn knows(&self) -> bool {
        self.who != Bot::NOBODY
    }
    pub fn at(&self) -> Vec3 {
        self.at
    }

    /// It was hit from there, or just lost them.
    pub fn told(&mut self, who: i32, at: Vec3) {
        (self.who, self.pending) = (who, who);
        self.at = at;
        self.off = Vec3::default();
        self.age = 0.0;
        self.news = true;
        self.open = false;
    }

    /// Once per step. `noises`: of all the fighters; `me`: its own place there.
    pub fn listen(
        &mut self,
        feet: Vec3,
        me: usize,
        noises: &[Noise],
        s: &SenseSkill,
        dt: f32,
        rng: &mut Random,
    ) {
        const FLOOR: f32 = 2.0; // each cm up or down counts as this many
        const STAYS: f32 = 0.7;
        const CLOSE: f32 = 900.0;
        const AGAIN: f32 = 1.5;
        if self.knows() {
            self.age += dt;
            if self.age > s.remembers {
                self.who = Bot::NOBODY;
            }
        }
        let mut nearest = None;
        let mut least = 1e9;
        for (k, n) in noises.iter().enumerate() {
            if k == me || n.left <= 0.0 {
                continue;
            }
            let d = flat(n.at, feet) + FLOOR * (n.at.z - feet.z).abs();
            if d > n.reach * s.hears {
                continue;
            }
            // it stays with the one it was paying attention to, unless another is much closer
            let counts = if k as i32 == self.who { d * STAYS } else { d };
            if counts < least {
                (least, nearest) = (counts, Some(k));
            }
        }
        let Some(k) = nearest else {
            self.pending = self.who;
            return;
        };
        let (at, k) = (noises[k].at, k as i32);
        if k == self.who {
            self.at = at + self.off;
            self.age = 0.0;
            return;
        }
        if k != self.pending {
            self.pending = k;
            self.ignores = least > CLOSE && rng.unit() > s.heeds;
            self.notice_in = if self.ignores {
                AGAIN
            } else {
                s.reacts * rng.between(0.7, 1.4)
            };
        }
        self.notice_in -= dt;
        if self.notice_in > 0.0 {
            return;
        }
        if self.ignores {
            self.pending = self.who; // and it may hear it the next time
            return;
        }
        let g = rng.between(0.0, std::f32::consts::TAU);
        let wrong = s.blurs * rng.between(0.3, 1.0);
        self.told(k, at);
        self.off = ahead(g) * wrong;
        self.at = at + self.off;
    }

    /// A side that is open, rather the one it did not look to the last time.
    fn check(&mut self, world: &World, eyes: Vec3, straight: f32, rests: bool, rng: &mut Random) {
        const OFFS: [f32; 5] = [35.0, 60.0, 90.0, 120.0, 165.0]; // degrees
        const REACH: f32 = 2500.0; // cm
        const OPEN: f32 = 500.0;
        let mut best = 0.0;
        for off in OFFS {
            for side in [self.side, -self.side] {
                let yaw = straight + side * off * DEGREES;
                let wall = world.raycast(eyes, eyes + ahead(yaw) * REACH, false);
                let open = if wall.found { wall.t * REACH } else { REACH };
                // behind it less often, and even less as it runs
                let behind = match (off > 100.0, rests) {
                    (true, true) => 0.7,
                    (true, false) => 0.35,
                    _ => 1.0,
                };
                let same = if side == self.side { 1.0 } else { 0.5 };
                let note = open * rng.between(0.3, 1.0) * same * behind;
                if open > OPEN && note > best {
                    (best, self.yaw) = (note, yaw);
                }
            }
        }
        self.side = -self.side;
        if best <= 0.0 {
            return;
        }
        self.pitch = head_level(world, eyes, self.yaw);
        self.left = if rests {
            rng.between(0.45, 1.0)
        } else {
            rng.between(0.3, 0.55)
        };
    }

    /// Where to look: the yaw, and the pitch where it matters. `straight`: where it is going, or was told to look; `rests`: it is not
    /// going anywhere.
    pub fn look(
        &mut self,
        world: &World,
        ways: &Ways,
        feet: Vec3,
        straight: f32,
        rests: bool,
        s: &SenseSkill,
        dt: f32,
        rng: &mut Random,
    ) -> (f32, Option<f32>) {
        const MOVED: f32 = 120.0;
        const GLANCE: f32 = 0.6;
        let eyes = feet + up(Self::EYES);
        self.left -= dt;
        self.next -= dt;
        if self.knows() {
            let first = !self.open;
            let moved = || {
                length(eyes - self.opened_from) > MOVED || length(self.at - self.opened_for) > MOVED
            };
            let again = !first && {
                self.step = self.step.wrapping_add(1);
                self.step.is_multiple_of(24)
            };
            if first || (again && moved()) {
                self.opens = coming_from(world, ways, eyes, self.at);
                self.opened_from = eyes;
                self.opened_for = self.at;
                self.open = true;
            }
            let yaw = yaw_to(eyes, self.opens);
            let pitch = (self.opens.z - eyes.z).atan2(flat(self.opens, eyes).max(60.0));
            if rests || length(self.at - feet) < Self::NEAR {
                return (yaw, Some(pitch));
            }
            // somebody far: a look there, and on
            if first {
                (self.yaw, self.pitch, self.left) = (yaw, pitch, GLANCE);
                self.next = self.left + s.every;
            }
        }
        if self.left <= 0.0 && self.next <= 0.0 {
            self.check(world, eyes, straight, rests, rng);
            let until = if rests {
                rng.between(0.0, 0.3)
            } else {
                rng.between(0.6, 1.3)
            };
            self.next = self.left.max(0.0) + s.every * until;
        }
        if self.left > 0.0 {
            return (self.yaw, Some(self.pitch));
        }
        (straight, None)
    }
}

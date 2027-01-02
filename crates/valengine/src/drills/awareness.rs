//! What the bots of a drill know together about the player, as a team that talks: who one of them sees, who they hear, and from where
//! an ally was killed. From there on the player may be as far as they could walk since then, less every place that a bot looks at
//! and finds empty. Nothing here ever says where the player really is.
use crate::bots::Bot;
use crate::drills::plan::DrillPlan;
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::Player;
use std::sync::Arc;

const EYES: f32 = 165.0;
/// Half of what a bot sees ahead, in radians, as in `Bots::watch`.
pub(crate) const VIEW: f32 = 0.96;
pub(crate) const TURN: f32 = std::f32::consts::TAU;

/// The ways given, or those of the map around the places of a drill.
pub fn ways_for(plan: &DrillPlan, world: &World, ways: Option<Arc<Ways>>) -> Arc<Ways> {
    ways.unwrap_or_else(|| {
        let mut starts = vec![plan.start];
        starts.extend(plan.spots.iter().map(|s| s.pos));
        let mut r = Ways::default();
        r.find(world, &starts);
        Arc::new(r)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Steps,
    Shot,
    Defuse,
    Seen,
    Death,
}

#[derive(Clone, Copy, Debug)]
pub struct Happened {
    /// Another one: something happened.
    pub number: i32,
    pub kind: Kind,
    /// The feet of the player when it happened.
    pub at: Vec3,
    /// Of a death.
    pub ally: Vec3,
    /// Seconds.
    pub since: f32,
    /// cm from which it is heard, for what one hears.
    pub reach: f32,
}

impl Default for Happened {
    fn default() -> Self {
        Self {
            number: 0,
            kind: Kind::Steps,
            at: Vec3::default(),
            ally: Vec3::default(),
            since: 1e9,
            reach: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Place {
    point: i32,
    /// Since when, in the time of `now`.
    from: f32,
}

pub struct Awareness {
    ways: Arc<Ways>,
    news: Happened,
    /// Of this step, only to take from it what is seen or heard.
    player: Vec3,
    now: f32,
    spreads: f32,
    steps: f32,
    shot_at: f32,
    seen_at: f32,
    /// cm from the player to the closest bot, in this step and in the last one.
    near: f32,
    nearest: f32,
    /// Somebody sees the player.
    seen: bool,
    shot_from: Vec3,
    all: Vec<Place>,
    is_in: Vec<bool>,
    next: usize,
    turn: u32,
}

impl Awareness {
    pub fn new(ways: Arc<Ways>) -> Self {
        Self {
            ways,
            news: Happened::default(),
            player: Vec3::default(),
            now: 0.0,
            spreads: 0.0,
            steps: 0.0,
            shot_at: -1e9,
            seen_at: -1e9,
            near: 1e9,
            nearest: 1e9,
            seen: false,
            shot_from: Vec3::default(),
            all: Vec::new(),
            is_in: Vec::new(),
            next: 0,
            turn: 0,
        }
    }

    pub fn ways(&self) -> &Ways {
        &self.ways
    }
    pub fn places(&self) -> usize {
        self.all.len()
    }

    pub fn clear(&mut self) {
        self.news = Happened::default();
        self.all.clear();
        self.is_in.clear();
        self.is_in.resize(self.ways.len(), false);
        self.now = 0.0;
        self.spreads = 0.0;
        self.shot_at = -1e9;
        self.seen_at = -1e9;
        self.seen = false;
        self.steps = 0.0;
        self.near = 1e9;
        self.nearest = 1e9;
    }

    /// `None` when nobody knows anything, or it was too long ago.
    pub fn news(&self) -> Option<Happened> {
        const FORGETS: [f32; 5] = [4.0, 6.0, 3.0, 10.0, 10.0]; // seconds, by kind
        let n = self.news;
        (n.number != 0 && n.since < FORGETS[n.kind as usize]).then_some(n)
    }

    fn add(&mut self, point: i32, from: f32) {
        if point < 0 || self.is_in[point as usize] {
            return;
        }
        self.is_in[point as usize] = true;
        self.all.push(Place { point, from });
    }

    /// Every point that is that close by foot.
    fn around(&mut self, feet: Vec3, radius: f32) {
        if self.is_in.len() != self.ways.len() {
            self.is_in.resize(self.ways.len(), false);
        }
        for p in self.all.drain(..) {
            self.is_in[p.point as usize] = false;
        }
        let ways = self.ways.clone();
        self.add(ways.nearest(feet), self.now);
        let mut i = 0;
        while i < self.all.len() {
            for &k in ways.around(self.all[i].point) {
                if flat(ways.at(k), feet) < radius {
                    self.add(k, self.now);
                }
            }
            i += 1;
        }
    }

    /// The same thing going on, as the steps of one run, is not news again.
    fn happened(&mut self, kind: Kind, feet: Vec3, reach: f32) {
        const SAME: f32 = 500.0; // cm
        const GOES_ON: f32 = 2.0; // seconds
        const RADIUS: [f32; 5] = [250.0, 200.0, 100.0, 100.0, 250.0]; // cm around, by kind: how well each one says the place
        let n = &mut self.news;
        let goes_on = n.number != 0
            && n.kind >= kind
            && n.since < GOES_ON
            && flat(n.at, feet) < SAME
            && kind != Kind::Death;
        if !goes_on {
            n.number += 1;
            n.kind = kind;
            n.at = feet;
            n.reach = reach;
        }
        n.since = 0.0;
        self.around(feet, RADIUS[kind as usize]);
    }

    /// Once per step: running is heard by who is near, walking is not.
    pub fn step(&mut self, p: &Player, dt: f32) {
        const RUNS: f32 = 400.0; // cm per second, walking is slower with any weapon
        const STEPS: f32 = 2200.0; // cm
        const EACH: f32 = 0.3; // seconds
        self.now += dt;
        self.news.since += dt;
        self.player = p.pos;
        if std::mem::take(&mut self.seen) {
            self.seen_at = self.now;
        }
        self.nearest = std::mem::replace(&mut self.near, 1e9);
        self.steps += dt;
        if p.on_ground && p.horizontal_speed() >= RUNS && self.steps > EACH && self.nearest < STEPS
        {
            self.steps = 0.0;
            self.happened(Kind::Steps, p.pos, STEPS);
        }
        self.spreads += dt;
        if self.spreads > 0.25 {
            self.spreads = 0.0;
            self.spread();
        }
    }

    pub fn shot(&mut self, eyes: Vec3) {
        const REACH: f32 = 3500.0;
        self.shot_from = eyes - up(EYES);
        self.shot_at = self.now;
        if self.nearest < REACH {
            self.happened(Kind::Shot, self.shot_from, REACH);
        }
    }

    pub fn defuse(&mut self, spike: Vec3) {
        self.happened(Kind::Defuse, spike, 6100.0); // FogOfWarAudibleDistance
    }

    /// A door that opened or a portal that took somebody.
    pub fn noise(&mut self, at: Vec3) {
        const REACH: f32 = 2200.0; // cm, as the steps
        if self.nearest < REACH {
            self.happened(Kind::Steps, at, REACH);
        }
    }

    /// Of an ally. Whoever killed it had it in sight. The shot says from where; without one, it was a knife.
    pub fn death(&mut self, feet: Vec3) {
        let from = if self.now - self.shot_at < 0.3 {
            self.shot_from
        } else {
            feet
        };
        self.happened(Kind::Death, from, 1e9);
        self.news.ally = feet;
    }

    /// Once per step of each bot: who it sees, and what it finds empty.
    pub fn look(&mut self, b: &Bot, world: &World) {
        const LOST: f32 = 0.3;
        const LOOKS: usize = 10;
        const FLOOR: f32 = 450.0;
        if (b.j.pos.z - self.player.z).abs() < FLOOR {
            self.near = self.near.min(flat(b.j.pos, self.player));
        }
        if b.aware && b.sees_player {
            let first = self.now - self.seen_at > LOST;
            self.seen = true;
            self.seen_at = self.now;
            if first || self.news.kind != Kind::Seen {
                if self.news.kind != Kind::Death || self.news.since > 1.0 {
                    self.happened(Kind::Seen, self.player, 1e9);
                }
            } else {
                self.news.at = self.player;
                self.news.since = 0.0;
                // the place itself follows, a few times per second
                self.next = self.next.wrapping_add(1);
                if self.next.is_multiple_of(16) {
                    self.around(self.player, 100.0);
                }
            }
            return;
        }
        if self.all.is_empty() {
            return;
        }
        self.turn = self.turn.wrapping_add(1);
        if !self.turn.is_multiple_of(4) {
            return;
        }
        let eyes = b.j.pos + up(EYES);
        for _ in 0..LOOKS {
            if self.all.is_empty() {
                break;
            }
            let i = self.next % self.all.len();
            self.next = self.next.wrapping_add(1);
            let at = self.ways.at(self.all[i].point) + up(EYES);
            let d = at - eyes;
            let ahead = remainder(d.y.atan2(d.x) - b.yaw, TURN).abs() < VIEW;
            if (!ahead && flat(at, eyes) > 150.0) || !world.sees(eyes, at) {
                continue;
            }
            self.is_in[self.all[i].point as usize] = false;
            self.all.swap_remove(i);
        }
    }

    /// As far as somebody careful goes: whoever runs is heard.
    fn spread(&mut self) {
        const SPEED: f32 = 280.0; // cm per second
        const MOST: usize = 1500;
        if self.news().is_none() {
            return;
        }
        let ways = self.ways.clone();
        for i in 0..self.all.len() {
            if self.all.len() >= MOST {
                break;
            }
            let Place { point, from } = self.all[i];
            for &k in ways.around(point) {
                let then = from + flat(ways.at(k), ways.at(point)) / SPEED;
                if then <= self.now {
                    self.add(k, then);
                }
            }
            for l in ways.links(point) {
                let then = from + l.cost / SPEED;
                if then <= self.now {
                    self.add(l.to, then);
                }
            }
        }
    }

    pub fn maybe(&self, point: i32) -> bool {
        point >= 0 && self.is_in.get(point as usize) == Some(&true)
    }

    /// A point of `ways()` where the player may be: the one it could be in for longer; -1: none. `before`: the last answer, which stays
    /// while it holds.
    pub fn expected(&self, before: i32) -> i32 {
        if self.news().is_none() {
            return -1;
        }
        if self.maybe(before) && flat(self.ways.at(before), self.news.at) < 900.0 {
            return before;
        }
        let (mut best, mut least) = (-1, 1e9f32);
        for p in &self.all {
            let worth = p.from * 300.0 + flat(self.ways.at(p.point), self.news.at);
            if worth < least {
                least = worth;
                best = p.point;
            }
        }
        best
    }
}

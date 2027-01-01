//! What makes the bots of the drills aim and fight as people do: the aim waits at the height of a head, where the player would show up;
//! what the team learns of the player (`Awareness`) moves it to where they would come from; and between bursts one sidesteps, or crouches
//! while it sprays. `Reaction` is what it does with its feet about the same news, instead of going on as if nothing had happened.
use crate::bots::Bot;
use crate::drills::awareness::{Awareness, Kind, TURN, VIEW};
use crate::drills::walker::SpikeRun;
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, STEP};
use crate::random::Random;

const EYES: f32 = 165.0;

/// How far up or down to look, from there and to that side, to be at the height of the head of who walks there.
pub fn head_level(world: &World, eyes: Vec3, yaw: f32) -> f32 {
    const FROM: f32 = 400.0;
    const EACH: f32 = 200.0;
    const UNTIL: f32 = 2600.0;
    const BELOW: f32 = 900.0;
    let way = ahead(yaw);
    let mut pitch = 0.0;
    let mut d = FROM;
    while d <= UNTIL {
        let over = eyes + way * d;
        if world.raycast(eyes, over, false).found {
            break;
        }
        let ground = world.raycast(over, over - up(BELOW), false);
        if ground.found {
            let head = over + up(EYES - BELOW * ground.t);
            if !world.raycast(eyes, head, false).found {
                pitch = (head.z - eyes.z).atan2(d);
            }
        }
        d += EACH;
    }
    pitch
}

/// Where a player heard at that place would come into sight: the nearest point beside it that can be seen. `None` when there is none.
pub fn comes_out(world: &World, eyes: Vec3, heard: Vec3) -> Option<Vec3> {
    const EACH: f32 = 60.0;
    const TRIES: i32 = 8;
    if !world.raycast(eyes, heard, false).found {
        return Some(heard);
    }
    let g = (heard.y - eyes.y).atan2(heard.x - eyes.x);
    let right = vec3(-g.sin(), g.cos(), 0.0);
    for k in 1..=TRIES {
        for side in [1.0, -1.0] {
            let p = heard + right * (k as f32 * EACH * side);
            // somewhere it can walk to from there, not on the other side of a wall
            if !world.raycast(eyes, p, false).found && !world.raycast(heard, p, true).found {
                return Some(p);
            }
        }
    }
    None
}

/// Where to look from there at who is heard and cannot come into sight: the nearest opening to that side, not the wall between them.
pub fn towards(world: &World, eyes: Vec3, heard: Vec3) -> Vec3 {
    const EACH: f32 = 0.21; // radians
    const OPEN: f32 = 450.0; // cm
    const LOOKS: f32 = 900.0;
    const TRIES: i32 = 5;
    let g = (heard.y - eyes.y).atan2(heard.x - eyes.x);
    let along = |yaw: f32| eyes + ahead(yaw) * LOOKS;
    for k in 0..=TRIES {
        for side in [1.0, -1.0] {
            let to = along(g + side * k as f32 * EACH);
            let wall = world.raycast(eyes, to, false);
            if !wall.found || wall.t * LOOKS > OPEN {
                return to;
            }
        }
    }
    along(g)
}

#[derive(Clone, Debug)]
pub struct Instincts {
    aim: Option<Vec3>,
    noticed: Option<Kind>,
    /// Numbers of the news: the one it is about to take notice of, and the last one it did.
    pending: i32,
    knows: i32,
    place: i32,
    aimed_at: i32,
    aimed_from: Vec3,
    /// Seconds until it takes notice.
    turns_in: f32,
    slow: f32,
    /// Also turns its back to what it watches for steps far away.
    keen: bool,
    /// Where the fight began.
    from: Vec3,
    began: bool,
    ducks: bool,
    blocked: bool,
    /// Of the sidesteps: which way, for how long, and until it turns.
    side: f32,
    since: f32,
    every: f32,
    step: u32,
}

impl Default for Instincts {
    fn default() -> Self {
        Self {
            aim: None,
            noticed: None,
            pending: 0,
            knows: 0,
            place: -1,
            aimed_at: -1,
            aimed_from: Vec3::default(),
            turns_in: 0.0,
            slow: 0.3,
            keen: true,
            from: Vec3::default(),
            began: false,
            ducks: false,
            blocked: false,
            side: 1.0,
            since: 0.0,
            every: 0.3,
            step: 0,
        }
    }
}

impl Instincts {
    pub const EYES: f32 = EYES;

    /// Somebody new, with ways of their own.
    pub fn new(rng: &mut Random) -> Self {
        Self {
            ducks: rng.unit() < 0.3,
            side: if rng.unit() < 0.5 { 1.0 } else { -1.0 },
            every: 0.22 + 0.2 * rng.unit(),
            slow: 0.18 + 0.3 * rng.unit(),
            keen: rng.unit() < 0.6,
            step: rng.bits() % 16,
            ..Default::default()
        }
    }

    pub fn warned(&self) -> bool {
        self.aim.is_some()
    }
    /// Of the ways: where it takes the player to be.
    pub fn place(&self) -> i32 {
        if self.aim.is_some() { self.place } else { -1 }
    }
    /// Once, when it takes notice.
    pub fn noticed(&mut self) -> Option<Kind> {
        self.noticed.take()
    }
    /// The fight is over.
    pub fn calm(&mut self) {
        self.began = false;
    }

    /// Where the player would come into sight from the place they should be in: that place, the corner of the way from it to here, or the
    /// opening nearest to it. `None` when it is behind a wall on the side the bot already watches, with nothing better to look at.
    fn opening(&self, mind: &Awareness, world: &World, eyes: Vec3, yaw: f32) -> Option<Vec3> {
        const FAR: f32 = 5000.0; // cm
        const WIDE: f32 = 1.9; // radians: a corner farther to the side than this says little of where they are
        let ways = mind.ways();
        let at = ways.at(self.place) + up(EYES);
        if let Some(beside) = comes_out(world, eyes, at) {
            return Some(beside);
        }
        let side = |p: Vec3| (p.y - eyes.y).atan2(p.x - eyes.x);
        let apart = |a: f32, b: f32| remainder(a - b, TURN).abs();
        for i in ways.route(self.place, ways.nearest(eyes - up(EYES)), FAR) {
            let p = ways.at(i) + up(EYES);
            if length(p - eyes) > 200.0
                && apart(side(p), side(at)) < WIDE
                && !world.raycast(eyes, p, false).found
            {
                return Some(p);
            }
        }
        if apart(side(at), yaw) < VIEW {
            return None;
        }
        Some(towards(world, eyes, at))
    }

    /// Once per step. `eyes`: from where it will see the player, which is not where it is when it still has to come out.
    /// `yaw`, `pitch`: where it looks when it knows nothing. It takes a moment to turn, longer for what another one tells it.
    pub fn watch(
        &mut self,
        b: &mut Bot,
        mind: &Awareness,
        world: &World,
        eyes: Vec3,
        yaw: f32,
        pitch: f32,
        looks: bool,
    ) {
        const FAR: f32 = 3500.0; // cm
        const FLOOR: f32 = 450.0;
        const CLOSE: f32 = 1400.0;
        const MOVES: f32 = 60.0;
        const TOLD: f32 = 0.25; // seconds more to hear it from another one
        let news = if looks { mind.news() } else { None };
        match &news {
            None => {
                self.aim = None;
                self.noticed = None;
                self.pending = self.knows;
                self.aimed_at = -1;
                self.place = -1;
            }
            Some(n) if n.number != self.pending && n.number != self.knows => {
                let d = n.at - eyes;
                let hears = length(d) < n.reach && d.z.abs() < FLOOR;
                // one of the steps after the other does not make it start over
                if self.pending == self.knows {
                    self.turns_in = if hears { self.slow } else { self.slow + TOLD };
                }
                self.pending = n.number;
            }
            _ => {}
        }
        if let Some(n) = &news
            && self.pending != self.knows
        {
            self.turns_in -= STEP;
            if self.turns_in <= 0.0 {
                self.knows = self.pending;
                let d = n.at - eyes;
                let far = length(d);
                let in_view = remainder(d.y.atan2(d.x) - yaw, TURN).abs() < VIEW;
                if far < FAR
                    && (self.keen
                        || in_view
                        || far < CLOSE
                        || (n.kind != Kind::Steps && n.kind != Kind::Seen))
                {
                    self.noticed = Some(n.kind);
                    self.place = mind.expected(-1);
                    self.step = 15;
                }
            }
        }
        self.step = self.step.wrapping_add(1);
        if self.step.is_multiple_of(16) && news.is_some() && self.place >= 0 {
            self.place = mind.expected(self.place);
            if self.place < 0 {
                self.aim = None;
                self.aimed_at = -1;
            } else if self.place != self.aimed_at || length(eyes - self.aimed_from) > MOVES {
                self.aim = self.opening(mind, world, eyes, yaw);
                self.aimed_at = self.place;
                self.aimed_from = eyes;
            }
        }
        let Some(aim) = self.aim else {
            b.faces = Some(yaw);
            b.nods = pitch;
            return;
        };
        let d = aim - eyes;
        b.faces = Some(d.y.atan2(d.x));
        b.nods = d.z.atan2(d.x.hypot(d.y).max(60.0));
    }

    /// The steps while it fights; one that is crouched, behind something low, stays there.
    pub fn fight(&mut self, b: &Bot, world: &World, crouched: bool, dt: f32) -> Command {
        const STOPS: f32 = 0.13; // seconds before the next shot
        const ROOM: f32 = 95.0; // cm to each side
        const AHEAD: f32 = 75.0; // and to look for a wall or an edge
        if !self.began {
            self.began = true;
            self.from = b.j.pos;
            self.since = 0.0;
        }
        let mut c = Command {
            yaw: b.yaw,
            crouch: crouched || (self.ducks && b.shooting && b.n_shot > 1),
            ..Default::default()
        };
        if crouched || b.shooting || b.n_shot == 0 || b.wait < STOPS {
            return c;
        }
        self.since += dt;
        let right = vec3(-b.yaw.sin(), b.yaw.cos(), 0.0);
        let d = b.j.pos - self.from;
        let off = d.x * right.x + d.y * right.y;
        if self.since > self.every || off * self.side > ROOM {
            if off * self.side > 0.0 {
                self.side = -self.side;
            }
            self.since = 0.0;
        }
        self.step = self.step.wrapping_add(1);
        if self.step.is_multiple_of(8) || self.since == 0.0 {
            let open = |side: f32| {
                let p = b.j.pos + right * (side * AHEAD);
                let (low, chest) = (up(40.0), up(100.0));
                !world.raycast(b.j.pos + chest, p + chest, true).found
                    && !world.raycast(b.j.pos + low, p + low, true).found
                    && world.raycast(p + low, p - low, true).found
            };
            self.blocked = !open(self.side);
            if self.blocked && open(-self.side) {
                self.side = -self.side;
                self.since = 0.0;
                self.blocked = false;
            }
        }
        if !self.blocked {
            c.side = self.side;
        }
        c
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Does {
    #[default]
    Nothing,
    Holds,
    Goes,
    Returns,
}

/// Between one thing and the next: holds where it is, goes for the player, or comes back from it. It goes to where the player should be
/// by what the team knows when it leaves, never after where they are.
#[derive(Clone, Debug, Default)]
pub struct Reaction {
    does: Does,
    run: SpikeRun,
    away: bool,
    saw_it: bool,
    /// Seconds until it goes on, and since it lost sight of the player.
    left: f32,
    lost: f32,
}

impl Reaction {
    pub fn does(&self) -> Does {
        self.does
    }
    /// Out of its place.
    pub fn away(&self) -> bool {
        self.away
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// Ahead.
    pub fn faces(&self, pos: Vec3) -> f32 {
        self.run.faces(pos)
    }
    /// It is on its way.
    pub fn runs(&self) -> bool {
        matches!(self.does, Does::Goes | Does::Returns)
    }

    fn hold(&mut self, seconds: f32) {
        self.does = Does::Holds;
        self.left = seconds;
    }

    /// Once per step, after `Instincts::watch`. `leaves`: may go; `home`: where it comes back to, or nowhere.
    pub fn step(
        &mut self,
        b: &Bot,
        mind: &Awareness,
        world: &World,
        instincts: &mut Instincts,
        leaves: bool,
        home: Option<Vec3>,
        dt: f32,
        rng: &mut Random,
    ) {
        const LOSES_IT: f32 = 0.35; // seconds
        const NEAR: f32 = 2600.0; // cm of walking to where they should be
        let mut news = instincts.noticed();
        if b.fights() {
            self.saw_it = true;
            self.lost = 0.0;
            if self.does == Does::Holds {
                self.left = self.left.max(0.8);
            }
            return;
        }
        if self.saw_it {
            self.lost += dt;
            if self.lost > LOSES_IT {
                self.saw_it = false;
                news = Some(Kind::Seen);
            }
        }
        if self.does == Does::Holds {
            self.left -= dt;
            if self.left <= 0.0 {
                self.does = Does::Nothing;
                if self.away
                    && let Some(home) = home
                {
                    let way = mind.ways().walk(world, b.j.pos, home, Ways::MOST);
                    if let Some(run) = SpikeRun::along(way, b.yaw) {
                        self.run = run;
                        self.does = Does::Returns;
                    }
                }
            }
        }
        if self.does == Does::Goes && (self.run.there() || self.run.stuck()) {
            self.hold(rng.between(1.0, 2.5));
        }
        if self.does == Does::Returns && (self.run.there() || self.run.stuck()) {
            self.does = Does::Nothing;
            self.away = false;
        }
        let Some(news) = news else { return };
        if !b.j.on_ground || news == Kind::Defuse {
            return;
        }
        // of each 100, by kind of news: how many go for it, and how many wait for them where they are
        const SHARES: [(i32, i32); 5] = [(8, 40), (12, 45), (0, 0), (32, 40), (50, 32)];
        let (goes, holds) = SHARES[news as usize];
        let place = mind.expected(instincts.place());
        let roll = (rng.bits() % 100) as i32;
        if place < 0 {
            return;
        }
        let at = mind.ways().at(place);
        let d = at - b.j.pos;
        if leaves && roll < goes {
            let way = mind.ways().walk(world, b.j.pos, at, NEAR);
            if let Some(run) = SpikeRun::along(way, d.y.atan2(d.x)) {
                self.run = run;
                self.does = Does::Goes;
                self.away = true;
                return;
            }
        }
        if self.does != Does::Goes && roll < goes + holds && d.x.hypot(d.y) < NEAR {
            self.hold(rng.between(0.8, 2.4));
        }
    }

    pub fn walk(&mut self, b: &Bot, dt: f32) -> Command {
        if self.runs() {
            return self.run.walk(b, dt);
        }
        Command {
            yaw: b.yaw,
            ..Default::default()
        }
    }
}

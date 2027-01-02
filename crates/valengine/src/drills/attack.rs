//! The drills made in the editor: the player clears a place. Each round draws some of the marked bots; they hold what they look at or
//! come out of their cover, and it ends when all of them are dead, the time is over or the player dies. With a spike planted by the player
//! they leave their places to take it back: one of them goes to defuse it, and those who came along spread out to hold the ways to it. It
//! is also won when it explodes.
use crate::bots::{Bot, BotGun, BotPilot, BotRules};
use crate::drills::awareness::{Awareness, TURN, VIEW, ways_for};
use crate::drills::instincts::{Does, Instincts, Reaction, head_level};
use crate::drills::plan::{DrillPlan, DrillSpot, OpenWay};
use crate::drills::spike_routes::SpikeRoutes;
use crate::drills::walker::{AIR, EYES, SpikeRun, Walker, Watched, braking};
use crate::drills::{COUNTDOWN, Drill, DrillPlace, News};
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, Player, STEP};
use crate::random::Random;
use crate::spike::{Spike, SpikeState};
use std::sync::Arc;

/// In Gold; the reaction runs from the moment it sees the player, even while it still moves.
pub(crate) const REACTION: f32 = 0.66;
pub(crate) const AT_HEAD: f32 = 0.25;
/// Seconds until it can shoot again from which it goes back behind its cover.
const LONG_WAIT: f32 = 0.9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenerState {
    #[default]
    Hidden,
    Opening,
    Out,
    Returning,
}

/// A bot going from where it hides to where it opens, and back.
#[derive(Clone, Debug, Default)]
pub struct Opener {
    pub state: OpenerState,
    /// Seconds in this state.
    pub since: f32,
    pub jumped: bool,
}

impl Opener {
    pub fn go(&mut self, s: OpenerState) {
        *self = Self {
            state: s,
            ..Default::default()
        };
    }

    pub fn walk(&mut self, spot: &DrillSpot, b: &Bot, dt: f32) -> Command {
        use OpenerState::*;
        let mut c = Command {
            yaw: b.yaw,
            ..Default::default()
        };
        self.since += dt;
        let Some(opens) = spot.opens else {
            self.state = Hidden;
            c.crouch = spot.crouched;
            return c;
        };
        let to = match self.state {
            Hidden => {
                c.crouch = spot.crouched;
                return c;
            }
            Out => {
                c.crouch = spot.way == OpenWay::Crouch;
                return c;
            }
            Opening => opens,
            Returning => spot.pos,
        };
        let left = flat(to, b.j.pos);
        let speed = b.j.horizontal_speed();
        let way = (to.y - b.j.pos.y).atan2(to.x - b.j.pos.x);
        let run = |c: &mut Command| {
            c.forward = (way - b.yaw).cos();
            c.side = (way - b.yaw).sin();
        };
        let jumps = self.state == Opening && spot.way == OpenWay::Jump;
        // whoever finds something in the way stays where it is
        const STUCK: f32 = 4.0;
        if self.since > STUCK
            || (!jumps && left <= braking(speed) + 6.0)
            || (jumps && self.jumped && b.j.on_ground && self.since > 0.1)
        {
            self.go(if self.state == Opening { Out } else { Hidden });
            return c;
        }
        if jumps {
            // off the ground so as to land there; from close by, right away
            if !b.j.on_ground {
                self.jumped = true;
                if left > 30.0 {
                    run(&mut c);
                }
                return c;
            }
            run(&mut c);
            if speed > 100.0 && left - braking(speed) <= speed * AIR {
                c.jump = true;
            }
            return c;
        }
        c.walk = self.state == Opening && spot.way == OpenWay::Walk;
        run(&mut c);
        c
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum End {
    #[default]
    None,
    Cleared,
    TimeOut,
    Died,
    Defused,
    Exploded,
}

/// From its place to the spike, when it is its turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Turn {
    #[default]
    Waits,
    Goes,
    Defuses,
    Holds,
    Cannot,
}

#[derive(Clone, Default)]
struct Actor {
    spot: usize,
    /// The spot, coming out a little more or less than marked.
    is: DrillSpot,
    opener: Opener,
    instincts: Instincts,
    reaction: Reaction,
    feet: Vec3,
    /// Seconds in sight before going back; 0: it comes to fight.
    shows: f32,
    /// Went back to reload or after showing itself, and comes again.
    covers: bool,
    /// Seconds between the player being in sight and coming out.
    delay: f32,
    /// Somebody next to it came out.
    called: bool,
    came: bool,
    placed: bool,
    dead: bool,
    /// Seconds without seeing the player.
    lost: f32,
    gun: BotGun,
    turn: Turn,
    /// Seconds until it goes.
    patience: f32,
    /// Comes along with another one, to hold a post.
    follows: bool,
    /// Stops near the spike until the others are at theirs.
    waits: bool,
    /// Seconds it already waited for them.
    regroups: f32,
    /// Of `SpikeRoutes::posts`.
    post: usize,
    tries: i32,
    run: SpikeRun,
}

/// While a function works on one actor, that one is out of the list: whoever goes through the others skips its place, `which`.
pub struct AttackDrill {
    plan: DrillPlan,
    mind: Awareness,
    routes: SpikeRoutes,
    rng: Random,
    drawn: Vec<usize>,
    actors: Vec<Actor>,
    eye: Vec3,
    /// Of each bot: cm of walking to the spike, while it holds a post.
    away: Vec<f32>,
    /// Of each spot: how far up or down a head would be.
    level: Vec<f32>,
    spike: Option<Spike>,
    wait: f32,
    end: End,
    left: f32,
    played: f32,
    since_end: f32,
    down_at: f32,
    best: f32,
    killed: i32,
    gone: usize,
    wins: i32,
    losses: i32,
    is_best: bool,
    step: usize,
}

impl AttackDrill {
    /// Seconds between the end of a round and the next one.
    pub const SHOWN: f32 = 2.4;
    pub const DEAD: f32 = 1.9;
    pub const EXPLODED: f32 = 6.2;

    /// `ways`: of the whole map, when somebody already walked it.
    pub fn new(plan: DrillPlan, world: &World, ways: Option<Arc<Ways>>) -> Self {
        let level = plan
            .spots
            .iter()
            .map(|s| head_level(world, s.looks_from() + up(EYES), s.yaw))
            .collect();
        let mut routes = SpikeRoutes::default();
        if let Some(spike) = &plan.spike {
            let places: Vec<Vec3> = plan.spots.iter().map(|s| s.pos).collect();
            routes.find(world, spike.pos, &places, ways.as_ref());
        }
        Self {
            mind: Awareness::new(ways_for(&plan, world, ways)),
            plan,
            routes,
            rng: Random::new(1),
            drawn: Vec::new(),
            actors: Vec::new(),
            eye: Vec3::default(),
            away: Vec::new(),
            level,
            spike: None,
            wait: COUNTDOWN,
            end: End::None,
            left: 0.0,
            played: 0.0,
            since_end: 0.0,
            down_at: -1.0,
            best: 0.0,
            killed: 0,
            gone: 0,
            wins: 0,
            losses: 0,
            is_best: false,
            step: 0,
        }
    }

    pub fn place(plan: &DrillPlan) -> DrillPlace {
        DrillPlace {
            start: plan.start,
            yaw: plan.yaw,
            heals: false,
            bots: BotRules {
                living: plan.bots().1,
                respawn: 0.0, // the drill itself says when
                hears: false, // the drill tells them what they hear
                lifelike: true,
                reaction: REACTION,
                head: AT_HEAD,
                ..Default::default()
            },
        }
    }

    pub fn end(&self) -> End {
        self.end
    }
    pub fn played(&self) -> f32 {
        self.played
    }
    /// The spots of this round.
    pub fn drawn(&self) -> &[usize] {
        &self.drawn
    }
    pub fn plan(&self) -> &DrillPlan {
        &self.plan
    }

    fn shown(&self) -> f32 {
        match self.end {
            End::Died => Self::DEAD,
            End::Exploded if self.down_at < 0.0 => Self::EXPLODED,
            End::Exploded => Self::EXPLODED.min(self.down_at + Self::DEAD),
            _ => Self::SHOWN,
        }
    }

    fn begin(&mut self, world: &World) {
        self.wait = COUNTDOWN;
        self.end = End::None;
        self.left = self.plan.seconds as f32;
        self.played = 0.0;
        self.since_end = 0.0;
        self.down_at = -1.0;
        self.killed = 0;
        self.gone = 0;
        self.is_best = false;
        self.mind.clear();
        self.spike = self.plan.spike.as_ref().map(|s| Spike::new(s, true));
        self.drawn.clear();
        self.actors.clear();
        let mut all: Vec<usize> = (0..self.plan.spots.len()).collect();
        self.rng.shuffle(&mut all);
        let all = self.plan.places(&all);
        let (least, most) = self.plan.bots_of(all.len());
        let count = least as usize + self.rng.below((most - least + 1) as usize);
        self.spread(all, count);
        self.rng.shuffle(&mut self.drawn);
        for i in self.drawn.clone() {
            let mut a = Actor {
                spot: i,
                is: self.plan.spots[i].clone(),
                instincts: Instincts::new(&mut self.rng),
                ..Default::default()
            };
            if let Some(opens) = a.is.opens {
                let d = opens - a.is.pos;
                let far = flat(opens, a.is.pos);
                if far > 1.0 {
                    let more = self.further(&a.is, opens, world);
                    a.is.opens = Some(opens + vec3(d.x, d.y, 0.0) * (more / far));
                }
                const BAITS: u32 = 22; // of each 100, show themselves first to draw a shot
                if a.is.way == OpenWay::Run && self.rng.bits() % 100 < BAITS {
                    a.shows = self.rng.between(0.04, 0.12);
                }
            }
            a.delay = self.rng.between(0.05, 0.7);
            a.patience = self.rng.between(2.0, 9.0);
            a.gun = gun_of(a.is.gun, &mut self.rng);
            self.actors.push(a);
        }
    }

    /// Draws so many of them. Halves the map again and again, giving to each half its share of the bots: no part of it stays empty while
    /// another one is full.
    fn spread(&mut self, mut places: Vec<usize>, count: usize) {
        let count = count.min(places.len());
        if count == 0 {
            return;
        }
        if count == places.len() {
            self.drawn.append(&mut places);
            return;
        }
        let at = |i: usize| self.plan.spots[i].looks_from();
        let mut low = at(places[0]);
        let mut high = low;
        for &i in &places {
            let p = at(i);
            low = vec3(low.x.min(p.x), low.y.min(p.y), 0.0);
            high = vec3(high.x.max(p.x), high.y.max(p.y), 0.0);
        }
        let along_x = high.x - low.x > high.y - low.y;
        places.sort_by(|&a, &b| {
            if along_x {
                at(a).x.total_cmp(&at(b).x)
            } else {
                at(a).y.total_cmp(&at(b).y)
            }
        });
        // an odd one falls to either side
        let half = (places.len() + self.rng.pick(2)) / 2;
        let rest = places.len() - half;
        let share = count as f32 * half as f32 / places.len() as f32;
        let first = ((share + self.rng.between(0.0, 1.0)) as usize)
            .clamp(count - count.min(rest), count.min(half));
        let others = places.split_off(half);
        self.spread(places, first);
        self.spread(others, count - first);
    }

    /// cm past where it was told to come out. Nobody comes out twice to the same point: a bit farther, while there is floor and no wall.
    fn further(&mut self, s: &DrillSpot, opens: Vec3, world: &World) -> f32 {
        const MOST: f32 = 70.0;
        const BODY: f32 = 50.0;
        let far = flat(opens, s.pos);
        let wanted = self.rng.between(0.0, MOST);
        if s.way == OpenWay::Jump || far < 1.0 {
            return 0.0;
        }
        let way = vec3((opens.x - s.pos.x) / far, (opens.y - s.pos.y) / far, 0.0);
        let to = opens + way * (wanted + BODY);
        let (chest, low) = (up(100.0), up(40.0));
        let clear = !world.raycast(opens + chest, to + chest, true).found
            && !world.raycast(opens + low, to + low, true).found
            && world.raycast(to + low, to - low, true).found;
        if clear { wanted } else { 0.0 }
    }

    fn finish(&mut self, end: End) {
        if self.end != End::None {
            return;
        }
        self.end = end;
        self.since_end = 0.0;
        if end != End::Cleared && end != End::Exploded {
            self.losses += 1;
            return;
        }
        self.wins += 1;
        if end == End::Exploded {
            return; // always at the same time
        }
        if self.best == 0.0 || self.played < self.best {
            self.is_best = self.best > 0.0;
            self.best = self.played;
        }
    }

    /// One bot less.
    fn one_gone(&mut self) {
        self.gone += 1;
        if self.gone == self.actors.len() {
            self.finish(End::Cleared);
        }
    }

    fn others(&self, which: usize) -> impl Iterator<Item = (usize, &Actor)> {
        self.actors
            .iter()
            .enumerate()
            .filter(move |(i, _)| *i != which)
    }

    fn somebody_goes(&self, which: usize) -> bool {
        self.others(which)
            .any(|(_, q)| q.came && !q.dead && matches!(q.turn, Turn::Goes | Turn::Defuses))
    }

    /// The nearest one that is free, and before any other one of a way nobody watches yet. False: there is none left for it.
    fn take_post(&self, which: usize, a: &mut Actor, b: &Bot, world: &World) -> bool {
        const WATCHED: f32 = 900.0; // cm it would rather walk than watch the same way as another one
        let all = self.routes.posts();
        let mut order: Vec<(f32, usize)> = Vec::new();
        for (i, post) in all.iter().enumerate() {
            let mut taken = false;
            let mut cost = flat(post.at, b.j.pos);
            for (_, q) in self.others(which) {
                if q.dead || q.turn != Turn::Holds {
                    continue;
                }
                taken |= q.post == i;
                if all[q.post].way == post.way {
                    cost += WATCHED;
                }
            }
            if !taken {
                order.push((cost, i));
            }
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in order {
            let d = all[i].look - all[i].at;
            let way = self.routes.to(world, b.j.pos, all[i].at);
            if let Some(run) = SpikeRun::along(way, d.y.atan2(d.x)) {
                a.run = run;
                a.post = i;
                return true;
            }
        }
        false
    }

    /// To the spike, of those with a post.
    fn is_nearest(&self, which: usize) -> bool {
        !self.others(which).any(|(i, q)| {
            i < self.away.len()
                && q.came
                && !q.dead
                && q.turn == Turn::Holds
                && self.away[i] < self.away[which]
        })
    }

    /// Of who has a post; false: it is its turn to defuse. On the way it looks ahead; there, at where the way it watches comes into view.
    fn hold(&self, which: usize, a: &mut Actor, b: &mut Bot, world: &World) -> bool {
        let eyes = b.j.pos + up(EYES);
        let d = self.routes.posts()[a.post].look - eyes;
        let (yaw, pitch) = if a.run.there() {
            (d.y.atan2(d.x), d.z.atan2(d.x.hypot(d.y)))
        } else {
            (a.run.faces(b.j.pos), 0.0)
        };
        a.instincts
            .watch(b, &self.mind, world, eyes, yaw, pitch, true);
        a.patience > 0.0 || self.somebody_goes(which)
    }

    /// With no spike it comes back to its place; from a place it holds near the spike, there. Otherwise it goes on from wherever it got to.
    fn react(&mut self, a: &mut Actor, b: &Bot, dt: f32, world: &World) {
        if self.plan.still && self.spike.is_none() {
            return;
        }
        let waits = matches!(a.turn, Turn::Waits | Turn::Cannot);
        let posted = a.turn == Turn::Holds && a.run.there();
        let still = matches!(a.opener.state, OpenerState::Hidden | OpenerState::Out);
        let is_out = a.opener.state == OpenerState::Out;
        let leaves = !a.follows && (posted || (waits && still));
        let home = if posted {
            Some(self.routes.posts()[a.post].at)
        } else if self.spike.is_none() || a.turn == Turn::Cannot {
            a.is.opens.filter(|_| is_out).or(Some(a.is.pos))
        } else {
            None
        };
        let was_away = a.reaction.away();
        a.reaction.step(
            b,
            &self.mind,
            world,
            &mut a.instincts,
            leaves,
            home,
            dt,
            &mut self.rng,
        );
        if a.reaction.away() && home.is_none() && a.reaction.does() == Does::Nothing {
            a.tries = a.tries.max(1);
            a.reaction.clear();
        } else if was_away && !a.reaction.away() {
            a.called = is_out;
        }
    }

    /// True: it is out of its place. Only one of them to defuse, and only while there is time for it; those near it come along and hold the
    /// ways to the spike, and one of these takes its place if it falls. In sight of the player it lets go and fights, unless it is about to
    /// finish.
    fn go_defuse(
        &mut self,
        which: usize,
        a: &mut Actor,
        b: &mut Bot,
        sees: bool,
        dt: f32,
        world: &World,
    ) -> bool {
        const FINISHES: f32 = 1.0; // seconds
        const GOES_ON: f32 = 0.8;
        const HURRIES: f32 = 5.0; // with no more than this to spare nobody waits
        let Some(spike) = &self.spike else {
            return false;
        };
        let d = spike.pos() - b.j.pos;
        let needs = Spike::DEFUSE - if spike.half() { Spike::HALF } else { 0.0 };
        let time = spike.left() - needs;
        let fights = sees || a.lost < GOES_ON;
        let looks = (self.step + which).is_multiple_of(8);
        if a.turn == Turn::Cannot {
            return a.tries > 0;
        }
        if a.turn == Turn::Waits && a.follows {
            a.patience -= if fights { 0.0 } else { dt };
            if fights || a.patience > 0.0 || !b.j.on_ground {
                return a.tries > 0;
            }
            if !self.take_post(which, a, b, world) {
                a.follows = false;
                a.patience = self.rng.between(2.0, 5.0);
                return a.tries > 0;
            }
            a.turn = Turn::Holds;
            a.patience = self.rng.between(0.6, 2.0); // from when nobody is defusing
        }
        let far = if looks {
            self.routes.length(world, b.j.pos)
        } else {
            0.0
        };
        let spare = time - far / SpikeRun::SPEED;
        if a.turn == Turn::Holds {
            self.away.resize(self.actors.len(), 0.0);
            if looks {
                self.away[which] = far;
            }
            if !fights && !self.somebody_goes(which) {
                a.patience -= dt;
            }
            if self.hold(which, a, b, world)
                || fights
                || !looks
                || !b.j.on_ground
                || far < 0.0
                || spare < 0.0
                || !self.is_nearest(which)
            {
                return true;
            }
            let Some(run) = SpikeRun::to_spike(&self.routes, world, b.j.pos) else {
                return true;
            };
            a.run = run;
            a.turn = Turn::Goes;
            a.regroups = 1e9; // the others are already where they hold
        }
        if a.turn == Turn::Waits {
            a.patience -= if fights { 0.0 } else { dt };
            if fights
                || !looks
                || !b.j.on_ground
                || far < 0.0
                || spare < 0.0
                || (a.patience > 0.0 && spare > HURRIES)
                || self.somebody_goes(which)
            {
                return a.tries > 0;
            }
            let Some(run) = SpikeRun::to_spike(&self.routes, world, b.j.pos) else {
                a.turn = Turn::Cannot;
                return a.tries > 0;
            };
            a.run = run;
            a.turn = Turn::Goes;
            const TOGETHER: f32 = 1200.0;
            const COMES: u32 = 85; // of each 100
            let spots = &self.plan.spots;
            for (i, q) in self.actors.iter_mut().enumerate() {
                if i != which
                    && q.came
                    && !q.dead
                    && q.turn == Turn::Waits
                    && flat(spots[q.spot].pos, spots[a.spot].pos) < TOGETHER
                    && self.rng.bits() % 100 < COMES
                {
                    q.follows = true;
                    q.patience = self.rng.between(0.1, 0.7);
                }
            }
        }
        if a.turn == Turn::Goes {
            // it does not kneel before the others are at their posts, for as long as there is time
            const STOPS: f32 = 450.0;
            const REGROUPS: f32 = 2.5;
            a.waits = b.j.on_ground
                && a.regroups < REGROUPS
                && d.x.hypot(d.y) < STOPS
                && time > HURRIES
                && self.others(which).any(|(_, q)| {
                    q.came
                        && !q.dead
                        && q.follows
                        && (q.turn == Turn::Waits || (q.turn == Turn::Holds && !q.run.there()))
                });
            let (eyes, yaw) = (b.j.pos + up(EYES), a.run.faces(b.j.pos));
            a.instincts
                .watch(b, &self.mind, world, eyes, yaw, 0.0, true);
            if a.waits {
                a.regroups += dt;
            } else if self.spike.as_ref().is_some_and(|s| s.reaches(b.j.pos)) {
                a.turn = Turn::Defuses;
            } else if a.run.stuck() {
                a.tries += 1;
                a.turn = if a.tries < 3 {
                    Turn::Waits
                } else {
                    Turn::Cannot
                };
                a.follows = false;
                a.patience = self.rng.between(0.5, 1.5);
            }
            return true;
        }
        let Some(spike) = &mut self.spike else {
            return true;
        };
        b.faces = Some(d.y.atan2(d.x));
        let ending = spike.holder() == which as i32 && Spike::DEFUSE - spike.progress() < FINISHES;
        if !b.j.on_ground || b.j.horizontal_speed() > 60.0 || (fights && !ending) {
            return true;
        }
        const LOOKS: f32 = 110.0; // cm: its eyes while crouched, and the middle of the spike
        const MIDDLE: f32 = 35.0;
        b.nods = (d.z + MIDDLE - LOOKS).atan2(d.x.hypot(d.y).max(40.0));
        b.defuses = true;
        b.holds_fire = true;
        spike.hold(which as i32);
        true
    }

    fn prepare_one(&mut self, which: usize, a: &mut Actor, b: &mut Bot, dt: f32, world: &World) {
        let (pos, yaw, way, opens) = {
            let s = &self.plan.spots[a.spot];
            (s.pos, s.yaw, s.way, s.opens.is_some())
        };
        b.gun = a.gun;
        let plays = !self.holds() && self.end == End::None;
        let runs = a.reaction.runs();
        a.feet = b.j.pos;
        if plays {
            self.mind.look(b, world);
        }
        if matches!(a.turn, Turn::Waits | Turn::Cannot) {
            let from = if a.reaction.away() || a.tries != 0 {
                b.j.pos
            } else {
                a.is.looks_from()
            };
            let (to, pitch) = if runs {
                (a.reaction.faces(b.j.pos), 0.0)
            } else {
                (yaw, self.level[a.spot])
            };
            a.instincts
                .watch(b, &self.mind, world, from + up(EYES), to, pitch, plays);
        }
        if !a.placed {
            a.placed = true;
            turn_at_once(b, yaw);
        }
        let fights = b.fights();
        let speed = b.j.horizontal_speed();
        b.zoomed = b.gun.is_sniper() && fights && speed < 60.0;
        b.dozes = self.holds();
        b.holds_fire = self.holds() || self.end != End::None || speed > 60.0 || !b.j.on_ground;
        a.lost = if fights { 0.0 } else { a.lost + dt };
        if a.lost > 0.5 {
            a.instincts.calm();
        }
        b.defuses = false;
        if !plays {
            return;
        }
        self.react(a, b, dt, world);
        if a.reaction.away() {
            let to = a.reaction.faces(b.j.pos);
            if a.turn == Turn::Holds {
                let eyes = b.j.pos + up(EYES);
                a.instincts.watch(b, &self.mind, world, eyes, to, 0.0, true);
            }
            return;
        }
        let still = matches!(a.opener.state, OpenerState::Hidden | OpenerState::Out);
        if self.spike.is_some() && still && self.go_defuse(which, a, b, fights, dt, world) {
            return;
        }
        if !opens {
            return;
        }
        let state = a.opener.state;
        if state == OpenerState::Hidden && !fights {
            if (self.step + which).is_multiple_of(8) && !a.called {
                // it comes out for whoever could be seen from there, on the side it watches
                let from = a.is.looks_from() + up(EYES);
                let d = self.eye - from;
                a.called = remainder(d.y.atan2(d.x) - yaw, TURN).abs() < VIEW
                    && world.sees(from, self.eye);
            }
            let ready = !a.covers || b.wait < 0.2;
            if a.called && ready {
                a.delay -= dt;
                if a.delay <= 0.0 {
                    a.opener.go(OpenerState::Opening);
                    a.covers = false;
                    // the ones next to it may come out together
                    for (i, q) in self.actors.iter_mut().enumerate() {
                        if i != which
                            && !q.called
                            && flat(self.plan.spots[q.spot].pos, pos) < 600.0
                            && self.rng.bits() % 100 < 60
                        {
                            q.called = true;
                            q.delay = self.rng.between(0.03, 0.35);
                        }
                    }
                }
            }
        } else if fights && a.shows > 0.0 && state == OpenerState::Opening {
            // only a shoulder, and it comes back at once
            a.shows -= dt;
            if a.shows <= 0.0 {
                a.shows = 0.0;
                a.opener.go(OpenerState::Returning);
                a.covers = true;
                a.called = true;
                a.delay = self.rng.between(0.15, 0.55);
            }
        } else if fights
            && state == OpenerState::Out
            && way != OpenWay::Crouch
            && b.wait > LONG_WAIT
        {
            a.opener.go(OpenerState::Returning);
            a.covers = true;
            a.called = true;
            a.delay = self.rng.between(0.05, 0.4);
        } else if state == OpenerState::Out && a.lost > 3.0 && a.opener.since > 3.0 {
            a.opener.go(OpenerState::Returning);
            a.called = false;
            a.delay = self.rng.between(0.2, 1.2);
        } else if state == OpenerState::Returning && fights && !a.covers {
            a.opener.go(OpenerState::Out);
        }
    }
}

pub(crate) fn gun_of(gun: i32, rng: &mut Random) -> BotGun {
    BotGun::at(if gun < 0 {
        rng.pick(BotGun::all().len())
    } else {
        gun as usize
    })
}

/// One that just appeared already looks there.
pub(crate) fn turn_at_once(b: &mut Bot, yaw: f32) {
    b.yaw = yaw;
    b.gaze = yaw;
    b.motion.look = yaw;
    b.motion.feet = yaw;
    b.before = b.motion;
}

impl BotPilot for AttackDrill {
    fn tick(&mut self, dt: f32, _: &World) {
        self.step += 1;
        if self.wait > 0.0 {
            self.wait = (self.wait - dt).max(0.0);
            return;
        }
        if let Some(s) = &mut self.spike {
            s.step(dt);
        }
        if self.end != End::None {
            self.since_end += dt;
            return;
        }
        if let Some(s) = &self.spike {
            self.played += dt;
            match s.state() {
                SpikeState::Defused => self.finish(End::Defused),
                SpikeState::Exploded => self.finish(End::Exploded),
                SpikeState::Planted => {}
            }
            return;
        }
        if self.actors.is_empty() {
            return;
        }
        self.played += dt;
        self.left = (self.left - dt).max(0.0);
        if self.plan.seconds != 0 && self.left <= 0.0 {
            self.finish(End::TimeOut);
        }
    }

    fn appear(&mut self, which: usize, _: &[Bot], _: Vec3, _: &World) -> Option<Vec3> {
        let a = self.actors.get_mut(which)?;
        if a.came {
            // fell out of the map, without anybody killing it
            if !a.dead {
                a.dead = true;
                self.one_gone();
            }
            return None;
        }
        a.came = true;
        Some(self.plan.spots[a.spot].pos)
    }

    fn prepare(&mut self, which: usize, b: &mut Bot, dt: f32, world: &World) {
        if which < self.actors.len() {
            let mut a = std::mem::take(&mut self.actors[which]);
            self.prepare_one(which, &mut a, b, dt, world);
            self.actors[which] = a;
        }
    }

    fn drive(&mut self, which: usize, b: &Bot, dt: f32, world: &World) -> Command {
        let Some(a) = self.actors.get_mut(which) else {
            return Command::default();
        };
        // at its mark, whatever it hears or sees
        if self.plan.still && self.plan.spike.is_none() && a.is.opens.is_none() {
            return Command {
                yaw: b.yaw,
                crouch: a.is.crouched,
                ..Default::default()
            };
        }
        let goes_on = self.end == End::None;
        let fights = b.fights() && b.j.on_ground;
        if a.reaction.away() && goes_on {
            return if fights {
                a.instincts.fight(b, world, false, dt)
            } else {
                a.reaction.walk(b, dt)
            };
        }
        if matches!(a.turn, Turn::Goes | Turn::Defuses | Turn::Holds) || a.tries != 0 {
            let walks = matches!(a.turn, Turn::Goes | Turn::Holds);
            if fights && a.turn != Turn::Defuses && goes_on {
                return a.instincts.fight(b, world, false, dt);
            }
            let waits = a.waits || (a.reaction.does() == Does::Holds && b.j.on_ground);
            return if !walks || waits || !goes_on || fights {
                Command {
                    yaw: b.yaw,
                    crouch: b.defuses,
                    ..Default::default()
                }
            } else {
                a.run.walk(b, dt)
            };
        }
        let is_out = a.opener.state == OpenerState::Out;
        let stands = is_out || (a.opener.state == OpenerState::Hidden && a.is.opens.is_none());
        if stands && fights && goes_on {
            let crouched = if is_out {
                a.is.way == OpenWay::Crouch
            } else {
                a.is.crouched
            };
            return a.instincts.fight(b, world, crouched, dt);
        }
        a.opener.walk(&a.is, b, dt)
    }

    fn arrived(&mut self, _: usize, _: &Bot) -> bool {
        false
    }

    fn died(&mut self, which: usize) {
        let Some(a) = self.actors.get_mut(which).filter(|a| !a.dead) else {
            return;
        };
        a.dead = true;
        let feet = a.feet;
        self.killed += 1;
        self.mind.death(feet);
        // nobody runs to the spike right behind the one who fell on it
        for a in &mut self.actors {
            if !a.follows || a.turn == Turn::Holds {
                a.patience = a.patience.max(self.rng.between(0.5, 2.5));
            }
        }
        self.one_gone();
    }

    fn heard(&mut self, from: Vec3) {
        self.mind.shot(from);
    }

    fn noise(&mut self, at: Vec3) {
        self.mind.noise(at);
    }
}

impl Drill for AttackDrill {
    fn reset(&mut self, seed: u32, world: &World) {
        self.rng.seed(seed);
        self.wins = 0;
        self.losses = 0;
        self.best = 0.0;
        self.begin(world);
    }
    fn player_died(&mut self) {
        self.down_at = self.since_end;
        self.finish(End::Died);
    }
    fn player_back(&mut self, world: &World) {
        self.begin(world);
    }
    fn confine(&mut self, p: &mut Player) {
        self.eye = p.pos + up(p.eye);
        self.mind.step(p, STEP);
    }
    fn number(&self) -> i32 {
        self.killed
    }
    fn columns(&self) -> Vec<(&'static str, String)> {
        let time = if self.best > 0.0 {
            format!("{:.1}s", self.best)
        } else {
            "-".into()
        };
        vec![
            ("CLEARED", self.wins.to_string()),
            ("LOST", self.losses.to_string()),
            ("BEST TIME", time),
            ("LEFT", self.remaining().to_string()),
        ]
    }
    fn over(&self) -> bool {
        self.since_end > self.shown()
    }
    fn attacks(&self) -> bool {
        true
    }
    fn score(&self) -> Option<(i32, i32)> {
        Some((self.wins, self.losses))
    }
    fn clock(&self) -> Option<f32> {
        Some(match &self.spike {
            Some(s) => s.left(),
            None if self.plan.seconds != 0 => self.left,
            None => self.played,
        })
    }
    fn remaining(&self) -> i32 {
        self.actors.len() as i32 - self.gone as i32
    }
    fn news(&self) -> News {
        let time = format!("{:.1} SECONDS", self.played);
        let left = match self.remaining() {
            1 => "1 ENEMY LEFT".into(),
            n => format!("{n} ENEMIES LEFT"),
        };
        let (text, good, with) = match self.end {
            End::Cleared if self.is_best => ("CLEARED", true, format!("BEST TIME: {time}")),
            End::Cleared => ("CLEARED", true, time),
            End::Defused => ("CHARGE DEFUSED", false, left),
            End::Exploded => ("CHARGE DETONATED", true, left),
            End::TimeOut => ("TIME OUT", false, left),
            End::Died => ("YOU DIED", false, left),
            End::None => ("", false, left),
        };
        News {
            text: text.into(),
            with,
            good,
            since: self.since_end,
            left: self.shown() - self.since_end,
        }
    }
    fn wait(&self) -> f32 {
        self.wait
    }
    fn spike(&mut self) -> Option<&mut Spike> {
        self.spike.as_mut()
    }
}

#[derive(Clone, Default)]
struct Going {
    walker: Walker,
    /// Seconds at the end.
    there: f32,
}

/// Every marked bot at once, for the editor: standing where it was put or, playing, opening and going back, or walking its path, again
/// and again.
#[derive(Default)]
pub struct Rehearsal {
    pub playing: bool,
    pub defense: bool,
    /// As they are in the editor right now; it keeps them up to date.
    pub spots: Vec<DrillSpot>,
    /// Of each spot of a defense; whoever knows the map fills it.
    pub watched: Vec<Watched>,
    openers: Vec<Opener>,
    walkers: Vec<Going>,
}

impl Rehearsal {
    pub fn new(spots: Vec<DrillSpot>, defense: bool) -> Self {
        Self {
            defense,
            spots,
            ..Default::default()
        }
    }

    pub fn rules(&self) -> BotRules {
        BotRules {
            living: self.spots.len() as i32,
            shoot_back: false,
            knows_player: true,
            respawn: 0.0,
            corpse: 0.0,
            ..Default::default()
        }
    }
}

impl BotPilot for Rehearsal {
    fn tick(&mut self, _: f32, _: &World) {
        self.openers.resize_with(self.spots.len(), Opener::default);
        self.walkers.resize_with(self.spots.len(), Going::default);
    }

    fn appear(&mut self, which: usize, _: &[Bot], _: Vec3, _: &World) -> Option<Vec3> {
        self.spots.get(which).map(|s| s.pos)
    }

    fn prepare(&mut self, which: usize, b: &mut Bot, dt: f32, _: &World) {
        if which >= self.openers.len() {
            return;
        }
        let s = &self.spots[which];
        b.gun = BotGun::at(if s.gun < 0 {
            which * 7 % BotGun::all().len()
        } else {
            s.gun as usize
        });
        b.faces = Some(s.yaw);
        b.holds_fire = true;
        b.zoomed = false;
        let o = &mut self.openers[which];
        const WAITS: f32 = 1.0;
        const SHOWS: f32 = 1.4;
        if self.playing && self.defense {
            let w = &mut self.walkers[which];
            let watched = self.watched.get(which).copied().unwrap_or(Watched {
                at: s.looks_from() + ahead(s.yaw) * 1000.0,
                from: 0.0,
            });
            b.faces = Some(w.walker.faces(s, &watched, b.j.pos));
            if !w.walker.there {
                return;
            }
            w.there += dt;
            if w.there < SHOWS {
                return;
            }
            *w = Going::default();
        } else if self.playing {
            if o.state == OpenerState::Hidden && s.opens.is_some() && o.since > WAITS {
                o.go(OpenerState::Opening);
            }
            if o.state == OpenerState::Out && o.since > SHOWS {
                o.go(OpenerState::Returning);
            }
            return;
        }
        if !self.playing {
            self.walkers[which] = Going::default();
        }
        o.go(OpenerState::Hidden);
        if flat(b.j.pos, s.pos) < 3.0 && (b.j.pos.z - s.pos.z).abs() < 20.0 {
            return;
        }
        b.j.pos = s.pos + up(2.0);
        b.j.vel = Vec3::default();
        b.ant = b.j;
    }

    fn drive(&mut self, which: usize, b: &Bot, dt: f32, _: &World) -> Command {
        if which >= self.openers.len() {
            return Command::default();
        }
        let s = &self.spots[which];
        if !self.defense {
            return self.openers[which].walk(s, b, dt);
        }
        if self.playing {
            return self.walkers[which].walker.walk(s, b, dt);
        }
        Command {
            yaw: b.yaw,
            crouch: s.crouched && s.path.is_empty(),
            ..Default::default()
        }
    }

    fn arrived(&mut self, _: usize, _: &Bot) -> bool {
        false
    }
    fn died(&mut self, _: usize) {}
}

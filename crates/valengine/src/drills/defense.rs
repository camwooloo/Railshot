//! The defense drills made in the editor: the player holds a place and enemies keep coming along the paths marked for them, a few at a
//! time, always at the same pace. It never ends; when the player dies it starts again from the countdown.
//! With a spike planted by them there are rounds: they hold the end of their paths, and it is won only by getting to the spike and
//! defusing it. Of those who hear the defuse one comes to the spike, and others to where they see it from.
use crate::bots::{Bot, BotGun, BotPilot, BotRules};
use crate::drills::attack::{AT_HEAD, REACTION, gun_of, turn_at_once};
use crate::drills::awareness::{Awareness, ways_for};
use crate::drills::instincts::{Does, Instincts, Reaction};
use crate::drills::plan::DrillPlan;
use crate::drills::spike_routes::SpikeRoutes;
use crate::drills::walker::{EYES, SpikeRun, Walker, Watched, watched};
use crate::drills::{COUNTDOWN, Drill, DrillPlace, News};
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, Player, STEP};
use crate::random::Random;
use crate::spike::{Spike, SpikeState};
use std::sync::Arc;

/// Seconds without seeing the player until it walks again.
const GOES_ON: f32 = 0.8;
/// Seconds at the end of the path with nobody in sight: it got in.
const LEAVES: f32 = 6.0;
/// Places for the dead ones still on the ground.
const BODIES: i32 = 4;

/// Only the first two without a spike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum End {
    #[default]
    None,
    Died,
    Defused,
    Exploded,
}

#[derive(Clone, Default)]
struct Actor {
    spot: usize,
    walker: Walker,
    gun: BotGun,
    alive: bool,
    placed: bool,
    fights: bool,
    instincts: Instincts,
    reaction: Reaction,
    feet: Vec3,
    /// Seconds it still goes on after seeing the player, before stopping to shoot.
    swings: f32,
    /// Seconds without fighting, and at the end without seeing the player.
    lost: f32,
    unseen: f32,
    /// Heard the player defusing; `pushes`: goes all the way to the spike.
    called: bool,
    pushes: bool,
    /// Of `SpikeRoutes::posts`, for the others.
    post: usize,
    /// Seconds until it goes.
    delay: f32,
    run: Option<SpikeRun>,
}

pub struct DefenseDrill {
    plan: DrillPlan,
    mind: Awareness,
    rng: Random,
    /// Of each spot.
    watched: Vec<Watched>,
    routes: SpikeRoutes,
    /// The player.
    defusing: bool,
    /// By place in the list of the bots.
    actors: Vec<Actor>,
    last: Option<usize>,
    /// Comes right behind the last one.
    along: Option<usize>,
    eye: Vec3,
    /// Seconds until the next one.
    gap: f32,
    since_end: f32,
    /// When the explosion took the player, after the end.
    down_at: f32,
    end: End,
    spike: Option<Spike>,
    wait: f32,
    /// Enemies of this round.
    came: i32,
    gone: i32,
    wins: i32,
    losses: i32,
    streak: i32,
    best: i32,
    kills: i32,
    deaths: i32,
    got_in: i32,
}

impl DefenseDrill {
    /// Seconds between the end and the next countdown.
    pub const DEAD: f32 = 1.9;
    pub const SHOWN: f32 = 2.4;
    pub const EXPLODED: f32 = 6.2;

    /// `ways`: of the whole map, when somebody already walked it.
    pub fn new(plan: DrillPlan, world: &World, ways: Option<Arc<Ways>>) -> Self {
        let mut routes = SpikeRoutes::default();
        if let Some(spike) = &plan.spike {
            let ends: Vec<Vec3> = plan.spots.iter().map(|s| s.looks_from()).collect();
            routes.find(world, spike.pos, &ends, ways.as_ref());
        }
        Self {
            mind: Awareness::new(ways_for(&plan, world, ways)),
            watched: plan
                .spots
                .iter()
                .map(|s| watched(s, plan.start, world))
                .collect(),
            plan,
            rng: Random::new(1),
            routes,
            defusing: false,
            actors: Vec::new(),
            last: None,
            along: None,
            eye: Vec3::default(),
            gap: 0.0,
            since_end: 0.0,
            down_at: -1.0,
            end: End::None,
            spike: None,
            wait: COUNTDOWN,
            came: 0,
            gone: 0,
            wins: 0,
            losses: 0,
            streak: 0,
            best: 0,
            kills: 0,
            deaths: 0,
            got_in: 0,
        }
    }

    pub fn place(plan: &DrillPlan) -> DrillPlace {
        DrillPlace {
            start: plan.start,
            yaw: plan.yaw,
            heals: true,
            bots: BotRules {
                living: plan.at_once + BODIES,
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
    pub fn got_in(&self) -> i32 {
        self.got_in
    }
    pub fn best_streak(&self) -> i32 {
        self.best
    }
    pub fn living(&self) -> i32 {
        self.actors.iter().filter(|a| a.alive).count() as i32
    }

    fn ended(&self) -> bool {
        self.end != End::None
    }
    fn shown(&self) -> f32 {
        match self.end {
            End::Died => Self::DEAD,
            End::Exploded if self.down_at < 0.0 => Self::EXPLODED,
            End::Exploded => Self::EXPLODED.min(self.down_at + Self::DEAD),
            _ => Self::SHOWN,
        }
    }

    fn begin(&mut self) {
        self.wait = COUNTDOWN;
        self.actors.clear();
        self.mind.clear();
        self.along = None;
        self.gap = 0.0;
        self.since_end = 0.0;
        self.down_at = -1.0;
        self.end = End::None;
        self.came = 0;
        self.gone = 0;
        self.spike = self.plan.spike.as_ref().map(|s| Spike::new(s, false));
        self.defusing = false;
        self.streak = 0;
    }

    fn finish(&mut self, end: End) {
        if self.ended() {
            return;
        }
        self.end = end;
        self.since_end = 0.0;
        if end == End::Defused {
            self.wins += 1;
        } else {
            self.losses += 1;
        }
    }

    /// Never where another one stands, nor the same place twice in a row; out of the sight of the player whenever there is a way.
    fn draw(&mut self, list: &[Bot], eye: Vec3, world: &World) -> Option<usize> {
        const ROOM: f32 = 90.0;
        let (mut hidden, mut seen) = (Vec::new(), Vec::new());
        for (i, s) in self.plan.spots.iter().enumerate() {
            if list
                .iter()
                .any(|b| b.alive && length(b.j.pos - s.pos) < ROOM)
            {
                continue;
            }
            if world.sees(s.pos + up(EYES), eye) {
                seen.push(i);
            } else {
                hidden.push(i);
            }
        }
        let mut from = if hidden.is_empty() { seen } else { hidden };
        if let Some(along) = self.along
            && from.contains(&along)
        {
            return Some(along);
        }
        if from.len() > 1
            && let Some(last) = self.last
        {
            from.retain(|&i| i != last);
        }
        if from.is_empty() {
            return None;
        }
        Some(from[self.rng.pick(from.len())])
    }

    fn prepare_one(&mut self, which: usize, a: &mut Actor, b: &mut Bot, dt: f32, world: &World) {
        b.gun = a.gun;
        if self.spike.is_some() && !self.ended() {
            self.go_to_spike(which, a, b, dt, world);
        }
        let (s, w) = (&self.plan.spots[a.spot], &self.watched[a.spot]);
        let mut yaw = a.walker.faces(s, w, b.j.pos);
        let mut pitch = a.walker.nods(s, w, b.j.pos);
        if a.reaction.runs() {
            yaw = a.reaction.faces(b.j.pos);
            pitch = 0.0;
        } else if let (Some(run), Some(spike)) = (&a.run, &self.spike) {
            // ahead, and once it stops, at who is on the spike
            let stops = if a.pushes {
                !self.defusing
            } else {
                run.there()
            };
            let d = spike.pos() + up(110.0) - b.j.pos - up(EYES);
            (yaw, pitch) = if stops {
                (d.y.atan2(d.x), d.z.atan2(d.x.hypot(d.y).max(100.0)))
            } else {
                (run.faces(b.j.pos), 0.0)
            };
        }
        a.feet = b.j.pos;
        let goes_on = !self.ended();
        if goes_on {
            self.mind.look(b, world);
        }
        let eyes = b.j.pos + up(EYES);
        a.instincts
            .watch(b, &self.mind, world, eyes, yaw, pitch, goes_on);
        if !a.placed {
            a.placed = true;
            turn_at_once(b, b.faces.unwrap_or(yaw));
        }
        let sees = b.fights();
        a.lost = if sees { 0.0 } else { a.lost + dt };
        if sees {
            a.swings -= dt;
        }
        if a.lost > 0.5 {
            a.instincts.calm();
        }
        if goes_on {
            self.react(a, b, dt, world);
        }
        // it stops to shoot, and walks on once the player is out of sight
        a.fights = sees || (a.fights && a.lost < GOES_ON);
        let speed = b.j.horizontal_speed();
        b.zoomed = b.gun.is_sniper() && sees && speed < 60.0;
        b.dozes = !goes_on;
        b.holds_fire = !goes_on || speed > 60.0 || !b.j.on_ground;
        let alone =
            a.walker.there && (!b.sees_player || b.barred) && a.reaction.does() == Does::Nothing;
        a.unseen = if alone { a.unseen + dt } else { 0.0 };
    }

    /// Called to the spike, or jumping, it does not leave; and it comes back to where its path ends, since it was going there.
    fn react(&mut self, a: &mut Actor, b: &Bot, dt: f32, world: &World) {
        let s = &self.plan.spots[a.spot];
        let was_away = a.reaction.away();
        let free = !a.called && a.run.is_none();
        let home = s.path.last().copied().unwrap_or(s.pos);
        a.reaction.step(
            b,
            &self.mind,
            world,
            &mut a.instincts,
            free,
            Some(home),
            dt,
            &mut self.rng,
        );
        if was_away && !a.reaction.away() {
            a.walker.there = true;
        }
    }

    /// The player started: one of them comes for sure, the one that was already coming if there is one, and others get closer to see the
    /// spike.
    fn hear_defuse(&mut self) {
        let Some(spike) = &self.spike else { return };
        let before = std::mem::replace(&mut self.defusing, spike.holder() == Spike::PLAYER);
        if !self.defusing {
            return;
        }
        self.mind.defuse(spike.pos());
        if before {
            return;
        }
        const COVERS: u32 = 75; // of each 100
        let mut free: Vec<usize> = (0..self.actors.len())
            .filter(|&i| {
                let a = &self.actors[i];
                a.alive && !a.fights && (a.walker.there || a.reaction.away())
            })
            .collect();
        self.rng.shuffle(&mut free);
        free.sort_by_key(|&i| !self.actors[i].pushes);
        for (i, which) in free.into_iter().enumerate() {
            let a = &mut self.actors[which];
            if i > 0 && (a.run.is_some() || self.rng.bits() % 100 >= COVERS) {
                continue; // who already has a place stays there
            }
            a.pushes = i == 0;
            a.called = true;
            a.delay = self.rng.between(0.3, 1.2);
        }
    }

    /// The nearest place with the spike in sight that nobody has.
    fn take_post(&self, which: usize, a: &mut Actor, b: &Bot, spike: Vec3, world: &World) {
        let all = self.routes.posts();
        let taken = |post: usize| {
            self.actors.iter().enumerate().any(|(i, q)| {
                i != which && q.alive && q.run.is_some() && !q.pushes && q.post == post
            })
        };
        let mut order: Vec<(f32, usize)> = (0..all.len())
            .filter(|&i| !taken(i))
            .map(|i| (flat(all[i].at, b.j.pos), i))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in order {
            let d = spike - all[i].at;
            let way = self.routes.to(world, b.j.pos, all[i].at);
            if let Some(run) = SpikeRun::along(way, d.y.atan2(d.x)) {
                a.run = Some(run);
                a.post = i;
                return;
            }
        }
    }

    /// Who goes to the spike does it only while the player is defusing; when they stop, it holds wherever it got to.
    fn go_to_spike(&mut self, which: usize, a: &mut Actor, b: &Bot, dt: f32, world: &World) {
        if !a.called || a.fights {
            return;
        }
        a.delay -= dt;
        if a.delay > 0.0 {
            return;
        }
        a.called = false;
        if !self.defusing {
            return;
        }
        if a.reaction.away() {
            a.walker.there = true;
        }
        a.reaction.clear();
        if !a.pushes {
            if let Some(spike) = self.spike.as_ref().map(|s| s.pos()) {
                self.take_post(which, a, b, spike, world);
            }
            return;
        }
        if let Some(run) = SpikeRun::to_spike(&self.routes, world, b.j.pos) {
            a.run = Some(run);
        }
    }
}

impl BotPilot for DefenseDrill {
    fn tick(&mut self, dt: f32, _: &World) {
        if self.wait > 0.0 {
            self.wait = (self.wait - dt).max(0.0);
            return;
        }
        if let Some(s) = &mut self.spike {
            s.step(dt);
        }
        if self.ended() {
            self.since_end += dt;
            return;
        }
        self.gap -= dt;
        self.hear_defuse();
        match self.spike.as_ref().map(|s| s.state()) {
            Some(SpikeState::Defused) => self.finish(End::Defused),
            Some(SpikeState::Exploded) => self.finish(End::Exploded),
            _ => {}
        }
    }

    fn appear(&mut self, which: usize, list: &[Bot], eye: Vec3, world: &World) -> Option<Vec3> {
        if which >= self.actors.len() {
            self.actors.resize_with(which + 1, Actor::default);
        }
        if std::mem::take(&mut self.actors[which].alive) {
            self.gone += 1; // one that fell out of the map
        }
        if self.holds() || self.ended() || self.gap > 0.0 || self.living() >= self.plan.at_once {
            return None;
        }
        if self.spike.is_some() && self.plan.enemies != 0 && self.came >= self.plan.enemies {
            return None;
        }
        let spot = self.draw(list, eye, world)?;
        let s = &self.plan.spots[spot];
        let mut a = Actor {
            spot,
            alive: true,
            instincts: Instincts::new(&mut self.rng),
            ..Default::default()
        };
        // some stop as soon as they see the player, others swing wide
        a.swings = if self.rng.bits() % 100 < 35 {
            self.rng.between(0.3, 0.55)
        } else {
            self.rng.between(0.0, 0.22)
        };
        self.came += 1;
        a.gun = gun_of(s.gun, &mut self.rng);
        self.actors[which] = a;
        let followed = self.along.take().is_some();
        self.last = Some(spot);
        self.gap = self.plan.gap * self.rng.between(0.6, 1.4);
        // one that starts next to it may come along
        if self.plan.at_once > 1 && !followed && self.rng.bits() % 100 < 50 {
            let spots = &self.plan.spots;
            let near: Vec<usize> = (0..spots.len())
                .filter(|&i| i != spot && length(spots[i].pos - s.pos) < 600.0)
                .collect();
            if !near.is_empty() {
                self.along = Some(near[self.rng.pick(near.len())]);
                self.gap = self.gap.min(self.rng.between(0.2, 0.5));
            }
        }
        Some(s.pos)
    }

    fn prepare(&mut self, which: usize, b: &mut Bot, dt: f32, world: &World) {
        if self.actors.get(which).is_some_and(|a| a.alive) {
            let mut a = std::mem::take(&mut self.actors[which]);
            self.prepare_one(which, &mut a, b, dt, world);
            self.actors[which] = a;
        }
    }

    fn drive(&mut self, which: usize, b: &Bot, dt: f32, world: &World) -> Command {
        let still = Command {
            yaw: b.yaw,
            ..Default::default()
        };
        let ended = self.ended();
        let Some(a) = self.actors.get_mut(which).filter(|a| a.alive && !ended) else {
            return still;
        };
        let s = &self.plan.spots[a.spot];
        // in the air it goes on: nobody stops halfway through a jump
        let ground = b.j.on_ground;
        let sees = b.fights() && ground;
        let (there, away) = (a.walker.there, a.reaction.away());
        if sees && (a.run.is_some() || away || there || a.swings <= 0.0) {
            let crouched = there && s.crouched && a.run.is_none() && !away;
            return a.instincts.fight(b, world, crouched, dt);
        }
        if a.reaction.does() != Does::Nothing && (ground || away) {
            return if sees { still } else { a.reaction.walk(b, dt) };
        }
        if let Some(run) = &mut a.run {
            let stops = a.fights || (a.pushes && !self.defusing);
            return if stops && ground {
                still
            } else {
                run.walk(b, dt)
            };
        }
        if a.fights && a.swings <= 0.0 && ground && !there {
            return still;
        }
        a.walker.walk(s, b, dt)
    }

    fn arrived(&mut self, which: usize, _: &Bot) -> bool {
        if self.ended() || self.spike.is_some() {
            return false;
        }
        match self.actors.get_mut(which) {
            Some(a) if a.alive && a.unseen >= LEAVES => {
                a.alive = false;
                self.got_in += 1;
                true
            }
            _ => false,
        }
    }

    fn died(&mut self, which: usize) {
        let Some(a) = self.actors.get_mut(which).filter(|a| a.alive) else {
            return;
        };
        a.alive = false;
        let feet = a.feet;
        self.mind.death(feet);
        self.kills += 1;
        self.streak += 1;
        self.best = self.best.max(self.streak);
        self.gone += 1;
    }

    fn heard(&mut self, from: Vec3) {
        self.mind.shot(from);
    }

    fn noise(&mut self, at: Vec3) {
        self.mind.noise(at);
    }
}

impl Drill for DefenseDrill {
    fn reset(&mut self, seed: u32, _: &World) {
        self.rng.seed(seed);
        self.kills = 0;
        self.deaths = 0;
        self.got_in = 0;
        self.best = 0;
        self.wins = 0;
        self.losses = 0;
        self.last = None;
        self.begin();
    }
    fn player_died(&mut self) {
        self.deaths += 1;
        self.down_at = self.since_end;
        self.finish(End::Died);
    }
    fn player_back(&mut self, _: &World) {
        self.begin();
    }
    fn confine(&mut self, p: &mut Player) {
        self.eye = p.pos + up(p.eye);
        self.mind.step(p, STEP);
    }
    fn number(&self) -> i32 {
        self.streak
    }
    fn columns(&self) -> Vec<(&'static str, String)> {
        if self.plan.spike.is_some() {
            vec![
                ("WON", self.wins.to_string()),
                ("LOST", self.losses.to_string()),
                ("KILLS IN A ROW", self.best.to_string()),
            ]
        } else {
            vec![
                ("STREAK", self.streak.to_string()),
                ("BEST", self.best.to_string()),
                ("GOT IN", self.got_in.to_string()),
            ]
        }
    }
    fn over(&self) -> bool {
        self.ended() && self.since_end > self.shown()
    }
    fn score(&self) -> Option<(i32, i32)> {
        Some(if self.plan.spike.is_some() {
            (self.wins, self.losses)
        } else {
            (self.kills, self.deaths)
        })
    }
    fn clock(&self) -> Option<f32> {
        self.spike.as_ref().map(|s| s.left())
    }
    fn remaining(&self) -> i32 {
        if self.plan.spike.is_some() && self.plan.enemies != 0 {
            self.plan.enemies - self.gone
        } else {
            -1
        }
    }
    fn news(&self) -> News {
        let (text, good) = match self.end {
            End::None => return News::default(),
            End::Died => ("YOU DIED", false),
            End::Exploded => ("CHARGE DETONATED", false),
            End::Defused => ("CHARGE DEFUSED", true),
        };
        News {
            text: text.into(),
            with: match self.streak {
                1 => "1 KILL".into(),
                n => format!("{n} KILLS"),
            },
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

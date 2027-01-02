//! Plant and defuse: two sides of five, short rounds, and money between them. One side has to bring a charge to one of the goals and keep
//! it there until it goes off, the other one has to stop that; after four rounds they swap. Not in the original: the rules, the numbers and
//! how the bots play together are our own. Only rules: no video, sound or window.
pub mod field;
pub mod money;

use crate::bots::{Bot, BotGun, BotPilot, BotRules};
use crate::deathmatch::Stand;
use crate::deathmatch::senses::{Noise, SenseSkill, Senses};
use crate::drills::instincts::{Instincts, head_level};
use crate::drills::walker::SpikeRun;
use crate::drills::{Drill, DrillPlace, News};
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, Player};
use crate::random::Random;
use crate::spike::{Spike, SpikeSpot, SpikeState};
use field::{AROUND, EYES, Field, TEAM};
use money::Purse;
use std::sync::Arc;

/// The player is the first fighter, and the bot k is the fighter k + 1. The first five are the side of the player.
pub const FIGHTERS: usize = 2 * TEAM;
pub const BOTS: usize = FIGHTERS - 1;
/// Rounds.
pub const TO_WIN: i32 = 5;
pub const LEAST_TO_WIN: i32 = 2;
pub const MOST_TO_WIN: i32 = 13;
/// Seconds.
pub const BUYS: f32 = 20.0;
pub const ROUND: f32 = 100.0;
pub const PLANT: f32 = 4.0;
const SHOWN: f32 = 5.0;
const SHOWN_AT_THE_END: f32 = 9.0;
/// cm from its start that the player may go before the round begins.
const ROOM: f32 = 900.0;
/// cm: whoever walks over the charge takes it.
const PICKS_UP: f32 = 90.0;

pub fn side_of(fighter: usize) -> usize {
    usize::from(fighter >= TEAM)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Buys,
    Plays,
    /// The charge is at a goal.
    Planted,
    /// Somebody won the round.
    Over,
}

/// What decided a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Eliminated,
    Defused,
    Exploded,
    Time,
}

/// What happened since the last time somebody asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// Everybody stands at the start again.
    Round,
    Swapped,
    Begins,
    Planted(usize),
    Dropped,
    PickedUp(usize),
    /// Of the side of the player.
    LastOne,
    Won(bool, How),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fighter {
    pub kills: i32,
    pub deaths: i32,
    pub plants: i32,
    pub defuses: i32,
}

/// Where a bot should be now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Errand {
    to: Vec3,
    yaw: f32,
    then: Then,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Then {
    #[default]
    Stays,
    Plants,
    Defuses,
}

#[derive(Clone, Debug, Default)]
struct Actor {
    alive: bool,
    /// It had its turn to appear in this round.
    came: bool,
    placed: bool,
    feet: Vec3,
    yaw: f32,
    gun: BotGun,
    shield: f32,
    money: i32,
    /// Another one of the places around a goal, and seconds until then.
    moves: usize,
    moves_in: f32,
    /// Seconds from when it hears of something until it goes there.
    reacts: f32,
    errand: Errand,
    run: Option<SpikeRun>,
    instincts: Instincts,
    senses: Senses,
    rests: f32,
    lost: f32,
    swings: f32,
    looks: f32,
    pitch: f32,
    life: f32,
    chases: bool,
    step: usize,
}

pub struct Rounds {
    field: Arc<Field>,
    ways: Arc<Ways>,
    rng: Random,
    rank: i32,
    /// The side of the player has the charge.
    attacks: bool,
    score: [i32; 2],
    to_win: i32,
    /// Where the player begins: 0 by chance, 1 with the charge, 2 against it.
    first: i32,
    /// The bots of the round before are gone.
    cleared: bool,
    losses: [i32; 2],
    round: i32,
    phase: Phase,
    /// Seconds in this phase.
    time: f32,
    fighters: [Fighter; FIGHTERS],
    actors: Vec<Actor>,
    pub purse: Purse,
    down: bool,
    killer: Option<usize>,
    feet: Vec3,
    yaw: f32,
    stand: Stand,
    /// Which place of the start each fighter has.
    stands: [usize; TEAM],
    noises: [Noise; FIGHTERS],
    carrier: Option<usize>,
    dropped: Option<Vec3>,
    /// Of whoever plants: who, and seconds so far.
    plants: Option<(usize, f32)>,
    asked: Option<usize>,
    spike: Option<Spike>,
    /// The plan of the attackers: which goal, where there, by two ways, and already inside.
    goal: usize,
    spot: usize,
    splits: bool,
    goes: bool,
    gathers_for: f32,
    /// The defenders know where, and since when.
    alarm: Option<(usize, f32)>,
    defuser: Option<usize>,
    /// Kills of the player in this round.
    streak: i32,
    how: How,
    won: bool,
    calls: Vec<Call>,
    planned: bool,
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.y - from.y).atan2(to.x - from.x)
}

impl Rounds {
    pub fn new(field: Arc<Field>, ways: Arc<Ways>) -> Self {
        let mut r = Self {
            field,
            ways,
            rng: Random::new(1),
            rank: 3,
            attacks: true,
            score: [0; 2],
            to_win: TO_WIN,
            first: 0,
            cleared: false,
            losses: [0; 2],
            round: 0,
            phase: Phase::Buys,
            time: 0.0,
            fighters: Default::default(),
            actors: Vec::new(),
            purse: Purse::default(),
            down: false,
            killer: None,
            feet: Vec3::default(),
            yaw: 0.0,
            stand: Stand::default(),
            stands: [0, 1, 2, 3, 4],
            noises: Default::default(),
            carrier: None,
            dropped: None,
            plants: None,
            asked: None,
            spike: None,
            goal: 0,
            spot: 0,
            splits: false,
            goes: false,
            gathers_for: 0.0,
            alarm: None,
            defuser: None,
            streak: 0,
            how: How::Time,
            won: false,
            calls: Vec::new(),
            planned: false,
        };
        r.begin(1);
        r
    }

    pub fn place() -> DrillPlace {
        DrillPlace {
            start: Vec3::default(),
            yaw: 0.0,
            bots: BotRules {
                living: BOTS as i32,
                respawn: 0.0,
                corpse: 1e9, // until the next round
                hears: false,
                lifelike: true,
                everyone: true,
                teams: true,
                reaction: 0.66,
                head: 0.25,
                ..Default::default()
            },
            heals: false,
        }
    }

    fn begin(&mut self, seed: u32) {
        self.rng.seed(seed);
        let luck = self.rng.pick(2) == 0;
        self.attacks = self.first == 1 || (self.first == 0 && luck);
        (self.score, self.losses, self.round) = ([0; 2], [0; 2], 0);
        self.fighters = Default::default();
        self.actors = vec![Actor::default(); BOTS];
        self.calls.clear();
        self.start_over(money::STARTS);
        self.begin_round();
    }

    /// Everybody with the same: at the beginning, and when the sides swap.
    fn start_over(&mut self, much: i32) {
        self.purse = Purse::with(much);
        for a in &mut self.actors {
            (a.money, a.gun, a.shield) = (much, money::free_gun(), 0.0);
        }
        self.losses = [0; 2];
    }

    fn begin_round(&mut self) {
        // one round before somebody can have won, and before the one that decides
        let half = self.to_win - 1;
        let last = 2 * half;
        if self.round == half || self.round == last {
            self.attacks = !self.attacks;
            let much = if self.round == last {
                money::LAST
            } else {
                money::STARTS
            };
            self.start_over(much);
            self.calls.push(Call::Swapped);
        }
        self.round += 1;
        (self.phase, self.time, self.cleared) = (Phase::Buys, 0.0, false);
        (self.down, self.killer, self.streak) = (false, None, 0);
        (self.dropped, self.plants, self.asked) = (None, None, None);
        (self.spike, self.alarm, self.defuser) = (None, None, None);
        self.noises = Default::default();
        self.rng.shuffle(&mut self.stands);
        self.stand = self.stand_of(0);
        (self.feet, self.yaw) = (self.stand.feet, self.stand.yaw);
        self.purse.open();

        // what the attackers are up to
        self.goal = self.rng.pick(self.field.goals.len().max(1));
        self.spot = self.rng.pick(64);
        self.splits = self.rng.pick(100) < 45;
        self.goes = self.rng.pick(100) < 25;
        self.gathers_for = self.rng.between(24.0, 42.0);
        let first = if self.attacks { 0 } else { TEAM };
        // whoever plays has it first, and then whoever it falls to
        let fresh = self.round == 1 || self.round == half + 1;
        self.carrier = Some(if self.attacks && (fresh || self.rng.pick(100) < 40) {
            0
        } else {
            first.max(1) + self.rng.pick(TEAM - usize::from(self.attacks))
        });

        let half_ends = self.round == half || self.round >= last;
        let deciding = self.score.iter().any(|s| *s == half);
        for k in 0..self.actors.len() {
            let stand = self.stand_of(k + 1);
            let rng = &mut self.rng;
            let a = &self.actors[k];
            let mut much = a.money;
            let (gun, shield) = money::shop(&mut much, a.gun, a.shield, half_ends || deciding, rng);
            self.actors[k] = Actor {
                gun,
                shield,
                money: much,
                feet: stand.feet,
                yaw: stand.yaw,
                looks: stand.yaw,
                lost: 9.0,
                moves: rng.pick(3),
                moves_in: rng.between(14.0, 30.0),
                reacts: rng.between(0.6, 2.4),
                // not all in the same step
                rests: rng.between(0.0, 0.5),
                instincts: Instincts::new(rng),
                senses: Senses::new(rng),
                ..Default::default()
            };
        }
        self.calls.push(Call::Round);
    }

    fn stand_of(&self, fighter: usize) -> Stand {
        let all = &self.field.starts[usize::from(!self.is_attacker(fighter))];
        // the place k of one side, and where there are fewer, somebody else's
        let k = self.stands[fighter % TEAM];
        all.get(k % all.len().max(1)).copied().unwrap_or_default()
    }

    pub fn field(&self) -> &Field {
        &self.field
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    /// From 1.
    pub fn round(&self) -> i32 {
        self.round
    }
    pub fn to_win(&self) -> i32 {
        self.to_win
    }
    /// For the next match.
    pub fn set_up(&mut self, to_win: i32, first: i32) {
        (self.to_win, self.first) = (to_win.clamp(LEAST_TO_WIN, MOST_TO_WIN), first);
    }
    /// After `Bots::begin_round`.
    pub fn cleared(&mut self) {
        self.cleared = true;
    }
    pub fn rounds_won(&self) -> [i32; 2] {
        self.score
    }
    pub fn fighter(&self, who: usize) -> &Fighter {
        &self.fighters[who]
    }
    pub fn is_attacker(&self, fighter: usize) -> bool {
        (side_of(fighter) == 0) == self.attacks
    }
    pub fn is_alive(&self, fighter: usize) -> bool {
        match fighter.checked_sub(1) {
            None => !self.down,
            Some(k) => self.actors.get(k).is_some_and(|a| a.alive || !a.came),
        }
    }
    pub fn money_of(&self, fighter: usize) -> i32 {
        match fighter.checked_sub(1) {
            None => self.purse.money,
            Some(k) => self.actors[k].money,
        }
    }
    pub fn shield_of(&self, fighter: usize) -> f32 {
        match fighter.checked_sub(1) {
            None => self.purse.kit.shield,
            Some(k) => self.actors[k].shield,
        }
    }
    pub fn stand(&self) -> Stand {
        self.stand
    }
    pub fn carrier(&self) -> Option<usize> {
        self.carrier
    }
    pub fn dropped(&self) -> Option<Vec3> {
        self.dropped
    }
    pub fn charge(&self) -> Option<&Spike> {
        self.spike.as_ref()
    }
    /// Seconds of somebody's planting.
    pub fn planting(&self) -> Option<(usize, f32)> {
        self.plants
    }
    pub fn won(&self) -> bool {
        self.won
    }
    pub fn is_match_over(&self) -> bool {
        self.phase == Phase::Over && self.score.contains(&self.to_win)
    }
    pub fn may_buy(&self) -> bool {
        self.phase == Phase::Buys && !self.down
    }
    pub fn is_safe(&self) -> bool {
        self.phase == Phase::Buys
    }
    pub fn take_calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.calls)
    }
    pub fn set_rank(&mut self, rank: i32) {
        self.rank = rank;
    }
    /// Before `player_died`: the place in `Bots::list`.
    pub fn killed_by(&mut self, bot: usize) {
        self.killer = Some(bot);
    }
    pub fn turned(&mut self, yaw: f32) {
        self.yaw = yaw;
    }

    /// The player has the charge and stands where it may be planted.
    pub fn may_plant(&self) -> bool {
        self.phase == Phase::Plays
            && self.carrier == Some(0)
            && !self.down
            && self.field.goal_at(self.feet).is_some()
    }
    /// On every step in which the player plants.
    pub fn plant(&mut self) {
        if self.may_plant() {
            self.asked = Some(0);
        }
    }
    /// The player lets the charge go, for one of the others.
    pub fn drop_charge(&mut self) {
        if self.phase == Phase::Plays && self.carrier == Some(0) {
            self.carrier = None;
            // not under the feet, or the player would take it again
            let at = self.feet + ahead(self.yaw) * (PICKS_UP + 60.0);
            let near = self.ways.nearest(at);
            self.dropped = Some(if near >= 0 { self.ways.at(near) } else { at });
            self.calls.push(Call::Dropped);
        }
    }

    fn feet_of(&self, fighter: usize) -> Vec3 {
        match fighter.checked_sub(1) {
            None => self.feet,
            Some(k) => self.actors[k].feet,
        }
    }

    fn living(&self, attackers: bool) -> impl Iterator<Item = usize> + '_ {
        (0..FIGHTERS).filter(move |&f| self.is_attacker(f) == attackers && self.is_alive(f))
    }

    pub fn left_of(&self, side: usize) -> usize {
        (0..FIGHTERS)
            .filter(|&f| side_of(f) == side && self.is_alive(f))
            .count()
    }

    fn finish(&mut self, attackers: bool, how: How) {
        if self.phase == Phase::Over {
            return;
        }
        let winner = usize::from(attackers != self.attacks);
        (self.phase, self.time) = (Phase::Over, 0.0);
        (self.how, self.won) = (how, winner == 0);
        self.plants = None;
        self.score[winner] += 1;
        let lost = money::for_loss(self.losses[1 - winner]);
        self.losses[1 - winner] += 1;
        self.losses[winner] = 0;
        let pays = |f: usize| {
            if side_of(f) == winner {
                money::WON
            } else {
                lost
            }
        };
        self.purse.earn(pays(0));
        for (k, a) in self.actors.iter_mut().enumerate() {
            a.money = (a.money + pays(k + 1)).min(money::MOST);
        }
        self.calls.push(Call::Won(self.won, how));
    }

    fn fall(&mut self, victim: usize, by: Option<usize>) {
        self.fighters[victim].deaths += 1;
        let gone = self
            .spike
            .as_ref()
            .is_some_and(|s| s.state() == SpikeState::Exploded);
        let by = by.filter(|&b| side_of(b) != side_of(victim) && !gone);
        if let Some(b) = by {
            self.fighters[b].kills += 1;
            match b.checked_sub(1) {
                None => {
                    self.streak += 1;
                    self.purse.earn(money::KILL);
                }
                Some(k) => {
                    let a = &mut self.actors[k];
                    a.money = (a.money + money::KILL).min(money::MOST);
                }
            }
        }
        if self.carrier == Some(victim) {
            self.carrier = None;
            self.dropped = Some(self.feet_of(victim));
            self.calls.push(Call::Dropped);
        }
        if self.defuser == Some(victim) {
            self.defuser = None;
        }
        if victim != 0 && self.left_of(0) == 1 && !self.down && side_of(victim) == 0 {
            self.calls.push(Call::LastOne);
        }
        // the first one to fall: no more waiting
        if matches!(self.phase, Phase::Plays) {
            self.goes = true;
        }
    }

    fn carry(&mut self) {
        let Some(at) = self.dropped else { return };
        let near = self.living(true).find(|&f| {
            let p = self.feet_of(f);
            flat(p, at) < PICKS_UP && (p.z - at.z).abs() < 150.0
        });
        if let Some(f) = near {
            (self.carrier, self.dropped) = (Some(f), None);
            self.calls.push(Call::PickedUp(f));
        }
    }

    fn step_plant(&mut self, dt: f32) {
        let who = self.asked.take().filter(|w| Some(*w) == self.carrier);
        let Some(who) = who else {
            self.plants = None;
            return;
        };
        let feet = self.feet_of(who);
        let Some(goal) = self.field.goal_at(feet) else {
            self.plants = None;
            return;
        };
        let so_far = match self.plants {
            Some((w, t)) if w == who => t,
            _ => 0.0,
        };
        self.plants = Some((who, so_far + dt));
        if so_far + dt < PLANT {
            return;
        }
        let yaw = match who {
            0 => self.yaw,
            k => self.actors[k - 1].looks,
        };
        let spot = SpikeSpot {
            pos: feet,
            yaw,
            ..Default::default()
        };
        self.spike = Some(Spike::new(&spot, self.attacks));
        (self.carrier, self.plants) = (None, None);
        (self.phase, self.time) = (Phase::Planted, 0.0);
        self.goal = goal;
        self.fighters[who].plants += 1;
        if self.is_attacker(0) {
            self.purse.earn(money::PLANTED);
        }
        for k in 0..self.actors.len() {
            if self.is_attacker(k + 1) {
                let a = &mut self.actors[k];
                a.money = (a.money + money::PLANTED).min(money::MOST);
            }
        }
        self.calls.push(Call::Planted(goal));
    }

    /// Where the attackers are going, as far as the defenders can know.
    fn watch_goals(&mut self, dt: f32, seen: bool) {
        const NEAR: f32 = 1.35 * AROUND;
        const FORGETS: f32 = 14.0;
        if self.phase == Phase::Planted {
            self.alarm = match self.alarm {
                Some((g, t)) if g == self.goal => Some((g, t + dt)),
                _ => Some((self.goal, 0.0)),
            };
            return;
        }
        let close = |g: &field::Goal, f: usize| flat(self.feet_of(f), g.middle) < NEAR;
        let under = self.field.goals.iter().position(|g| {
            let come = self.living(true).filter(|&f| close(g, f)).count();
            let wait = self.living(false).filter(|&f| close(g, f)).count();
            come >= 3 || (come >= 2 && seen && wait > 0)
        });
        self.alarm = match (self.alarm, under) {
            (Some((g, t)), Some(now)) if g == now => Some((g, t + dt)),
            (_, Some(now)) => Some((now, 0.0)),
            (Some((g, t)), None) if t < FORGETS => Some((g, t + dt)),
            _ => None,
        };
    }

    /// The attackers wait for each other, and then all go at once. With the player carrying, they go along.
    fn lead(&mut self) {
        const MINE: f32 = 2600.0;
        const HURRY: f32 = 42.0;
        if self.carrier == Some(0) {
            let (g, far) = self.field.nearest(self.feet);
            if far < MINE {
                (self.goal, self.goes) = (g, true);
                return;
            }
        }
        if self.goes {
            return;
        }
        let waiting = |f: &usize| {
            let Some(k) = f.checked_sub(1) else {
                return true;
            };
            let a = &self.actors[k];
            flat(a.feet, a.errand.to) < 350.0 && self.time > 6.0
        };
        let all = self.living(true).all(|f| waiting(&f));
        let late = self.time > self.gathers_for.min(ROUND - HURRY);
        self.goes = all || late;
    }

    fn errand(&mut self, which: usize, dt: f32) -> Errand {
        let fighter = which + 1;
        let attacks = self.is_attacker(fighter);
        let slot = fighter % TEAM;
        let field = self.field.clone();
        let a = &mut self.actors[which];
        a.moves_in -= dt;
        if a.moves_in <= 0.0 {
            a.moves_in = self.rng.between(12.0, 28.0);
            a.moves += 1;
        }
        let a = &self.actors[which];
        let post = |goal: usize, side: usize, turn: usize| {
            let g = &field.goals[goal];
            let p = g.posts[(slot + TEAM * turn + usize::from(side == 1) * 2) % g.posts.len()];
            Errand {
                to: p.feet,
                yaw: p.yaws[side],
                then: Then::Stays,
            }
        };
        let home = self.stand_of(fighter);
        let away = Errand {
            to: home.feet,
            yaw: home.yaw,
            then: Then::Stays,
        };
        if attacks {
            return match self.phase {
                Phase::Planted => {
                    const LEAVES: f32 = 8.5;
                    let s = self.spike.as_ref().unwrap();
                    if s.left() < LEAVES && s.progress() <= 0.0 {
                        away
                    } else {
                        // the same place as before it was planted
                        post(self.goal, 1, a.moves)
                    }
                }
                _ if self.carrier == Some(fighter) && self.goes => {
                    let g = &field.goals[self.goal];
                    let to = g.spots.get(self.spot % g.spots.len().max(1));
                    Errand {
                        to: to.copied().unwrap_or(g.middle),
                        yaw: a.looks,
                        then: Then::Plants,
                    }
                }
                _ if let Some(at) = self.dropped
                    && self.fetches(which, at) =>
                {
                    Errand {
                        to: at,
                        yaw: a.looks,
                        then: Then::Stays,
                    }
                }
                _ if self.goes => post(self.goal, 1, a.moves),
                _ => {
                    let g = &field.goals[self.goal];
                    let to = g.gathers[usize::from(self.splits && slot.is_multiple_of(2))];
                    // not all on the same spot
                    let turn = ahead(slot as f32 * 1.257) * 110.0;
                    let near = self.ways.nearest(to + turn);
                    let to = if near >= 0 { self.ways.at(near) } else { to };
                    Errand {
                        to,
                        yaw: yaw_to(to, g.middle),
                        then: Then::Stays,
                    }
                }
            };
        }
        if let Some(s) = self.spike.as_ref().filter(|_| self.phase == Phase::Planted) {
            let far = flat(a.feet, s.pos());
            let rest = if s.half() { Spike::HALF } else { Spike::DEFUSE };
            let needs = rest
                - if s.holder() == which as i32 {
                    s.progress() % rest
                } else {
                    0.0
                };
            if s.left() < needs + far / SpikeRun::SPEED {
                return away;
            }
            let (at, left) = (s.pos(), s.left());
            if self.defuser == Some(fighter) && self.takes_back(at, left) {
                let d = a.feet - at;
                let side = if far > 1.0 {
                    d * (1.0 / far)
                } else {
                    ahead(0.0)
                };
                return Errand {
                    to: at + vec3(side.x, side.y, 0.0) * if far < 110.0 { 0.0 } else { 60.0 },
                    yaw: yaw_to(a.feet, at),
                    then: Then::Defuses,
                };
            }
            return post(self.goal, 0, a.moves);
        }
        let goals = field.goals.len();
        // two at each goal, and the last one where it likes
        let mine = if slot == TEAM - 1 {
            self.spot % goals
        } else {
            slot % goals
        };
        let stays = slot < goals && self.living(true).count() > 2;
        if let Some((goal, since)) = self.alarm
            && goal != mine
            && !stays
            && since > a.reacts
        {
            return post(goal, 0, a.moves);
        }
        post(mine, 0, a.moves)
    }

    /// The closest one of those who can, and the player is not one of them.
    fn fetches(&self, which: usize, at: Vec3) -> bool {
        let bots = self.living(true).filter(|f| *f > 0);
        let far = |f: &usize| flat(self.feet_of(*f), at);
        bots.min_by(|a, b| far(a).total_cmp(&far(b))) == Some(which + 1)
    }

    /// Together, when nobody is in the way any more, or when there is no more time to wait.
    fn takes_back(&self, at: Vec3, left: f32) -> bool {
        const NO_MORE: f32 = 17.0;
        let near = |f: usize| flat(self.feet_of(f), at) < AROUND;
        left < NO_MORE || self.living(true).next().is_none() || self.living(false).all(near)
    }

    fn choose_defuser(&mut self) {
        let Some(s) = &self.spike else { return };
        // the player is at it: the others look out
        if s.holder() == Spike::PLAYER {
            self.defuser = None;
            return;
        }
        if self.defuser.is_none() {
            let at = s.pos();
            let far = |f: &usize| flat(self.feet_of(*f), at);
            let bots = self.living(false).filter(|f| *f > 0);
            self.defuser = bots.min_by(|a, b| far(a).total_cmp(&far(b)));
        }
    }

    /// Heard only by the other side.
    fn make_noise(&mut self, who: usize, feet: Vec3, reach: f32) {
        const LASTS: f32 = 0.3;
        let n = &mut self.noises[who];
        if n.left <= 0.0 || reach >= n.reach {
            (n.reach, n.left) = (reach, LASTS);
        }
        n.at = feet;
    }

    fn prepare_one(&mut self, a: &mut Actor, which: usize, b: &mut Bot, dt: f32, world: &World) {
        a.feet = b.j.pos;
        b.gun = a.gun;
        if !std::mem::replace(&mut a.placed, true) {
            a.looks = a.yaw;
            b.life = 100.0 + a.shield;
            a.life = b.life;
            (b.yaw, b.gaze, b.motion.look, b.motion.feet) = (a.yaw, a.yaw, a.yaw, a.yaw);
            b.before = b.motion;
        }
        let speed = b.j.horizontal_speed();
        if b.t_flash < dt * 1.5 {
            self.make_noise(which + 1, a.feet, Noise::SHOT);
        } else if b.j.on_ground && speed > Noise::RUNS {
            self.make_noise(which + 1, a.feet, Noise::STEPS);
        }
        let waits = matches!(self.phase, Phase::Buys | Phase::Over);
        let sees = b.fights();
        let hurt = b.life < std::mem::replace(&mut a.life, b.life);
        if hurt && !sees && b.foe != Bot::NOBODY && !waits {
            let from = usize::try_from(b.foe + 1).map_or(a.feet, |f| self.feet_of(f));
            a.senses.told(b.foe + 1, from);
        }
        let rng = &mut self.rng;
        if sees {
            if a.lost > 0.5 {
                a.swings = if rng.pick(100) < 30 {
                    rng.between(0.2, 0.45)
                } else {
                    rng.between(0.0, 0.15)
                };
            }
            a.lost = 0.0;
            a.swings -= dt;
            a.run = None;
        } else {
            const GIVES_UP: f32 = 0.6;
            if a.lost < GIVES_UP && a.lost + dt >= GIVES_UP {
                a.instincts.calm();
                a.chases = b.foe != Bot::NOBODY && rng.pick(100) < 25;
                a.rests = if a.chases { 0.0 } else { rng.between(0.2, 1.1) };
            }
            a.lost += dt;
        }
        if a.step % 32 == which % 32 {
            a.pitch = head_level(world, b.j.pos + up(EYES), b.yaw);
        }
        a.step += 1;
        b.faces = Some(a.looks);
        b.nods = a.pitch;
        if !sees && !waits {
            self.sense(a, which, b, dt, world);
        }
        // whoever is at the charge looks at it, until somebody comes
        b.defuses = self.is_defusing(which);
        b.zoomed = b.gun.is_sniper() && sees && speed < 60.0;
        b.dozes = waits || (b.defuses && self.has_to_go_on());
        b.holds_fire = b.dozes || speed > 60.0 || !b.j.on_ground;
    }

    fn is_defusing(&self, which: usize) -> bool {
        let s = self.spike.as_ref();
        s.is_some_and(|s| s.holder() == which as i32 && s.state() == SpikeState::Planted)
    }

    /// Letting go now would be too late for another try.
    fn has_to_go_on(&self) -> bool {
        let Some(s) = &self.spike else { return false };
        let again = if s.half() { Spike::HALF } else { Spike::DEFUSE };
        s.left() < again + 2.0
    }

    fn sense(&mut self, a: &mut Actor, which: usize, b: &mut Bot, dt: f32, world: &World) {
        let skill = SenseSkill::of(self.rank);
        // of the other side only
        let mut noises = self.noises;
        let mine = side_of(which + 1);
        for (f, n) in noises.iter_mut().enumerate() {
            if side_of(f) == mine {
                n.left = 0.0;
            }
        }
        let rng = &mut self.rng;
        (a.senses).listen(a.feet, which + 1, &noises, &skill, dt, rng);
        a.senses.take_news();
        let rests = match &a.run {
            Some(run) if !run.there() => {
                a.looks = run.faces(b.j.pos);
                false
            }
            _ => true,
        };
        let (yaw, pitch) =
            (a.senses).look(world, &self.ways, a.feet, a.looks, rests, &skill, dt, rng);
        b.faces = Some(yaw);
        a.pitch = pitch.unwrap_or(a.pitch);
        b.nods = a.pitch;
    }

    fn drive_one(
        &mut self,
        a: &mut Actor,
        which: usize,
        b: &Bot,
        dt: f32,
        world: &World,
    ) -> Command {
        const STAYS: f32 = 0.5; // seconds after losing sight of someone
        const THERE: f32 = 75.0;
        let still = Command {
            yaw: b.yaw,
            ..Default::default()
        };
        if !a.alive || matches!(self.phase, Phase::Buys | Phase::Over) {
            return still;
        }
        let errand = a.errand;
        let off = flat(errand.to, b.j.pos);
        let level = (errand.to.z - b.j.pos.z).abs() < 130.0;
        let busy = b.defuses && self.has_to_go_on();
        if b.fights() && b.j.on_ground && !busy {
            if a.swings <= 0.0 {
                return a.instincts.fight(b, world, false, dt);
            }
            let speed = b.j.horizontal_speed();
            if speed < 60.0 {
                return still;
            }
            let (c, s) = (b.yaw.cos(), b.yaw.sin());
            return Command {
                forward: (b.j.vel.x * c + b.j.vel.y * s) / speed,
                side: (b.j.vel.y * c - b.j.vel.x * s) / speed,
                ..still
            };
        }
        if a.lost < STAYS && b.j.on_ground && !busy {
            return still;
        }
        let works = Command {
            crouch: true,
            ..still
        };
        match errand.then {
            Then::Plants if level && off < THERE && self.carrier == Some(which + 1) => {
                a.run = None;
                if self.field.goal_at(b.j.pos).is_some() {
                    self.asked = Some(which + 1);
                    return works;
                }
            }
            Then::Defuses => {
                if let Some(s) = &mut self.spike
                    && s.reaches(b.j.pos)
                    && off < THERE
                {
                    a.run = None;
                    a.looks = errand.yaw;
                    s.hold(which as i32);
                    return works;
                }
            }
            _ => {}
        }
        if a.run.as_ref().is_some_and(|r| r.there() || r.stuck()) {
            let stuck = a.run.as_ref().is_some_and(|r| r.stuck());
            a.run = None;
            if stuck {
                a.rests = self.rng.between(0.2, 0.6);
                a.moves += 1; // rather another place
            }
        }
        if a.run.is_none() {
            a.rests -= dt;
            if off < THERE && level {
                a.looks = errand.yaw;
                return still;
            }
            if a.rests > 0.0 || !b.j.on_ground || self.planned || self.ways.is_empty() {
                return still;
            }
            self.planned = true; // one way is found in each step
            const FAR: f32 = 30_000.0;
            let path = self.ways.walk(world, b.j.pos, errand.to, FAR);
            a.run = SpikeRun::along(path, errand.yaw);
            if a.run.is_none() {
                a.rests = 0.5;
                a.moves += 1;
                return still;
            }
        }
        let Some(run) = &mut a.run else { return still };
        let mut c = run.walk(b, dt);
        // quietly to where nobody should hear of it yet
        let waits = self.is_attacker(which + 1) && !self.goes && self.phase == Phase::Plays;
        c.walk |= waits && off < 700.0;
        c
    }
}

impl BotPilot for Rounds {
    fn tick(&mut self, dt: f32, world: &World) {
        self.planned = false;
        self.time += dt;
        for n in &mut self.noises {
            n.left -= dt;
        }
        // an explosion goes on growing, and a beep doesn't
        if let Some(s) = &mut self.spike
            && (self.phase == Phase::Planted || s.state() != SpikeState::Planted)
        {
            let holder = s.holder();
            s.step(dt);
            let defused = s.state() == SpikeState::Defused && self.phase == Phase::Planted;
            if defused && let Ok(f) = usize::try_from(holder + 1) {
                self.fighters[f].defuses += 1;
            }
        }
        match self.phase {
            Phase::Buys => {
                if self.time >= BUYS {
                    (self.phase, self.time) = (Phase::Plays, 0.0);
                    self.calls.push(Call::Begins);
                }
                return;
            }
            Phase::Over => {
                if self.time >= SHOWN && !self.is_match_over() {
                    self.keep_what_is_left();
                    self.begin_round();
                }
                return;
            }
            Phase::Plays => {
                self.carry();
                self.step_plant(dt);
                self.lead();
            }
            Phase::Planted => self.choose_defuser(),
        }
        let seen = self.alarm.is_some() || {
            // one pair each step is enough to notice them in time
            let (k, n) = (self.rng.pick(TEAM), self.rng.pick(TEAM));
            let (a, d) = if self.attacks {
                (k, TEAM + n)
            } else {
                (TEAM + k, n)
            };
            let eyes = |f: usize| self.feet_of(f) + up(EYES);
            self.is_alive(a) && self.is_alive(d) && world.sees(eyes(d), eyes(a))
        };
        self.watch_goals(dt, seen);
        let attackers = self.living(true).next().is_some();
        let defenders = self.living(false).next().is_some();
        let state = self.spike.as_ref().map(Spike::state);
        match (self.phase, state) {
            (_, Some(SpikeState::Defused)) => self.finish(false, How::Defused),
            (_, Some(SpikeState::Exploded)) => self.finish(true, How::Exploded),
            _ if !defenders => self.finish(true, How::Eliminated),
            (Phase::Plays, _) if !attackers => self.finish(false, How::Eliminated),
            (Phase::Plays, _) if self.time >= ROUND && self.plants.is_none() => {
                self.finish(false, How::Time);
            }
            _ => {}
        }
        for k in 0..self.actors.len() {
            if self.actors[k].alive && self.phase != Phase::Over {
                let e = self.errand(k, dt);
                let a = &mut self.actors[k];
                if length(e.to - a.errand.to) > 40.0 {
                    a.run = None;
                }
                a.errand = e;
            }
        }
    }

    fn appear(&mut self, which: usize, _: &[Bot], _: Vec3, _: &World) -> Option<Vec3> {
        if !self.cleared {
            return None;
        }
        let a = self.actors.get_mut(which)?;
        if std::mem::replace(&mut a.came, true) {
            return None;
        }
        a.alive = true;
        Some(a.feet)
    }

    fn team(&self, which: usize) -> u8 {
        side_of(which + 1) as u8
    }

    fn prepare(&mut self, which: usize, b: &mut Bot, dt: f32, world: &World) {
        if self.actors.get(which).is_some_and(|a| a.alive) {
            let mut a = std::mem::take(&mut self.actors[which]);
            // `feet_of` must not find it gone
            (self.actors[which].feet, self.actors[which].alive) = (a.feet, true);
            self.prepare_one(&mut a, which, b, dt, world);
            self.actors[which] = a;
        }
    }

    fn drive(&mut self, which: usize, b: &Bot, dt: f32, world: &World) -> Command {
        if which >= self.actors.len() {
            return Command::default();
        }
        let mut a = std::mem::take(&mut self.actors[which]);
        (self.actors[which].feet, self.actors[which].alive) = (a.feet, a.alive);
        let c = self.drive_one(&mut a, which, b, dt, world);
        self.actors[which] = a;
        c
    }

    fn arrived(&mut self, _: usize, _: &Bot) -> bool {
        false
    }

    fn died(&mut self, which: usize) {
        self.slain(which, Bot::PLAYER);
    }

    fn slain(&mut self, which: usize, by: i32) {
        let Some(a) = self.actors.get_mut(which).filter(|a| a.alive) else {
            return;
        };
        a.alive = false;
        self.fall(which + 1, usize::try_from(by + 1).ok());
    }

    fn heard(&mut self, _: Vec3) {
        self.make_noise(0, self.feet, Noise::SHOT);
    }

    fn noise(&mut self, at: Vec3) {
        self.make_noise(0, at, Noise::STEPS);
    }
}

impl Rounds {
    /// Who lives keeps the weapon and the shield, the others begin with nothing.
    fn keep_what_is_left(&mut self) {
        for a in self.actors.iter_mut().filter(|a| !a.alive) {
            (a.gun, a.shield) = (money::free_gun(), 0.0);
        }
        for a in self.actors.iter_mut().filter(|a| a.alive) {
            a.shield = a.shield.min((a.life - 100.0 + a.shield * 0.5).max(0.0));
        }
        if self.down {
            self.purse.kit = money::Kit::bare();
        }
    }

    /// Of the player's shield, when a round is over.
    pub fn wore(&mut self, left: f32) {
        self.purse.kit.shield = left.clamp(0.0, self.purse.kit.shield).round();
    }

    /// What the bots of the player's side see, as places in `Bots::list`.
    pub fn seen(&self, bots: &[Bot]) -> Vec<usize> {
        let mates = bots
            .iter()
            .filter(|b| b.alive && b.team == 0 && b.sees_player);
        let mut all: Vec<usize> = mates.filter_map(|b| usize::try_from(b.foe).ok()).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
}

impl Drill for Rounds {
    fn reset(&mut self, seed: u32, _: &World) {
        self.begin(seed);
    }

    fn player_died(&mut self) {
        if std::mem::replace(&mut self.down, true) {
            return;
        }
        let by = self.killer.take();
        self.fall(0, by.map(|b| b + 1));
    }

    fn player_back(&mut self, _: &World) {}

    /// One may walk around a little while the others still buy.
    fn steer(&self, c: Command) -> Command {
        c
    }

    fn confine(&mut self, p: &mut Player) {
        if self.down {
            return;
        }
        if self.phase == Phase::Buys {
            let d = p.pos - self.stand.feet;
            let off = d.x.hypot(d.y);
            if off > ROOM {
                let (x, y) = (d.x / off, d.y / off);
                p.pos.x = self.stand.feet.x + x * ROOM;
                p.pos.y = self.stand.feet.y + y * ROOM;
                let out = (p.vel.x * x + p.vel.y * y).max(0.0);
                p.vel.x -= x * out;
                p.vel.y -= y * out;
            }
        }
        self.feet = p.pos;
        if p.on_ground && p.horizontal_speed() > Noise::RUNS && self.phase != Phase::Buys {
            self.make_noise(0, p.pos, Noise::STEPS);
        }
    }

    fn number(&self) -> i32 {
        self.streak
    }
    fn columns(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }
    fn over(&self) -> bool {
        self.is_match_over() && self.time > SHOWN_AT_THE_END
    }
    fn attacks(&self) -> bool {
        self.attacks
    }
    /// Nobody shoots before the round begins.
    fn holds(&self) -> bool {
        self.phase == Phase::Buys
    }
    fn score(&self) -> Option<(i32, i32)> {
        Some((self.score[0], self.score[1]))
    }
    fn clock(&self) -> Option<f32> {
        Some(match self.phase {
            Phase::Buys => BUYS - self.time,
            Phase::Plays => (ROUND - self.time).max(0.0),
            _ => 0.0,
        })
    }
    fn remaining(&self) -> i32 {
        self.left_of(1) as i32
    }

    fn news(&self) -> News {
        if self.phase != Phase::Over {
            return News::default();
        }
        let ends = self.is_match_over();
        let text = match (ends, self.won) {
            (true, true) => "VICTORY",
            (true, false) => "DEFEAT",
            (false, true) => "ROUND WON",
            (false, false) => "ROUND LOST",
        };
        let how = match (self.how, self.won) {
            (How::Eliminated, true) => "Nobody of them is left",
            (How::Eliminated, false) => "Nobody of you is left",
            (How::Defused, _) => "The charge was defused",
            (How::Exploded, _) => "The charge went off",
            (How::Time, _) => "The time ran out",
        };
        let with = if ends {
            format!("{} : {}", self.score[0], self.score[1])
        } else {
            how.into()
        };
        let lasts = if ends { SHOWN_AT_THE_END } else { SHOWN };
        News {
            text: text.into(),
            with,
            good: self.won,
            since: self.time,
            left: lasts - self.time,
        }
    }

    fn wait(&self) -> f32 {
        if self.phase == Phase::Buys {
            BUYS - self.time
        } else {
            0.0
        }
    }
    fn spike(&mut self) -> Option<&mut Spike> {
        self.spike.as_mut()
    }
    fn rounds(&self) -> Option<&Rounds> {
        Some(self)
    }
    fn rounds_mut(&mut self) -> Option<&mut Rounds> {
        Some(self)
    }
}

#[cfg(test)]
mod tests;

//! The deathmatch: fourteen alone against each other, and the first one to get to the goal wins. Whoever dies leaves a pack of life, and
//! comes back where the fewest see them. How the bots move between fights is a choice of the original. Only rules: no video, sound or
//! window.
pub mod senses;
pub mod starts;

use crate::bots::{Bot, BotGun, BotPilot, BotRules};
use crate::drills::instincts::{Instincts, head_level};
use crate::drills::walker::SpikeRun;
use crate::drills::{Drill, DrillPlace, News};
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, Player};
use crate::random::Random;
use crate::spike::Spike;
use senses::{Noise, SenseSkill, Senses};
use std::sync::Arc;

pub const BOTS: usize = 13;
/// The player is the first fighter, and the bot k is the fighter k + 1.
pub const FIGHTERS: usize = BOTS + 1;
pub const GOAL: i32 = 40;
pub const LEAST_GOAL: i32 = 5;
pub const MOST_GOAL: i32 = 100;
/// Seconds.
pub const STARTS: f32 = 5.0;
pub const ROUND: f32 = 540.0;
pub const RESPAWN: f32 = 1.5;
pub const SAFE: f32 = 5.0;
/// A bot that comes back stays where it is, protected, so that its sound and its look come before it.
const PREPARES: f32 = 1.5;
/// Until the next match.
const SHOWN: f32 = 3.0;
/// Bullets of a kill, in the magazine and in the reserve, and seconds after it.
pub const AMMO: i32 = 30;
pub const AMMO_AFTER: f64 = 0.1;

const EYES: f32 = 165.0;
/// A sphere this wide, lower than the middle of who died, against the capsule of who walks.
const PACK_HEIGHT: f32 = 73.0;
const PACK_RADIUS: f32 = 50.0;
const BODY_RADIUS: f32 = 42.0;
const BODY_HEIGHT: f32 = 196.0;

/// A place of the map where one may come back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FreeStart {
    pub feet: Vec3,
    /// It looks to one of these.
    pub yaws: Vec<f32>,
    /// Also where the match begins.
    pub initial: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    pub feet: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fighter {
    pub kills: i32,
    pub deaths: i32,
    /// Kills in a row, each one before the time of the last one ran out.
    pub streak: i32,
    /// Seconds: how long there was for the next one, and how long there still is.
    pub window: f32,
    pub left: f32,
    /// The time of the match when it made the last one.
    since: f32,
}

/// Life on the ground, for whoever walks over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pack {
    pub id: u32,
    pub at: Vec3,
    pub left: f32,
}

impl Pack {
    pub const LASTS: f32 = 8.0;
}

/// What the announcer tells, each thing once in a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Minute,
    /// So many kills are left for that fighter: 10, 5 or 1.
    Left(i32, usize),
}

/// What the bots buy, of each 100, with the easiest bots, the usual ones and the best; the ranks between them, in between. The second name: the weapon of
/// Railshot's own that takes its place.
const BOUGHT: [(&str, &str, [f32; 3]); 14] = [
    ("Vandal", "Rifle", [13.0, 33.0, 47.0]),
    ("Phantom", "Rifle", [9.0, 27.0, 34.0]),
    ("Operator", "Sniper", [4.0, 7.0, 12.0]),
    ("Sheriff", "Revolver", [2.0, 6.0, 7.0]),
    ("Odin", "Machinegun", [24.0, 6.0, 0.0]),
    ("Ares", "Machinegun", [10.0, 3.0, 0.0]),
    ("Spectre", "SMG", [12.0, 5.0, 0.0]),
    ("Bulldog", "Carbine", [7.0, 4.0, 0.0]),
    ("Judge", "Shotgun", [8.0, 2.0, 0.0]),
    ("Bucky", "Shotgun", [4.0, 1.0, 0.0]),
    ("Stinger", "SMG", [4.0, 1.0, 0.0]),
    ("Guardian", "Carbine", [1.0, 3.0, 0.0]),
    ("Marshal", "Marksman", [2.0, 1.0, 0.0]),
    ("Outlaw", "Marksman", [0.0, 1.0, 0.0]),
];

/// Of each thousand that one of that rank buys.
fn share_of(shares: &[f32; 3], rank: i32) -> i32 {
    const USUAL: f32 = 3.0;
    const BEST: f32 = 8.0;
    let rank = rank as f32;
    let (from, to, t) = if rank < USUAL {
        (shares[0], shares[1], rank / USUAL)
    } else {
        (shares[1], shares[2], (rank - USUAL) / (BEST - USUAL))
    };
    (10.0 * (from + (to - from) * t)).round() as i32
}

fn gun_named(name: &str, own: &str) -> Option<BotGun> {
    let mut all = BotGun::all().iter().copied();
    all.find(|g| g.name() == name || g.name() == own)
}

/// How much better a place is the farther it is from where one died.
fn weight_of(distance: f32) -> f32 {
    const NONE: f32 = 1000.0;
    const HALF: f32 = 4791.9;
    const WHOLE: f32 = 7206.0;
    if distance <= HALF {
        0.5 * ((distance - NONE) / (HALF - NONE)).clamp(0.0, 1.0)
    } else {
        0.5 + 0.5 * ((distance - HALF) / (WHOLE - HALF)).min(1.0)
    }
}

/// Seconds for the next kill after so many in a row.
pub fn window_after(streak: i32) -> f32 {
    const MORE: [f32; 6] = [0.0, 2.0, 4.0, 8.0, 4.0, 2.0];
    let more = usize::try_from(streak - 1).ok().and_then(|k| MORE.get(k));
    4.0 + more.copied().unwrap_or(0.0)
}

#[derive(Clone, Debug, Default)]
struct Actor {
    alive: bool,
    placed: bool,
    refills: bool,
    /// Where it is, and where it died.
    feet: Vec3,
    fell: Option<Vec3>,
    yaw: f32,
    gun: BotGun,
    instincts: Instincts,
    run: Option<SpikeRun>,
    /// Seconds until it moves, sees or shoots in this life.
    prepares: f32,
    /// Seconds: it stays where it is, without fighting; since it lost who it fought; and until it stops to shoot.
    rests: f32,
    lost: f32,
    swings: f32,
    looks: f32,
    pitch: f32,
    life: f32,
    senses: Senses,
    /// After somebody it heard, without making noise; and already close to them.
    hunts: bool,
    sneaks: bool,
    quiet: bool,
    hunts_at: Vec3,
    /// The one it was fighting went out of sight.
    chases: bool,
    step: usize,
}

pub struct Deathmatch {
    starts: Vec<FreeStart>,
    ways: Arc<Ways>,
    rng: Random,
    goal: i32,
    /// Not in the original: nothing hurts the player in the first seconds of the match either, until it moves or shoots.
    pub shelters: bool,
    /// The stand of each fighter when the match begins.
    first: Vec<usize>,
    /// Of each start: how many of the living see it.
    sights: Vec<i32>,
    counted: usize,
    fighters: [Fighter; FIGHTERS],
    actors: Vec<Actor>,
    packs: Vec<Pack>,
    packs_made: u32,
    told: [bool; 4],
    pub calls: Vec<Call>,
    stand: Stand,
    /// Of the player.
    feet: Vec3,
    noise_at: Vec3,
    noises: [Noise; FIGHTERS],
    rank: i32,
    time: f32,
    wait: f32,
    since_end: f32,
    since_down: f32,
    safe: f32,
    since_noise: f32,
    killer: Option<usize>,
    ended: bool,
    down: bool,
    fired: bool,
    took: bool,
    planned: bool,
}

impl Deathmatch {
    /// `starts`: at least one.
    pub fn new(starts: Vec<FreeStart>, ways: Arc<Ways>, goal: i32) -> Self {
        let mut d = Self {
            sights: vec![0; starts.len()],
            first: Vec::new(),
            starts,
            ways,
            rng: Random::new(1),
            goal: goal.clamp(1, MOST_GOAL),
            shelters: false,
            counted: 0,
            fighters: Default::default(),
            actors: Vec::new(),
            packs: Vec::new(),
            packs_made: 0,
            told: [false; 4],
            calls: Vec::new(),
            stand: Stand::default(),
            feet: Vec3::default(),
            noise_at: Vec3::default(),
            noises: Default::default(),
            rank: 3,
            time: 0.0,
            wait: STARTS,
            since_end: 0.0,
            since_down: 0.0,
            safe: 0.0,
            since_noise: 99.0,
            killer: None,
            ended: false,
            down: false,
            fired: false,
            took: false,
            planned: false,
        };
        d.begin(1);
        d
    }

    /// Of a match on that map; the start is the one of the map.
    pub fn place() -> DrillPlace {
        DrillPlace {
            start: Vec3::default(),
            yaw: 0.0,
            bots: BotRules {
                living: BOTS as i32,
                respawn: RESPAWN,
                corpse: RESPAWN - 0.05, // the same one comes back: its body has to be gone
                hears: false,           // what they hear is a place to go to
                lifelike: true,
                everyone: true,
                reaction: 0.66,
                head: 0.25,
                ..Default::default()
            },
            heals: false,
        }
    }

    fn begin(&mut self, seed: u32) {
        self.rng.seed(seed);
        self.fighters = Default::default();
        self.actors = vec![
            Actor {
                lost: 9.0,
                ..Default::default()
            };
            BOTS
        ];
        self.packs.clear();
        self.calls.clear();
        self.told = [false; 4];
        self.wait = STARTS;
        (self.time, self.since_end, self.since_down) = (0.0, 0.0, 0.0);
        self.safe = if self.shelters { SAFE } else { 0.0 };
        self.since_noise = 99.0;
        self.noises = Default::default();
        self.killer = None;
        (self.ended, self.down, self.fired, self.took) = (false, false, false, false);
        self.planned = false;
        self.sights.fill(0);
        self.counted = 0;
        // the initial ones, shuffled; the others only where there are not enough
        let mut all: Vec<usize> = (0..self.starts.len()).collect();
        self.rng.shuffle(&mut all);
        all.sort_by_key(|&i| !self.starts[i].initial);
        self.first = all;
        if self.starts.is_empty() {
            return;
        }
        self.stand = self.choose(0, None);
        self.feet = self.stand.feet;
    }

    /// The best first.
    pub fn standings(&self) -> Vec<usize> {
        let mut r: Vec<usize> = (0..FIGHTERS).collect();
        r.sort_by(|&a, &b| {
            let (x, y) = (&self.fighters[a], &self.fighters[b]);
            // with the same kills, who got there first
            y.kills
                .cmp(&x.kills)
                .then(x.since.partial_cmp(&y.since).unwrap())
        });
        r
    }

    pub fn fighter(&self, who: usize) -> &Fighter {
        &self.fighters[who]
    }
    /// From 1; those with the same kills share it.
    pub fn place_of(&self, who: usize) -> usize {
        let mine = self.fighters[who].kills;
        1 + self.fighters.iter().filter(|f| f.kills > mine).count()
    }
    pub fn tied(&self, who: usize) -> bool {
        let mine = self.fighters[who].kills;
        self.fighters.iter().filter(|f| f.kills == mine).count() > 1
    }
    pub fn goal(&self) -> i32 {
        self.goal
    }
    /// For the next match.
    pub fn set_goal(&mut self, kills: i32) {
        self.goal = kills.clamp(1, MOST_GOAL);
    }
    pub fn ended(&self) -> bool {
        self.ended
    }
    /// After another match, whose end was already a wait.
    pub fn skip_countdown(&mut self) {
        (self.wait, self.safe) = (0.0, SAFE);
    }
    /// Of the bots: what they buy from then on, and how much they notice.
    pub fn set_rank(&mut self, rank: i32) {
        self.rank = rank;
    }
    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }
    /// The player, since the last time it was asked.
    pub fn took_pack(&mut self) -> bool {
        std::mem::take(&mut self.took)
    }
    /// Of the player, in this life.
    pub fn stand(&self) -> Stand {
        self.stand
    }
    pub fn starts(&self) -> &[FreeStart] {
        &self.starts
    }
    pub fn may_return(&self) -> bool {
        self.down && !self.ended && self.since_down >= RESPAWN
    }
    /// Until the player may return.
    pub fn returns_in(&self) -> Option<f32> {
        (self.down && !self.ended).then(|| (RESPAWN - self.since_down).max(0.0))
    }
    /// Before `player_died`: the place in `Bots::list`.
    pub fn killed_by(&mut self, bot: usize) {
        self.killer = Some(bot);
    }
    /// Not after the first shot of each life.
    pub fn may_buy(&self) -> bool {
        self.down || !self.fired
    }
    /// Nothing hurts the player.
    pub fn is_safe(&self) -> bool {
        self.safe > 0.0 || self.wait > 0.0
    }
    /// Seconds of that, once the match goes on.
    pub fn safe_for(&self) -> f32 {
        if self.wait > 0.0 { 0.0 } else { self.safe }
    }

    /// The player, to another stand.
    pub fn come_back(&mut self) {
        self.stand = self.choose(0, Some(self.feet));
        self.feet = self.stand.feet;
        (self.down, self.fired, self.took) = (false, false, false);
        self.safe = SAFE;
    }

    /// Each living one looks at one of the places per step: all of them at once would be seen in the frame.
    fn count_sights(&mut self, world: &World) {
        if self.starts.is_empty() {
            return;
        }
        self.counted = (self.counted + 1) % self.starts.len();
        let at = self.starts[self.counted].feet + up(EYES);
        let alive = self.actors.iter().filter(|a| a.alive).map(|a| a.feet);
        let player = (!self.down).then_some(self.feet);
        let seen = alive
            .chain(player)
            .filter(|&f| world.sees(f + up(EYES), at));
        self.sights[self.counted] = seen.count() as i32;
    }

    /// Where the fewest see it and nobody is close; of those, the far ones from where it died are more likely.
    fn choose(&mut self, who: usize, fell: Option<Vec3>) -> Stand {
        const CLOSE: f32 = 1000.0; // cm
        let pick = if let Some(fell) = fell {
            let mut best = (true, i32::MAX);
            let mut open = Vec::new();
            for (i, s) in self.starts.iter().enumerate() {
                let close = |p: Vec3| length(s.feet - p) < CLOSE;
                let others = self.actors.iter().enumerate();
                let near = (!self.down && who != 0 && close(self.feet))
                    || others
                        .filter(|(k, a)| k + 1 != who && a.alive)
                        .any(|(_, a)| close(a.feet));
                let now = (near, self.sights[i]);
                if now > best {
                    continue;
                }
                if now < best {
                    open.clear();
                }
                best = now;
                open.push(i);
            }
            let weight = |i: usize| weight_of(length(self.starts[i].feet - fell));
            let sum: f32 = open.iter().map(|&i| weight(i)).sum();
            if sum <= 0.0 {
                open[self.rng.pick(open.len())]
            } else {
                let mut luck = self.rng.unit() * sum;
                let chosen = open.iter().copied().find(|&i| {
                    luck -= weight(i);
                    luck < 0.0
                });
                chosen.unwrap_or(open[open.len() - 1])
            }
        } else {
            self.first[who % self.first.len()]
        };
        let s = &self.starts[pick];
        let yaw = match s.yaws.len() {
            0 => 0.0,
            n => s.yaws[self.rng.pick(n)],
        };
        Stand { feet: s.feet, yaw }
    }

    fn score_kill(&mut self, who: Option<usize>, victim: usize) {
        let lost = &mut self.fighters[victim];
        lost.deaths += 1;
        (lost.streak, lost.left) = (0, 0.0);
        let Some(who) = who.filter(|&w| w != victim && !self.ended) else {
            return;
        };
        let f = &mut self.fighters[who];
        f.kills += 1;
        f.streak += 1;
        f.window = window_after(f.streak);
        f.left = f.window;
        f.since = self.time;
        let left = self.goal - f.kills;
        if who > 0 {
            self.actors[who - 1].refills = true;
        }
        for (k, n) in [(1, 10), (2, 5), (3, 1)] {
            if left == n && !std::mem::replace(&mut self.told[k], true) {
                self.calls.push(Call::Left(n, who));
            }
        }
        if left <= 0 {
            self.finish();
        }
    }

    fn finish(&mut self) {
        if !std::mem::replace(&mut self.ended, true) {
            self.since_end = 0.0;
        }
    }

    fn drop_pack(&mut self, feet: Vec3) {
        self.packs_made += 1;
        self.packs.push(Pack {
            id: self.packs_made,
            at: feet + up(PACK_HEIGHT),
            left: Pack::LASTS,
        });
    }

    /// Who stands there takes the packs within reach.
    fn take(&mut self, feet: Vec3) -> bool {
        let before = self.packs.len();
        self.packs.retain(|p| {
            flat(p.at, feet) > PACK_RADIUS + BODY_RADIUS
                || p.at.z + PACK_RADIUS < feet.z
                || p.at.z - PACK_RADIUS > feet.z + BODY_HEIGHT
        });
        self.packs.len() < before
    }

    fn make_noise(&mut self, who: usize, feet: Vec3, reach: f32) {
        const LASTS: f32 = 0.3; // seconds: a step after the other
        let n = &mut self.noises[who];
        if n.left <= 0.0 || reach >= n.reach {
            (n.reach, n.left) = (reach, LASTS);
        }
        n.at = feet;
        if reach >= Noise::SHOT {
            self.noise_at = feet;
            self.since_noise = 0.0;
        }
    }

    fn draw_gun(&mut self) -> BotGun {
        let mut luck = self.rng.pick(1000) as i32;
        for (name, own, shares) in &BOUGHT {
            luck -= share_of(shares, self.rank);
            if luck < 0
                && let Some(g) = gun_named(name, own)
            {
                return g;
            }
        }
        BotGun::usual()
    }

    /// Where it goes next: after who got away, to a pack when it is hurt, to the shots, or to anywhere.
    fn plan(&mut self, a: &mut Actor, b: &Bot, world: &World) -> bool {
        const FOLLOWS: f32 = 2500.0; // cm
        const PACKS: f32 = 1400.0;
        const HUNTS: f32 = 4000.0;
        const FAR: f32 = 7000.0;
        const LEAST: f32 = 1200.0;
        const HURT: f32 = 110.0; // life
        const OLD: f32 = 4.0; // seconds
        if self.planned || self.ways.is_empty() {
            return false;
        }
        self.planned = true; // one way is found in each step
        let here = b.j.pos;
        let ways = self.ways.clone();
        let goes = |to: Vec3, most: f32| {
            let d = to - here;
            SpikeRun::along(ways.walk(world, here, to, most), d.y.atan2(d.x))
        };
        if std::mem::take(&mut a.chases) {
            a.run = goes(b.guess, FOLLOWS);
            if a.run.is_some() {
                return true;
            }
        }
        if b.life < HURT {
            for p in &self.packs {
                if p.left > 2.0 && length(p.at - here) < PACKS {
                    a.run = goes(p.at - up(PACK_HEIGHT), PACKS * 1.5);
                    if a.run.is_some() {
                        return true;
                    }
                }
            }
        }
        if std::mem::take(&mut a.hunts) && a.senses.knows() {
            a.run = goes(a.senses.at(), HUNTS);
            if a.run.is_some() {
                a.hunts = true;
                a.hunts_at = a.senses.at();
                return true;
            }
        }
        // somewhere else; the better ones, more to where the shots are
        let follows = self.since_noise < OLD && self.rng.unit() < SenseSkill::of(self.rank).hunts;
        let mut best: Option<Vec3> = None;
        let mut found = 0;
        for _ in 0..12 {
            if found >= if follows { 4 } else { 1 } {
                break;
            }
            let to = self.starts[self.rng.pick(self.starts.len())].feet;
            let d = length(to - here);
            if !(LEAST..=FAR * 0.7).contains(&d) {
                continue;
            }
            found += 1;
            let off = |p: Vec3| length(p - self.noise_at);
            if best.is_none_or(|b| off(to) < off(b)) {
                best = Some(to);
            }
        }
        a.run = best.and_then(|to| goes(to, FAR));
        if a.run.is_some() {
            return true;
        }
        a.rests = 0.1; // looking for a way costs a lot: it tries again a little later
        false
    }

    /// What it does about who it hears: goes after them, waits for them, or just goes on with its eyes on where they would come out.
    fn sense(&mut self, a: &mut Actor, which: usize, b: &mut Bot, dt: f32, world: &World) {
        const HUNTED: f32 = 3000.0; // cm
        const CHANGED: f32 = 600.0;
        const QUIET: f32 = 1300.0;
        const WAITS: usize = 30; // of each 100
        let skill = SenseSkill::of(self.rank);
        let rng = &mut self.rng;
        (a.senses).listen(a.feet, which + 1, &self.noises, &skill, dt, rng);
        let far = if a.senses.knows() {
            length(a.senses.at() - a.feet)
        } else {
            1e9
        };
        if a.senses.take_news() {
            (a.hunts, a.sneaks) = (false, false);
            if far < HUNTED && rng.unit() < skill.hunts {
                a.hunts = true;
                a.sneaks = rng.unit() < skill.sneaks;
                a.run = None;
                a.rests = 0.0;
            } else if far < Senses::NEAR && rng.pick(100) < WAITS {
                a.run = None;
                a.rests = rng.between(0.8, 2.2);
            }
        }
        if !a.senses.knows() {
            (a.hunts, a.sneaks) = (false, false);
        } else if a.hunts && length(a.senses.at() - a.hunts_at) > CHANGED {
            a.run = None;
        }
        a.quiet = a.sneaks && far < QUIET;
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

    fn prepare_one(&mut self, a: &mut Actor, which: usize, b: &mut Bot, dt: f32, world: &World) {
        a.feet = b.j.pos;
        b.gun = a.gun;
        if !std::mem::replace(&mut a.placed, true) {
            b.safe = SAFE;
            a.looks = a.yaw;
            (b.yaw, b.gaze, b.motion.look, b.motion.feet) = (a.yaw, a.yaw, a.yaw, a.yaw);
            b.before = b.motion;
        }
        a.prepares = (a.prepares - dt).max(0.0);
        let speed = b.j.horizontal_speed();
        if a.prepares <= 0.0 && (speed > 10.0 || b.t_flash < 0.1) {
            b.safe = 0.0;
        }
        if b.t_flash < dt * 1.5 {
            self.make_noise(which + 1, a.feet, Noise::SHOT);
        } else if b.j.on_ground && speed > Noise::RUNS {
            self.make_noise(which + 1, a.feet, Noise::STEPS);
        }
        if !self.ended && self.take(a.feet) {
            b.life = 150.0;
            a.refills = true;
        }
        if std::mem::take(&mut a.refills) && b.wait < 0.5 {
            b.loaded = None; // a full magazine
        }
        let sees = b.fights();
        let hurt = b.life < std::mem::replace(&mut a.life, b.life);
        if hurt && !sees && b.foe != Bot::NOBODY && !self.holds() {
            let from = usize::try_from(b.foe).ok();
            let from = from
                .and_then(|k| self.actors.get(k))
                .map_or(self.feet, |a| a.feet);
            a.senses.told(b.foe + 1, from);
        }
        let rng = &mut self.rng;
        if sees {
            if a.lost > 0.5 {
                a.swings = if rng.pick(100) < 35 {
                    rng.between(0.25, 0.5)
                } else {
                    rng.between(0.0, 0.2)
                };
            }
            a.lost = 0.0;
            a.swings -= dt;
            a.run = None;
        } else {
            const GIVES_UP: f32 = 0.6;
            if a.lost < GIVES_UP && a.lost + dt >= GIVES_UP {
                a.instincts.calm();
                a.chases = b.foe != Bot::NOBODY && rng.pick(100) < 60;
                a.rests = if a.chases { 0.0 } else { rng.between(0.0, 0.8) };
            }
            a.lost += dt;
        }
        if a.step % 32 == which % 32 {
            a.pitch = head_level(world, b.j.pos + up(EYES), b.yaw);
        }
        a.step += 1;
        b.faces = Some(a.looks);
        b.nods = a.pitch;
        if !sees && !self.holds() {
            self.sense(a, which, b, dt, world);
        }
        b.zoomed = b.gun.is_sniper() && sees && speed < 60.0;
        b.dozes = self.holds() || a.prepares > 0.0;
        b.holds_fire = b.dozes || speed > 60.0 || !b.j.on_ground;
    }

    fn drive_one(&mut self, a: &mut Actor, b: &Bot, dt: f32, world: &World) -> Command {
        const STAYS: f32 = 0.6; // seconds after losing sight of someone
        let still = Command {
            yaw: b.yaw,
            ..Default::default()
        };
        if !a.alive || self.holds() || a.prepares > 0.0 {
            return still;
        }
        if b.fights() && b.j.on_ground {
            if a.swings <= 0.0 {
                return a.instincts.fight(b, world, false, dt);
            }
            // not yet stopped: it goes on the way it was going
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
        if a.lost < STAYS && b.j.on_ground {
            return still;
        }
        if a.run.as_ref().is_some_and(|r| r.there() || r.stuck()) {
            a.run = None;
            a.rests = if self.rng.pick(100) < 55 {
                0.0
            } else {
                self.rng.between(0.4, 2.2)
            };
        }
        if a.run.is_none() {
            a.rests -= dt;
            if a.rests > 0.0 || !b.j.on_ground || !self.plan(a, b, world) {
                return still;
            }
        }
        let Some(run) = &mut a.run else { return still };
        let mut c = run.walk(b, dt);
        c.walk |= a.quiet;
        c
    }
}

impl BotPilot for Deathmatch {
    fn tick(&mut self, dt: f32, world: &World) {
        const MINUTE: f32 = 60.0;
        self.planned = false;
        self.count_sights(world);
        if self.wait > 0.0 {
            self.wait = (self.wait - dt).max(0.0);
            return;
        }
        if self.ended {
            self.since_end += dt;
            return;
        }
        self.time += dt;
        if ROUND - self.time <= MINUTE && !std::mem::replace(&mut self.told[0], true) {
            self.calls.push(Call::Minute);
        }
        if self.time >= ROUND {
            return self.finish();
        }
        self.safe = (self.safe - dt).max(0.0);
        self.since_down += dt;
        self.since_noise += dt;
        for f in &mut self.fighters {
            if f.streak > 0 {
                f.left -= dt;
                if f.left <= 0.0 {
                    (f.streak, f.left) = (0, 0.0);
                }
            }
        }
        for n in &mut self.noises {
            n.left -= dt;
        }
        for p in &mut self.packs {
            p.left -= dt;
        }
        self.packs.retain(|p| p.left > 0.0);
    }

    fn appear(&mut self, which: usize, _: &[Bot], _: Vec3, _: &World) -> Option<Vec3> {
        const CHANGES: usize = 25; // of each 100: buys another weapon
        if which >= self.actors.len() || self.starts.is_empty() || self.ended {
            return None;
        }
        // one that fell out of the map has no points, and neither has anybody else
        self.actors[which].alive = false;
        let (fell, gun) = (self.actors[which].fell, self.actors[which].gun);
        let s = self.choose(which + 1, fell);
        let gun = if fell.is_some() && self.rng.pick(100) >= CHANGES {
            gun
        } else {
            self.draw_gun()
        };
        self.actors[which] = Actor {
            gun,
            fell: Some(s.feet),
            feet: s.feet,
            yaw: s.yaw,
            alive: true,
            lost: 9.0,
            prepares: self.rng.between(PREPARES, PREPARES + 0.7),
            instincts: Instincts::new(&mut self.rng),
            senses: Senses::new(&mut self.rng),
            ..Default::default()
        };
        Some(s.feet)
    }

    fn prepare(&mut self, which: usize, b: &mut Bot, dt: f32, world: &World) {
        if self.actors.get(which).is_some_and(|a| a.alive) {
            let mut a = std::mem::take(&mut self.actors[which]);
            self.prepare_one(&mut a, which, b, dt, world);
            self.actors[which] = a;
        }
    }

    fn drive(&mut self, which: usize, b: &Bot, dt: f32, world: &World) -> Command {
        if which >= self.actors.len() {
            return Command::default();
        }
        let mut a = std::mem::take(&mut self.actors[which]);
        let c = self.drive_one(&mut a, b, dt, world);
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
        let feet = a.feet;
        a.fell = Some(feet);
        self.drop_pack(feet);
        self.score_kill(usize::try_from(by + 1).ok(), which + 1);
    }

    fn heard(&mut self, _: Vec3) {
        self.safe = 0.0;
        self.fired = true;
        self.make_noise(0, self.feet, Noise::SHOT);
    }

    fn noise(&mut self, at: Vec3) {
        self.make_noise(0, at, Noise::STEPS);
    }
}

impl Drill for Deathmatch {
    fn reset(&mut self, seed: u32, _: &World) {
        self.begin(seed);
    }

    fn player_died(&mut self) {
        if std::mem::replace(&mut self.down, true) {
            return;
        }
        self.since_down = 0.0;
        self.drop_pack(self.feet);
        let by = self.killer.take();
        self.score_kill(by.map(|b| b + 1), 0);
    }

    fn player_back(&mut self, _: &World) {}

    fn confine(&mut self, p: &mut Player) {
        if self.down {
            return;
        }
        self.feet = p.pos;
        let speed = p.horizontal_speed();
        // whoever moves or fires is no longer protected
        if self.wait <= 0.0 && speed > 10.0 {
            self.safe = 0.0;
        }
        if p.on_ground && speed > Noise::RUNS {
            self.make_noise(0, p.pos, Noise::STEPS);
        }
        if !self.ended {
            self.took |= self.take(p.pos);
        }
    }

    fn number(&self) -> i32 {
        self.fighters[0].streak
    }
    fn columns(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }
    fn over(&self) -> bool {
        self.ended && self.since_end > SHOWN
    }
    fn holds(&self) -> bool {
        self.wait > 0.0 || self.ended
    }
    fn score(&self) -> Option<(i32, i32)> {
        None
    }
    fn clock(&self) -> Option<f32> {
        Some((ROUND - self.time).max(0.0))
    }
    fn remaining(&self) -> i32 {
        -1
    }

    fn news(&self) -> News {
        if !self.ended {
            return News::default();
        }
        let (place, kills) = (self.place_of(0), self.fighters[0].kills);
        let end = match place {
            1 => "ST",
            2 => "ND",
            3 => "RD",
            _ => "TH",
        };
        News {
            text: format!("{place}{end} PLACE"),
            with: if self.tied(0) {
                "(TIED)".into()
            } else {
                format!("{kills} KILL{}", if kills == 1 { "" } else { "S" })
            },
            good: place == 1,
            since: self.since_end,
            left: SHOWN - self.since_end,
        }
    }

    fn wait(&self) -> f32 {
        self.wait
    }
    fn spike(&mut self) -> Option<&mut Spike> {
        None
    }
    fn deathmatch(&self) -> Option<&Deathmatch> {
        Some(self)
    }
    fn deathmatch_mut(&mut self) -> Option<&mut Deathmatch> {
        Some(self)
    }
}

#[cfg(test)]
pub(crate) mod tests;

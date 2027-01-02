//! Bots: where they spawn, how they move, where each bullet hits and how much life it takes. Independent of window and video.
pub mod agents;
pub mod draw;
pub mod pose;

use crate::abilities::Blast;
use crate::maps::map_use::{Did, MapUse};
use crate::maps::parts::MapParts;
use crate::math::{DEGREES, Vec3, clamp, dot, length, turn_to, vec3};
use crate::physics::collision::World;
use crate::player::footsteps::{Foot, Footsteps};
use crate::player::movement::{Command, MovementSettings, OtherBody, Player, Tag, step_movement};
use crate::random::Random;
use crate::skeleton::{IDENTITY, Matrix, transform_point};
use crate::weapons::penetration::BulletPath;
use crate::weapons::stats::{
    Damage, KnifeSwing, WeaponStats, catalog, curve_or, find_weapon, first_weapons,
};
use pose::{BotMotion, BotPose, BotSkeleton, DEFUSER, Region};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::Arc;

/// `Blended` rolls one of the others on each spawn, in the proportion given in `spawn`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BotsMode {
    #[default]
    Blended,
    StandStill,
    MoveAfterShooting,
    BackAndForth,
    Peeking,
}

/// What a bot holds, in the order of `catalog()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, PartialOrd, Ord, Hash)]
#[repr(usize)]
pub enum BotGun {
    Classic,
    Shorty,
    Frenzy,
    Ghost,
    Bandit,
    Sheriff,
    Stinger,
    Spectre,
    Bucky,
    Judge,
    Bulldog,
    Guardian,
    Phantom,
    #[default]
    Vandal,
    Warden,
    Marshal,
    Outlaw,
    Operator,
    Ares,
    Odin,
}

impl BotGun {
    const ALL: [BotGun; 20] = [
        BotGun::Classic,
        BotGun::Shorty,
        BotGun::Frenzy,
        BotGun::Ghost,
        BotGun::Bandit,
        BotGun::Sheriff,
        BotGun::Stinger,
        BotGun::Spectre,
        BotGun::Bucky,
        BotGun::Judge,
        BotGun::Bulldog,
        BotGun::Guardian,
        BotGun::Phantom,
        BotGun::Vandal,
        BotGun::Warden,
        BotGun::Marshal,
        BotGun::Outlaw,
        BotGun::Operator,
        BotGun::Ares,
        BotGun::Odin,
    ];

    /// Those there are in `catalog()`.
    pub fn all() -> &'static [BotGun] {
        &Self::ALL[..catalog().len().min(Self::ALL.len())]
    }

    /// By its place, also one from a longer list.
    pub fn at(place: usize) -> Self {
        let all = Self::all();
        all[place % all.len()]
    }

    /// What everybody holds who isn't told otherwise.
    pub fn usual() -> Self {
        let first = first_weapons()[0];
        let all = Self::all().iter().copied();
        all.clone()
            .find(|g| g.name() == first)
            .unwrap_or(Self::ALL[0])
    }

    pub fn name(self) -> &'static str {
        let all = catalog();
        all[self as usize % all.len()].name
    }

    pub fn is_sniper(self) -> bool {
        find_weapon(self.name()).is_some_and(|w| w.category == "Sniper Rifles")
    }
}

/// Seconds, degrees on the first aim, fractions.
#[derive(Clone, Debug, PartialEq)]
pub struct BotRules {
    pub living: i32,
    pub mode: BotsMode,
    pub armor: bool,
    /// Only headshots deal damage to bots.
    pub headshot_only: bool,
    pub dist_min: f32,
    pub dist_max: f32,
    pub respawn: f32,
    pub shoot_back: bool,
    pub reaction: f32,
    pub error: f32,
    pub head: f32,
    pub control: f32,
    /// Seconds to close the aim in, and the degrees left at the end.
    pub settle: f32,
    pub final_error: f32,
    /// Of the sniper rifles: times the reaction, and times the shots that miss.
    pub slower: f32,
    pub misses: f32,
    /// Turns to the shots of the player nearby.
    pub hears: bool,
    /// Attack drills and tests: always knows where the player is, without having to notice.
    pub knows_player: bool,
    /// Drills: gets ready while it still moves, and shoots sooner and closer when its aim was already there.
    pub lifelike: bool,
    /// Seconds a dead one stays on the ground.
    pub corpse: f32,
    /// Each one is against all the others, and not only against the player. Whoever comes back is the same agent.
    pub everyone: bool,
    /// Not in the original: two sides, see `Bot::team`. Nobody hurts their own side, and they walk through each other.
    pub teams: bool,
    /// The player is down: nobody looks for it, and nobody bumps into it.
    pub player_out: bool,
    /// Not in the original: seconds in which whoever just appeared notices nobody, when no pilot moves it.
    pub grace: f32,
    /// Each one that appears rolls one of these; a pilot may give another.
    pub guns: Vec<BotGun>,
}

impl Default for BotRules {
    fn default() -> Self {
        Self {
            living: 5,
            mode: BotsMode::Blended,
            armor: true,
            headshot_only: false,
            dist_min: 600.0,
            dist_max: 3500.0,
            respawn: 1.0,
            shoot_back: true,
            reaction: 0.585,
            error: 6.5,
            head: 0.22,
            control: 0.61,
            settle: 0.3,
            final_error: 0.5,
            slower: 1.0,
            misses: 1.0,
            hears: true,
            knows_player: false,
            lifelike: false,
            corpse: 2.5,
            everyone: false,
            teams: false,
            player_out: false,
            grace: 0.0,
            guns: vec![BotGun::usual()],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bot {
    pub j: Player,
    /// On the step before.
    pub ant: Player,
    pub yaw: f32,
    pub life: f32,
    pub side: f32,
    pub t_swap: f32,
    pub t_death: f32,
    pub t_first: f32,
    pub alive: bool,
    pub exists: bool,
    /// Of this step and of the previous one.
    pub motion: BotMotion,
    pub before: BotMotion,
    pub feet: Footsteps,
    /// Place in `Bots::agents`, or -1 without any.
    pub agent: i32,
    /// Which body it moves.
    pub body: usize,
    /// Who it fights: a place in `Bots::list`, `Bot::PLAYER` or `Bot::NOBODY`. What is told here of the player is told of that one.
    pub foe: i32,
    /// With `BotRules::teams`: 0 is the side of the player.
    pub team: u8,
    /// Seconds in which nothing hurts it.
    pub safe: f32,
    /// Sees it, but through something that stops the bullets.
    pub barred: bool,
    /// Seconds since it appeared.
    pub age: f32,
    /// Noticed the player.
    pub aware: bool,
    /// Saw it for long enough to go on shooting at where it went.
    pub knew: bool,
    /// Where the player was last seen, or must be now behind the wall; and its speed there.
    pub guess: Vec3,
    pub guess_way: Vec3,
    /// Seconds it goes on shooting through that wall, and until it starts.
    pub guesses: f32,
    pub guess_in: f32,
    pub t_lost: f32,
    /// Turns to a noise.
    pub t_called: f32,
    /// Where it looks.
    pub gaze: f32,
    pub magazine: i32,
    pub sees_player: bool,
    pub aims_at_head: bool,
    pub blocked: bool,
    pub shooting: bool,
    pub t_sees: f32,
    pub error: f32,
    pub wait: f32,
    pub t_flash: f32,
    pub n_shot: i32,
    /// Bot aim.
    pub pulls: f32,
    pub mode: BotsMode,
    pub crouched: bool,
    pub going: bool,
    pub point_a: Vec3,
    pub point_b: Vec3,
    pub holds: f32,
    pub gun: BotGun,
    /// The one the magazine is of.
    pub loaded: Option<BotGun>,
    pub t_reload: f32,
    // what a pilot decides
    pub holds_fire: bool,
    pub zoomed: bool,
    /// Notices nobody.
    pub dozes: bool,
    /// The spike, with the device in its hands.
    pub defuses: bool,
    /// While it looks where the pilot says, how far up or down.
    pub nods: f32,
    /// Lifelike: times the reaction, by how far off the aim was when it saw the player.
    pub ready: f32,
    /// Killed by the explosion of the spike.
    pub dissolves: bool,
    /// Looks there and not at the player; one that has to notice the player looks there again after losing it.
    pub faces: Option<f32>,
    /// With a sniper rifle: seconds until the shot, and how many of them hit.
    pub reaction: f32,
    pub accuracy: f32,
    /// Of a dead one: how much it turns up or down to lie on the ground, once that is known.
    pub lean: Option<f32>,
    /// To where, on the map.
    pub falls: Vec3,
    /// On a rope, or waiting for a door.
    pub busy: bool,
    /// Seconds until it may shoot the door again.
    t_breaks: f32,
    /// Moves between A and B; a peeking bot hides at A and shows up at B.
    pub trips: i32,
}

impl Default for Bot {
    fn default() -> Self {
        Self {
            j: Player::default(),
            ant: Player::default(),
            yaw: 0.0,
            life: 0.0,
            side: 0.0,
            t_swap: 0.0,
            t_death: 0.0,
            t_first: -1.0,
            alive: false,
            exists: false,
            motion: BotMotion::default(),
            before: BotMotion::default(),
            feet: Footsteps::default(),
            agent: -1,
            body: 0,
            foe: Self::PLAYER,
            team: 1,
            safe: 0.0,
            barred: false,
            age: 0.0,
            aware: false,
            knew: false,
            guess: Vec3::default(),
            guess_way: Vec3::default(),
            guesses: 0.0,
            guess_in: 0.0,
            t_lost: 0.0,
            t_called: 0.0,
            gaze: 0.0,
            magazine: 25,
            sees_player: false,
            aims_at_head: false,
            blocked: false,
            shooting: false,
            t_sees: 0.0,
            error: 0.0,
            wait: 0.0,
            t_flash: 9.0,
            n_shot: 0,
            pulls: 0.0,
            mode: BotsMode::StandStill,
            crouched: false,
            going: true,
            point_a: Vec3::default(),
            point_b: Vec3::default(),
            holds: 0.0,
            gun: BotGun::usual(),
            loaded: None,
            t_reload: 99.0,
            holds_fire: false,
            zoomed: false,
            dozes: false,
            defuses: false,
            nods: 0.0,
            ready: 1.0,
            dissolves: false,
            faces: None,
            reaction: 0.0,
            accuracy: 1.0,
            lean: None,
            falls: Vec3::default(),
            busy: false,
            t_breaks: 0.0,
            trips: 0,
        }
    }
}

impl Bot {
    pub const PLAYER: i32 = -1;
    pub const NOBODY: i32 = -2;

    pub fn fights(&self) -> bool {
        self.aware && ((self.sees_player && !self.barred) || self.guesses > 0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub found: bool,
    pub killed: bool,
    pub backstab: bool,
    pub region: Region,
    pub damage: f32,
    pub dist: f32,
    /// Of a kill, since the first bullet that hit.
    pub lasted: f32,
    /// Of who was hit, as in `Bot`.
    pub agent: i32,
    /// Place in `Bots::list`, or -1, and bone that was hit.
    pub who: i32,
    pub bone: usize,
}

impl Default for Hit {
    fn default() -> Self {
        Self {
            found: false,
            killed: false,
            backstab: false,
            region: Region::Body,
            damage: 0.0,
            dist: 0.0,
            lasted: 0.0,
            agent: -1,
            who: -1,
            bone: 0,
        }
    }
}

/// Zero damage: missed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotShot {
    pub from: Vec3,
    pub dist: f32,
    pub damage: f32,
    pub region: Region,
    /// Place in `Bots::list`.
    pub who: usize,
    /// As in `Bot`.
    pub agent: i32,
    pub gun: BotGun,
    pub dir: Vec3,
    /// Hit through a wall.
    pub wall: bool,
    /// Shot at who it does not see.
    pub blind: bool,
    /// At whom it aimed, as in `Bot`.
    pub foe: i32,
    /// Another bot it hit: place, where, in which part, and whether that one died of it.
    pub struck: Option<Struck>,
    /// A door of the map it shoots; below 0: none.
    pub part: i32,
}

/// A bot went through a portal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    /// Place in the portals of the map.
    pub portal: usize,
    /// Its feet, on the other side.
    pub out: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub who: usize,
    pub at: Vec3,
    pub region: Region,
    pub killed: bool,
}

/// A bot killed another: places in `Bots::list`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotKill {
    pub by: usize,
    pub who: usize,
    pub gun: BotGun,
    pub head: bool,
    pub wall: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotStep {
    pub at: Vec3,
    pub foot: Foot,
    /// As in `Bot`.
    pub agent: i32,
}

/// A mode that moves the bots its own way. `which`: position in `Bots::list`; `eye`: of the player; `world`: where all of it happens.
pub trait BotPilot {
    /// Once per step.
    fn tick(&mut self, dt: f32, world: &World);
    /// `None`: not now.
    fn appear(&mut self, which: usize, list: &[Bot], eye: Vec3, world: &World) -> Option<Vec3>;
    /// With `BotRules::teams`: its side.
    fn team(&self, _which: usize) -> u8 {
        1
    }
    /// Once per step, before it looks and shoots.
    fn prepare(&mut self, _which: usize, _b: &mut Bot, _dt: f32, _world: &World) {}
    fn drive(&mut self, which: usize, b: &Bot, dt: f32, world: &World) -> Command;
    /// True: it vanishes, to appear somewhere else.
    fn arrived(&mut self, which: usize, b: &Bot) -> bool;
    fn died(&mut self, which: usize);
    /// The same, and who did it: another one, or `Bot::PLAYER`.
    fn slain(&mut self, which: usize, _by: i32) {
        self.died(which);
    }
    /// A shot of the player, from there.
    fn heard(&mut self, _from: Vec3) {}
    /// Of the map, which the player made: a door, a portal.
    fn noise(&mut self, _at: Vec3) {}
}

/// Who moves the bots: `None`, and they move by the rules.
pub type Pilot<'a> = Option<&'a mut dyn BotPilot>;

/// Length of the clip of a reload, and the part of it that repeats for each bullet.
#[derive(Clone, Copy, Debug, Default)]
struct Loading {
    clip: f32,
    from: f32,
    until: f32,
}

/// How each weapon goes through walls.
pub type Crosses = Arc<dyn Fn(&World, Vec3, Vec3, f32, BotGun) -> BulletPath + Send + Sync>;

/// Killed by the spike (FXC_RadianiteBombKill): the body falls slower, by a rate it draws from .55 to .75, and is gone while it does.
const BLAST_DEATH: f32 = 0.65;
const DISSOLVED: f32 = 0.7;

#[derive(Clone)]
pub struct Bots {
    /// Shots fired by the bots since the last read; the reader empties it.
    pub shots: Vec<BotShot>,
    /// The same for the feet that made noise.
    pub steps: Vec<BotStep>,
    /// The same for those who fell to one of the others.
    pub kills: Vec<BotKill>,
    /// The same for those who went through a portal.
    pub crossings: Vec<Crossing>,
    /// What they do with the doors, the ropes and the portals of the map. `None`: nothing.
    pub uses: Option<MapUse>,
    /// As in `Footsteps`.
    pub pace: f32,
    pub landing: f32,
    /// Where the bots of `fixed_spots` face.
    pub fixed_yaw: f32,
    /// Place of each bot, in order; empty: rolls on the map.
    pub fixed_spots: Vec<Vec3>,
    pub list: Vec<Bot>,
    /// The body the player leaves when it dies.
    pub fallen: Option<Bot>,
    /// Body of each agent ready to appear, -1 for an empty place.
    pub agents: Vec<i32>,
    pub rules: BotRules,
    /// Without it the first wall stops the bullet.
    pub crosses: Option<Crosses>,
    pose: BotPose,
    /// Bones.
    head_bone: usize,
    waist_bone: usize,
    guns: Arc<Vec<WeaponStats>>,
    loading: [Loading; 20],
    pub(crate) points: Vec<Vec3>,
    random: Random,
    time: f32,
    standing_head: f32,
    crouched_head: f32,
    step_count: u32,
    you: Player,
}

impl Default for Bots {
    fn default() -> Self {
        Self {
            shots: Vec::new(),
            steps: Vec::new(),
            kills: Vec::new(),
            crossings: Vec::new(),
            uses: None,
            pace: 0.3,
            landing: 105.0,
            fixed_yaw: 0.0,
            fixed_spots: Vec::new(),
            list: Vec::new(),
            fallen: None,
            agents: Vec::new(),
            rules: BotRules::default(),
            crosses: None,
            pose: BotPose::default(),
            head_bone: 0,
            waist_bone: 0,
            guns: Arc::new(vec![WeaponStats::default(); 20]),
            loading: Default::default(),
            points: Vec::new(),
            random: Random::new(1),
            time: 0.0,
            standing_head: 155.0,
            crouched_head: 115.0,
            step_count: 0,
            you: Player::default(),
        }
    }
}

/// Clip of a hit or of a death by the side of the body the bullet comes from.
fn side_clip(names: &[[&'static str; 4]; 3], region: Region, dir: Vec3, feet: f32) -> &'static str {
    let side = ((turn_to(feet, (-dir.y).atan2(-dir.x)) / (90.0 * DEGREES)).round() as i32 + 4) % 4;
    names[region as usize][side as usize]
}

const HITS: [[&str; 4]; 3] = [
    [
        "HitReact_Body_Front",
        "HitReact_Body_Right",
        "HitReact_Body_Back",
        "HitReact_Body_Left",
    ],
    [
        "HitReact_Head_Front",
        "HitReact_Head_Right",
        "HitReact_Head_Back",
        "HitReact_Head_Left",
    ],
    [
        "HitReact_Leg_Front",
        "HitReact_Leg_Right",
        "HitReact_Leg_Back",
        "HitReact_Leg_Left",
    ],
];
const DEATHS: [[&str; 4]; 3] = [
    [
        "Death_Body_Front",
        "Death_Body_Right",
        "Death_Body_Back",
        "Death_Body_Left",
    ],
    [
        "Death_Head_Front",
        "Death_Head_Right",
        "Death_Head_Back",
        "Death_Head_Left",
    ],
    [
        "Death_Leg_Front",
        "Death_Leg_Right",
        "Death_Leg_Back",
        "Death_Leg_Left",
    ],
];
const SMALL_DEATHS: [[&str; 4]; 3] = [
    [
        "Death_Body_Front_Small",
        "Death_Body_Right_Small",
        "Death_Body_Back_Small",
        "Death_Body_Left_Small",
    ],
    [
        "Death_Head_Front_Small",
        "Death_Head_Right_Small",
        "Death_Head_Back_Small",
        "Death_Head_Left_Small",
    ],
    DEATHS[2],
];

/// Points of the map where one can stand, found from the player's spawn. At most 12000 is usual.
pub fn walkable_points(m: &World, start: Vec3, maximum: usize) -> Vec<Vec3> {
    const GRID_STEP: f32 = 100.0;
    let mut r = Vec::new();
    let mut queue = VecDeque::from([(0i32, 0i32, start.z)]);
    let mut seen = HashSet::new();
    let mut first = true;
    while r.len() < maximum {
        let Some((x, y, z)) = queue.pop_front() else {
            break;
        };
        let p = vec3(
            start.x + x as f32 * GRID_STEP,
            start.y + y as f32 * GRID_STEP,
            z,
        );
        let c = m.raycast(p + vec3(0.0, 0.0, 60.0), p - vec3(0.0, 0.0, 110.0), true);
        if !c.found || c.n.z.abs() < 0.7 {
            continue;
        }
        let ground = vec3(p.x, p.y, p.z + 60.0 - 170.0 * c.t);
        if !seen.insert((x, y, (ground.z / 80.0).floor() as i32)) {
            continue;
        }
        if !first
            && m.deeper(ground + vec3(0.0, 0.0, 46.0), 42.0, 150.0)
                .background
                > 1.0
        {
            continue;
        }
        first = false;
        r.push(ground);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let a = ground + vec3(0.0, 0.0, 100.0);
            if !m
                .raycast(
                    a,
                    a + vec3(dx as f32 * GRID_STEP, dy as f32 * GRID_STEP, 0.0),
                    true,
                )
                .found
            {
                queue.push_back((x + dx, y + dy, ground.z));
            }
        }
    }
    r
}

/// Distance to where the ray enters a capsule.
pub fn capsule_radius(from: Vec3, dir: Vec3, a: Vec3, b: Vec3, r: f32) -> Option<f32> {
    let (ba, oa) = (b - a, from - a);
    let (baba, bard, baoa, rdoa, oaoa) = (
        dot(ba, ba),
        dot(ba, dir),
        dot(ba, oa),
        dot(dir, oa),
        dot(oa, oa),
    );
    // behind the start also counts as not found
    let ahead = |t: f32| (t >= 0.0).then_some(t);
    let sphere = |c: Vec3| {
        let o = from - c;
        let h = dot(o, dir);
        let k = h * h - dot(o, o) + r * r;
        if k < 0.0 { None } else { ahead(-h - k.sqrt()) }
    };
    if baba > 1e-6 {
        let k2 = baba - bard * bard;
        let k1 = baba * rdoa - baoa * bard;
        let k0 = baba * oaoa - baoa * baoa - r * r * baba;
        let h = k1 * k1 - k2 * k0;
        if h < 0.0 {
            return None;
        }
        if k2 > 1e-6 {
            let t = (-k1 - h.sqrt()) / k2;
            let y = baoa + t * bard;
            if y > 0.0 && y < baba {
                return ahead(t);
            }
            return sphere(if y <= 0.0 { a } else { b });
        }
        return sphere(if bard > 0.0 { a } else { b });
    }
    sphere(a)
}

fn up(z: f32) -> Vec3 {
    vec3(0.0, 0.0, z)
}

/// Chance of the burst continuing after the 1st, 2nd, 3rd and 4th shot onwards, by distance (up to 10 m, up to 20 m, farther):
/// reference measurement for automatic weapons.
const CONTINUOUS: [[f32; 4]; 3] = [
    [0.88, 0.83, 0.89, 0.91],
    [0.84, 0.69, 0.85, 0.88],
    [0.71, 0.46, 0.72, 0.83],
];

impl Bots {
    /// The numbers of the weapons; without them, those of the Vandal and the Operator.
    pub fn arm(&mut self, stats: &BTreeMap<String, WeaponStats>) {
        let guns = Arc::make_mut(&mut self.guns);
        for (w, g) in guns.iter_mut().zip(BotGun::all()) {
            if let Some(s) = stats.get(g.name()) {
                *w = s.clone();
                continue;
            }
            let sniper = g.is_sniper();
            w.shot.fire_rate = if sniper { 0.6 } else { 9.75 };
            w.shot.damage.distance = vec![1.0, 0.0, if sniper { 150.0 } else { 40.0 }, 0.0, 0.0];
            w.shot.damage.regions = if sniper {
                [1.0, 1.7, 0.8]
            } else {
                [1.0, 4.0, 0.85]
            };
            w.magazine = if sniper { 5 } else { 25 };
            w.speed = if sniper { 0.76 } else { 0.8 };
        }
    }

    pub fn init(&mut self, skeleton: Arc<BotSkeleton>, points: Vec<Vec3>) {
        self.points = points;
        self.pose = BotPose::new(skeleton.clone());
        if let Some(c) = skeleton
            .boxes
            .iter()
            .rev()
            .find(|c| c.region == Region::Head)
        {
            self.head_bone = c.bone;
        }
        if let Some(i) = skeleton.bone("Spine1") {
            self.waist_bone = skeleton.parents[i].max(0) as usize;
        }
        if self.guns[0].magazine <= 1 {
            self.arm(&BTreeMap::new());
        }
        for (q, g) in self.loading.iter_mut().zip(BotGun::all()) {
            let (from, until) = skeleton
                .reload_loops
                .get(g.name())
                .copied()
                .unwrap_or_default();
            let clip = skeleton
                .clip(&format!("{}Reload_UB", g.name()))
                .map_or(0.0, |c| c.dur);
            *q = Loading { clip, from, until };
        }
        // middle of the head box
        let height = |crouch: f32| {
            let c = skeleton.boxes.iter().find(|c| c.region == Region::Head)?;
            let pose = self
                .pose
                .of(&BotMotion::default(), Vec3::default(), crouch, true, 0);
            Some(
                transform_point(
                    (c.a + c.b) * 0.5,
                    &self.pose.place(&pose, &IDENTITY)[c.bone],
                )
                .z,
            )
        };
        let standing = height(0.0).unwrap_or(155.0);
        let crouched = height(1.0).unwrap_or(standing - 40.0);
        (self.standing_head, self.crouched_head) = (standing, crouched);
    }

    pub fn skeleton(&self) -> &Arc<BotSkeleton> {
        self.pose.skeleton()
    }

    pub fn points(&self) -> usize {
        self.points.len()
    }

    /// Height of the model's head above the feet, standing or crouched.
    pub fn head(&self, b: &Bot) -> f32 {
        self.crouched_head
            + (self.standing_head - self.crouched_head)
                * ((b.j.height - 156.0) / 40.0).clamp(0.0, 1.0)
    }

    pub fn reset(&mut self, seed: u32) {
        self.random.seed(seed);
        self.list.clear();
        self.shots.clear();
        self.steps.clear();
        self.kills.clear();
        self.time = 0.0;
    }

    /// A random agent among those ready, different from the ones already on the map while there are enough.
    fn dress(&mut self, which: usize) {
        let all: Vec<i32> = (0..self.agents.len() as i32)
            .filter(|&i| self.agents[i as usize] >= 0)
            .collect();
        let taken = |i: i32| {
            let all = self.rules.everyone;
            let mut others = self.list.iter().enumerate();
            others.any(|(k, o)| k != which && (o.exists || all) && o.agent == i)
        };
        let free: Vec<i32> = all.iter().copied().filter(|&i| !taken(i)).collect();
        let from = if free.is_empty() { all } else { free };
        let agent = if from.is_empty() {
            -1
        } else {
            from[self.random.pick(from.len())]
        };
        let b = &mut self.list[which];
        b.agent = agent;
        b.body = if agent < 0 {
            0
        } else {
            self.agents[agent as usize] as usize
        };
    }

    /// Looks beside p, which the player sees, for a standing place where the player does not see the bot.
    fn hideout(&self, m: &World, eye: Vec3, p: Vec3) -> Option<Vec3> {
        let g = (eye.y - p.y).atan2(eye.x - p.x);
        let side = vec3(-g.sin(), g.cos(), 0.0);
        let (middle, high) = (up(100.0), up(self.standing_head));
        for w in [150.0, 250.0] {
            for s in [1.0, -1.0] {
                let q = p + side * (w * s);
                if m.is_open(eye, q + high) || m.is_open(eye, q + middle) {
                    continue;
                }
                if m.raycast(p + middle, q + middle, true).found
                    || !m.raycast(q + up(60.0), q - up(70.0), true).found
                    || m.deeper(q + up(60.0), 42.0, 150.0).background > 1.0
                {
                    continue;
                }
                return Some(q);
            }
        }
        None
    }

    fn appear(&mut self, which: usize, p: Vec3, eye: Vec3) {
        self.list[which] = Bot {
            agent: self.list[which].agent,
            ..Default::default()
        };
        if let Some(u) = &mut self.uses {
            u.appeared(which);
        }
        let last = self.list[which].agent;
        let body = usize::try_from(last).ok().and_then(|a| self.agents.get(a));
        match body {
            Some(&body) if self.rules.everyone && body >= 0 => {
                self.list[which].body = body as usize
            }
            _ => self.dress(which),
        }
        let guns = &self.rules.guns;
        let gun = match guns.len() {
            0 => None,
            1 => Some(guns[0]),
            n => Some(guns[self.random.pick(n)]),
        };
        let time = self.random.unit() * 4.0;
        let b = &mut self.list[which];
        b.j.pos = p + up(2.0);
        b.ant = b.j;
        b.life = if self.rules.armor { 150.0 } else { 100.0 };
        if let Some(gun) = gun {
            b.gun = gun;
        }
        if self.rules.everyone {
            b.foe = Bot::NOBODY;
        }
        b.reaction = self.rules.reaction / self.rules.slower;
        b.accuracy = 0.8;
        b.alive = true;
        b.exists = true;
        b.yaw = if self.fixed_spots.is_empty() {
            (eye.y - p.y).atan2(eye.x - p.x)
        } else {
            self.fixed_yaw
        };
        b.gaze = b.yaw;
        b.motion.look = b.yaw;
        b.motion.feet = b.yaw;
        b.motion.time = time;
        b.before = b.motion;
    }

    fn spawn(&mut self, which: usize, m: &World, player: &Player, pilot: &mut Pilot) {
        let eye = player.pos + up(player.eye);
        if let Some(pilot) = pilot {
            if let Some(p) = pilot.appear(which, &self.list, eye, m) {
                self.appear(which, p, eye);
                self.list[which].team = pilot.team(which);
            }
            return;
        }
        if !self.fixed_spots.is_empty() {
            let p = self.fixed_spots[which % self.fixed_spots.len()];
            self.appear(which, p, eye);
            let b = &mut self.list[which];
            b.point_a = p;
            b.point_b = p;
            return;
        }
        if self.points.is_empty() {
            return;
        }
        let mut radii = 0; // few map searches at a time, so the frame does not stall; the rest waits for the next attempt
        for _ in 0..60 {
            if radii >= 3 {
                break;
            }
            let p = self.points[self.random.below(self.points.len())];
            let d = length(p + up(150.0) - eye);
            if d < self.rules.dist_min || d > self.rules.dist_max {
                continue;
            }
            radii += 1;
            if !m.sees(eye, p + up(150.0)) {
                continue; // always spawns in view
            }
            if self
                .list
                .iter()
                .enumerate()
                .any(|(k, o)| k != which && o.exists && length(o.j.pos - p) < 200.0)
            {
                continue;
            }
            self.appear(which, p, eye);
            let side = self.random.side();
            // Reference measurement: 45% stand still, 41% move after shooting, 7% crouched and the rest follow a path, which here
            // becomes back and forth or peeking.
            let luck = self.random.pick(100);
            let mut mode = self.rules.mode;
            let mut crouched = false;
            if mode == BotsMode::Blended {
                crouched = luck < 7;
                mode = match luck {
                    0..52 => BotsMode::StandStill,
                    52..93 if self.rules.shoot_back => BotsMode::MoveAfterShooting,
                    52..96 => BotsMode::BackAndForth,
                    _ => BotsMode::Peeking,
                };
            }
            let hidden = if mode == BotsMode::Peeking {
                self.hideout(m, eye, p)
            } else {
                None
            };
            let b = &mut self.list[which];
            b.side = side;
            b.crouched = crouched;
            if let Some(q) = hidden {
                b.point_a = q;
                b.point_b = p;
                b.j.pos = q + up(2.0);
                b.ant = b.j;
                b.holds = 0.5;
            } else {
                if mode == BotsMode::Peeking {
                    mode = BotsMode::BackAndForth;
                }
                // 300 uu: the distance of the back and forth drills
                let g = (eye.y - p.y).atan2(eye.x - p.x);
                b.point_a = p;
                b.point_b = p + vec3(-g.sin() * side, g.cos() * side, 0.0) * 300.0;
            }
            b.mode = mode;
            return;
        }
    }

    /// `b`: the one in the place `which`, which may be out of the list.
    fn may_fight(&self, b: &Bot, which: usize, who: i32) -> bool {
        let others = |team: u8| !self.rules.teams || team != b.team;
        match usize::try_from(who) {
            Ok(k) => k != which && self.list.get(k).is_some_and(|o| o.alive && others(o.team)),
            Err(_) => who == Bot::PLAYER && !self.rules.player_out && others(0),
        }
    }

    /// On the side of the player.
    pub fn is_mate(&self, b: &Bot) -> bool {
        self.rules.teams && b.team == 0
    }

    /// Another round: everybody appears again, the same as before.
    pub fn begin_round(&mut self) {
        for b in &mut self.list {
            (b.alive, b.exists, b.t_death) = (false, false, self.rules.respawn);
        }
        self.shots.clear();
        self.steps.clear();
        self.kills.clear();
        self.fallen = None;
    }

    /// Another bot, as the one who aims at it sees the player.
    fn body_of(&self, who: i32) -> Player {
        let Some(b) = usize::try_from(who).ok().and_then(|k| self.list.get(k)) else {
            return self.you;
        };
        Player {
            eye: self.head(b),
            ..b.j
        }
    }

    /// It stays with the one it is fighting while it sees them. Otherwise, the nearest one in front of it.
    fn choose_foe(&self, b: &mut Bot, which: usize, m: &World) {
        const VIEW: f32 = 55.0 * DEGREES;
        let from = b.j.pos + up(self.head(b));
        let gun = b.gun;
        let seen = |who: i32| {
            let j = self.body_of(who);
            let eye = j.pos + up(j.eye);
            let d = eye - from;
            let away = length(d);
            // nobody to fight behind a glass that stops the bullets
            m.sees(from, eye) && (away < 1.0 || self.reaches(m, from, d * (1.0 / away), away, gun))
        };
        b.sees_player = self.may_fight(b, which, b.foe) && seen(b.foe);
        if b.sees_player {
            return;
        }
        let mut ahead = Vec::new();
        for i in Bot::PLAYER..self.list.len() as i32 {
            if i == b.foe || !self.may_fight(b, which, i) {
                continue;
            }
            let d = self.body_of(i).pos - b.j.pos;
            if turn_to(b.yaw, d.y.atan2(d.x)).abs() < VIEW {
                ahead.push((dot(d, d), i));
            }
        }
        ahead.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, who)) = ahead.into_iter().find(|a| seen(a.1)) else {
            return;
        };
        b.foe = who;
        b.sees_player = true;
        (b.aware, b.knew) = (false, false);
        (b.t_sees, b.guesses, b.t_lost, b.t_called) = (0.0, 0.0, 0.0, 0.0);
    }

    /// One shot, straight along `dir`, with all its pellets. The body of the player is three capsules, and so is that of another bot.
    fn fire(
        &mut self,
        b: &mut Bot,
        which: usize,
        m: &World,
        from: Vec3,
        dir: Vec3,
        away: f32,
        pilot: &mut Pilot,
    ) {
        let guns = self.guns.clone();
        let w = &guns[b.gun as usize];
        let mut t = BotShot {
            from,
            dist: away,
            damage: 0.0,
            region: Region::Body,
            who: which,
            agent: b.agent,
            gun: b.gun,
            dir,
            wall: false,
            blind: !b.sees_player,
            foe: b.foe,
            struck: None,
            part: -1,
        };
        let body = |j: Player, who: i32| {
            let eye = j.pos + up(j.eye);
            [
                (eye, eye, 13.0, Region::Head, who),
                (
                    j.pos + up(j.height * 0.5),
                    eye - up(38.0),
                    19.0,
                    Region::Body,
                    who,
                ),
                (
                    j.pos + up(14.0),
                    j.pos + up(j.height * 0.42),
                    14.0,
                    Region::Leg,
                    who,
                ),
            ]
        };
        let mut capsules = Vec::new();
        if self.rules.everyone {
            for i in Bot::PLAYER..self.list.len() as i32 {
                if self.may_fight(b, which, i) {
                    capsules.extend(body(self.body_of(i), i));
                }
            }
        } else {
            capsules.extend(body(self.you, Bot::PLAYER));
        }
        // of the other bots: what each one takes, its worst pellet, and whether any came through a wall
        let mut wounds: BTreeMap<usize, (f32, f32, Region, f32, bool)> = BTreeMap::new();
        let spread = if w.shot.pellets > 1 {
            curve_or(&w.released.error, 0.0, 3.0) * DEGREES
        } else {
            0.0
        };
        let mut most = 0.0;
        for _ in 0..w.shot.pellets {
            let mut way = dir;
            if spread > 0.0 {
                let ang = self.random.unit() * 360.0 * DEGREES;
                let r = self.random.unit().sqrt() * spread;
                let side = dir.x.hypot(dir.y);
                let right = vec3(-dir.y / side, dir.x / side, 0.0);
                let above = vec3(-dir.x * dir.z / side, -dir.y * dir.z / side, side);
                way = dir + right * (ang.cos() * r) + above * (ang.sin() * r);
                way = way * (1.0 / length(way));
            }
            let mut nearby = 1e9;
            let mut region = Region::Body;
            let mut who = Bot::PLAYER;
            for &(a, b, r, reg, whose) in &capsules {
                if let Some(d) = capsule_radius(from, way, a, b, r).filter(|&d| d < nearby) {
                    (nearby, region, who) = (d, reg, whose);
                }
            }
            if nearby > 1e8 {
                continue;
            }
            let mut left = 1.0;
            if m.raycast(from, from + way * nearby, false).found {
                let Some(crosses) = &self.crosses else {
                    continue;
                };
                let path = crosses(m, from, way, nearby + 1.0, b.gun);
                left = if path.until < nearby {
                    0.0
                } else {
                    path.left(nearby)
                };
                if left <= 0.0 {
                    continue;
                }
            }
            let damage = w.shot.damage.at(nearby, region as usize) * left;
            if let Ok(k) = usize::try_from(who) {
                let w = wounds
                    .entry(k)
                    .or_insert((0.0, 0.0, Region::Body, 0.0, false));
                w.0 += damage;
                w.4 |= left < 1.0;
                if damage > w.1 {
                    (w.1, w.2, w.3) = (damage, region, nearby);
                }
                continue;
            }
            t.wall |= left < 1.0;
            t.damage += damage;
            if damage > most {
                most = damage;
                t.region = region;
            }
        }
        for (who, (damage, _, region, dist, wall)) in wounds {
            let mut h = Hit {
                found: true,
                region,
                damage,
                dist,
                ..Default::default()
            };
            self.list[who]
                .j
                .tag(if wall { Tag::ThroughWall } else { Tag::Bullet });
            self.hurt(who, &mut h, dir, which as i32, pilot);
            t.struck = Some(Struck {
                who,
                at: from + dir * dist,
                region,
                killed: h.killed,
            });
            if h.killed {
                self.kills.push(BotKill {
                    by: which,
                    who,
                    gun: b.gun,
                    head: region == Region::Head,
                    wall,
                });
            }
        }
        self.shots.push(t);
        b.t_flash = 0.0;
        b.n_shot += 1;
    }

    /// Seconds until it shoots again.
    fn reload_time(&self, g: BotGun) -> f32 {
        let (w, q) = (&self.guns[g as usize], self.loading[g as usize]);
        if q.until > q.from {
            q.clip + (w.magazine - 1) as f32 * (q.until - q.from)
        } else {
            w.reload.duration
        }
    }

    /// Where the clip of the reload is.
    fn reload_clip_time(&self, b: &Bot) -> f32 {
        let q = self.loading[b.gun as usize];
        let repeats = q.until - q.from;
        let all = repeats * self.guns[b.gun as usize].magazine as f32;
        let t = b.t_reload;
        if repeats <= 0.0 || t < q.from {
            t
        } else if t < q.from + all {
            q.from + (t - q.from) % repeats
        } else {
            t - all + repeats
        }
    }

    fn reload(&self, b: &mut Bot) {
        b.magazine = self.guns[b.gun as usize].magazine;
        b.shooting = false;
        b.t_reload = 0.0;
        b.wait = self.reload_time(b.gun);
    }

    /// Shoots the door that is in its way. Who reads the shots takes the life of the door.
    fn break_in(&mut self, b: &mut Bot, which: usize, did: &Did, dt: f32) {
        b.t_breaks = (b.t_breaks - dt).max(0.0);
        let Some(part) = did.breaks else { return };
        let from = b.j.pos + up(self.head(b));
        let d = did.at - from;
        b.yaw += turn_to(b.yaw, d.y.atan2(d.x)).clamp(-9.0 * dt, 9.0 * dt);
        if b.t_breaks > 0.0 || b.magazine <= 0 {
            return;
        }
        let dist = length(d);
        let w = &self.guns[b.gun as usize];
        self.shots.push(BotShot {
            from,
            dist,
            damage: w.shot.damage.at(dist, Region::Body as usize) * w.shot.pellets as f32,
            region: Region::Body,
            who: which,
            agent: b.agent,
            gun: b.gun,
            dir: d * (1.0 / dist.max(1.0)),
            wall: false,
            blind: false,
            foe: b.foe,
            struck: None,
            part,
        });
        b.t_flash = 0.0;
        b.t_breaks = 1.0 / w.shot.fire_rate.max(0.1);
        b.magazine -= 1;
        if b.magazine <= 0 {
            self.reload(b);
        }
    }

    /// Whether it is worth shooting there: nothing between, or only walls that leave enough of the damage.
    fn reaches(&self, m: &World, from: Vec3, dir: Vec3, away: f32, gun: BotGun) -> bool {
        const LEAST: f32 = 0.3;
        if !m.raycast(from, from + dir * away, false).found {
            return true;
        }
        self.crosses.as_ref().is_some_and(|crosses| {
            let path = crosses(m, from, dir, away, gun);
            path.until >= away - 1.0 && path.left(away) >= LEAST
        })
    }

    /// Whoever saw the player go behind something that its bullets cross shoots through it for a moment, at where the player must be by
    /// the way it was moving. It does not know where the player really is: turning back is enough to escape.
    fn suspect(&mut self, b: &mut Bot, m: &World, player: &Player, dt: f32) {
        const CHANCE: f32 = 0.7;
        const KNOWS: f32 = 0.2; // seconds
        const AHEAD: f32 = 0.35;
        let may = self.rules.lifelike && self.rules.shoot_back && !b.dozes;
        if !may || b.sees_player || !b.aware {
            b.guesses = 0.0;
        }
        if b.sees_player {
            b.knew = b.aware && (b.knew || b.t_sees > KNOWS);
            b.guess = player.pos;
            b.guess_way = vec3(player.vel.x, player.vel.y, 0.0);
            return;
        }
        if !std::mem::take(&mut b.knew) {
            b.guesses = (b.guesses - dt).max(0.0);
            return;
        }
        if !may || !b.aware || self.crosses.is_none() || self.random.unit() > CHANCE {
            return;
        }
        let chest = up(120.0);
        let moves = b.guess_way * AHEAD;
        let wall = m.raycast(b.guess + chest, b.guess + chest + moves, true);
        b.guess = b.guess + moves * if wall.found { wall.t * 0.7 } else { 1.0 };
        let from = b.j.pos + up(self.head(b));
        let d = b.guess + chest - from;
        let away = length(d);
        if !self.reaches(m, from, d * (1.0 / away), away, b.gun) {
            return;
        }
        b.guesses = 0.7 + 0.9 * self.random.unit();
        b.guess_in = 0.1 + 0.25 * self.random.unit();
    }

    /// The chest, or the head when what covers the chest stops the bullet.
    fn exposed(&self, m: &World, from: Vec3, player: &Player, gun: BotGun) -> Vec3 {
        let chest = player.pos + up(player.height * 0.62);
        let d = chest - from;
        let away = length(d).max(1.0);
        if self.reaches(m, from, d * (1.0 / away), away, gun) {
            chest
        } else {
            player.pos + up(player.eye)
        }
    }

    /// A sniper rifle: one shot after the reaction, that nearly always hits the chest; then the bolt, and another. Whoever moves is
    /// harder to hit.
    fn snipe(
        &mut self,
        b: &mut Bot,
        which: usize,
        m: &World,
        player: &Player,
        dt: f32,
        pilot: &mut Pilot,
    ) {
        const MOVING: f32 = 0.8; // share of the accuracy against who runs
        const AIMS_AGAIN: f32 = 0.5; // seconds, when the rifle is faster than that
        b.wait = (b.wait - dt).max(0.0);
        if b.t_sees < b.reaction * self.rules.slower * b.ready || b.wait > 0.0 || b.holds_fire {
            return;
        }
        let from = b.j.pos + up(self.head(b));
        let v = self.exposed(m, from, player, b.gun) - from;
        let chance = (1.0 - (1.0 - b.accuracy) * self.rules.misses)
            * if player.horizontal_speed() > 200.0 {
                MOVING
            } else {
                1.0
            };
        let hits = self.random.unit() < chance;
        let away = length(v);
        let off = if hits {
            0.0
        } else {
            let far = 45.0 + 50.0 * self.random.unit();
            far * self.random.side() / away
        };
        let g = v.y.atan2(v.x) + off;
        let h = v.z.atan2(v.x.hypot(v.y));
        self.fire(
            b,
            which,
            m,
            from,
            vec3(g.cos() * h.cos(), g.sin() * h.cos(), h.sin()),
            away,
            pilot,
        );
        b.wait = (1.0 / self.guns[b.gun as usize].shot.fire_rate).max(AIMS_AGAIN);
        b.magazine -= 1;
        if b.magazine <= 0 {
            self.reload(b);
        }
    }

    /// The bot reacts after seeing the player, starts with the aim far off and closes in. Fires bursts, standing still.
    fn aim(
        &mut self,
        b: &mut Bot,
        which: usize,
        m: &World,
        player: &Player,
        dt: f32,
        pilot: &mut Pilot,
    ) {
        let eye = player.pos + up(player.eye);
        let from = b.j.pos + up(self.head(b));
        b.t_flash += dt;
        let sniper = b.gun.is_sniper();
        let blind = !b.sees_player && b.guesses > 0.0;
        if ((!b.sees_player || b.barred) && !blind)
            || !b.aware
            || !self.rules.shoot_back
            || (b.holds_fire && (!self.rules.lifelike || sniper))
        {
            b.t_sees = 0.0;
            b.shooting = false;
            b.error = self.rules.error;
            b.ready = 1.0;
            return;
        }
        if blind {
            b.t_sees = self.rules.reaction * 0.5; // coming back into sight, the player is still expected
            let waits = b.guess_in > 0.0;
            b.guess_in = (b.guess_in - dt).max(0.0);
            if waits {
                return;
            }
        }
        if self.rules.lifelike && b.t_sees == 0.0 {
            // from an aim that was already there to one that has to turn a lot
            const FAR: f32 = 35.0 * DEGREES;
            let off = (turn_to(b.yaw, (eye.y - from.y).atan2(eye.x - from.x)).abs() / FAR).min(1.0);
            b.ready = 0.9 + 0.35 * off;
            b.error = self.rules.error * (0.6 + 0.4 * off);
        }
        b.t_sees += dt;
        if sniper && !blind {
            return self.snipe(b, which, m, player, dt, pilot);
        }
        if !blind && b.t_sees < self.rules.reaction * b.ready {
            return;
        }
        let last = self.rules.final_error;
        b.error = last + (b.error.max(last) - last) * (-dt / self.rules.settle).exp();
        b.wait = (b.wait - dt).max(-dt);
        if b.holds_fire {
            b.shooting = false;
            return;
        }
        if !b.shooting && b.wait <= 0.0 {
            b.shooting = true;
            b.n_shot = 0;
            b.aims_at_head = self.random.unit() < self.rules.head;
            b.pulls = if self.random.unit() < 0.5 { -1.0 } else { 1.0 };
        }
        if !b.shooting || b.wait > 0.0 {
            return;
        }
        // through the wall it sweeps from side to side of the place
        const SWEEPS: f32 = 45.0; // cm
        const SWEEP: f32 = 6.0; // radians per second
        let across = (b.guess.y - from.y).atan2(b.guess.x - from.x);
        let swept = SWEEPS * (b.guesses * SWEEP).sin() * b.pulls;
        let target = if blind {
            b.guess + vec3(-across.sin() * swept, across.cos() * swept, 120.0)
        } else if b.aims_at_head {
            eye
        } else {
            self.exposed(m, from, player, b.gun)
        };
        let v = target - from;
        if turn_to(b.yaw, v.y.atan2(v.x)).abs() > 12.0 * DEGREES {
            return; // still turning
        }
        let ang = self.random.unit() * std::f32::consts::TAU;
        let r =
            self.random.unit().sqrt() * (b.error + 3.0 * (b.j.horizontal_speed() / 200.0).min(1.0));
        // Leftover recoil the bot did not control: climbs a little and pulls to one side, rolled for each burst.
        let leftover = (1.0 - self.rules.control) * (b.n_shot as f32 * 0.9).min(6.0);
        let g = v.y.atan2(v.x) + (r * ang.cos() + leftover * 0.85 * b.pulls) * DEGREES;
        let h = v.z.atan2(v.x.hypot(v.y)) + (r * ang.sin() + leftover * 0.35) * DEGREES;
        let dir = vec3(g.cos() * h.cos(), g.sin() * h.cos(), h.sin());
        let away = length(v);
        if blind && !self.reaches(m, from, dir, away, b.gun) {
            // that part of the wall stops the bullet: there is no point in going on
            b.guesses = 0.0;
            b.shooting = false;
            return;
        }
        self.fire(b, which, m, from, dir, away, pilot);
        if blind && sniper {
            b.guesses = 0.0; // one is enough
        }
        let w = &self.guns[b.gun as usize];
        const FINGER: f32 = 1.3; // a trigger pulled for each shot is slower than the weapon
        const SLOW: f32 = 5.0; // from here down there are no bursts
        let rate = w.shot.fire_rate;
        b.wait += if w.automatic { 1.0 } else { FINGER } / rate;
        b.magazine -= 1;
        if b.magazine <= 0 {
            return self.reload(b);
        }
        if rate < SLOW {
            return;
        }
        let row = if away < 1000.0 {
            0
        } else if away <= 2000.0 {
            1
        } else {
            2
        };
        if self.random.unit() >= CONTINUOUS[row][b.n_shot.min(4) as usize - 1] {
            // longer pause after a longer burst, also a reference measurement
            b.shooting = false;
            let pause = match b.n_shot {
                ..=3 => 0.34,
                4 => 0.6,
                _ => 0.78,
            };
            b.wait = pause * (0.5 * self.random.normal().clamp(-3.0, 3.0)).exp();
            b.side = self.random.side();
        }
    }

    /// Where the bot looks: always ahead, the way it appeared. Only one that shoots back turns to the player, after seeing, hearing or
    /// being hit by them, and it stays that way when it loses them.
    fn watch(&self, b: &mut Bot, eye: Vec3, dt: f32) {
        let rules = &self.rules;
        let from = b.j.pos + up(self.head(b));
        let d = eye - from;
        let g = d.y.atan2(d.x);
        let above = d.z.atan2(d.x.hypot(d.y));
        if rules.knows_player {
            b.aware = true;
            (b.yaw, b.motion.pitch) = b.faces.map_or((g, above), |faces| (faces, b.nods));
            return;
        }
        const VIEW: f32 = 55.0 * DEGREES;
        b.t_called = (b.t_called - dt).max(0.0);
        b.t_lost = if b.sees_player { 0.0 } else { b.t_lost + dt };
        if !rules.shoot_back || b.dozes || b.t_lost > 2.0 {
            b.aware = false;
        } else if b.sees_player && turn_to(b.yaw, g).abs() < VIEW {
            b.aware = true;
        }
        const TURNS: f32 = 0.35; // of the reaction, until the aim starts moving
        let turns =
            b.aware && b.sees_player && (!rules.lifelike || b.t_sees >= rules.reaction * TURNS);
        let alert = rules.shoot_back && !b.dozes && (b.t_called > 0.0 || turns);
        const LOST: f32 = 0.4; // seconds until who lost the player looks where the pilot says
        let looks_ahead = !b.aware || (rules.lifelike && b.t_lost > LOST && b.guesses <= 0.0);
        match b.faces {
            Some(faces) if b.defuses => b.gaze = faces,
            _ if b.guesses > 0.0 => b.gaze = (b.guess.y - from.y).atan2(b.guess.x - from.x),
            _ if alert => b.gaze = g,
            Some(faces) if looks_ahead => b.gaze = faces,
            _ => {}
        }
        let most = 540.0 * DEGREES * dt;
        let k = 1.0 - (-dt * 14.0).exp();
        b.yaw += clamp(turn_to(b.yaw, b.gaze) * k, -most, most);
        let goal = if b.faces.is_some() && (b.defuses || looks_ahead) {
            b.nods
        } else if b.aware && b.sees_player {
            above
        } else if rules.lifelike {
            b.motion.pitch
        } else {
            0.0
        };
        b.motion.pitch += (goal - b.motion.pitch) * k;
    }

    /// The legs follow the look: at once when running; standing, with steps in place when the chest cannot turn any further.
    fn animate(&self, b: &mut Bot, dt: f32) {
        b.t_reload += dt;
        let reload = self.reload_clip_time(b);
        let m = &mut b.motion;
        let speed = b.j.horizontal_speed();
        for t in [&mut m.time, &mut m.turn, &mut m.landed, &mut m.hit] {
            *t += dt;
        }
        m.reload = reload;
        m.look = b.yaw;
        m.shot = b.t_flash;
        if b.defuses {
            m.defuse = if m.lets_go > 0.0 { dt } else { m.defuse + dt };
            m.lets_go = 0.0;
        } else if m.defuse > 0.0 {
            m.lets_go += dt;
            if m.lets_go >= BotMotion::LETS_GO {
                m.defuse = 0.0;
                m.lets_go = 0.0;
            }
        }
        m.gun = if b.defuses { DEFUSER } else { b.gun as usize };
        m.zoom = (m.zoom + if b.zoomed { dt } else { -dt } / 0.15).clamp(0.0, 1.0);
        // meters of each lap of the walking and running clips: their speed times their duration
        m.stride += dt * speed / (322.0 + 32.0 * ((speed - 371.0) / 170.0).clamp(0.0, 1.0));
        if b.j.on_ground {
            if m.air > 0.25 {
                m.landed = 0.0;
            }
            m.air = 0.0;
        } else {
            m.air += dt;
        }
        const STARTS: f32 = 65.0 * DEGREES;
        const MOST: f32 = 85.0 * DEGREES;
        const TURN: f32 = 90.0 * DEGREES;
        const LASTS: f32 = 0.7;
        let off = turn_to(m.feet, m.look);
        if speed > 40.0 {
            m.feet += off * (1.0 - (-dt * 12.0).exp());
            m.turn = 9.0;
        } else if m.turn < LASTS {
            m.feet += m.turn_side * TURN * dt / LASTS;
        } else if off.abs() > STARTS {
            m.turn = 0.0;
            m.turn_side = if off > 0.0 { 1.0 } else { -1.0 };
        }
        let now = turn_to(m.feet, m.look);
        if now.abs() > MOST {
            m.feet += now - MOST.copysign(now);
        }
    }

    fn walk(&mut self, b: &mut Bot, m: &World, eye: Vec3, looks: bool, dt: f32, c: &mut Command) {
        c.crouch = b.crouched;
        if b.mode == BotsMode::StandStill || b.shooting {
            return;
        }
        let right = vec3(-b.yaw.sin(), b.yaw.cos(), 0.0);
        let (side, mut forward) = (b.side, 0.0);
        let side = if b.mode == BotsMode::MoveAfterShooting {
            if b.wait > 0.12 && b.n_shot > 0 {
                side
            } else {
                0.0
            } // stops an instant before shooting again
        } else {
            b.holds -= dt;
            if b.holds > 0.0 {
                return;
            }
            let target = if b.going { b.point_b } else { b.point_a };
            let d = vec3(target.x - b.j.pos.x, target.y - b.j.pos.y, 0.0);
            let n = length(d);
            b.t_swap += dt;
            if n < 25.0 || b.t_swap > 2.0 {
                // arrived, or got stuck
                b.going = !b.going;
                b.t_swap = 0.0;
                if b.mode != BotsMode::Peeking {
                    return;
                }
                if b.going {
                    b.holds = 0.6 + 0.6 * self.random.unit();
                } else {
                    // shows up for 150 to 500 ms, as in the drills; sometimes only shows the shoulder and goes back
                    let shoulder = b.trips > 0;
                    b.trips -= 1;
                    b.holds = if shoulder {
                        0.0
                    } else {
                        0.15 + 0.35 * self.random.unit()
                    };
                }
                if b.going && b.trips < 0 {
                    b.trips = self.random.pick(3) as i32;
                }
                return;
            }
            forward = (d.x * b.yaw.cos() + d.y * b.yaw.sin()) / n;
            dot(d, right) / n
        };
        if side == 0.0 && forward == 0.0 {
            return;
        }
        let dir = right * side + vec3(b.yaw.cos(), b.yaw.sin(), 0.0) * forward;
        let ahead = b.j.pos + dir * 90.0;
        // Map searches are expensive: each bot looks around 16 times per second, on alternating steps.
        if looks {
            b.blocked = m
                .raycast(b.j.pos + up(100.0), ahead + up(100.0), true)
                .found
                || !m.raycast(ahead + up(60.0), ahead - up(70.0), true).found
                || (b.mode != BotsMode::Peeking
                    && m.raycast(eye, b.j.pos + dir * 100.0 + up(150.0), false)
                        .found);
        }
        if b.blocked {
            b.blocked = false;
            if b.mode == BotsMode::MoveAfterShooting {
                b.side = -b.side;
            } else if b.mode == BotsMode::BackAndForth {
                let (to, other) = if b.going {
                    (&mut b.point_b, &mut b.point_a)
                } else {
                    (&mut b.point_a, &mut b.point_b)
                };
                *to = b.j.pos;
                if length(*other - b.j.pos) < 60.0 {
                    *other = b.j.pos - dir * 300.0;
                }
                b.going = !b.going;
                b.t_swap = 0.0;
            }
            return;
        }
        c.side = side;
        c.forward = forward;
    }

    /// Living bots, minus one: who blocks the way.
    pub fn bodies(&self, less: Option<usize>, team: u8) -> Vec<OtherBody> {
        let others = self
            .list
            .iter()
            .enumerate()
            .filter(|(k, b)| b.alive && Some(*k) != less)
            .filter(|(_, b)| !(self.rules.teams && b.team == team));
        others
            .map(|(_, b)| OtherBody {
                pos: b.j.pos,
                height: b.j.height,
            })
            .collect()
    }

    pub fn step(
        &mut self,
        m: &World,
        player: &Player,
        mov: &MovementSettings,
        dt: f32,
        mut pilot: Pilot,
        mut parts: Option<&mut MapParts>,
    ) {
        let eye = player.pos + up(player.eye);
        self.you = *player;
        self.step_count = self.step_count.wrapping_add(1);
        let mut n = 0;
        self.time += dt;
        let living = self.rules.living.max(0) as usize;
        let respawn = self.rules.respawn;
        self.list.resize_with(living, || Bot {
            t_death: respawn,
            ..Default::default()
        });
        if let Some(mut f) = self.fallen.take() {
            f.before = f.motion;
            f.ant = f.j;
            f.t_death += dt;
            f.motion.death = f.t_death;
            f.j.pos = player.pos;
            if f.lean.is_none() && player.on_ground {
                self.lie(&mut f, m);
            }
            self.fallen = Some(f);
        }
        if let Some(pilot) = &mut pilot {
            pilot.tick(dt, m);
        }
        for which in 0..self.list.len() {
            let mut b = std::mem::take(&mut self.list[which]);
            if !b.alive {
                b.t_death += dt;
                b.motion.death = b.t_death * if b.dissolves { BLAST_DEATH } else { 1.0 };
                if b.exists && b.lean.is_none() {
                    self.lie(&mut b, m);
                }
                if b.exists
                    && b.t_death
                        > if b.dissolves {
                            DISSOLVED
                        } else {
                            self.rules.corpse
                        }
                {
                    b.exists = false;
                }
                let appears = b.t_death >= respawn && !b.exists && b.t_death % 0.1 < dt;
                self.list[which] = b;
                if appears {
                    self.spawn(which, m, player, &mut pilot);
                }
                let b = &mut self.list[which];
                if !b.alive {
                    b.ant = b.j;
                    b.before = b.motion;
                    continue;
                }
            } else {
                self.list[which] = b;
            }
            // While it moves it is out of the list: only the others are in its way.
            let mut b = std::mem::take(&mut self.list[which]);
            let looks = self.step_count.wrapping_add(n).is_multiple_of(8);
            n += 1;
            if self.rules.everyone {
                b.safe = (b.safe - dt).max(0.0);
                if !self.may_fight(&b, which, b.foe) {
                    b.foe = Bot::NOBODY;
                    (b.aware, b.knew, b.sees_player) = (false, false, false);
                    (b.guesses, b.t_called, b.t_sees) = (0.0, 0.0, 0.0);
                }
                if looks {
                    self.choose_foe(&mut b, which, m);
                }
            } else if looks {
                let from = b.j.pos + up(self.head(&b));
                let d = eye - from;
                let away = length(d);
                b.sees_player = m.sees(from, eye);
                b.barred = b.sees_player
                    && away > 1.0
                    && !self.reaches(m, from, d * (1.0 / away), away, b.gun);
            }
            let foe = self.body_of(b.foe);
            b.ant = b.j;
            b.before = b.motion;
            b.age += dt;
            self.suspect(&mut b, m, &foe, dt);
            if let Some(pilot) = &mut pilot {
                pilot.prepare(which, &mut b, dt, m);
            } else {
                b.zoomed = b.gun.is_sniper() && b.sees_player && b.aware;
                b.dozes = b.age < self.rules.grace;
            }
            let w = &self.guns[b.gun as usize];
            let speed = w.speed;
            if b.loaded != Some(b.gun) {
                b.loaded = Some(b.gun);
                b.magazine = w.magazine;
            }
            self.watch(&mut b, foe.pos + up(foe.eye), dt);
            self.aim(&mut b, which, m, &foe, dt, &mut pilot);
            let mut c = if let Some(pilot) = &mut pilot {
                pilot.drive(which, &b, dt, m)
            } else {
                let mut c = Command {
                    yaw: b.yaw,
                    ..Default::default()
                };
                self.walk(&mut b, m, eye, looks, dt, &mut c);
                c
            };
            if let Some(mut uses) = self.uses.take() {
                let free = !b.fights();
                let parts = parts.as_deref_mut();
                let did = uses.step(which, (&mut b.j, &mut b.yaw), &mut c, m, parts, free, dt);
                self.uses = Some(uses);
                b.busy = did.busy;
                if let Some(portal) = did.took {
                    b.ant = b.j;
                    b.gaze = b.yaw;
                    (b.motion.look, b.motion.feet) = (b.yaw, b.yaw);
                    b.before = b.motion;
                    self.crossings.push(Crossing {
                        portal,
                        out: b.j.pos,
                        yaw: b.yaw,
                    });
                }
                self.break_in(&mut b, which, &did, dt);
            }
            let mut others = self.bodies(Some(which), b.team);
            if !self.rules.player_out && !self.is_mate(&b) {
                others.push(OtherBody {
                    pos: player.pos,
                    height: player.height,
                });
            }
            let own = MovementSettings {
                weapon_factor: speed,
                ..mov.clone()
            };
            step_movement(&mut b.j, &c, &own, m, dt, &others);
            b.feet.pace = self.pace;
            b.feet.landing = self.landing;
            let foot = b.feet.step(&b.ant, &b.j, &c, mov, dt);
            if foot != Foot::None {
                self.steps.push(BotStep {
                    at: b.j.pos,
                    foot,
                    agent: b.agent,
                });
            }
            self.animate(&mut b, dt);
            if b.j.pos.z < b.ant.pos.z - 200.0 {
                b.alive = false;
                b.exists = false;
            }
            if let Some(pilot) = &mut pilot
                && b.alive
                && pilot.arrived(which, &b)
            {
                b.alive = false;
                b.exists = false;
                b.t_death = 0.0;
            }
            self.list[which] = b;
        }
    }

    /// In the world; `k` interpolates between the last two steps.
    pub fn bones(&self, b: &Bot, k: f32) -> Vec<Matrix> {
        let mut m = b.motion;
        m.look = b.before.look + turn_to(b.before.look, m.look) * k;
        m.feet = b.before.feet + turn_to(b.before.feet, m.feet) * k;
        m.pitch = b.before.pitch + (m.pitch - b.before.pitch) * k;
        m.zoom = b.before.zoom + (m.zoom - b.before.zoom) * k;
        m.stride = b.before.stride + (m.stride - b.before.stride) * k;
        // With the game animations the model faces +X, same as zero yaw.
        let (c, s) = (m.feet.cos(), m.feet.sin());
        let pos = b.ant.pos + (b.j.pos - b.ant.pos) * k;
        let mut axes = [vec3(c, s, 0.0), vec3(-s, c, 0.0), up(1.0)];
        if let Some(lean) = b.lean.filter(|&l| !b.alive && l != 0.0) {
            let t = (m.death / 0.5).clamp(0.0, 1.0);
            let angle = lean * t * t * (3.0 - 2.0 * t);
            let (ca, sa) = (angle.cos(), angle.sin());
            for v in &mut axes {
                let along = dot(*v, b.falls);
                let high = v.z;
                *v = *v
                    + b.falls * (along * (ca - 1.0) - high * sa)
                    + up(high * (ca - 1.0) + along * sa);
            }
        }
        let [f, l, u] = axes;
        let world = [
            f.x, f.y, f.z, 0.0, l.x, l.y, l.z, 0.0, u.x, u.y, u.z, 0.0, pos.x, pos.y, pos.z, 1.0,
        ];
        let crouch = ((196.0 - b.j.height) / 40.0).clamp(0.0, 1.0);
        self.pose
            .place(&self.pose.of(&m, b.j.vel, crouch, b.alive, b.body), &world)
    }

    pub fn waist(&self, b: &Bot, k: f32) -> Vec3 {
        transform_point(Vec3::default(), &self.bones(b, k)[self.waist_bone])
    }

    /// The clips fall on a flat floor: on stairs and ramps the body turns around its feet until the head is also on the ground.
    fn lie(&self, b: &mut Bot, m: &World) {
        b.lean = Some(0.0);
        if self.skeleton().names.is_empty() {
            return;
        }
        let mut last = b.clone();
        last.ant = last.j;
        last.motion.death = 99.0;
        last.before = last.motion;
        let at = transform_point(Vec3::default(), &self.bones(&last, 1.0)[self.head_bone]);
        let feet = b.j.pos;
        let d = vec3(at.x - feet.x, at.y - feet.y, 0.0);
        let high = up(150.0);
        let away = length(d);
        if away < 40.0 || m.raycast(feet + high, feet + d + high, false).found {
            return;
        }
        let from = feet + d + high;
        let ground = m.raycast(from, from - up(300.0), false);
        if !ground.found {
            return;
        }
        let rise = high.z - 300.0 * ground.t;
        if rise.abs() > away {
            return;
        }
        b.falls = d * (1.0 / away);
        b.lean = Some(rise.atan2(away));
    }

    /// The bot in front of the ray: body part and distance, without firing. `k` same as in drawing: hits what is on screen.
    pub fn aim_at(&self, from: Vec3, dir: Vec3, until: f32, k: f32) -> Hit {
        let mut a = Hit {
            dist: until,
            ..Default::default()
        };
        for (which, b) in self.list.iter().enumerate() {
            if !b.alive || self.is_mate(b) {
                continue;
            }
            let v = b.j.pos + up(100.0) - from;
            let outside = length(v - dir * dot(v, dir));
            if dot(v, dir) < 0.0 || outside > 180.0 {
                continue;
            }
            let o = self.bones(b, k);
            for c in &self.skeleton().boxes {
                let (p, q) = (
                    transform_point(c.a, &o[c.bone]),
                    transform_point(c.b, &o[c.bone]),
                );
                if let Some(t) = capsule_radius(from, dir, p, q, c.radius).filter(|&t| t < a.dist) {
                    a = Hit {
                        found: true,
                        dist: t,
                        region: c.region,
                        bone: c.bone,
                        who: which as i32,
                        ..a
                    };
                }
            }
        }
        a
    }

    /// `by`: another one, or `Bot::PLAYER`.
    fn hurt(&mut self, which: usize, a: &mut Hit, dir: Vec3, by: i32, pilot: &mut Pilot) {
        let (time, everyone) = (self.time, self.rules.everyone);
        let target = &mut self.list[which];
        target.dissolves = false;
        if target.safe > 0.0 {
            a.damage = 0.0;
        }
        a.agent = target.agent;
        a.who = which as i32;
        if target.t_first < 0.0 {
            target.t_first = time;
        }
        target.life -= a.damage;
        if target.life > 0.0 {
            target.motion.hit = 0.0;
            target.motion.hit_clip = side_clip(&HITS, a.region, dir, target.motion.feet);
            target.t_called = 1.0;
            // it turns to who hit it, unless it is already fighting another one
            if everyone && target.foe != by && !(target.sees_player && target.aware) {
                target.foe = by;
                (target.sees_player, target.aware, target.knew) = (false, false, false);
                (target.t_sees, target.guesses) = (0.0, 0.0);
            }
            return;
        }
        a.killed = true;
        a.lasted = time - target.t_first;
        target.alive = false;
        if let Some(pilot) = pilot {
            pilot.slain(which, by);
        }
        target.t_death = 0.0;
        target.motion.death = 0.0;
        target.motion.death_clip = death(&mut self.random, a.region, dir, target.motion.feet);
    }

    /// Kills whoever is within it, and says where each one was.
    pub fn blast(&mut self, center: Vec3, radius: f32, mut pilot: Pilot) -> Vec<Vec3> {
        let mut n = Vec::new();
        for which in 0..self.list.len() {
            let b = &self.list[which];
            let middle = b.j.pos + up(b.j.height / 2.0);
            let d = middle - center;
            if !b.alive || length(d) > radius {
                continue;
            }
            let mut h = Hit {
                damage: b.life,
                ..Default::default()
            };
            self.hurt(which, &mut h, d, Bot::PLAYER, &mut pilot);
            if self.list[which].alive {
                continue;
            }
            self.list[which].dissolves = true;
            n.push(middle);
        }
        n
    }

    /// Not in the original: an explosion that hurts less the further away they are, and nobody behind a wall. Who it hit, and where.
    pub fn explode(&mut self, b: &Blast, world: &World, mut pilot: Pilot) -> Vec<(Hit, Vec3)> {
        let mut all = Vec::new();
        for which in 0..self.list.len() {
            let t = &self.list[which];
            let middle = t.j.pos + up(t.j.height * 0.6);
            let d = middle - b.at;
            let away = length(d);
            if !t.alive || self.is_mate(t) || away > b.radius || !world.is_open(b.at, middle) {
                continue;
            }
            let mut h = Hit {
                found: true,
                damage: b.damage(away),
                dist: away,
                ..Default::default()
            };
            self.hurt(which, &mut h, d, Bot::PLAYER, &mut pilot);
            all.push((h, middle));
        }
        all
    }

    /// The body the player leaves when it dies. `dir`: of the bullet; `body`: as in `Bot`. It falls until `rise`.
    pub fn fall(
        &mut self,
        player: &Player,
        yaw: f32,
        pitch: f32,
        gun: BotGun,
        region: Region,
        dir: Vec3,
        agent: i32,
        body: usize,
    ) {
        let death_clip = death(&mut self.random, region, dir, yaw);
        let motion = BotMotion {
            look: yaw,
            feet: yaw,
            pitch,
            gun: gun as usize,
            death_clip,
            ..Default::default()
        };
        self.fallen = Some(Bot {
            exists: true,
            j: *player,
            ant: *player,
            yaw,
            gun,
            agent,
            body,
            motion,
            before: motion,
            ..Default::default()
        });
    }

    pub fn rise(&mut self) {
        self.fallen = None;
    }

    /// Knife: sphere sweeping in front of the eye. Gives also the point of the body it touched. `region`: always the body, the knife
    /// has no multiplier.
    pub fn strike(
        &mut self,
        from: Vec3,
        dir: Vec3,
        g: &KnifeSwing,
        m: &World,
        k: f32,
        mut pilot: Pilot,
    ) -> (Hit, Vec3) {
        let mut a = Hit::default();
        let mut at = Vec3::default();
        let mut which = 0;
        let mut best = 1e9;
        for (i, b) in self.list.iter().enumerate() {
            if !b.alive || self.is_mate(b) {
                continue;
            }
            let v = b.j.pos + up(100.0) - from;
            if length(v) > g.range + g.radius + 200.0 {
                continue;
            }
            let o = self.bones(b, k);
            for c in &self.skeleton().boxes {
                let (p, q) = (
                    transform_point(c.a, &o[c.bone]),
                    transform_point(c.b, &o[c.bone]),
                );
                let on_axis = |x: Vec3| {
                    let e = q - p;
                    let n = dot(e, e);
                    p + e * if n > 1e-6 {
                        (dot(x - p, e) / n).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                };
                let t = if length(on_axis(from) - from) <= g.radius + c.radius {
                    0.0
                } else {
                    capsule_radius(from, dir, p, q, c.radius + g.radius).unwrap_or(-1.0)
                };
                if t < 0.0 || t > g.range {
                    continue;
                }
                let outside = length(on_axis(from + dir * t) - from - dir * t);
                if t == 0.0 && dot(on_axis(from) - from, dir) < 0.0 {
                    continue;
                }
                let note = t + outside * 0.5;
                if note >= best {
                    continue; // the nearest and most centered wins
                }
                let axis = on_axis(from + dir * t);
                let back = from - axis;
                let tap = axis + back * (c.radius.min(length(back)) / length(back).max(1e-3));
                if m.raycast(from, tap, false).found {
                    continue;
                }
                best = note;
                at = tap;
                which = i;
                a.found = true;
                a.bone = c.bone;
                a.dist = length(tap - from);
            }
        }
        if !a.found {
            return (a, at);
        }
        let target = &self.list[which];
        let n = dir.x.hypot(dir.y).max(1e-3);
        let joined = (dir.x * target.yaw.cos() + dir.y * target.yaw.sin()) / n;
        a.backstab = joined > (g.angle * 0.008_726_646).cos();
        a.damage = if a.backstab { g.backstab } else { g.damage };
        self.hurt(which, &mut a, dir, Bot::PLAYER, &mut pilot);
        (a, at)
    }

    /// `k` same as in drawing: hits what is on screen. `walls`: what the bullet crossed, which takes from the damage of who is behind;
    /// `pellet`: one of many of the same shot.
    pub fn shoot(
        &mut self,
        from: Vec3,
        dir: Vec3,
        until: f32,
        damage: &Damage,
        k: f32,
        walls: Option<&BulletPath>,
        pellet: bool,
        mut pilot: Pilot,
    ) -> Hit {
        const HEARD: f32 = 2500.0;
        if let Some(pilot) = &mut pilot {
            pilot.heard(from);
        }
        if self.rules.shoot_back && self.rules.hears {
            for b in &mut self.list {
                if b.alive && length(b.j.pos - from) < HEARD {
                    b.t_called = 1.0;
                }
            }
        }
        let mut a = self.aim_at(from, dir, until, k);
        if !a.found {
            return a;
        }
        let which = a.who as usize;
        if self.rules.headshot_only && a.region != Region::Head {
            a.damage = 0.0;
            return a;
        }
        a.damage = damage.at(a.dist, a.region as usize);
        let left = walls.map_or(1.0, |w| w.left(a.dist));
        a.damage *= left;
        const FAR: f32 = 1000.0; // from here on a pellet slows less
        let tag = if left < 1.0 {
            Tag::ThroughWall
        } else if pellet && a.dist > FAR {
            Tag::FarPellet
        } else {
            Tag::Bullet
        };
        self.list[which].j.tag(tag);
        self.hurt(which, &mut a, dir, Bot::PLAYER, &mut pilot);
        a
    }
}

fn death(random: &mut Random, region: Region, dir: Vec3, feet: f32) -> &'static str {
    let small = region != Region::Leg && random.bits() & 1 != 0;
    side_clip(
        if small { &SMALL_DEATHS } else { &DEATHS },
        region,
        dir,
        feet,
    )
}

//! First person weapon and arms. Life of the weapon in hand: request, arrival, draw, store and the queries of the game.
use crate::assets::names;
use crate::audio::Speaker;
use crate::audio::event::SoundEvent;
use crate::math::{Vec3, clamp};
use crate::physics::collision::World;
use crate::random::Random;
use crate::render::model::{Model, Painter, Painting};
use crate::skeleton::{Bone, IDENTITY, Matrix, Quat};
use crate::weapons::clip_pose::LookSpring;
use crate::weapons::effects::FxPoint;
use crate::weapons::glows::WeaponEffects;
use crate::weapons::hands::{Hands, HandsPose};
use crate::weapons::load::{Anim, Line, Package, Piece};
use crate::weapons::particles::Particles;
use crate::weapons::penetration::{BulletForce, BulletPath, Touch, WallRules, cross_walls};
use crate::weapons::recoil::{Deviation, Recoil, ShotState};
use crate::weapons::stats::{Damage, KnifeSwing, Reload, SightWay, WeaponStats, find_weapon};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wgpu::TextureView;

/// Weapon field of view: 70 degrees horizontal at 16:9. The 82.4 in the files (EquippableGroupControlFOV) is not the angle it is shown
/// with on screen: with it the stock and the arm enter the image, and the game crops them.
pub(crate) const WEAPON_FOV: f32 = 70.0;
/// The eye stays still in arms space, at the height of the Camera bone of the idle pose.
pub(crate) const ARMS_EYE: f32 = 167.35;
/// The game's StopAnimBlendOutTime; using the same time for every interrupted action is the original's choice.
pub(super) const SPLICE: f32 = 0.125;

/// One bullet on its way, with the walls it crosses and where it stops.
#[derive(Clone, Debug, Default)]
pub struct Bullet {
    pub from: Vec3,
    pub dir: Vec3,
    pub path: BulletPath,
    /// Distance to who it hit.
    pub hit: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponButtons {
    pub shoot: bool,
    pub aim: bool,
    pub reload: bool,
    pub inspect: bool,
    /// One click turns it on, another turns it off.
    pub toggle_aim: bool,
    pub toggle_scope: bool,
}

impl Default for WeaponButtons {
    fn default() -> Self {
        Self {
            shoot: false,
            aim: false,
            reload: false,
            inspect: false,
            toggle_aim: false,
            toggle_scope: true,
        }
    }
}

/// How fast the next weapon comes up (EEquipSpeed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Draw {
    #[default]
    Normal,
    Quick,
    Instant,
}

/// What happened to the weapon that was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Received {
    Nothing,
    Reading,
    Swapped,
    Failed(String),
}

/// What the game does with what the weapon does. `()` is a game without anybody to hit.
pub trait WeaponEvents {
    /// Called on every shot with all its bullets, to mark those that hit someone. `fresh` false: fragments of the same shot.
    fn shoot(&mut self, _bullets: &mut [Bullet], _damage: &Damage, _fresh: bool) {}

    /// The faces each bullet crossed before stopping or hitting someone. `worn`: the effects of the skin in hand. False: the simple mark
    /// is used.
    fn impact(&mut self, _bullet: &Bullet, _touch: &Touch, _worn: Option<&WeaponEffects>) -> bool {
        false
    }

    /// How the weapon in hand goes through walls; here the first one stops the bullet.
    fn crosses(&mut self, world: &World, from: Vec3, dir: Vec3, range: f32) -> BulletPath {
        let force = BulletForce::default();
        cross_walls(world, from, dir, range, &WallRules::default(), force)
    }

    /// Knife: called at the instant the swing lands. `which`: place in `KnifeStats::swings`.
    fn swing(&mut self, _swing: &KnifeSwing, _which: usize) {}

    /// Tells whoever draws the kill banner: kill number in the round, headshot and the skin's roll. True when it already played this kill's
    /// sound.
    fn kill(&mut self, _turn: i32, _head: bool, _state: i32) -> bool {
        false
    }

    /// The skin has something to say.
    fn speak(&mut self, _line: &Arc<SoundEvent>, _priority: i32) {}
}

impl WeaponEvents for () {}

/// Match state that skins query. In the game it comes from the server; here the pause menu turns each thing on. It belongs to the player:
/// the knife shows the kills made with the gun.
#[derive(Clone, Debug, Default)]
pub struct Match {
    /// Leads in kills, only by the choice in the menu.
    pub mvp: bool,
    /// The next kill ends the round.
    pub last: bool,
    pub started: bool,
    /// After the fifth kill, the ace, the next one is the first again.
    pub loops: bool,
    pub total: i32,
    pub in_round: i32,
    /// Portrait of the agent of who died last.
    pub victim: Option<TextureView>,
}

/// Error in degrees for the crosshair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimError {
    pub shot: f32,
    pub movement: f32,
    /// First shot standing still.
    pub minimum: f32,
    /// In seconds.
    pub since_shot: f32,
    pub fire_rate: f32,
}

impl Default for AimError {
    fn default() -> Self {
        Self {
            shot: 0.0,
            movement: 0.0,
            minimum: 0.0,
            since_shot: 99.0,
            fire_rate: 10.0,
        }
    }
}

/// The weapon and its skin.
#[derive(Clone)]
pub(super) struct Item {
    pub name: Arc<str>,
    pub path: Arc<Path>,
    pub base: Arc<Package>,
    pub skin: Option<Arc<Package>>,
    /// The knife's other form; the two trade places.
    pub other: Option<Arc<Package>>,
    /// The form that started the running action, already traded for the one in `skin`.
    pub acting: Option<Arc<Package>>,
    /// Same model: only the action still belongs to the old form, and they trade when it ends.
    pub turned: bool,
}

impl Item {
    pub fn num(&self) -> &WeaponStats {
        &self.base.num
    }

    /// What the weapon in hand looks like; 0: the arms, which only the common weapon has.
    pub fn package(&self, m: usize) -> &Arc<Package> {
        match &self.skin {
            Some(s) if m > 0 => s,
            _ => &self.base,
        }
    }

    /// Arms and weapon, which are always there.
    pub fn model(&self, m: usize) -> &Model {
        self.package(m).models[m]
            .as_ref()
            .expect("checked on reading")
    }

    pub fn pieces(&self) -> (&Arc<Package>, &[Piece]) {
        let of = match &self.skin {
            Some(s) if !s.pieces.is_empty() => s,
            _ => &self.base,
        };
        (of, &of.pieces)
    }

    pub fn lens(&self) -> Option<&Piece> {
        self.pieces().1.iter().find(|p| p.scope.is_some())
    }

    pub fn swap_forms(&mut self) {
        std::mem::swap(&mut self.skin, &mut self.other);
    }

    pub fn sockets(&self) -> impl Iterator<Item = &FxPoint> {
        let base = &self.base.effects.points;
        self.package(1).effects.points.iter().chain(base)
    }

    /// Named place on the weapon: a bone or a socket.
    pub fn place(&self, n: &str, ga: &[Matrix]) -> Option<Matrix> {
        self.place_on(self.model(1), n, n, ga)
    }

    /// `socket`: the whole name, when it is not the one of a bone.
    pub fn place_on(&self, m: &Model, n: &str, socket: &str, g: &[Matrix]) -> Option<Matrix> {
        if let Some(o) = m.bone(n) {
            return Some(g[o]);
        }
        self.sockets()
            .filter(|k| k.name.eq_ignore_ascii_case(socket))
            .find_map(|k| {
                Some(crate::skeleton::times(
                    &k.local.matrix(),
                    &g[m.bone(&k.bone)?],
                ))
            })
    }

    pub fn closes(&self) -> bool {
        find_weapon(&self.name).is_some_and(|i| i.closes)
    }

    /// The sounds of the skin's state.
    pub fn line(&self) -> Option<&Line> {
        let p = self.skin.as_ref().filter(|p| !p.voice_lines.is_empty())?;
        let now = p.fx().is_new as usize;
        Some(&p.voice_lines[now % p.voice_lines.len()])
    }
}

/// Splice (Inertialization, the root of the game's animation program): whatever changes at once starts from the pose on screen, and the
/// difference fades over its duration.
#[derive(Clone, Debug)]
pub(super) struct Splice {
    pub dif: Vec<Bone>,
    /// Instead of the difference: the pose the new one fades over, as between two montages.
    pub from: Vec<Bone>,
    pub t: f32,
    pub dur: f32,
    /// The end of a shot: seen on the weapon, but the aim is centered without it, as without the shot.
    pub of_shot: bool,
}

impl Default for Splice {
    fn default() -> Self {
        Self {
            dif: Vec::new(),
            from: Vec::new(),
            t: 1.0,
            dur: 0.0,
            of_shot: false,
        }
    }
}

impl Splice {
    pub fn clear(&mut self) {
        self.dif.clear();
        self.from.clear();
    }

    pub fn fades(&self) -> bool {
        !self.from.is_empty() && self.t < self.dur
    }
}

/// Which way each bone goes from idle to the action.
pub(super) struct Recovery {
    pub turns: Vec<Quat>,
    pub time: f32,
    pub action: &'static str,
}

/// What each of the other weapons shows, and the same splice when its animation changes.
#[derive(Default)]
pub(super) struct OtherState {
    pub pose: Vec<Bone>,
    pub splice: Splice,
    pub action: &'static str,
    pub t: f32,
    pub g: Vec<Matrix>,
    pub world: Matrix,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Plumb {
    pub d: Vec3,
    pub v: Vec3,
    pub p: Vec3,
    pub vp: Vec3,
    pub fresh: bool,
}

impl Default for Plumb {
    fn default() -> Self {
        Self {
            d: Vec3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
            v: Vec3::default(),
            p: Vec3::default(),
            vp: Vec3::default(),
            fresh: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Spring {
    pub look: LookSpring,
    /// At the hip and aiming.
    pub weight: [[f32; 4]; 2],
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Running {
    pub factor: f32,
    pub vel: f32,
    pub ang: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Pendulum {
    pub places: Vec<Vec3>,
    pub before: Vec<Vec3>,
}

/// A casing or a magazine that already left the weapon.
pub(super) struct Falling {
    pub magazine: bool,
    pub m: Matrix,
    pub vel: Vec3,
    pub axis: Vec3,
    pub turns: f32,
    pub life: f32,
    pub t: f32,
    pub owner: Arc<Package>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Flight {
    pub to: Vec3,
    pub alt: bool,
    pub shot: i32,
}

/// The weapon by itself in front of a camera that looks along x: nobody holds it, and it does nothing but its idle.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    /// Where its middle shows, from -1 to 1 on the screen.
    pub x: f32,
    pub y: f32,
    /// The most it takes, as a part of half of the screen.
    pub wide: f32,
    pub tall: f32,
    /// Radians.
    pub turn: f32,
    pub lift: f32,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            wide: 0.5,
            tall: 0.5,
            turn: 0.0,
            lift: 0.0,
        }
    }
}

/// Of the weapon on display: how it is turned to be seen from the side, and half of what it takes that way.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SideView {
    pub turned: Matrix,
    pub half: Vec3,
}

#[derive(Clone, Debug)]
struct Request {
    name: String,
    file: PathBuf,
    skin: PathBuf,
    side: u32,
}

/// Time since the program started. The rolls of the skins come from it.
pub type Clock = Arc<dyn Fn() -> Duration + Send + Sync>;

pub struct Weapon {
    painting: Arc<Painting>,
    pub(super) pi: Painter,
    clock: Clock,

    // what the game sets
    /// The last ones used, which come back at once.
    pub keeps: usize,
    /// It is only displayed: no sound of it ever plays.
    pub silent: bool,
    /// Player velocity in the world: tilts and lowers the weapon.
    pub walking: Vec3,
    /// With the walk key.
    pub slowly: bool,
    /// The speed over the most that running, walking, crouching or aiming allows now.
    pub pace: f32,
    /// The agent's; without it, the arms of the weapon file.
    pub hands: Option<Arc<Hands>>,
    pub left_handed: bool,
    pub infinite_reserve: bool,
    /// Test: compare with and without.
    pub no_effects: bool,
    /// Whoever draws the crosshair also draws the dot of the scope.
    pub no_scope_dot: bool,
    /// What the bullets leave in the air.
    pub tracers: bool,
    /// The same for every weapon of the player.
    pub game: Match,

    // what the game reads
    pub bullets: i32,
    pub reserve: i32,
    pub shots: i64,
    pub swings: i64,
    /// Measurement: where things show, frame by frame, as the original writes it.
    #[doc(hidden)]
    pub trace: Option<String>,
    #[doc(hidden)]
    pub short_trace: bool,

    // what is in the hand, and what comes next
    pub(super) item: Option<Item>,
    stored: Vec<Item>,
    /// Forgotten, until the next one is in the hand.
    retired: Vec<Item>,
    reading: Option<JoinHandle<Result<Item, String>>>,
    asked: Option<Request>,
    /// Request made during another read.
    again: bool,
    asked_at: Instant,
    read_time: Duration,
    /// Which of the side pieces the skin carries, when it has several (Recon).
    pub(super) side: u32,
    /// The next one.
    draw: Draw,
    /// The one being made: its time runs at its own pace.
    pub(super) quick: bool,
    /// Another one was asked for: this one is already out of the hand. It neither acts nor sounds, so the new one always goes through its
    /// whole equip before the first shot.
    pub(super) leaving: bool,
    /// Stored, not drawn until it is pulled out again.
    pub(super) away: bool,
    /// Ammo of each weapon already used in this life.
    ammo: BTreeMap<String, (i32, i32)>,

    // pose
    pub(super) recovery: RefCell<[Recovery; 3]>,
    pub(super) splice: [Splice; 3],
    pub(super) others: Vec<OtherState>,
    pub(super) of_others: usize,
    pub(super) sides: Vec<SideView>,
    /// Half of what all of them take.
    pub(super) seen: Vec3,
    pub(super) seen_of: usize,
    pub(super) display: Option<Display>,
    pub(super) hands_pose: HandsPose,
    /// Whose effects are on.
    pub(super) fx_hands: usize,
    pub(super) plumb: Plumb,
    pub(super) springs: [Spring; 2],
    pub(super) looked: [f32; 2],
    pub(super) fresh_spring: bool,
    pub(super) in_air: bool,
    pub(super) t_air: f32,
    pub(super) t_ground: f32,
    pub(super) air: f32,
    pub(super) walks: f32,
    pub(super) moves: f32,
    pub(super) tilts: [f32; 4],
    pub(super) two_hands: Cell<(usize, bool)>,
    pub(super) running: Vec<Running>,
    pub(super) pendulums: Vec<Pendulum>,
    pub(super) previous_owner: Matrix,
    pub(super) pendulums_of: usize,
    pub(super) turned: Vec<f32>,

    // actions
    pub(super) action: &'static str,
    pub(super) shot_anim: &'static str,
    pub(super) arm_shot: &'static str,
    /// Presses of the inspection since the last swing: some knives change with each one.
    pub(super) inspects: usize,
    pub(super) was_cut: bool,
    /// It was, for the frame that runs now.
    pub(super) cut_now: bool,
    pub(super) phase: i32,
    pub(super) remaining: i32,
    pub(super) t_action: f32,
    pub(super) t_sound: f32,
    pub(super) t_shot: f32,
    pub(super) t_arm_shot: f32,
    pub(super) t_arm_before: f32,
    pub(super) t_step: f32,
    pub(super) t_rest: f32,
    pub(super) t_idle: f32,
    pub(super) t_start: f32,
    pub(super) weight: f32,
    pub(super) wait: f32,
    pub(super) request: f32,
    pub(super) alt_request: f32,
    pub(super) closes: f32,
    pub(super) hot: f32,
    pub(super) full: bool,
    pub(super) was_fire: bool,
    pub(super) was_aim: bool,
    pub(super) was_inspect: bool,
    pub(super) recoil: Recoil,
    pub(super) state: ShotState,
    pub(super) aim: f32,
    pub(super) t_sight: f32,
    pub(super) shot_delay: f32,
    pub(super) way: SightWay,
    /// Where the weapon is in that way: 0 at the hip, 1 at the eye.
    pub(super) view: f32,
    pub(super) opens: bool,
    pub(super) level: usize,
    pub(super) wanted: usize,
    seed: u32,
    pub(super) swing: Option<usize>,
    pub(super) next: usize,
    pub(super) t_swing: f32,
    pub(super) knife_wait: f32,
    pub(super) did_hit: bool,

    // visible bullets and magazines, and the ones that already left the weapon
    pub(super) falling: Vec<Falling>,
    pub(super) eject: Vec<usize>,
    pub(super) shown_bullets: i32,
    pub(super) shown_magazine: bool,
    pub(super) shown_hold: bool,
    pub(super) t_banner: f32,
    pub(super) t_banner_shot: f32,
    pub(super) of_action: &'static str,
    pub(super) previous_magazine: Option<Matrix>,
    /// Pieces that only show up later, already drawn once with no size (see `Particles::prepare`).
    pub(super) unseen: usize,
    pub(super) marks: Vec<(Vec3, Vec3)>,
    pub(super) next_mark: usize,

    // sounds
    pub(super) attached: Vec<Arc<SoundEvent>>,
    pub(super) sounding: Vec<(Arc<SoundEvent>, bool)>,
    /// Of actions that are over; only leaving the hand stops them.
    pub(super) tails: Vec<Arc<SoundEvent>>,

    // effects
    pub(super) fx: Particles,
    /// Tracers: they live in the world, apart from the weapon, and leave from where the muzzle shows on the screen.
    pub(super) flying: Particles,
    pub(super) flights: Vec<Flight>,
    pub(super) fx_variant: i32,
    pub(super) asked_fx: Vec<(&'static str, [f32; 3])>,
    /// Effects still living their own time, and how much of it is left.
    pub(super) lives_fx: BTreeMap<&'static str, f32>,
    pub(super) action_fx: &'static str,
    pub(super) dt_fx: f32,
    /// When it was drawn last, in seconds.
    pub(super) t_drawn: f32,
    pub(super) dice: Random,
    pub(super) smokes: f32,
    pub(super) smoking: bool,
    pub(super) new_fx: bool,
    pub(super) finished_fx: bool,
    /// Kill number in the round, for its effect.
    pub(super) kill_fx: i32,
}

/// Which package it is, to notice another one.
pub(super) fn id_of<T>(p: &Arc<T>) -> usize {
    Arc::as_ptr(p).addr()
}

fn read_item(
    painting: &Painting,
    clock: &Clock,
    asked: &Request,
    same: Option<Arc<Package>>,
) -> Result<Item, String> {
    let base = match same {
        Some(b) => b,
        None => Package::read(painting, &asked.file, None)?,
    };
    let mut i = Item {
        name: asked.name.as_str().into(),
        path: asked.skin.as_path().into(),
        base,
        skin: None,
        other: None,
        acting: None,
        turned: false,
    };
    if asked.skin.as_os_str().is_empty() {
        return Ok(i);
    }
    let skin = Package::read(painting, &asked.skin, Some(&i.base))?;
    if !skin.turns.is_empty() {
        let mut form = asked.skin.file_stem().unwrap_or_default().to_owned();
        form.push("~form.weapon");
        let form = asked.skin.with_file_name(form);
        if form.exists() {
            i.other = Some(Package::read(painting, &form, Some(&i.base))?);
        }
    }
    skin.fx().roll_first(clock());
    i.skin = Some(skin);
    Ok(i)
}

impl Weapon {
    pub fn new(painting: &Arc<Painting>) -> Self {
        let start = Instant::now();
        Self::with_clock(painting, Arc::new(move || start.elapsed()))
    }

    pub fn with_clock(painting: &Arc<Painting>, clock: Clock) -> Self {
        Self {
            painting: painting.clone(),
            pi: Painter::new(painting),
            clock,
            keeps: 5,
            silent: false,
            walking: Vec3::default(),
            slowly: false,
            pace: 0.0,
            hands: None,
            left_handed: false,
            infinite_reserve: false,
            no_effects: false,
            no_scope_dot: false,
            tracers: true,
            game: Match::default(),
            bullets: 0,
            reserve: 0,
            shots: 0,
            swings: 0,
            trace: None,
            short_trace: false,
            item: None,
            stored: Vec::new(),
            retired: Vec::new(),
            reading: None,
            asked: None,
            again: false,
            asked_at: Instant::now(),
            read_time: Duration::ZERO,
            side: 0,
            draw: Draw::Normal,
            quick: false,
            leaving: false,
            away: false,
            ammo: BTreeMap::new(),
            recovery: RefCell::new(std::array::from_fn(|_| Recovery {
                turns: Vec::new(),
                time: 99.0,
                action: "",
            })),
            splice: Default::default(),
            others: Vec::new(),
            of_others: 0,
            sides: Vec::new(),
            seen: Vec3::default(),
            seen_of: 0,
            display: None,
            hands_pose: HandsPose::default(),
            fx_hands: 0,
            plumb: Plumb::default(),
            springs: Default::default(),
            looked: [0.0; 2],
            fresh_spring: true,
            in_air: false,
            t_air: 0.0,
            t_ground: 99.0,
            air: 0.0,
            walks: 0.0,
            moves: 0.0,
            tilts: [0.0; 4],
            two_hands: Cell::new((0, false)),
            running: Vec::new(),
            pendulums: Vec::new(),
            previous_owner: IDENTITY,
            pendulums_of: 0,
            turned: Vec::new(),
            action: "",
            shot_anim: names::SHOOT,
            arm_shot: names::SHOOT,
            inspects: 0,
            was_cut: false,
            cut_now: false,
            phase: 0,
            remaining: 0,
            t_action: 0.0,
            t_sound: 0.0,
            t_shot: 99.0,
            t_arm_shot: 99.0,
            t_arm_before: 99.0,
            t_step: 0.0,
            t_rest: 0.0,
            t_idle: 0.0,
            t_start: 0.0,
            weight: 0.0,
            wait: 0.0,
            request: 0.0,
            alt_request: 0.0,
            closes: 0.0,
            hot: 0.0,
            full: false,
            was_fire: false,
            was_aim: false,
            was_inspect: false,
            recoil: Recoil::new(Arc::default()),
            state: ShotState::default(),
            aim: 0.0,
            t_sight: 99.0,
            shot_delay: 0.0,
            way: SightWay::default(),
            view: 0.0,
            opens: false,
            level: 0,
            wanted: 0,
            seed: 0,
            swing: None,
            next: 0,
            t_swing: 0.0,
            knife_wait: 0.0,
            did_hit: false,
            falling: Vec::new(),
            eject: Vec::new(),
            shown_bullets: 99,
            shown_magazine: true,
            shown_hold: true,
            t_banner: -1.0,
            t_banner_shot: -1.0,
            of_action: "",
            previous_magazine: None,
            unseen: 0,
            marks: Vec::new(),
            next_mark: 0,
            attached: Vec::new(),
            sounding: Vec::new(),
            tails: Vec::new(),
            fx: Particles::default(),
            flying: Particles::default(),
            flights: Vec::new(),
            fx_variant: 0,
            asked_fx: Vec::new(),
            lives_fx: BTreeMap::new(),
            action_fx: "",
            dt_fx: 0.0,
            t_drawn: 0.0,
            dice: Random::new(7),
            smokes: 0.0,
            smoking: false,
            new_fx: true,
            finished_fx: false,
            kill_fx: 1,
        }
    }

    pub(super) fn now(&self) -> Duration {
        (self.clock)()
    }

    /// The one that was asked for last.
    pub(super) fn asked_name(&self) -> &str {
        self.asked.as_ref().map_or("", |a| &a.name)
    }

    pub(super) fn painting(&self) -> &Arc<Painting> {
        &self.painting
    }

    fn launch(&mut self) {
        let Some(asked) = self.asked.clone() else {
            return;
        };
        self.keep_forms();
        if self.left_handed {
            self.painting.kit.mirrored.store(true, Relaxed);
        }
        let same = self.stored.iter().rfind(|g| *g.name == asked.name);
        let equal = self
            .stored
            .iter()
            .rfind(|g| *g.name == asked.name && *g.path == *asked.skin)
            .cloned();
        let same = same.map(|g| g.base.clone());
        let (painting, clock) = (self.painting.clone(), self.clock.clone());
        self.reading = Some(std::thread::spawn(move || match equal {
            Some(e) => Ok(e),
            None => read_item(&painting, &clock, &asked, same),
        }));
    }

    /// The forms of a knife trade places while it is in the hand: the one stored has to know.
    fn keep_forms(&mut self) {
        if let Some(i) = &self.item
            && let Some(g) = self.stored.iter_mut().find(|g| same_item(g, i))
        {
            g.clone_from(i);
        }
    }

    /// Reads the weapon in the background; the current one stays in hand until the new one is ready. Empty `skin`: standard look. `side`:
    /// which of the side pieces the skin carries, when it has several (Recon).
    pub fn ask(&mut self, name: &str, file: &Path, skin: &Path, side: u32) {
        self.asked_at = Instant::now();
        self.asked = Some(Request {
            name: name.to_owned(),
            file: file.to_owned(),
            skin: skin.to_owned(),
            side,
        });
        self.draw = Draw::Normal;
        self.leaving = self.item.is_some();
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.launch();
        }
    }

    /// Its file is another one now: the next `ask` reads it again.
    pub fn forget(&mut self, name: &str) {
        // a sound of it may still be playing
        self.retired
            .extend(self.stored.extract_if(.., |g| *g.name == *name));
    }

    /// Bought again, comes back with full ammo.
    pub fn refill(&mut self, name: &str) {
        self.ammo.remove(name);
    }

    pub fn receive(&mut self, sound: &mut dyn Speaker, wait: bool) -> Received {
        match &self.reading {
            None => return Received::Nothing,
            Some(r) if !wait && !r.is_finished() => return Received::Reading,
            _ => {}
        }
        let read = self.reading.take().expect("checked above").join();
        let fresh = match read.unwrap_or_else(|_| Err("the weapon could not be read".into())) {
            Ok(i) => i,
            Err(problem) => {
                self.leaving = false;
                self.away = false;
                if std::mem::take(&mut self.again) {
                    self.leaving = self.item.is_some();
                    self.launch();
                } else if self.item.is_some() {
                    self.start_action(names::EQUIP);
                }
                return Received::Failed(problem);
            }
        };
        if std::mem::take(&mut self.again) {
            self.launch();
            return Received::Reading;
        }
        self.read_time = self.asked_at.elapsed();
        self.keep_forms();
        // Keeps the last weapons used: going back to them is immediate. Sounds stop before the oldest one is released.
        let only = self.item.as_ref().is_some_and(|i| i.name == fresh.name);
        let fresh = match self.stored.iter().position(|g| same_item(g, &fresh)) {
            Some(k) => self.stored.remove(k),
            None => fresh,
        };
        self.stored.push(fresh.clone());
        if self.stored.len() > self.keeps {
            if !self.silent {
                sound.mute_all();
            }
            self.stored.remove(0);
        }
        self.quiet(sound);
        self.leaving = false;
        self.away = false;
        self.was_cut = false;
        self.falling.clear();
        self.eject.clear();
        self.of_action = "";
        self.previous_magazine = None;
        self.flights.clear();
        self.put_out();
        if let Some(i) = &self.item {
            self.ammo
                .insert(i.name.to_string(), (self.bullets, self.reserve));
        }
        self.recoil.take(fresh.base.num.clone());
        let ammo = self.ammo.get(&*fresh.name).copied();
        self.item = Some(fresh);
        self.side = self.asked.as_ref().map_or(0, |a| a.side);
        if !self.retired.is_empty() {
            if !self.silent {
                sound.mute_all();
            }
            self.retired.clear();
        }
        self.put_out();
        self.fx.forget();
        if let Some(i) = &self.item {
            for p in [Some(&i.base), i.skin.as_ref(), i.other.as_ref()]
                .into_iter()
                .flatten()
            {
                self.fx.prepare(&p.fx(), &p.coat);
            }
        }
        self.unseen = 0;
        if only {
            self.start_action(self.drawing());
            self.lower();
            self.remaining = 0;
        } else {
            self.zero();
            if let Some((bullets, reserve)) = ammo {
                self.bullets = bullets;
                self.reserve = reserve;
            }
        }
        Received::Swapped
    }

    /// Stops aiming at once.
    fn lower(&mut self) {
        self.aim = 0.0;
        self.view = 0.0;
        self.way = SightWay::default();
        self.wanted = 0;
    }

    pub fn reset(&mut self) {
        self.ammo.clear();
        self.zero();
    }

    /// It is not drawn: what the shots left does not wait.
    pub fn unseen(&mut self) {
        self.flights.clear();
        self.asked_fx.clear();
        self.eject.clear();
    }

    /// Lets go of everything that was loaded.
    pub fn forget_all(&mut self) {
        if self.reading.is_some() {
            return;
        }
        self.put_out();
        self.fx.forget();
        self.item = None;
        self.stored.clear();
        // another one may be born in the place of one already released
        self.seen_of = 0;
        self.of_others = 0;
    }

    pub(super) fn quiet(&mut self, sound: &mut dyn Speaker) {
        for (e, _) in self.sounding.drain(..) {
            sound.stop(&e);
        }
        for e in self.attached.drain(..).chain(self.tails.drain(..)) {
            sound.stop(&e);
        }
    }

    pub(super) fn leave_tail(&mut self, sound: &mut dyn Speaker, e: Arc<SoundEvent>) {
        sound.stop_loops(&e);
        if !self.tails.iter().any(|t| Arc::ptr_eq(t, &e)) {
            self.tails.push(e);
        }
    }

    /// Leaves the hand: stops aiming, forgets the burst and silences what its actions were playing.
    pub fn store(&mut self, sound: &mut dyn Speaker) {
        if self.item.is_none() {
            return;
        }
        self.quiet(sound);
        self.away = true;
        self.draw = Draw::Normal;
        self.lower();
        self.remaining = 0;
        self.opens = false;
        self.t_shot = 99.0;
        self.t_arm_shot = 99.0;
        self.forget_burst();
        self.cut(true);
    }

    fn forget_burst(&mut self) {
        self.seed = self.seed.wrapping_add(1);
        self.recoil.reset(self.seed);
    }

    pub(super) fn seed(&self) -> u32 {
        self.seed
    }

    /// Pulls out the one already loaded. `Instant`: the short draw of a weapon that comes back by itself; it also counts for one that is
    /// still being read.
    pub fn unholster(&mut self, draw: Draw) {
        self.draw = draw;
        if self.item.is_some() && !(draw != Draw::Normal && self.leaving) {
            self.swing = None;
            self.next = 0;
            self.t_swing = 0.0;
            self.knife_wait = 0.0;
            self.away = false;
            self.put_out();
            self.start_action(self.drawing());
        }
    }

    /// One frame out of the hand. The game keeps the moment of the next shot as an instant (FiringStateComponent, CanFire), and the scope
    /// that waits for it too: the bolt of the Operator goes on through a dash instead of standing still until it ends.
    pub fn rest(&mut self, dt: f32) {
        self.wait = (self.wait - dt).max(0.0);
        self.closes = (self.closes - dt).max(0.0);
    }

    /// The game ends every effect of an equippable that leaves the hand, and the permanent ones are born again when it is drawn. Here they
    /// stood still while the weapon was away and went on, over the new equip, from where they were.
    pub(super) fn put_out(&mut self) {
        self.fx.clear();
        self.asked_fx.clear();
        self.action_fx = "";
        self.lives_fx.clear();
        self.new_fx = true;
        if let Some(s) = self.skin() {
            s.fx().rested = true;
        }
    }

    fn zero(&mut self) {
        let Some(i) = &self.item else { return };
        self.bullets = i.num().magazine;
        self.reserve = i.num().reserve;
        self.shots = 0;
        self.marks.clear();
        self.next_mark = 0;
        self.t_shot = 99.0;
        self.t_arm_shot = 99.0;
        for t in [
            &mut self.wait,
            &mut self.request,
            &mut self.alt_request,
            &mut self.closes,
            &mut self.hot,
        ] {
            *t = 0.0;
        }
        self.remaining = 0;
        self.lower();
        self.level = 0;
        self.opens = false;
        self.t_sight = 99.0;
        self.forget_burst();
        self.fresh_spring = true;
        if let Some(s) = self.skin() {
            let mut fx = s.fx();
            fx.zero();
            fx.roll_paint(self.now());
        }
        self.start_action(self.drawing());
    }

    pub fn clear_kills(&mut self) {
        self.game.total = 0;
        self.game.in_round = 0;
        if let Some(s) = self.skin() {
            s.fx().zero();
        }
    }

    pub(super) fn skin(&self) -> Option<&Arc<Package>> {
        self.item.as_ref()?.skin.as_ref()
    }

    /// Name of the color in use; empty: common weapon.
    pub fn skin_color(&self) -> String {
        let Some(i) = self.item.as_ref().filter(|i| i.skin.is_some()) else {
            return String::new();
        };
        let mut s = i
            .path
            .file_stem()
            .map_or(String::new(), |s| s.to_string_lossy().into_owned());
        // "Name~2": another look of the same skin
        if let Some((k, '~')) = s.char_indices().rev().nth(1)
            && k > 0
        {
            s.truncate(k);
        }
        s
    }

    /// Bullet by bullet reload: the clip has an intro, a segment that repeats for each bullet and an outro.
    pub(super) fn time(&self, a: &Anim) -> f32 {
        let r = *self.reload();
        if !self.reloading() || !r.per_bullet {
            return self.t_action;
        }
        let part = |n: &str, lacking: f32| a.parts.get(n).copied().unwrap_or(lacking);
        let ini = part("Reload_Loop", a.dur * 0.11);
        let end = part("Reload_Exit", a.dur * 0.33);
        match self.phase {
            0 => ini * (self.t_action / r.intro.max(1e-3)).min(1.0),
            1 => ini + (end - ini) * (self.t_action / r.duration).min(1.0),
            _ => end + self.t_action,
        }
    }

    /// The knife hit something: heats up what the skin heats up.
    pub fn struck(&mut self) {
        if let Some(s) = self.skin() {
            s.fx().t_hit = 0.0;
        }
    }

    /// Event the knife plays where it hits.
    pub fn hit_sound(&self) -> Option<&Arc<SoundEvent>> {
        let i = self.item.as_ref()?;
        [i.skin.as_ref(), Some(&i.base)]
            .into_iter()
            .flatten()
            .flat_map(|p| &p.of_effect)
            .find(|s| s.action == names::HIT_SOUND)
            .map(|s| &s.sound)
    }

    // Queries.

    pub fn is_ready(&self) -> bool {
        self.item.is_some()
    }

    pub fn name(&self) -> &str {
        self.item.as_ref().map_or("", |i| &i.name)
    }

    /// 0 released, 1 aiming.
    pub fn aiming(&self) -> f32 {
        self.aim
    }

    /// Of the weapon in hand; the defaults without one.
    pub fn num(&self) -> &WeaponStats {
        self.item
            .as_ref()
            .map_or(&**self.recoil.stats(), |i| i.num())
    }

    /// How much of the zoom is already in: in scopes the image only zooms in the final part of the opening.
    pub fn openness(&self) -> f32 {
        let from = self
            .item
            .as_ref()
            .filter(|i| i.lens().is_some())
            .and_then(|i| find_weapon(&i.name))
            .map_or(0.0, |i| i.zoom_of);
        clamp((self.aim - from) / (1.0 - from), 0.0, 1.0)
    }

    pub fn zoom(&self) -> f32 {
        match &self.item {
            Some(i) if !i.num().zoom.is_empty() => {
                1.0 + (i.num().zoom[self.level].magnification - 1.0) * self.openness()
            }
            _ => 1.0,
        }
    }

    /// The weapon vanishes and the scope border stays.
    pub fn scope(&self) -> bool {
        let Some(i) = &self.item else { return false };
        !i.num().zoom.is_empty()
            && self.aim > 0.0
            && i.lens().is_some()
            && self.aim >= find_weapon(&i.name).map_or(1.0, |i| i.lens_at)
    }

    /// On the others the crosshair stays, as in the game.
    pub fn has_scope(&self) -> bool {
        self.item.as_ref().is_some_and(|i| i.lens().is_some())
    }

    pub fn speed(&self) -> f32 {
        let Some(i) = &self.item else { return 0.8 };
        let aims = if self.aim > 0.0 { 1.0 } else { 0.0 };
        i.num().speed * (1.0 + (i.num().zoom_speed - 1.0) * aims)
    }

    pub fn camera(&self) -> Deviation {
        self.recoil.camera()
    }

    pub fn aim_error(&self) -> AimError {
        let Some(i) = &self.item else {
            return AimError::default();
        };
        let e = self.recoil.errors(&self.state, false);
        AimError {
            shot: e[0],
            movement: e[1],
            minimum: self.recoil.still_error(&self.state),
            since_shot: self.t_shot,
            fire_rate: i.num().shot.fire_rate,
        }
    }

    /// While aiming, the crosshair follows the recoil (AdsCrosshairFollows).
    pub fn beyond_camera(&self) -> Deviation {
        if self.item.is_some() {
            self.recoil.weapon(self.aim)
        } else {
            Deviation::default()
        }
    }

    pub fn crosshair_opacity(&self) -> f32 {
        self.recoil.crosshair_opacity()
    }

    pub fn reflection(&self) -> Option<&TextureView> {
        self.item.as_ref()?.base.reflection.as_ref()
    }

    /// The skin says its own lines on a kill.
    pub fn speaks(&self) -> bool {
        self.skin().is_some_and(|s| !s.voice.is_empty())
    }

    pub fn has_variants(&self) -> bool {
        self.skin().is_some_and(|s| s.fx().varies())
    }

    pub(super) fn reload(&self) -> &Reload {
        if self.action == names::RELOAD_EMPTY {
            &self.num().empty
        } else {
            &self.num().reload
        }
    }

    pub fn reloading(&self) -> bool {
        self.action.starts_with(names::RELOAD)
    }

    pub fn equipping(&self) -> bool {
        self.action == names::EQUIP || self.action == names::FAST_EQUIP
    }

    /// The draw that comes next.
    pub fn drawing(&self) -> &'static str {
        if self.draw != Draw::Normal && self.anim(names::FAST_EQUIP, 0).is_some() {
            names::FAST_EQUIP
        } else {
            names::EQUIP
        }
    }

    pub(super) fn next_draw(&mut self) -> &mut Draw {
        &mut self.draw
    }

    /// The firing state lasts the whole interval of the weapon: with a fixed time, the effects of the slow ones left it and came back
    /// between two shots.
    pub fn firing(&self) -> bool {
        let n = self.num();
        let rate = if self.shot_anim == names::SHOOT_ALT && n.alt.exists {
            n.alt.fire_rate
        } else {
            n.shot.fire_rate
        };
        self.t_shot < (1.0 / rate.max(0.5)).max(0.12)
    }

    pub fn current_action(&self) -> &'static str {
        self.action
    }

    /// Since the action began; 99 without one.
    pub fn action_time(&self) -> f32 {
        if self.action.is_empty() {
            99.0
        } else {
            self.t_action
        }
    }

    /// Starts an action by its name.
    pub fn act(&mut self, action: &'static str) {
        self.start_action(action);
    }

    pub fn effects_list(&self) -> String {
        self.fx.list() + &self.flying.list()
    }

    pub fn live_effects(&self) -> usize {
        self.fx.count()
    }

    pub fn live_particles(&self) -> usize {
        self.fx.particles()
    }

    /// How many of its materials are drawn with the game's own programs: of the common weapon, then of the skin.
    pub fn paints(&self) -> Vec<(usize, usize)> {
        let Some(i) = &self.item else {
            return Vec::new();
        };
        [Some(&i.base), i.skin.as_ref()]
            .into_iter()
            .flatten()
            .map(|p| (p.coat.pin.iter().flatten().count(), p.coat.pin.len()))
            .collect()
    }

    /// Last swap: time until it was ready.
    pub fn read_time(&self) -> Duration {
        self.read_time
    }
}

fn same_item(a: &Item, b: &Item) -> bool {
    a.name == b.name && a.path == b.path && Arc::ptr_eq(&a.base, &b.base)
}

//! The editor of drills, inside the map: the player flies, points at the floor and clicks. The bots marked are there, with their
//! weapons, and the marks around them say where they look and where they come out. Every change is saved at once.
mod view;

use crate::bots::{BotGun, capsule_radius};
use crate::drills::attack::Rehearsal;
use crate::drills::plan::{DrillPlan, DrillSpot, OpenWay};
use crate::drills::walker::{blocked_at, watched};
use crate::maps::file::Portal;
use crate::math::{Vec3, dot, length, up, vec3};
use crate::physics::collision::World;
use crate::settings::keys::{KEYS, WHEEL_DOWN, WHEEL_UP};
use crate::spike::{BombSite, SpikeSpot};
use std::path::PathBuf;
use std::sync::Arc;
pub use view::FlyKeys;

const FAR: f32 = 20000.0;
/// cm, of the mark of a bot.
const RING: f32 = 46.0;
const LEFT: i32 = 1;
const RIGHT: i32 = 2;
const DELETE: i32 = 0x2E;

fn flat(a: Vec3, b: Vec3) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}
fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.y - from.y).atan2(to.x - from.x)
}

/// What the player does in a frame.
pub struct Flight<'a> {
    pub dt: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub forward: f32,
    pub side: f32,
    pub up: f32,
    pub fast: bool,
    /// By the code of each key.
    pub down: &'a [bool; KEYS as usize],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Drag {
    #[default]
    None,
    New,
    Move,
    Look,
    /// A point of the path of the one chosen.
    Step,
}

#[derive(Clone, Copy, Debug, Default)]
struct Aim {
    found: bool,
    fits: bool,
    /// Only crouched.
    low: bool,
    at: Vec3,
    ground: Vec3,
    spot: Option<usize>,
}

/// Whether a path can be walked.
#[derive(Clone, Default)]
struct Checked {
    /// When it was walked.
    spot: DrillSpot,
    start: Vec3,
    blocked: Option<usize>,
}

pub struct DrillEditor {
    pub plan: DrillPlan,
    portals: Arc<Vec<Portal>>,
    file: PathBuf,
    pub rehearsal: Rehearsal,
    pub eye: Vec3,
    /// Could not save.
    failed: bool,
    /// Of this map, once they are known.
    pub sites: Option<Vec<BombSite>>,
    /// Why the spike was not planted there.
    refused: &'static str,
    since_refused: f32,
    aim: Aim,
    selected: Option<usize>,
    step: usize,
    drag: Drag,
    /// This drag already changed something.
    moved: bool,
    grabbed: Vec3,
    speed: Vec3,
    past: Vec<DrillPlan>,
    was_down: [bool; KEYS as usize],
    /// Of each mark: 1 in sight, less behind something.
    shown: Vec<f32>,
    in_sight: Vec<bool>,
    next: usize,
    paths: Vec<Checked>,
}

impl DrillEditor {
    pub fn new(plan: DrillPlan, file: PathBuf, eye: Vec3, portals: Arc<Vec<Portal>>) -> Self {
        Self {
            rehearsal: Rehearsal::new(plan.spots.clone(), plan.defense),
            plan,
            portals,
            file,
            eye,
            failed: false,
            sites: None,
            refused: "",
            since_refused: 9.0,
            aim: Aim::default(),
            selected: None,
            step: 0,
            drag: Drag::None,
            moved: false,
            grabbed: Vec3::default(),
            speed: Vec3::default(),
            past: Vec::new(),
            was_down: [false; KEYS as usize],
            shown: Vec::new(),
            in_sight: Vec::new(),
            next: 0,
            paths: Vec::new(),
        }
    }

    /// Coming back from a menu: what is held does not count.
    pub fn release(&mut self) {
        self.was_down.fill(true);
        self.drag = Drag::None;
    }

    pub fn save(&mut self) {
        self.failed = self.plan.save(&self.file).is_err();
    }

    fn on_site(&self, ground: Vec3) -> bool {
        (self.sites.iter().flatten()).any(|s| s.holds(ground))
    }

    fn chosen(&self) -> Option<&DrillSpot> {
        self.plan.spots.get(self.selected?)
    }

    fn chosen_mut(&mut self) -> Option<&mut DrillSpot> {
        self.plan.spots.get_mut(self.selected?)
    }

    /// The floor under what is pointed at. Against a wall, the floor next to it.
    fn look(&self, dir: Vec3, world: &World) -> Aim {
        let mut a = Aim::default();
        let hit = world.raycast(self.eye, self.eye + dir * FAR, false);
        let until = if hit.found { hit.t * FAR } else { FAR };
        let mut nearest = until + 60.0;
        for (i, s) in self.plan.spots.iter().enumerate() {
            let tall = if s.crouched { 125.0 } else { 165.0 };
            let (low, high) = (s.pos + up(30.0), s.pos + up(tall));
            let t = capsule_radius(self.eye, dir, low, high, 34.0);
            if let Some(t) = t.filter(|t| *t < nearest) {
                nearest = t;
                a.spot = Some(i);
            }
        }
        if !hit.found {
            return a;
        }
        a.at = self.eye + dir * until;
        let n = if dot(hit.n, dir) > 0.0 {
            hit.n * -1.0
        } else {
            hit.n
        };
        let mut p = a.at;
        if n.z < 0.7 {
            p = p + vec3(n.x, n.y, 0.0) * 46.0;
        }
        for _ in 0..5 {
            let floor = world.raycast(p + up(30.0), p - up(1500.0), true);
            if !floor.found {
                return a;
            }
            a.found = true;
            a.ground = vec3(p.x, p.y, p.z + 30.0 - 1530.0 * floor.t);
            // what is lower than a step does not count
            let feet = a.ground + up(46.0);
            let c = world.deeper(feet, 42.0, 150.0);
            if c.background <= 1.0 {
                a.fits = true;
                return a;
            }
            if world.deeper(feet, 42.0, 110.0).background <= 1.0 {
                (a.fits, a.low) = (true, true);
                return a;
            }
            p = a.ground + vec3(c.n.x, c.n.y, 0.0) * (c.background + 1.0);
        }
        a
    }

    /// Of the path of the one chosen.
    fn step_at(&self, ground: Vec3) -> Option<usize> {
        let s = self.chosen().filter(|_| self.plan.defense)?;
        (s.path.iter()).position(|p| length(*p - ground) < RING * 1.3)
    }

    /// Whether each path can be walked: one of those that changed per frame.
    fn check_paths(&mut self, world: &World) {
        let (n, start) = (self.plan.spots.len(), self.plan.start);
        self.paths.resize_with(n, Checked::default);
        self.rehearsal.watched.resize(n, Default::default());
        for (i, c) in self.paths.iter_mut().enumerate() {
            let (s, q) = (&self.plan.spots[i], &c.spot);
            let walked = s.pos == q.pos && s.way == q.way && s.path == q.path;
            if walked && s.yaw == q.yaw && start == c.start {
                continue;
            }
            self.rehearsal.watched[i] = watched(s, start, world);
            if !walked {
                c.blocked = blocked_at(s, world, &self.portals);
            }
            c.spot = s.clone();
            c.start = start;
            return;
        }
    }

    /// Before a change.
    fn remember(&mut self) {
        const MOST: usize = 200;
        self.past.push(self.plan.clone());
        if self.past.len() > MOST {
            self.past.remove(0);
        }
    }

    fn undo(&mut self) {
        let Some(p) = self.past.pop() else { return };
        let plan = &mut self.plan;
        (plan.spots, plan.start, plan.spike, plan.yaw) = (p.spots, p.start, p.spike, p.yaw);
        if self.chosen().is_none() {
            self.selected = None;
        }
        self.save();
    }

    fn refuse(&mut self, why: &'static str) {
        (self.refused, self.since_refused) = (why, 0.0);
    }

    fn change(&mut self, what: impl FnOnce(&mut DrillPlan)) {
        self.remember();
        what(&mut self.plan);
        self.save();
    }

    fn change_spot(&mut self, what: impl FnOnce(&mut DrillSpot)) {
        self.remember();
        if let Some(s) = self.chosen_mut() {
            what(s);
        }
        self.save();
    }

    pub fn update(&mut self, f: &Flight, world: &World) {
        self.since_refused += f.dt;
        let ((sy, cy), (sp, cp)) = (f.yaw.sin_cos(), f.pitch.sin_cos());
        let dir = vec3(cy * cp, sy * cp, sp);
        let right = vec3(-sy, cy, 0.0);
        let mut wish = dir * f.forward + right * f.side + up(f.up);
        let n = length(wish);
        if n > 1.0 {
            wish = wish * (1.0 / n);
        }
        let fast = if f.fast { 2600.0 } else { 1000.0 };
        let follows = 1.0 - (-f.dt * 12.0).exp();
        self.speed = self.speed + (wish * fast - self.speed) * follows;
        self.eye = self.eye + self.speed * f.dt;

        let was = std::mem::replace(&mut self.was_down, *f.down);
        let down = |k: i32| f.down[k as usize];
        let pressed = |k: i32| down(k) && !was[k as usize];
        let letter = |c: u8| pressed(i32::from(c));
        self.aim = self.look(dir, world);

        if letter(b'F') {
            self.rehearsal.playing = !self.rehearsal.playing;
        }
        if letter(b'Z') && self.drag == Drag::None {
            self.undo();
        }
        if pressed(LEFT) && self.drag == Drag::None {
            self.take();
        }
        if pressed(RIGHT) && self.drag == Drag::None && self.chosen().is_some() && self.aim.found {
            self.remember();
            self.drag = Drag::Look;
        }
        self.pull(down(LEFT), down(RIGHT));
        let held = match self.drag {
            Drag::None => true,
            Drag::Look => down(RIGHT),
            _ => down(LEFT),
        };
        if !held {
            if !matches!(self.drag, Drag::Move | Drag::Step) || self.moved {
                self.save();
            }
            self.drag = Drag::None;
        }
        if self.drag == Drag::None {
            if self.chosen().is_some() {
                self.change_chosen(&pressed, world);
            }
            if letter(b'G') && self.aim.found {
                self.plant(f.yaw);
            }
            if letter(b'P') && self.aim.fits && !self.aim.low {
                let ground = self.aim.ground;
                self.change(|p| (p.start, p.yaw) = (ground, f.yaw));
            }
            if self.plan.defense {
                self.check_paths(world);
            }
        }
        if self.rehearsal.spots != self.plan.spots {
            self.rehearsal.spots.clone_from(&self.plan.spots);
        }
        self.see_marks(f.dt, world);
    }

    /// The click: a bot, a step of its path, or a new bot.
    fn take(&mut self) {
        self.moved = false;
        let a = self.aim;
        let step = if a.found {
            self.step_at(a.ground)
        } else {
            None
        };
        if a.spot.is_some() {
            self.selected = a.spot;
            self.grabbed = a.ground;
            self.drag = Drag::Move;
        } else if let Some(k) = step {
            self.step = k;
            self.grabbed = a.ground;
            self.drag = Drag::Step;
        } else if a.fits && self.plan.spots.len() < DrillPlan::MOST_SPOTS {
            self.remember();
            // looks at who puts it there, with the weapon of the last one
            let like = self.chosen().or(self.plan.spots.last());
            let mut s = DrillSpot {
                pos: a.ground,
                yaw: yaw_to(a.ground, self.eye),
                crouched: a.low,
                ..Default::default()
            };
            s.gun = like.map_or(s.gun, |l| l.gun);
            self.plan.spots.push(s);
            self.selected = Some(self.plan.spots.len() - 1);
            self.drag = Drag::New;
        } else {
            self.selected = None;
        }
    }

    /// What is being dragged follows the mouse.
    fn pull(&mut self, left: bool, right: bool) {
        /// cm from where the button went down.
        const TURNS: f32 = 70.0;
        const MOVES: f32 = 35.0;
        let (a, grabbed, step) = (self.aim, self.grabbed, self.step);
        let begins = |most: f32| self.moved || flat(a.ground, grabbed) > most;
        let moves = match self.drag {
            Drag::Move => left && a.fits && begins(MOVES),
            Drag::Step => left && a.fits && !a.low && begins(10.0),
            _ => false,
        };
        if moves && self.chosen().is_some() && !std::mem::replace(&mut self.moved, true) {
            self.remember();
        }
        let drag = self.drag;
        let Some(s) = self.chosen_mut() else { return };
        match drag {
            Drag::New if left && a.found && flat(a.at, s.pos) > TURNS => {
                s.yaw = yaw_to(s.pos, a.at);
            }
            Drag::Look if right && a.found && flat(a.at, s.looks_from()) > 20.0 => {
                s.yaw = yaw_to(s.looks_from(), a.at);
            }
            Drag::Move if moves => {
                s.pos = a.ground;
                s.crouched |= a.low;
            }
            Drag::Step if moves => s.path[step] = a.ground,
            _ => {}
        }
    }

    /// The keys that change the bot chosen.
    fn change_chosen(&mut self, pressed: &dyn Fn(i32) -> bool, world: &World) {
        let (a, defense) = (self.aim, self.plan.defense);
        let letter = |c: u8| pressed(i32::from(c));
        let turns = i32::from(pressed(WHEEL_UP)) - i32::from(pressed(WHEEL_DOWN));
        if turns != 0 {
            // any weapon, which is -1, and each of them
            let n = BotGun::all().len() as i32 + 1;
            self.change_spot(|s| s.gun = (s.gun + 1 + turns + n) % n - 1);
        }
        if letter(b'C') {
            self.change_spot(|s| s.crouched = !s.crouched);
        }
        let goes = |s: &DrillSpot| s.opens.is_some() || !s.path.is_empty();
        if letter(b'Q') && self.chosen().is_some_and(goes) {
            let n = OpenWay::ALL.len() - usize::from(defense);
            self.change_spot(|s| s.way = OpenWay::ALL[(s.way as usize + 1) % n]);
        }
        if letter(b'E')
            && let Some(s) = self.chosen()
        {
            let (from, steps, at) = (s.looks_from(), s.path.len(), s.pos);
            let (opens, start) = (s.opens.is_some(), self.plan.start);
            let on_it = a.spot == self.selected;
            if defense {
                // on a point of the path, takes it out; anywhere else, one more
                let step = if a.found {
                    self.step_at(a.ground)
                } else {
                    None
                };
                if let Some(k) = step {
                    self.change_spot(|s| {
                        s.path.remove(k);
                    });
                } else if a.fits
                    && !a.low
                    && flat(a.ground, from) > 45.0
                    && steps < DrillPlan::MOST_STEPS
                {
                    // to where the player holds, if it can be seen from there
                    let eyes = up(165.0);
                    let hidden = world.raycast(a.ground + eyes, start + eyes, false).found;
                    self.change_spot(|s| {
                        s.path.push(a.ground);
                        s.yaw = if hidden {
                            yaw_to(from, a.ground)
                        } else {
                            yaw_to(a.ground, start)
                        };
                    });
                }
            } else if !on_it && a.fits && flat(a.ground, at) > 45.0 {
                self.change_spot(|s| s.opens = Some(a.ground));
            } else if opens && (on_it || a.found) {
                self.change_spot(|s| s.opens = None);
            }
        }
        if (letter(b'X') || pressed(DELETE))
            && let Some(k) = self.selected
        {
            self.change(|p| drop(p.spots.remove(k)));
            self.selected = None;
        }
    }

    fn plant(&mut self, yaw: f32) {
        const ON_IT: f32 = 60.0;
        let a = self.aim;
        let spike = self.plan.spike;
        if spike.is_some_and(|s| flat(a.ground, s.pos) < ON_IT) {
            return self.change(|p| p.spike = None);
        }
        let why = match &self.sites {
            None => "STILL READING THE BOMB SITES",
            Some(s) if s.is_empty() => "THIS MAP HAS NO BOMB SITE",
            _ if !self.on_site(a.ground) => "THE CHARGE ONLY GOES ON A BOMB SITE",
            _ if !a.fits => "NO ROOM TO PLANT IT THERE",
            _ => {
                let new = SpikeSpot {
                    pos: a.ground,
                    yaw,
                    seconds: spike.unwrap_or_default().seconds,
                };
                return self.change(|p| p.spike = Some(new));
            }
        };
        self.refuse(why);
    }

    /// Whether each mark is behind something: a few searches per frame. The start of the player is the last one.
    fn see_marks(&mut self, dt: f32, world: &World) {
        let marks = self.plan.spots.len() + 1;
        self.shown.resize(marks, 1.0);
        self.in_sight.resize(marks, true);
        for _ in 0..3 {
            self.next = (self.next + 1) % marks;
            let spot = self.plan.spots.get(self.next);
            let at = spot.map_or(self.plan.start, |s| s.pos) + up(60.0);
            self.in_sight[self.next] = !world.raycast(self.eye, at, false).found;
        }
        let goes = 1.0 - (-dt * 10.0).exp();
        for (v, sees) in self.shown.iter_mut().zip(&self.in_sight) {
            *v += (if *sees { 1.0 } else { 0.3 } - *v) * goes;
        }
    }
}

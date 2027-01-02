//! The doors, the glass and the plates of a map: what opens or turns with a switch, what falls when something else breaks, and what breaks. Each round starts with the doors open, as in
//! the game. Only rules and collision: whoever draws and plays reads the places and the news.
use crate::maps::file::{Part, Switch};
use crate::math::*;
use crate::physics::collision::World;
use crate::physics::rope::TurnedZone;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Starts,
    Arrives,
    Breaks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct News {
    pub what: What,
    pub part: usize,
    pub opening: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartState {
    /// 0 closed, 1 open.
    pub open: f32,
    pub life: f32,
    /// Seconds until the switch works.
    pub wait: f32,
    /// Of the switch, from 0 to 1.
    pub lever: f32,
    pub opening: bool,
    pub gone: bool,
    pub pulled: bool,
    /// Something thrown is there.
    pub passed: bool,
    /// Of a door that opens by itself: seconds with nobody near, and until it may open.
    pub alone: f32,
    pub rest: f32,
    /// Of a door that turns: where its last turn started, radians.
    pub turned: f32,
}

/// Somebody who stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub feet: Vec3,
    pub radius: f32,
    pub height: f32,
    /// In the air.
    pub falls: bool,
}

/// Of the box of a switch.
const OWN_SIZE: f32 = 35.0;
const ROOM: f32 = 6.0;

#[derive(Clone, Default)]
pub struct MapParts {
    parts: Arc<Vec<Part>>,
    states: Vec<PartState>,
    news: Vec<News>,
    crushed: Vec<usize>,
}

fn moves(p: &Part) -> bool {
    p.turns != 0.0 || dot(p.opens, p.opens) > 0.0
}

impl MapParts {
    /// `world`: of the map they are from, here and everywhere else.
    pub fn new(parts: Arc<Vec<Part>>, world: &mut World) -> Self {
        let mut all = Self {
            parts,
            ..Default::default()
        };
        all.reset(world);
        all
    }

    pub fn reset(&mut self, world: &mut World) {
        self.news.clear();
        self.crushed.clear();
        self.states = self
            .parts
            .iter()
            .map(|p| PartState {
                open: if p.by_itself.is_some() { 0.0 } else { 1.0 },
                life: p.life,
                wait: 0.0,
                lever: 0.0,
                opening: p.by_itself.is_none(),
                gone: false,
                pulled: false,
                passed: false,
                alone: 0.0,
                rest: 0.0,
                turned: -p.turns, // a turn that is over
            })
            .collect();
        for k in 0..self.states.len() {
            self.place(k, world);
        }
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }
    pub fn states(&self) -> &[PartState] {
        &self.states
    }
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// Of the ones given to `step`, who was under what fell.
    pub fn take_crushed(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.crushed)
    }

    fn place(&self, k: usize, world: &mut World) {
        let (by, turn) = (self.moved(k), self.angle(k));
        world.move_part(k as i32, by, self.states[k].gone, turn);
    }

    /// Of its movement.
    fn done(&self, part: usize) -> f32 {
        let (way, open) = (&self.parts[part].way, self.states[part].open);
        if way.len() < 2 {
            return open;
        }
        let at = open * (way.len() - 1) as f32;
        let k = (at as usize).min(way.len() - 2);
        way[k] + (way[k + 1] - way[k]) * (at - k as f32)
    }

    /// Radians, from where it is in the file. Drawbridge: the turn that closes it goes on the same way as the one that opened it.
    pub fn angle(&self, part: usize) -> f32 {
        let turns = self.parts[part].turns;
        if turns == 0.0 {
            return 0.0;
        }
        self.states[part].turned + turns * self.done(part)
    }

    pub fn is_turning(&self, part: usize) -> bool {
        self.parts[part].turns != 0.0 && self.states[part].open < 1.0
    }

    /// From closed.
    pub fn moved(&self, part: usize) -> Vec3 {
        let (p, s) = (&self.parts[part], &self.states[part]);
        let Some(b) = p.by_itself.filter(|b| b.curve > 0.0) else {
            return p.opens * self.done(part);
        };
        let time = if s.opening { p.open_time } else { p.close_time };
        let k = (s.open * time / b.curve).min(1.0); // CurveFloat_TimedDoorEvac
        p.opens * (k * k * (3.0 - 2.0 * k))
    }

    /// From 0 to 1.
    pub fn life(&self, part: usize) -> f32 {
        let (whole, s) = (self.parts[part].life, &self.states[part]);
        if whole > 0.0 && !s.gone {
            clamp(s.life / whole, 0.0, 1.0)
        } else {
            0.0
        }
    }

    /// TimedDoorEvac
    fn watch(&mut self, k: usize, dt: f32, alive: &[Body]) {
        let parts = self.parts.clone();
        let Some(b) = &parts[k].by_itself else {
            return;
        };
        let any_in = |z: &TurnedZone| alive.iter().any(|b| z.touches(b.feet, b.radius, b.height));
        let s = &mut self.states[k];
        s.rest = (s.rest - dt).max(0.0);
        let close = any_in(&b.watched) | std::mem::take(&mut s.passed);
        s.alone = if close { 0.0 } else { s.alone + dt };
        let turn = if !s.opening {
            (close && s.rest <= 0.0) || (s.open > 0.0 && any_in(&b.doorway))
        } else if s.alone >= b.stays {
            let free = !any_in(&b.doorway);
            if !free {
                s.alone = 0.0;
            }
            free
        } else {
            false
        };
        if !turn {
            return;
        }
        s.opening = !s.opening;
        if s.opening {
            s.alone = 0.0;
        } else {
            s.rest = b.rests;
        }
        let opening = s.opening;
        self.tell(What::Starts, k, opening);
    }

    fn tell(&mut self, what: What, part: usize, opening: bool) {
        self.news.push(News {
            what,
            part,
            opening,
        });
    }

    /// DescentBox_v5: whoever touches a box as wide as what falls, a little inside its faces, and that starts at its lower side. Whoever is
    /// in the air is safe until it arrives; then the box is thinner, and nobody is.
    fn crush(&mut self, k: usize, alive: &[Body]) {
        let arrived = self.states[k].open <= 0.0;
        let (by, b) = (self.moved(k), &self.parts[k].bounds);
        let inside = if arrived { 20.0 } else { 1.0 };
        let (x, y) = if b.max.x - b.min.x < b.max.y - b.min.y {
            (inside, -10.0)
        } else {
            (-10.0, inside)
        };
        let (min, max) = (b.min + by + vec3(x, y, 0.0), b.max + by - vec3(x, y, 0.0));
        for (i, q) in alive.iter().enumerate() {
            let f = q.feet;
            // a box thinner than that is nowhere
            let dx = f.x - f.x.max(min.x).min(max.x);
            let dy = f.y - f.y.max(min.y).min(max.y);
            if dx * dx + dy * dy < q.radius * q.radius
                && f.z < max.z
                && f.z + q.height > min.z
                && (arrived || !q.falls)
            {
                self.crushed.push(i);
            }
        }
    }

    /// What any ability throws, once per step: the doors open for it too, and close on it. Their Trigger counts whatever touches it, not
    /// only people; only people keep them from closing.
    pub fn passes(&mut self, thrown: Vec3) {
        for (s, p) in self.states.iter_mut().zip(self.parts.iter()) {
            if p.by_itself.is_some_and(|b| b.watched.holds(thrown)) {
                s.passed = true;
            }
        }
    }

    /// Of what shows its life. Emissive Mult, written by WindowShield and RespawningWallPlate at each hit: red as the life ends. A whole
    /// door has its own color.
    pub fn glow(&self, part: usize) -> Vec3 {
        let p = &self.parts[part];
        let life = if p.life > 0.0 {
            clamp(self.states[part].life / p.life, 0.0, 1.0)
        } else {
            1.0
        };
        if p.door && life >= 1.0 {
            return vec3(0.0, 1.0, 1.0);
        }
        let k = life.powf(5.0);
        vec3(2.0 - 2.0 * k, 2.0 * k, 1.147_283 * k)
    }

    /// Of the switch: green when it works. Mat_Emissive_GreenGlow and Mat_Emissive_RedGlowB.
    pub fn lamp(&self, part: usize) -> Vec3 {
        let s = &self.states[part];
        if s.gone || s.wait > 0.0 {
            vec3(10.0, 0.871, 0.0)
        } else {
            vec3(0.466, 10.0, 1.08)
        }
    }

    /// Where it is now, with some room.
    pub fn bounds(&self, part: usize) -> Box3 {
        let (room, moved) = (vec3(ROOM, ROOM, ROOM), self.moved(part));
        let b = &self.parts[part].bounds;
        Box3 {
            min: b.min + moved - room,
            max: b.max + moved + room,
        }
    }

    /// The player, and everyone alive, who the doors that open by themselves wait for.
    pub fn step(&mut self, world: &mut World, dt: f32, player: Body, alive: &[Body]) {
        self.crushed.clear();
        let parts = self.parts.clone();
        for (k, p) in parts.iter().enumerate() {
            let s = &mut self.states[k];
            s.wait = (s.wait - dt).max(0.0);
            let lasts = p.switches.first().map_or(0.0, |s| s.lever_time);
            if lasts > 0.0 {
                let way = dt / lasts;
                s.lever = if s.pulled {
                    (s.lever + way).min(1.0)
                } else {
                    (s.lever - way).max(0.0)
                };
            }
            if s.gone {
                continue;
            }
            if p.touch {
                let (life, b) = (s.life, self.bounds(k));
                let is_in = |q: &Body| {
                    q.feet.x + q.radius > b.min.x
                        && q.feet.x - q.radius < b.max.x
                        && q.feet.y + q.radius > b.min.y
                        && q.feet.y - q.radius < b.max.y
                        && q.feet.z + q.height > b.min.z
                        && q.feet.z < b.max.z
                };
                if is_in(&player) || alive.iter().any(is_in) {
                    self.damage(world, k, life);
                }
                continue;
            }
            self.watch(k, dt, alive);
            let s = self.states[k];
            let goal = if s.opening { 1.0 } else { 0.0 };
            if !moves(p) || s.open == goal {
                continue;
            }
            let time = if s.opening { p.open_time } else { p.close_time };
            let way = dt / time.max(0.01);
            let open = if s.opening {
                (s.open + way).min(1.0)
            } else {
                (s.open - way).max(0.0)
            };
            self.states[k].open = open;
            self.place(k, world);
            if p.crushes && !s.opening {
                self.crush(k, alive);
            }
            if open == goal {
                self.tell(What::Arrives, k, s.opening);
            }
        }
    }

    /// The part whose switch is at hand, and which of its switches.
    pub fn at_hand(&self, world: &World, eye: Vec3) -> Option<(usize, usize)> {
        let near = |s: &Switch| {
            let d = s.place - eye;
            let far = dot(d, d);
            if far >= s.reach * s.reach {
                return false;
            }
            // not through a wall; the switch itself may be in the way
            let wall = world.raycast(eye, s.place, false);
            !wall.found || (1.0 - wall.t) * far.sqrt() < OWN_SIZE
        };
        let all = self.parts.iter().zip(&self.states).enumerate();
        all.filter(|(_, (_, s))| !s.gone)
            .find_map(|(k, (p, _))| Some((k, p.switches.iter().position(near)?)))
    }

    pub fn use_switch(&mut self, part: usize) {
        let s = &mut self.states[part];
        if s.gone || s.wait > 0.0 {
            return;
        }
        let p = &self.parts[part];
        if p.turns != 0.0 {
            if s.open < 1.0 {
                return;
            }
            // from half a turn to the one side to half a turn to the other
            s.turned = (s.turned + p.turns + PI).rem_euclid(TAU) - PI;
            s.open = 0.0;
        } else {
            s.opening = !s.opening;
        }
        s.pulled = !s.pulled;
        s.wait = p.wait;
        let opening = s.opening;
        self.tell(What::Starts, part, opening);
    }

    pub fn damage(&mut self, world: &mut World, part: usize, amount: f32) {
        let s = &mut self.states[part];
        if s.gone || amount <= 0.0 || self.parts[part].life <= 0.0 {
            return;
        }
        s.life -= amount;
        if s.life > 0.0 {
            return;
        }
        s.gone = true;
        self.place(part, world);
        self.tell(What::Breaks, part, true);
        for k in 0..self.states.len() {
            if self.parts[k].closed_by == Some(part) && self.states[k].opening {
                self.states[k].opening = false;
                self.tell(What::Starts, k, false);
            }
        }
    }
}

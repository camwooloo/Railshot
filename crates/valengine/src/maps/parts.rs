//! The doors, the glass and the plates of a map: what opens with a switch and what breaks. Each round starts with the doors open, as in
//! the game. Only rules and collision: whoever draws and plays reads the places and the news.
use crate::maps::file::Part;
use crate::math::*;
use crate::physics::collision::World;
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
}

/// UseDistance of the switches (UsableTunings, PC).
const REACH: f32 = 200.0;
/// Of the box of a switch.
const OWN_SIZE: f32 = 35.0;
const ROOM: f32 = 6.0;

#[derive(Clone, Default)]
pub struct MapParts {
    parts: Arc<Vec<Part>>,
    states: Vec<PartState>,
    news: Vec<News>,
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
        self.states = self
            .parts
            .iter()
            .map(|p| PartState {
                open: 1.0,
                life: p.life,
                wait: 0.0,
                lever: 0.0,
                opening: true,
                gone: false,
                pulled: false,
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

    fn place(&self, k: usize, world: &mut World) {
        world.move_part(k as i32, self.up(k), self.states[k].gone);
    }

    pub fn up(&self, part: usize) -> f32 {
        self.parts[part].opens.z * self.states[part].open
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
        let (room, moved) = (vec3(ROOM, ROOM, ROOM), up(self.up(part)));
        let b = &self.parts[part].bounds;
        Box3 {
            min: b.min + moved - room,
            max: b.max + moved + room,
        }
    }

    /// `feet`, `radius` and `height` are those of the player.
    pub fn step(&mut self, world: &mut World, dt: f32, feet: Vec3, radius: f32, height: f32) {
        let parts = self.parts.clone();
        for (k, p) in parts.iter().enumerate() {
            let s = &mut self.states[k];
            s.wait = (s.wait - dt).max(0.0);
            if p.lever_time > 0.0 {
                let way = dt / p.lever_time;
                s.lever = if s.pulled {
                    (s.lever + way).min(1.0)
                } else {
                    (s.lever - way).max(0.0)
                };
            }
            let s = *s;
            if s.gone {
                continue;
            }
            if p.touch {
                let b = self.bounds(k);
                if feet.x + radius > b.min.x
                    && feet.x - radius < b.max.x
                    && feet.y + radius > b.min.y
                    && feet.y - radius < b.max.y
                    && feet.z + height > b.min.z
                    && feet.z < b.max.z
                {
                    self.damage(world, k, s.life);
                }
                continue;
            }
            let goal = if s.opening { 1.0 } else { 0.0 };
            if p.opens.z == 0.0 || s.open == goal {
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
            if open == goal {
                self.news.push(News {
                    what: What::Arrives,
                    part: k,
                });
            }
        }
    }

    /// The part whose switch is at hand.
    pub fn at_hand(&self, world: &World, eye: Vec3) -> Option<usize> {
        (0..self.states.len()).find(|&k| {
            let p = &self.parts[k];
            let d = p.place - eye;
            let far = dot(d, d);
            if !p.has_switch || self.states[k].gone || far >= REACH * REACH {
                return false;
            }
            // not through a wall; the switch itself may be in the way
            let wall = world.raycast(eye, p.place, false);
            !wall.found || (1.0 - wall.t) * far.sqrt() < OWN_SIZE
        })
    }

    pub fn use_switch(&mut self, part: usize) {
        let s = &mut self.states[part];
        if s.gone || s.wait > 0.0 {
            return;
        }
        s.opening = !s.opening;
        s.pulled = !s.pulled;
        s.wait = self.parts[part].wait;
        self.news.push(News {
            what: What::Starts,
            part,
        });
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
        self.news.push(News {
            what: What::Breaks,
            part,
        });
    }
}

//! What a bot does with the things of the map on its way: the portals take it as they take the player, it climbs the ropes, and it opens
//! or breaks the door in front of it. The doors that open by themselves only need it near (`MapParts`).
use crate::maps::file::Portal;
use crate::maps::parts::MapParts;
use crate::maps::portals::Portals;
use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, Player};
use std::sync::Arc;

const RADIUS: f32 = 42.0;
const CHEST: f32 = 100.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Did {
    /// The portal that took it: it is already on the other side.
    pub took: Option<usize>,
    /// On a rope, or waiting for a door: it is not stuck.
    pub busy: bool,
    /// To `at`, where the switch of the door is.
    pub walks: bool,
    /// The part it has to shoot, at `at`.
    pub breaks: Option<i32>,
    pub at: Vec3,
}

impl Did {
    const WAITS: Did = Did {
        took: None,
        busy: true,
        walks: false,
        breaks: None,
        at: vec3(0.0, 0.0, 0.0),
    };
}

#[derive(Clone, Debug, Default)]
struct User {
    portals: Portals,
    step: u32,
    last: Did,
    /// The part whose switch it walks to, and for how long, in seconds.
    seeks: Option<usize>,
    sought: f32,
    /// Where it gets off the rope, and the last place it got to on it.
    leaves: Vec3,
    hangs_at: Vec3,
    /// For how long it is at `hangs_at`.
    hangs: f32,
    /// Seconds until it takes another.
    no_rope: f32,
}

#[derive(Clone, Debug, Default)]
pub struct MapUse {
    pub portals: Arc<Vec<Portal>>,
    users: Vec<User>,
}

fn middle_of(feet: Vec3, height: f32) -> Vec3 {
    feet + up(height / 2.0)
}

impl MapUse {
    pub fn new(portals: Arc<Vec<Portal>>) -> Self {
        Self {
            portals,
            users: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.users.clear();
    }

    pub fn appeared(&mut self, who: usize) {
        if who >= self.users.len() {
            self.users.resize_with(who + 1, User::default);
        }
        self.users[who] = User {
            portals: Portals::new(self.portals.clone()),
            ..Default::default()
        };
    }

    /// Once per step of each one, before its movement, which it changes. `free`: it is not fighting. Without `parts` the doors are left alone.
    pub fn step(
        &mut self,
        who: usize,
        (j, yaw): (&mut Player, &mut f32),
        c: &mut Command,
        world: &World,
        parts: Option<&mut MapParts>,
        free: bool,
        dt: f32,
    ) -> Did {
        if who >= self.users.len() {
            self.appeared(who);
        }
        let u = &mut self.users[who];
        if !self.portals.is_empty() {
            if let Some(k) = u.portals.step(dt, j.pos, RADIUS, j.height) {
                let p = &self.portals[k];
                if j.rope.is_some() {
                    j.let_go();
                }
                cross(j, p, world, RADIUS);
                *yaw = remainder(*yaw + p.turn(), std::f32::consts::TAU);
                *c = Command {
                    yaw: *yaw,
                    ..Default::default()
                };
                return Did {
                    took: Some(k),
                    ..Did::WAITS
                };
            }
            if u.portals.holds() {
                (c.forward, c.side, c.jump) = (0.0, 0.0, false);
                return Did::WAITS;
            }
        }
        if !world.ropes.is_empty() {
            u.climb(j, c, world, dt);
        }
        if j.rope.is_some() {
            return Did::WAITS;
        }
        let parts = parts.filter(|p| !p.states().is_empty());
        let (Some(parts), true, Some(to)) = (parts, free, c.to) else {
            u.last = Did::default();
            return u.last;
        };
        u.sought = if u.seeks.is_some() {
            u.sought + dt
        } else {
            0.0
        };
        if u.step.is_multiple_of(8) {
            u.last = match u.seeks {
                Some(part) => u.to_switch(part, j, world, parts),
                None => u.door(j, to, world, parts),
            };
        }
        u.step = u.step.wrapping_add(1);
        if u.last.walks {
            c.yaw = (u.last.at.y - j.pos.y).atan2(u.last.at.x - j.pos.x);
            (c.pitch, c.forward, c.side) = (0.0, 1.0, 0.0);
            (c.jump, c.crouch, c.walk) = (false, false, false);
        } else if u.last.busy {
            (c.forward, c.side, c.jump) = (0.0, 0.0, false);
        }
        u.last
    }
}

/// Through a portal: no fall is counted through it.
pub fn cross(j: &mut Player, p: &Portal, world: &World, radius: f32) {
    j.pos = p.lands(world, j.pos, radius, j.height);
    j.vel = p.turned(j.vel);
    j.apex = j.pos.z + j.height / 2.0;
    j.output = j.apex;
    j.peak_feet = j.pos.z;
    (j.smooth, j.smooth_speed) = (0.0, 0.0);
}

impl User {
    /// On a rope only when the next place is at another of its floors, or across nothing to walk on. Who is on one goes to the end of it
    /// even with nowhere to go anymore, as when it sees somebody: the way is only looked for from the ground.
    fn climb(&mut self, j: &mut Player, c: &mut Command, world: &World, dt: f32) {
        // cm
        const BESIDE: f32 = 260.0;
        const LEAST: f32 = 200.0;
        const HIGHER: f32 = 120.0;
        const THERE: f32 = 25.0;
        const DEEP: f32 = 300.0;
        const OVER: f32 = 40.0;
        const END: f32 = 400.0;
        // seconds
        const GIVES_UP: f32 = 1.0;
        const AGAIN: f32 = 4.0;
        let Some(r) = j.rope.and_then(|r| world.ropes.get(r)) else {
            self.no_rope = (self.no_rope - dt).max(0.0);
            let Some(goal) = c.to.filter(|_| self.no_rope <= 0.0) else {
                return;
            };
            let (from, to) = (middle_of(j.pos, j.height), middle_of(goal, j.height));
            for (k, r) in world.ropes.iter().enumerate() {
                let (here, there) = (r.nearest(from), r.nearest(to));
                let end = *r.points.last().unwrap_or(&from);
                let backwards =
                    r.automatic && (there.key < here.key || length(there.at - end) > END);
                if there.away > BESIDE
                    || length(here.at - there.at) < LEAST
                    || backwards
                    || !j.reaches(r)
                {
                    continue;
                }
                let half = (j.pos + goal) * 0.5;
                let floor = || world.raycast(half + up(CHEST), half - up(DEEP), true).found;
                if (to.z - from.z).abs() < HIGHER && floor() {
                    continue;
                }
                j.hold_rope(k);
                self.leaves = goal;
                self.hangs = 0.0;
                self.hangs_at = j.pos;
                return;
            }
            return;
        };
        (c.jump, c.crouch, c.walk) = (false, false, false);
        if r.automatic {
            return;
        }
        self.leaves = c.to.unwrap_or(self.leaves);
        // the feet go a little over the floor
        let middle = middle_of(j.pos, j.height);
        let to = middle_of(self.leaves, j.height) + up(OVER);
        let (here, there) = (r.nearest(middle), r.nearest(to));
        // somebody else or a wall is in the way: down from there, and by another way
        const FARTHER: f32 = 20.0;
        self.hangs = if length(self.hangs_at - j.pos) > FARTHER {
            0.0
        } else {
            self.hangs + dt
        };
        if self.hangs <= 0.0 {
            self.hangs_at = j.pos;
        }
        if self.hangs > GIVES_UP && j.may_let_go(world) {
            j.let_go();
            self.no_rope = AGAIN;
            return;
        }
        (c.forward, c.side) = (1.0, 0.0);
        if length(here.at - there.at) < THERE || (there.key - here.key).abs() < 1e-4 {
            if !j.may_let_go(world) {
                c.forward = 0.0;
                return;
            }
            let (dx, dy) = (to.x - middle.x, to.y - middle.y);
            c.yaw = dy.atan2(dx);
            c.pitch = 0.0;
            // off it towards the floor beside it, or straight down when it is right under
            if dx.hypot(dy) > RADIUS {
                c.jump = true;
            } else {
                j.let_go();
            }
            return;
        }
        let look = r.plane * if there.key > here.key { -1.0 } else { 1.0 };
        c.yaw = look.y.atan2(look.x);
        c.pitch = look.z.clamp(-1.0, 1.0).asin();
    }

    /// A door that turns has a switch on each side, away from it: to the one on this side, a step in front of its wall.
    fn to_switch(&mut self, part: usize, j: &Player, world: &World, parts: &mut MapParts) -> Did {
        const FAR: f32 = 900.0;
        const IN_FRONT: f32 = 75.0;
        const GIVES_UP: f32 = 5.0;
        let eye = j.pos + up(j.eye);
        if parts.is_turning(part) {
            self.seeks = None;
            return Did::WAITS;
        }
        if parts.at_hand(world, eye).is_some_and(|h| h.0 == part) {
            parts.use_switch(part);
            return Did::WAITS;
        }
        if self.sought > GIVES_UP {
            self.seeks = None;
            return Did::default();
        }
        let slab = parts.bounds(part);
        let middle = (slab.min + slab.max) * 0.5;
        let across = if slab.max.x - slab.min.x < slab.max.y - slab.min.y {
            vec3(1.0, 0.0, 0.0)
        } else {
            vec3(0.0, 1.0, 0.0)
        };
        let side = if dot(j.pos - middle, across) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let mut least = FAR;
        let mut did = Did::WAITS;
        for s in &parts.parts()[part].switches {
            let far = length(s.place - eye);
            if far >= least || dot(s.place - middle, across) * side < 0.0 {
                continue;
            }
            least = far;
            did.walks = true;
            did.at = s.place + across * (side * IN_FRONT);
        }
        if !did.walks {
            self.seeks = None;
            return Did::default();
        }
        did
    }

    fn door(&mut self, j: &Player, to: Vec3, world: &World, parts: &mut MapParts) -> Did {
        const AHEAD: f32 = 170.0;
        let none = Did::default();
        let chest = j.pos + up(CHEST);
        let way = vec3(to.x - j.pos.x, to.y - j.pos.y, 0.0);
        let far = way.x.hypot(way.y);
        if far < 1.0 {
            return none;
        }
        let until = chest + way * (far.min(AHEAD) / far);
        let hit = world.raycast(chest, until, true);
        let Some(k) = usize::try_from(hit.part).ok().filter(|_| hit.found) else {
            return none;
        };
        let (Some(p), s) = (parts.parts().get(k), parts.states()[k]) else {
            return none;
        };
        if s.gone || p.touch {
            return none;
        }
        if p.turns != 0.0 {
            if parts.is_turning(k) {
                return Did::WAITS;
            }
            self.seeks = Some(k);
            self.sought = 0.0;
            return self.to_switch(k, j, world, parts);
        }
        let (switched, life) = (!p.switches.is_empty(), p.life);
        if p.by_itself.is_some() || (switched && s.opening) {
            return Did::WAITS;
        }
        if switched && (parts.at_hand(world, j.pos + up(j.eye))).is_some_and(|h| h.0 == k) {
            parts.use_switch(k); // it may still have to wait for it
            return Did::WAITS;
        }
        if life <= 0.0 {
            return none;
        }
        Did {
            breaks: Some(hit.part),
            at: chest + (until - chest) * hit.t,
            ..Did::WAITS
        }
    }
}

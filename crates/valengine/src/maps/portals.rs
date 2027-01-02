//! Who goes through the portals of a map: the player and what the player throws. Only the rules; whoever draws and plays is told.
use crate::maps::file::Portal;
use crate::math::*;
use crate::physics::collision::World;
use std::sync::Arc;

impl Portal {
    pub fn turn(&self) -> f32 {
        self.to_yaw - self.from_yaw
    }

    pub fn turned(&self, v: Vec3) -> Vec3 {
        let (s, k) = self.turn().sin_cos();
        vec3(v.x * k - v.y * s, v.x * s + v.y * k, v.z)
    }

    /// Where the middle of what it takes comes out.
    pub fn exit(&self, middle: Vec3) -> Vec3 {
        let d = (middle - self.from) * self.nearer;
        self.to + self.turned(vec3(-d.x, -d.y, d.z))
    }

    /// Where the feet of who it takes come out, not through a wall nor under the floor.
    pub fn lands(&self, world: &World, feet: Vec3, radius: f32, height: f32) -> Vec3 {
        let half = height / 2.0;
        let mut middle = self.exit(feet + up(half));
        let way = middle - self.to;
        let away = way.x.hypot(way.y);
        if away > 1.0 {
            let ahead = vec3(way.x, way.y, 0.0) * (1.0 / away);
            let reach = away + radius;
            let wall = world.raycast(self.to, self.to + ahead * reach, true);
            if wall.found {
                let at = self.to + ahead * (wall.t * reach - radius - 1.0).max(0.0);
                middle = vec3(at.x, at.y, middle.z);
            }
        }
        let top = vec3(middle.x, middle.y, self.to.z);
        let below = (top.z - middle.z + half).max(1.0);
        let floor = world.raycast(top, top - up(below), true);
        if floor.found {
            middle.z = top.z - floor.t * below + half;
        }
        middle - up(half)
    }
}

#[derive(Clone, Copy, Debug)]
struct Gone {
    /// 0: the player.
    who: i32,
    portal: usize,
    left: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Portals {
    pub all: Arc<Vec<Portal>>,
    gone: Vec<Gone>,
    taking: Option<(usize, f32)>,
}

impl Portals {
    pub fn new(all: Arc<Vec<Portal>>) -> Self {
        Self {
            all,
            ..Default::default()
        }
    }

    pub fn reset(&mut self) {
        self.gone.clear();
        self.taking = None;
    }

    /// About to take: the player stands still.
    pub fn holds(&self) -> bool {
        self.taking.is_some()
    }

    fn rests(&self, who: i32, portal: usize) -> bool {
        (self.gone.iter()).any(|g| g.who == who && g.portal == portal)
    }

    fn goes(&mut self, who: i32, portal: usize) -> usize {
        self.gone.push(Gone {
            who,
            portal,
            left: self.all[portal].rests,
        });
        portal
    }

    /// Once per step. The portal that takes the player in this one.
    pub fn step(&mut self, dt: f32, feet: Vec3, radius: f32, height: f32) -> Option<usize> {
        for g in &mut self.gone {
            g.left -= dt;
        }
        self.gone.retain(|g| g.left > 0.0);
        let Some((k, wait)) = self.taking else {
            let touched =
                |k: &usize| !self.rests(0, *k) && self.all[*k].zone.touches(feet, radius, height);
            let k = (0..self.all.len()).find(touched)?;
            self.taking = Some((k, self.all[k].delay));
            return None;
        };
        // it takes whoever touched it, even if it is no longer there
        let wait = wait - dt;
        if wait > 0.0 {
            self.taking = Some((k, wait));
            return None;
        }
        self.taking = None;
        Some(self.goes(0, k))
    }

    /// What was thrown goes at once.
    pub fn takes(&mut self, thrown: i32, at: Vec3) -> Option<usize> {
        let held = |k: &usize| self.all[*k].zone.holds(at) && !self.rests(thrown, *k);
        let k = (0..self.all.len()).find(held)?;
        Some(self.goes(thrown, k))
    }
}

//! The way to the spike from anywhere near it, for the bots who leave their places: nobody marks it. The floor around the spike is walked
//! once, from it outwards, until it gets to every place a bot may leave from. The same floor says where to hold the spike from.
use crate::heap::{Cells, Nearest, cell};
use crate::maps::ways::{Ways, corners, stands};
use crate::math::*;
use crate::physics::collision::World;
use std::sync::Arc;

const CLIMBS: f32 = 60.0; // cm: what a jump gets up to, and how far down it may let itself fall
const DROPS: f32 = 450.0;
const CHEST: f32 = 100.0;
const RING: f32 = 1600.0; // cm of walking from the spike, where whoever comes to it is still far
const EYES: f32 = 165.0;
const STEP: f32 = 60.0;
const FLOOR: f32 = 80.0; // closer than this in height, it is the same floor
const EACH: f32 = 30.0;

/// Where one holds the spike from: near something to stand by, with the spike in sight and the aim on where one of the ways to it
/// comes into view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub at: Vec3,
    pub look: Vec3,
    /// Which of the ways it watches.
    pub way: usize,
}

struct Point {
    at: Vec3,
    /// The one after it, on the way to the spike.
    next: i32,
    /// cm to the spike, walking.
    left: f32,
}

#[derive(Default)]
pub struct SpikeRoutes {
    spike: Vec3,
    points: Vec<Point>,
    posts: Vec<Post>,
    cells: Cells,
    /// Those of the map, when a portal or a rope is in them.
    ways: Option<Arc<Ways>>,
}

#[derive(Clone, Copy)]
struct Open {
    which: i32,
    x: i32,
    y: i32,
}

impl SpikeRoutes {
    /// cm from the spike, where the way ends.
    pub const BESIDE: f32 = 70.0;

    /// The best one of each way, then the second best...
    pub fn posts(&self) -> &[Post] {
        &self.posts
    }

    fn at(&self, i: i32) -> Vec3 {
        self.points[i as usize].at
    }

    fn known(&self, x: i32, y: i32, z: f32) -> i32 {
        let here = self.cells.get(&cell(x, y));
        here.into_iter()
            .flatten()
            .copied()
            .find(|&i| (self.at(i).z - z).abs() < FLOOR)
            .unwrap_or(-1)
    }

    fn nearest(&self, world: &World, feet: Vec3) -> i32 {
        let x = ((feet.x - self.spike.x) / STEP).round() as i32;
        let y = ((feet.y - self.spike.y) / STEP).round() as i32;
        let (mut best, mut least) = (-1, 1e9f32);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let i = self.known(x + dx, y + dy, feet.z);
                if i < 0 {
                    continue;
                }
                let at = self.at(i);
                let d = flat(at, feet);
                if d < least && !world.raycast(feet + up(CHEST), at + up(CHEST), true).found {
                    least = d;
                    best = i;
                }
            }
        }
        best
    }

    /// `ways`: those of the map, for its portals and ropes.
    pub fn find(&mut self, world: &World, spike: Vec3, wanted: &[Vec3], ways: Option<&Arc<Ways>>) {
        self.ways = ways.filter(|w| w.linked()).cloned();
        self.spike = spike;
        self.walk(world, wanted);
        self.find_posts(world);
    }

    fn walk(&mut self, world: &World, wanted: &[Vec3]) {
        const MOST: usize = 20000;
        const LOOKS: usize = 200;
        const AROUND: f32 = 400.0; // cm past the last place: the bots do not stand exactly on them
        let mut until = 1e9f32;
        let spike = self.spike;
        self.points = vec![Point {
            at: spike,
            next: -1,
            left: 0.0,
        }];
        self.cells.clear();
        self.cells.insert(cell(0, 0), vec![0]);
        let mut left = wanted.to_vec();
        let mut open = Nearest::default();
        open.push(
            0.0,
            Open {
                which: 0,
                x: 0,
                y: 0,
            },
        );
        let mut n = 1;
        while self.points.len() < MOST {
            let Some((here, o)) = open.pop() else { break };
            if here > until {
                return;
            }
            if n % LOOKS == 0 && !left.is_empty() {
                left.retain(|&p| self.nearest(world, p) < 0);
                if left.is_empty() {
                    until = here.max(RING) + AROUND;
                }
            }
            let p = self.at(o.which);
            for dx in -2i32..=2 {
                for dy in -2i32..=2 {
                    let most = dx.abs().max(dy.abs());
                    // two steps away only to come down: next to something high there is no room to stand
                    if most == 0 || (most == 2 && dx != 0 && dy != 0) {
                        continue;
                    }
                    let (x, y) = (o.x + dx, o.y + dy);
                    let q = vec3(spike.x + x as f32 * STEP, spike.y + y as f32 * STEP, p.z);
                    let new = most == 1 && self.known(x, y, p.z) < 0;
                    let mut add = |high: f32, low: f32| {
                        let c = world.raycast(q + up(high), q + up(low), true);
                        if !c.found || c.n.z < 0.7 {
                            return;
                        }
                        let at = q + up(high + (low - high) * c.t);
                        let over = vec3(p.x, p.y, at.z.max(p.z) + CHEST);
                        let chest = vec3(at.x, at.y, over.z);
                        if self.known(x, y, at.z) >= 0
                            || world.raycast(chest, over, true).found
                            || !stands(world, at)
                        {
                            return;
                        }
                        if at.z > p.z + CLIMBS && world.raycast(over, p + up(20.0), true).found {
                            return;
                        }
                        let far = here + (dx as f32).hypot(dy as f32) * STEP;
                        let which = self.points.len() as i32;
                        self.points.push(Point {
                            at,
                            next: o.which,
                            left: far,
                        });
                        self.cells.entry(cell(x, y)).or_default().push(which);
                        open.push(far, Open { which, x, y });
                    };
                    if new {
                        add(CLIMBS, -CLIMBS);
                    }
                    // from something high it only comes down
                    if dx == 0 || dy == 0 {
                        add(DROPS, CLIMBS);
                    }
                }
            }
            n += 1;
        }
    }

    fn chain(&self, mut i: i32) -> Vec<i32> {
        let mut r = Vec::new();
        while i >= 0 {
            r.push(i);
            i = self.points[i as usize].next;
        }
        r
    }

    fn find_posts(&mut self, world: &World) {
        const GATE: f32 = 900.0; // cm
        const APART: f32 = 300.0;
        const NEAR: f32 = 380.0;
        const FAR: f32 = 1300.0;
        const LEAST: f32 = 300.0;
        const IDEAL: f32 = 700.0;
        const BETWEEN: f32 = 230.0;
        const LEAN: f32 = 80.0;
        const MOST_WAYS: usize = 8;
        const ROUNDS: usize = 3;
        self.posts.clear();
        let (eyes, chest) = (up(EYES), up(CHEST));
        // The ways to the spike: those that are still apart when they get near it.
        let farthest = self.points.iter().fold(0.0f32, |m, p| m.max(p.left));
        let ring = RING.min(farthest - 90.0);
        let mut ways: Vec<Vec<i32>> = Vec::new();
        let mut gates: Vec<Vec3> = Vec::new();
        for (i, p) in self.points.iter().enumerate() {
            if ways.len() >= MOST_WAYS {
                break;
            }
            if p.left < ring || p.left > ring + 90.0 {
                continue;
            }
            let way = self.chain(i as i32);
            let gate = way
                .iter()
                .find(|&&k| self.points[k as usize].left <= GATE)
                .map_or(p.at, |&k| self.at(k));
            if gates
                .iter()
                .any(|&g| flat(g, gate) < APART && (g.z - gate.z).abs() < FLOOR)
            {
                continue;
            }
            gates.push(gate);
            ways.push(way);
        }
        struct Seen {
            point: i32,
            worth: f32,
            /// Of each way, the first point of it that comes into sight; -1: none does.
            first: Vec<i32>,
        }
        let mut seen: Vec<Seen> = Vec::new();
        for (i, p) in self.points.iter().enumerate() {
            let x = ((p.at.x - self.spike.x) / STEP).round() as i32;
            let y = ((p.at.y - self.spike.y) / STEP).round() as i32;
            if p.left < NEAR
                || p.left > FAR
                || x % 2 != 0
                || y % 2 != 0
                || world
                    .raycast(p.at + eyes, self.spike + up(60.0), false)
                    .found
            {
                continue;
            }
            let mut s = Seen {
                point: i as i32,
                worth: -(p.left - IDEAL).abs() / 500.0,
                first: vec![-1; ways.len()],
            };
            let leans = (0..8).any(|k| {
                let g = k as f32 * std::f32::consts::FRAC_PI_4;
                let to = p.at + chest + vec3(g.cos() * LEAN, g.sin() * LEAN, 0.0);
                world.raycast(p.at + chest, to, true).found
            });
            if leans {
                s.worth += 2.0; // something to stand by
            }
            for (w, way) in ways.iter().enumerate() {
                for &k in way.iter().step_by(3) {
                    let o = self.at(k);
                    if flat(o, p.at) < LEAST {
                        break;
                    }
                    if world.raycast(p.at + eyes, o + eyes, false).found {
                        continue;
                    }
                    s.first[w] = k;
                    s.worth -= 0.5; // in the open for each way it can be seen from
                    break;
                }
            }
            seen.push(s);
        }
        for _ in 0..ROUNDS {
            for w in 0..ways.len() {
                let mut best: Option<&Seen> = None;
                for s in &seen {
                    if s.first[w] >= 0
                        && best.is_none_or(|b| s.worth > b.worth)
                        && !self
                            .posts
                            .iter()
                            .any(|q| flat(q.at, self.at(s.point)) < BETWEEN)
                    {
                        best = Some(s);
                    }
                }
                if let Some(b) = best {
                    let post = Post {
                        at: self.at(b.point),
                        look: self.at(b.first[w]) + eyes,
                        way: w,
                    };
                    self.posts.push(post);
                }
            }
        }
    }

    /// From anywhere to one of the places; empty when there is no way. The floor only knows the way to the spike: this one goes along it
    /// until it meets the way of that place, and follows that one back.
    pub fn to(&self, world: &World, feet: Vec3, place: Vec3) -> Vec<Vec3> {
        if self.points.is_empty() {
            return Vec::new();
        }
        let there = self.chain(self.nearest(world, feet));
        let back = self.chain(self.nearest(world, place));
        if there.is_empty() || back.is_empty() {
            return self
                .shorter(world, feet, place, None)
                .map_or(Vec::new(), |w| w.0);
        }
        let same = there
            .iter()
            .rev()
            .zip(back.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        if same == 0 {
            return Vec::new();
        }
        let mut all: Vec<Vec3> = there[..=there.len() - same]
            .iter()
            .map(|&i| self.at(i))
            .collect();
        for &i in back[..back.len() - same].iter().rev() {
            let next = self.at(i);
            if all.last().is_some_and(|last| next.z > last.z + CLIMBS) {
                return Vec::new(); // down there one only falls
            }
            all.push(next);
        }
        if self.ways.is_some() {
            let first = all.first().map_or(0.0, |&a| flat(feet, a));
            let by_foot = all.windows(2).fold(first, |sum, p| sum + flat(p[0], p[1]));
            if let Some((other, _)) = self.shorter(world, feet, place, Some(by_foot)) {
                return other;
            }
        }
        corners(world, &all, EACH)
    }

    /// By a portal or a rope, when it is worth it, and how long that is.
    fn shorter(
        &self,
        world: &World,
        feet: Vec3,
        place: Vec3,
        by_foot: Option<f32>,
    ) -> Option<(Vec<Vec3>, f32)> {
        const WORTH: f32 = 0.85; // of the way by foot
        const MOST: f32 = 12000.0;
        let ways = self.ways.as_ref()?;
        let route = ways.route(ways.nearest(feet), ways.nearest(place), MOST);
        let (far, links) = ways.length_of(&route);
        if route.is_empty() || by_foot.is_some_and(|b| !links || far > b * WORTH) {
            return None;
        }
        Some((ways.walk(world, feet, place, MOST), far))
    }

    /// The corners of the way to the spike, one after the other; empty when there is none.
    pub fn from(&self, world: &World, feet: Vec3) -> Vec<Vec3> {
        if self.points.is_empty() {
            return Vec::new();
        }
        let i = self.nearest(world, feet);
        let by_foot = (self.points.get(i as usize)).map(|p| p.left);
        let mut r = if let Some((other, _)) = self.shorter(world, feet, self.spike, by_foot) {
            other
        } else {
            let all: Vec<Vec3> = self.chain(i).into_iter().map(|i| self.at(i)).collect();
            corners(world, &all, EACH)
        };
        let before = if r.len() > 1 { r[r.len() - 2] } else { feet };
        if let Some(last) = r.last_mut() {
            *last = self.spike
                + (before - self.spike)
                    * (Self::BESIDE / Self::BESIDE.max(flat(before, self.spike)));
            last.z = self.spike.z;
        }
        r
    }

    /// cm; below 0 when there is none.
    pub fn length(&self, world: &World, feet: Vec3) -> f32 {
        if self.points.is_empty() {
            return -1.0;
        }
        let i = self.nearest(world, feet);
        let by_foot = (self.points.get(i as usize)).map(|p| p.left);
        match self.shorter(world, feet, self.spike, by_foot) {
            Some((_, far)) => far,
            None => by_foot.unwrap_or(-1.0),
        }
    }
}

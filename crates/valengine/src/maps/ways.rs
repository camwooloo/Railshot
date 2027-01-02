//! The floor of a whole map, walked once: from anywhere to anywhere, by foot or by ear. A sound that does not come straight goes around the
//! walls, and how much longer that way is says how much they muffle it.
use crate::heap::{Cells, Nearest, cell};
use crate::math::*;
use crate::physics::collision::World;
use std::cell::RefCell;

const FLOOR: f32 = 70.0; // cm; closer than this in height, it is the same
const CLIMBS: f32 = 60.0;
const DROPS: f32 = 450.0;
const CHEST: f32 = 100.0;
const HEAD: f32 = 150.0;

pub(crate) fn stands(world: &World, feet: Vec3) -> bool {
    world.deeper(feet + up(46.0), 42.0, 150.0).background <= 1.0
}

/// Walks from one to the other without going around anything.
pub(crate) fn straight(world: &World, a: Vec3, b: Vec3, each: f32) -> bool {
    let far = flat(a, b);
    let mut z = a.z;
    let mut d = each;
    while d < far {
        let p = a + (b - a) * (d / far);
        let c = world.raycast(vec3(p.x, p.y, z + 40.0), vec3(p.x, p.y, z - 40.0), true);
        if !c.found || c.n.z < 0.7 {
            return false;
        }
        z += 40.0 - 80.0 * c.t;
        if !stands(world, vec3(p.x, p.y, z)) {
            return false;
        }
        d += each;
    }
    (z - b.z).abs() < 40.0
}

struct Point {
    at: Vec3,
    to: Vec<i32>,
    /// Both ways, also up to where one can only fall from.
    joined: Vec<i32>,
}

#[derive(Default)]
pub struct Ways {
    points: Vec<Point>,
    cells: Cells,
}

/// Of the last search, to not fill them again for each one.
#[derive(Default)]
struct Search {
    far: Vec<f32>,
    before: Vec<i32>,
    touched: Vec<i32>,
}

thread_local! {
    static SEARCH: RefCell<Search> = RefCell::default();
}

impl Ways {
    /// cm between two points.
    pub const EACH: f32 = 75.0;
    /// How long a way `route` and `walk` look for, when nothing else is said.
    pub const MOST: f32 = 6000.0;

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
    pub fn len(&self) -> usize {
        self.points.len()
    }
    pub fn at(&self, i: i32) -> Vec3 {
        self.points[i as usize].at
    }
    /// Where one walks to from there.
    pub fn around(&self, i: i32) -> &[i32] {
        &self.points[i as usize].to
    }

    /// The points one can walk to from there and back again.
    pub fn around_from(&self, start: i32) -> Vec<i32> {
        let Ok(start) = usize::try_from(start) else {
            return Vec::new();
        };
        let mut back: Vec<Vec<i32>> = vec![Vec::new(); self.points.len()];
        for (i, p) in self.points.iter().enumerate() {
            for &to in &p.to {
                back[to as usize].push(i as i32);
            }
        }
        let reached = |next: &dyn Fn(usize) -> Vec<i32>| {
            let mut seen = vec![false; self.points.len()];
            let mut all = vec![start];
            seen[start] = true;
            while let Some(i) = all.pop() {
                for to in next(i) {
                    if !std::mem::replace(&mut seen[to as usize], true) {
                        all.push(to as usize);
                    }
                }
            }
            seen
        };
        let there = reached(&|i| self.points[i].to.clone());
        let home = reached(&|i| back[i].clone());
        (0..self.points.len())
            .filter(|&i| there[i] && home[i])
            .map(|i| i as i32)
            .collect()
    }

    fn known(&self, x: i32, y: i32, z: f32) -> i32 {
        let here = self.cells.get(&cell(x, y));
        here.into_iter()
            .flatten()
            .copied()
            .find(|&i| (self.at(i).z - z).abs() < FLOOR)
            .unwrap_or(-1)
    }

    /// -1: nothing there.
    pub fn nearest(&self, feet: Vec3) -> i32 {
        let x = (feet.x / Self::EACH).round() as i32;
        let y = (feet.y / Self::EACH).round() as i32;
        let (mut best, mut least) = (-1, 1e9f32);
        for dx in -2..=2 {
            for dy in -2..=2 {
                for &i in self.cells.get(&cell(x + dx, y + dy)).into_iter().flatten() {
                    // one in the air, over it, is still there
                    let d = self.at(i) - feet;
                    if d.z > FLOOR || d.z < -200.0 {
                        continue;
                    }
                    let far = d.x.hypot(d.y) + d.z.abs();
                    if far < least {
                        least = far;
                        best = i;
                    }
                }
            }
        }
        best
    }

    pub fn find(&mut self, world: &World, starts: &[Vec3]) {
        const MOST: usize = 60000;
        self.points.clear();
        self.cells.clear();
        let mut cell_of: Vec<(i32, i32)> = Vec::new();
        let ground = |x: i32, y: i32, high: f32, low: f32| -> Option<Vec3> {
            let p = vec3(x as f32 * Self::EACH, y as f32 * Self::EACH, 0.0);
            let c = world.raycast(p + up(high), p + up(low), true);
            (c.found && c.n.z >= 0.7).then(|| p + up(high + (low - high) * c.t))
        };
        for s in starts {
            // next to a wall the closest point may have no room
            let x = (s.x / Self::EACH).round() as i32;
            let y = (s.y / Self::EACH).round() as i32;
            let around = [(0, 0)]
                .into_iter()
                .chain((-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))));
            for (dx, dy) in around {
                let Some(at) = ground(x + dx, y + dy, s.z + CLIMBS, s.z - FLOOR) else {
                    continue;
                };
                if self.known(x + dx, y + dy, at.z) >= 0 {
                    break;
                }
                if stands(world, at) {
                    self.add(&mut cell_of, x + dx, y + dy, at);
                    break;
                }
            }
        }
        let mut i = 0;
        while i < self.points.len() {
            for dx in -2i32..=2 {
                for dy in -2i32..=2 {
                    let most = dx.abs().max(dy.abs());
                    let (x, y) = (cell_of[i].0 + dx, cell_of[i].1 + dy);
                    // two steps away only to come down: next to something high there is no room to stand
                    if most == 0 || (most == 2 && dx != 0 && dy != 0) {
                        continue;
                    }
                    let p = self.points[i].at;
                    let Some(at) = ground(x, y, p.z + CLIMBS, p.z - DROPS) else {
                        continue;
                    };
                    if most == 2 && at.z > p.z - CLIMBS {
                        continue;
                    }
                    let over = vec3(p.x, p.y, at.z.max(p.z) + CHEST);
                    if world.raycast(over, vec3(at.x, at.y, over.z), true).found {
                        continue;
                    }
                    let mut k = self.known(x, y, at.z);
                    if k < 0 {
                        if self.points.len() >= MOST || !stands(world, at) {
                            continue;
                        }
                        k = self.add(&mut cell_of, x, y, at);
                    }
                    self.points[i].to.push(k);
                    for (a, b) in [(i, k), (k as usize, i as i32)] {
                        let all = &mut self.points[a].joined;
                        if !all.contains(&b) {
                            all.push(b);
                        }
                    }
                }
            }
            i += 1;
        }
    }

    fn add(&mut self, cell_of: &mut Vec<(i32, i32)>, x: i32, y: i32, at: Vec3) -> i32 {
        let i = self.points.len() as i32;
        self.points.push(Point {
            at,
            to: Vec::new(),
            joined: Vec::new(),
        });
        cell_of.push((x, y));
        self.cells.entry(cell(x, y)).or_default().push(i);
        i
    }

    /// Both included; empty when there is no way that short.
    pub fn route(&self, from: i32, to: i32, most: f32) -> Vec<i32> {
        self.search(from, to, most, false)
    }

    fn search(&self, from: i32, to: i32, most: f32, sound: bool) -> Vec<i32> {
        if from < 0 || to < 0 {
            return Vec::new();
        }
        SEARCH.with_borrow_mut(|s| {
            if s.far.len() < self.points.len() {
                s.far.resize(self.points.len(), 1e9);
                s.before.resize(self.points.len(), -1);
            }
            let mut open = Nearest::default();
            // Trusting the straight line a bit too much costs a slightly longer way, and saves most of the search.
            const STRAIGHT: f32 = 1.3;
            const MOST_TRIED: i32 = 2500; // points: nothing in the match waits longer than this for a way
            let mut tried = 0;
            let end = self.at(to);
            s.far[from as usize] = 0.0;
            s.before[from as usize] = -1;
            s.touched.push(from);
            open.push(length(self.at(from) - end) * STRAIGHT, from);
            let mut r = Vec::new();
            while !open.is_empty() && tried < MOST_TRIED {
                tried += 1;
                let Some((all, which)) = open.pop() else {
                    break;
                };
                if which == to {
                    let mut i = to;
                    while i >= 0 {
                        r.push(i);
                        i = s.before[i as usize];
                    }
                    r.reverse();
                    break;
                }
                let here = s.far[which as usize];
                if all > here + length(self.at(which) - end) * STRAIGHT + 0.1 {
                    continue;
                }
                let point = &self.points[which as usize];
                for &k in if sound { &point.joined } else { &point.to } {
                    let d = here + length(point.at - self.at(k));
                    let left = length(self.at(k) - end);
                    if d >= s.far[k as usize] - 0.01 || d + left > most {
                        continue;
                    }
                    if s.far[k as usize] > 1e8 {
                        s.touched.push(k);
                    }
                    s.far[k as usize] = d;
                    s.before[k as usize] = which;
                    open.push(d + left * STRAIGHT, k);
                }
            }
            for i in s.touched.drain(..) {
                s.far[i as usize] = 1e9;
            }
            r
        })
    }

    /// Only its corners.
    pub fn walk(&self, world: &World, from: Vec3, to: Vec3, most: f32) -> Vec<Vec3> {
        let all: Vec<Vec3> = self
            .route(self.nearest(from), self.nearest(to), most)
            .into_iter()
            .map(|i| self.at(i))
            .collect();
        corners(world, &all, 35.0)
    }

    /// How much longer the way around the walls is, in cm: 0 when nothing is between them.
    pub fn detour(&self, world: &World, ear: Vec3, sound: Vec3) -> f32 {
        const AROUND: f32 = 2500.0; // cm longer: from here on it hardly gets duller, so farther is not looked for
        const NONE: f32 = 6000.0;
        const AHEAD: usize = 40;
        if self.points.is_empty() || !world.raycast(ear, sound, false).found {
            return 0.0;
        }
        let direct = length(ear - sound);
        let all = self.search(
            self.nearest(ear - up(HEAD)),
            self.nearest(sound - up(CHEST)),
            direct + AROUND,
            true,
        );
        if all.is_empty() {
            return NONE;
        }
        let mut p = vec![ear];
        p.extend(all.iter().map(|&i| self.at(i) + up(HEAD)));
        p.push(sound);
        // the air goes straight from corner to corner, not from point to point
        let mut total = 0.0;
        let mut i = 0;
        while i + 1 < p.len() {
            // farther each time while it is seen, and then back by halves
            let mut next = i + 1;
            let mut step = 1;
            while step > 0 {
                let to = (p.len() - 1).min(next + step);
                if to == next {
                    break;
                }
                let seen = !world.raycast(p[i], p[to], false).found;
                if seen {
                    next = to;
                }
                step = if seen && step * 2 <= AHEAD {
                    step * 2
                } else {
                    step / 2
                };
                if seen && step * 2 > AHEAD {
                    break;
                }
            }
            total += length(p[i] - p[next]);
            i = next;
        }
        (total - direct).max(0.0)
    }
}

/// Only the points where the way turns.
pub(crate) fn corners(world: &World, all: &[Vec3], each: f32) -> Vec<Vec3> {
    const AHEAD: usize = 14;
    let Some(&first) = all.first() else {
        return Vec::new();
    };
    let mut r = vec![first];
    let mut i = 0;
    while i + 1 < all.len() {
        let mut next = i + 1;
        while next + 1 < all.len()
            && next - i < AHEAD
            && straight(world, all[i], all[next + 1], each)
        {
            next += 1;
        }
        i = next;
        r.push(all[i]);
    }
    r
}

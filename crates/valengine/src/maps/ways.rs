//! The floor of a whole map, walked once: from anywhere to anywhere, by foot or by ear. A sound that does not come straight goes around the
//! walls, and how much longer that way is says how much they muffle it.
use crate::heap::{Cells, Nearest, cell};
use crate::maps::file::Portal;
use crate::math::*;
use crate::physics::collision::World;
use crate::physics::rope::{Place, Rope, TurnedZone};
use std::cell::RefCell;
use std::collections::HashMap;

const FLOOR: f32 = 70.0; // cm; closer than this in height, it is the same
const CLIMBS: f32 = 60.0;
const DROPS: f32 = 450.0;
const CHEST: f32 = 100.0;
const HEAD: f32 = 150.0;
/// cm and cm per second, of who walks.
const RADIUS: f32 = 42.0;
const TALL: f32 = 196.0;
const RUNS: f32 = 500.0;

/// Where a portal or a rope takes one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub to: i32,
    /// cm that would be walked in the same time.
    pub cost: f32,
}

struct Shortcut {
    zone: TurnedZone,
    from: Vec3,
    to: Vec3,
    cost: f32,
}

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
    links: HashMap<i32, Vec<Link>>,
    /// The portals.
    shortcuts: Vec<Shortcut>,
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

    pub fn links(&self, i: i32) -> &[Link] {
        self.links.get(&i).map_or(&[], |l| l)
    }
    pub fn linked(&self) -> bool {
        !self.links.is_empty()
    }
    fn between(&self, from: i32, to: i32) -> Option<Link> {
        self.links(from).iter().find(|l| l.to == to).copied()
    }

    /// The least it can be, with the portals.
    fn straight_to(&self, from: Vec3, end: Vec3) -> f32 {
        (self.shortcuts.iter()).fold(length(from - end), |least, s| {
            least.min(length(from - s.from) + s.cost + length(s.to - end))
        })
    }

    /// cm, and whether it takes any link.
    pub fn length_of(&self, route: &[i32]) -> (f32, bool) {
        let mut all = (0.0, false);
        for p in route.windows(2) {
            let link = self.between(p[0], p[1]);
            all.1 |= link.is_some();
            all.0 += link.map_or_else(|| length(self.at(p[0]) - self.at(p[1])), |l| l.cost);
        }
        all
    }

    fn meets_portal(&self, a: Vec3, b: Vec3) -> bool {
        const EACH: f32 = 35.0;
        let far = length(a - b);
        let count = (far / EACH) as i32;
        let on = |k: i32| a + (b - a) * (k as f32 * EACH / far.max(1.0));
        (self.shortcuts.iter()).any(|s| (0..=count).any(|k| s.zone.touches(on(k), RADIUS, TALL)))
    }

    /// Whoever steps on one is taken: from there there is no other way on.
    fn link_portals(&mut self, world: &World, portals: &[Portal]) {
        for p in portals {
            let cost = p.delay * RUNS;
            let (mut from, mut to, mut n) = (Vec3::default(), Vec3::default(), 0.0);
            for i in 0..self.points.len() {
                let feet = self.points[i].at;
                if length(feet - p.from) > 600.0 || !p.zone.touches(feet, RADIUS, TALL) {
                    continue;
                }
                let lands = p.lands(world, feet, RADIUS, TALL);
                let there = self.nearest(lands);
                if there < 0 {
                    continue;
                }
                self.points[i].to.clear();
                (self.links.entry(i as i32).or_default()).push(Link { to: there, cost });
                (from, to, n) = (from + feet, to + lands, n + 1.0);
            }
            if n > 0.0 {
                self.shortcuts.push(Shortcut {
                    zone: p.zone,
                    from: from * (1.0 / n),
                    to: to * (1.0 / n),
                    cost,
                });
            }
        }
    }

    /// Between the floors a rope passes by, one place for each.
    fn link_ropes(&mut self, ropes: &[Rope]) {
        // cm
        const REACH: f32 = 220.0;
        const HOLDS: f32 = 150.0; // for taking it and leaving it
        const APART: f32 = 400.0;
        const END: f32 = 400.0;
        struct Stop {
            point: i32,
            place: Place,
            takes: bool,
        }
        for r in ropes {
            let mut near: Vec<Stop> = Vec::new();
            for (i, p) in self.points.iter().enumerate() {
                let place = r.nearest(p.at + up(TALL / 2.0));
                if place.away <= REACH {
                    near.push(Stop {
                        point: i as i32,
                        place,
                        takes: r.zone.touches(p.at, RADIUS, TALL),
                    });
                }
            }
            near.sort_by(|a, b| {
                (b.takes.cmp(&a.takes)).then(a.place.away.total_cmp(&b.place.away))
            });
            let mut stops: Vec<Stop> = Vec::new();
            for s in near {
                let at = self.at(s.point);
                let same = |o: &Stop| {
                    let other = self.at(o.point);
                    (other.z - at.z).abs() < 100.0 && length(other - at) < APART
                };
                if !stops.iter().any(same) {
                    stops.push(s);
                }
            }
            let end = *r.points.last().unwrap_or(&Vec3::default());
            for a in stops.iter().filter(|a| a.takes) {
                for b in stops.iter().filter(|b| b.point != a.point) {
                    let far = length(a.place.at - b.place.at);
                    if far < 200.0 || (r.automatic && length(b.place.at - end) > END) {
                        continue;
                    }
                    let level = (self.at(a.point).z - self.at(b.point).z).abs() < 120.0;
                    if level && !self.route(a.point, b.point, far * 1.5).is_empty() {
                        continue; // by foot
                    }
                    let cost = HOLDS + far * RUNS / (r.run * 0.79).max(100.0);
                    (self.links.entry(a.point).or_default()).push(Link { to: b.point, cost });
                }
            }
        }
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
        self.find_with(world, starts, &[]);
    }

    /// Also by the portals, and by the ropes of `world`.
    pub fn find_with(&mut self, world: &World, starts: &[Vec3], portals: &[Portal]) {
        const MOST: usize = 60000;
        self.links.clear();
        self.shortcuts.clear();
        let mut starts = starts.to_vec();
        for p in portals {
            starts.push(p.lands(world, p.from - up(TALL / 2.0), RADIUS, TALL));
        }
        for r in world.ropes.iter() {
            for end in [r.points.first(), r.points.last()].into_iter().flatten() {
                for k in 0..9 {
                    // the floors around its ends
                    let (x, y) = ((k % 3 - 1) as f32 * 120.0, (k / 3 - 1) as f32 * 120.0);
                    let p = *end + vec3(x, y, 0.0);
                    let floor = world.raycast(p, p - up(400.0), true);
                    if floor.found && floor.n.z >= 0.7 {
                        starts.push(p - up(400.0 * floor.t));
                    }
                }
            }
        }
        self.points.clear();
        self.cells.clear();
        let mut cell_of: Vec<(i32, i32)> = Vec::new();
        let ground = |x: i32, y: i32, high: f32, low: f32| -> Option<Vec3> {
            let p = vec3(x as f32 * Self::EACH, y as f32 * Self::EACH, 0.0);
            let c = world.raycast(p + up(high), p + up(low), true);
            (c.found && c.n.z >= 0.7).then(|| p + up(high + (low - high) * c.t))
        };
        for s in &starts {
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
        self.link_ropes(&world.ropes);
        self.link_portals(world, portals);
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
            const MOST_TRIED: i32 = 4000; // points: nothing in the match waits longer than this for a way
            let mut tried = 0;
            let end = self.at(to);
            s.far[from as usize] = 0.0;
            s.before[from as usize] = -1;
            s.touched.push(from);
            open.push(self.straight_to(self.at(from), end) * STRAIGHT, from);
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
                if all > here + self.straight_to(self.at(which), end) * STRAIGHT + 0.1 {
                    continue;
                }
                let point = &self.points[which as usize];
                let walked = if sound { &point.joined } else { &point.to };
                let links = if sound { &[] } else { self.links(which) };
                let all = (walked.iter().map(|&k| (k, length(point.at - self.at(k)))))
                    .chain(links.iter().map(|l| (l.to, l.cost)));
                for (k, d) in all {
                    let d = here + d;
                    let left = self.straight_to(self.at(k), end);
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
        let route = self.route(self.nearest(from), self.nearest(to), most);
        let Some(&first) = route.first() else {
            return Vec::new();
        };
        let mut r = vec![self.at(first)];
        let mut i = 0;
        while i + 1 < route.len() {
            let mut next = i + 1;
            if self.between(route[i], route[next]).is_none() {
                const AHEAD: usize = 14;
                // as far as one walks without a portal or a rope
                let mut last = next;
                while last + 1 < route.len()
                    && last - i < AHEAD
                    && self.between(route[last], route[last + 1]).is_none()
                {
                    last += 1;
                }
                // farther each time while it is straight, and then back by halves: each try walks the whole way again
                let (mut step, mut grows) = (1, true);
                while step > 0 {
                    let to = last.min(next + step);
                    let (a, b) = (self.at(route[i]), self.at(route[to]));
                    let goes = to > next && straight(world, a, b, 35.0) && !self.meets_portal(a, b);
                    if goes {
                        next = to;
                    } else {
                        grows = false;
                    }
                    step = if goes && grows { step * 2 } else { step / 2 };
                }
            }
            i = next;
            r.push(self.at(route[i]));
        }
        r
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

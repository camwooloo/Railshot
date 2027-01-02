//! Finding a way: characters that walk around walls, up stairs and past each other.
//!
//! The ground is looked at in small squares, only where somebody searches, and then remembered. Nothing has to be prepared,
//! so levels can change, grow and be loaded in pieces while playing. A scene in which nobody walks pays nothing.
//! Long searches are spread over several steps, see `BUDGET`.

use crate::scene::Shape;
use crate::world::{PLAYER, STEP, World};
use glam::{Quat, Vec3};
use rapier3d::prelude::{
    Collider, ColliderHandle, PhysicsWorld, Pose, QueryFilter, Ray, SharedShape,
};
use std::cell::Cell;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};

/// How high somebody steps up without jumping, and how deep they let themselves down.
const STEP_UP: f32 = 0.45;
const DROP: f32 = 1.3;
/// How far a stone or an edge may stand out of the ground without people keeping away from it. Slopes don't count.
const BUMP: f32 = 0.15;
/// The steepest ground that can be walked on, as the height of its normal.
const STEEP: f32 = 0.64;
/// How many new places may be looked at in one step, for everybody together.
const BUDGET: usize = 160;
/// Squares that one search goes through before it takes the nearest it has found.
const LONGEST: usize = 24_000;
/// Remembered places. More than that, and it starts afresh.
const MOST: usize = 400_000;

/// How much room somebody needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub radius: f32,
    pub height: f32,
}

/// What is under a place. Any ray down that starts between `low` and `from` finds the same.
#[derive(Clone, Copy)]
struct Floor {
    from: f32,
    low: f32,
    /// Nothing where there is no ground, or no room to stand.
    stand: bool,
}

/// The ground as somebody of one size sees it.
struct Grid {
    room: Room,
    cell: f32,
    body: SharedShape,
    columns: HashMap<(i32, i32), Vec<Floor>>,
}

/// Who isn't part of the level: everybody who walks, and what moves right now. Bodies that have fallen never are.
type Soft = HashSet<u128>;

fn hard(soft: &Soft) -> impl Fn(ColliderHandle, &Collider) -> bool + '_ {
    move |_, c| {
        c.user_data != PLAYER
            && c.collision_groups().memberships != crate::limp::groups().memberships
            && !soft.contains(&c.user_data)
    }
}

impl Grid {
    fn new(room: Room) -> Self {
        // A little slimmer than they are, so that doors and gaps between things aren't missed.
        let radius = room.radius * 0.92;
        let (low, high) = (
            STEP_UP + radius,
            (room.height - radius).max(STEP_UP + radius + 0.01),
        );
        let body = SharedShape::capsule(Vec3::Y * low, Vec3::Y * high, radius);
        Self {
            room,
            cell: room.radius.clamp(0.3, 0.7),
            body,
            columns: HashMap::new(),
        }
    }
    fn of(&self, at: Vec3) -> (i32, i32) {
        (
            (at.x / self.cell).floor() as i32,
            (at.z / self.cell).floor() as i32,
        )
    }
    fn middle(&self, (x, z): (i32, i32), y: f32) -> Vec3 {
        Vec3::new(
            (x as f32 + 0.5) * self.cell,
            y,
            (z as f32 + 0.5) * self.cell,
        )
    }

    /// The height of the ground in a square for somebody whose feet are at `y`. Nothing where nobody can stand.
    fn floor(
        &mut self,
        physics: &PhysicsWorld,
        soft: &Soft,
        at: (i32, i32),
        y: f32,
        looked: &Cell<usize>,
    ) -> Option<f32> {
        let from = y + STEP_UP + 0.05;
        if let Some(f) = self
            .columns
            .get(&at)
            .and_then(|c| c.iter().find(|f| f.low <= from && from <= f.from))
        {
            return f.stand.then_some(f.low);
        }
        looked.set(looked.get() + 1);
        let middle = self.middle(at, from);
        let test = hard(soft);
        let filter = QueryFilter::default().predicate(&test);
        let far = STEP_UP + 0.05 + DROP + 0.5;
        let f = match physics.cast_ray_and_get_normal(
            &Ray::new(middle, Vec3::NEG_Y),
            far,
            true,
            filter,
        ) {
            None => Floor {
                from,
                low: from - far,
                stand: false,
            },
            // It begins inside of something.
            Some((_, h)) if h.time_of_impact <= 0.0 => Floor {
                from,
                low: from,
                stand: false,
            },
            Some((_, h)) => {
                let low = from - h.time_of_impact;
                let feet = Pose::from_parts(Vec3::new(middle.x, low, middle.z), Quat::IDENTITY);
                let stand = h.normal.y.abs() > STEEP
                    && physics
                        .intersect_shape(feet, &*self.body, filter)
                        .next()
                        .is_none();
                Floor { from, low, stand }
            }
        };
        let known = self.columns.entry(at).or_default();
        // The same floor, seen from higher up.
        match known
            .iter_mut()
            .find(|k| (k.low - f.low).abs() < 1e-3 && k.stand == f.stand)
        {
            Some(k) => k.from = k.from.max(f.from),
            None => known.push(f),
        }
        f.stand.then_some(f.low)
    }

    /// The nearest square where somebody can stand.
    fn near(
        &mut self,
        physics: &PhysicsWorld,
        soft: &Soft,
        at: Vec3,
        looked: &Cell<usize>,
    ) -> Option<Key> {
        let (x, z) = self.of(at);
        let mut best: Option<(f32, Key)> = None;
        for ring in 0..=4i32 {
            for (dx, dz) in (-ring..=ring)
                .flat_map(|a| (-ring..=ring).map(move |b| (a, b)))
                .filter(|(a, b)| a.abs().max(b.abs()) == ring)
            {
                let c = (x + dx, z + dz);
                if let Some(y) = self.floor(physics, soft, c, at.y, looked) {
                    let far = self.middle(c, y).distance(at);
                    if best.is_none_or(|b| far < b.0) {
                        best = Some((far, Key::of(c, y)));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|b| b.1)
    }

    /// Whether somebody can walk straight from one place to the other. With `free` there is also room on both sides,
    /// so that nobody brushes along a wall and gets caught on a stone.
    fn straight(
        &mut self,
        physics: &PhysicsWorld,
        soft: &Soft,
        from: Vec3,
        to: Vec3,
        free: bool,
        looked: &Cell<usize>,
    ) -> bool {
        let way = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
        let n = (way.length() / (self.cell * 0.5)).ceil().max(1.0) as usize;
        let side = Vec3::new(-way.z, 0.0, way.x).normalize_or_zero() * self.cell;
        let (mut y, mut last, mut rise) = (from.y, None, 0.0);
        for i in 1..=n {
            let place = from + way * (i as f32 / n as f32);
            let at = self.of(place);
            if last == Some(at) {
                continue;
            }
            last = Some(at);
            let before = y;
            match self.floor(physics, soft, at, y, looked) {
                Some(f) if (f - y).abs() <= STEP_UP => y = f,
                _ => return false,
            }
            if free {
                let [a, b] =
                    [side, -side].map(|s| self.floor(physics, soft, self.of(place + s), y, looked));
                let (Some(a), Some(b)) = (a, b) else {
                    return false;
                };
                if (a + b - 2.0 * y).abs() > BUMP || (y - before - rise).abs() > BUMP {
                    return false;
                }
                rise = y - before;
            }
        }
        (y - to.y).abs() < 1.0
    }

    fn forget(&mut self, low: Vec3, high: Vec3) {
        let more = Vec3::splat(self.room.radius + self.cell);
        let (a, b) = (self.of(low - more), self.of(high + more));
        let (wide, long) = ((b.0 - a.0 + 1) as usize, (b.1 - a.1 + 1) as usize);
        if wide.saturating_mul(long) > self.columns.len() {
            self.columns
                .retain(|c, _| c.0 < a.0 || c.0 > b.0 || c.1 < a.1 || c.1 > b.1);
        } else {
            for x in a.0..=b.0 {
                for z in a.1..=b.1 {
                    self.columns.remove(&(x, z));
                }
            }
        }
    }
}

/// A square, and which of the floors above each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key(i32, i32, i32);

impl Key {
    fn of(at: (i32, i32), y: f32) -> Self {
        Self(at.0, at.1, (y * 3.0).round() as i32)
    }
}

struct Seen {
    cost: f32,
    y: f32,
    before: Key,
    done: bool,
}

#[derive(PartialEq)]
struct Next(f32, Key);
impl Eq for Next {}
impl PartialOrd for Next {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Next {
    /// The cheapest comes first.
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0)
            .then_with(|| (o.1.0, o.1.1, o.1.2).cmp(&(self.1.0, self.1.1, self.1.2)))
    }
}

/// A way from one place to another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    /// Where to turn, with the end as the last one.
    pub points: Vec<Vec3>,
    /// It leads all the way. Otherwise it ends as near as one can get.
    pub whole: bool,
}

impl Way {
    pub fn length(&self, from: Vec3) -> f32 {
        self.points
            .iter()
            .fold((0.0, from), |(sum, last), p| (sum + last.distance(*p), *p))
            .0
    }
}

/// A search that can go on in the next step.
struct Search {
    from: Vec3,
    to: Vec3,
    goal: Option<Key>,
    open: BinaryHeap<Next>,
    seen: HashMap<Key, Seen>,
    nearest: (f32, Key),
    steps: usize,
}

const AROUND: [(i32, i32); 8] = [
    (1, 0),
    (0, 1),
    (-1, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
    (1, -1),
];

impl Search {
    fn new(
        grid: &mut Grid,
        physics: &PhysicsWorld,
        soft: &Soft,
        from: Vec3,
        to: Vec3,
        looked: &Cell<usize>,
    ) -> Option<Self> {
        let first = grid.near(physics, soft, from, looked)?;
        let goal = grid.near(physics, soft, to, looked);
        let y = grid.floor(physics, soft, (first.0, first.1), from.y, looked)?;
        let mut s = Self {
            from,
            to,
            goal,
            open: BinaryHeap::new(),
            seen: HashMap::new(),
            nearest: (f32::MAX, first),
            steps: 0,
        };
        s.seen.insert(
            first,
            Seen {
                cost: 0.0,
                y,
                before: first,
                done: false,
            },
        );
        s.open.push(Next(0.0, first));
        Some(s)
    }

    fn left(&self, grid: &Grid, k: (i32, i32), y: f32) -> f32 {
        let d = (grid.middle(k, y) - self.to).abs();
        let (long, short) = (d.x.max(d.z), d.x.min(d.z));
        long + 0.414 * short + d.y * 1.5
    }

    /// Go on until the way is found or `looked` is too much for this step.
    fn go_on(
        &mut self,
        grid: &mut Grid,
        physics: &PhysicsWorld,
        soft: &Soft,
        looked: &Cell<usize>,
        budget: usize,
    ) -> Option<Way> {
        let (began, mut easy) = (self.steps, 0);
        while let Some(Next(_, key)) = self.open.pop() {
            let Some(s) = self.seen.get_mut(&key) else {
                continue;
            };
            if s.done {
                continue;
            }
            s.done = true;
            let (cost, y) = (s.cost, s.y);
            self.steps += 1;
            easy += 1;
            let left = self.left(grid, (key.0, key.1), y);
            if left < self.nearest.0 {
                self.nearest = (left, key);
            }
            if self.goal == Some(key) {
                return Some(self.finish(grid, physics, soft, key, true, looked));
            }
            let mut open = [false; 8];
            // Beside a wall or a stone every step costs more, so that a way keeps some distance where there is room.
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| {
                grid.floor(
                    physics,
                    soft,
                    (key.0 + AROUND[i].0, key.1 + AROUND[i].1),
                    y,
                    looked,
                )
                .unwrap_or(f32::MAX)
            });
            let close = if (a + c - 2.0 * y).abs().max((b + d - 2.0 * y).abs()) > BUMP {
                grid.cell * 0.8
            } else {
                0.0
            };
            for (i, (dx, dz)) in AROUND.into_iter().enumerate() {
                // Never around a corner that the shoulders would touch.
                if i >= 4 && !(open[i - 4] && open[(i - 3) % 4]) {
                    continue;
                }
                let at = (key.0 + dx, key.1 + dz);
                let Some(f) = grid.floor(physics, soft, at, y, looked) else {
                    continue;
                };
                let up = f - y;
                if !(-DROP..=STEP_UP).contains(&up) {
                    continue;
                }
                open[i] = up >= -STEP_UP;
                let next = Key::of(at, f);
                let price = cost
                    + grid.cell * if i < 4 { 1.0 } else { 1.414 }
                    + up.abs() * 0.5
                    + if up < -STEP_UP { 2.5 } else { 0.0 }
                    + close;
                if self
                    .seen
                    .get(&next)
                    .is_none_or(|s| price < s.cost - 1e-4 && !s.done)
                {
                    self.seen.insert(
                        next,
                        Seen {
                            cost: price,
                            y: f,
                            before: key,
                            done: false,
                        },
                    );
                    self.open
                        .push(Next(price + self.left(grid, at, f) * 1.15, next));
                }
            }
            if self.steps > LONGEST {
                break;
            }
            // Places that are known already are much cheaper than new ones.
            if looked.get() + easy / 12 >= budget && self.steps > began {
                looked.set(looked.get() + easy / 12);
                return None;
            }
        }
        Some(self.finish(grid, physics, soft, self.nearest.1, false, looked))
    }

    /// Back from the end to the start, and then with as few turns as possible.
    fn finish(
        &self,
        grid: &mut Grid,
        physics: &PhysicsWorld,
        soft: &Soft,
        end: Key,
        whole: bool,
        looked: &Cell<usize>,
    ) -> Way {
        let mut all = vec![];
        let mut k = end;
        while let Some(s) = self.seen.get(&k) {
            all.push(grid.middle((k.0, k.1), s.y));
            if s.before == k {
                break;
            }
            k = s.before;
        }
        all.reverse();
        let mut points = vec![];
        let (mut i, mut at) = (0, Vec3::new(self.from.x, all[0].y, self.from.z));
        // Only somebody who stands well can leave out the first square.
        if grid.of(at) != grid.of(all[0]) {
            at = all[0];
            points.push(at);
        }
        while i + 1 < all.len() {
            // With room on both sides if there is any, and otherwise only a short piece at once.
            let far = [64, 32, 16, 8, 4, 2]
                .into_iter()
                .map(|f| (f, true))
                .chain([4, 2].into_iter().map(|f| (f, false)));
            let to = far
                .map(|(f, free)| ((i + f).min(all.len() - 1), free))
                .find(|(to, free)| grid.straight(physics, soft, at, all[*to], *free, looked))
                .map_or(i + 1, |f| f.0);
            (i, at) = (to, all[to]);
            points.push(at);
        }
        // To the very place, and not only to the middle of its square.
        if whole && grid.of(self.to) == (end.0, end.1) {
            let to = Vec3::new(self.to.x, at.y, self.to.z);
            match points.last_mut() {
                Some(p) => *p = to,
                None => points.push(to),
            }
        } else if points.is_empty() {
            points.push(at);
        }
        Way { points, whole }
    }
}

/// Where somebody goes, or what they look at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Place(Vec3),
    Object(u32),
    Player,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Walking,
    Arrived,
    /// There is no way, or something keeps them from going on. They stand as near as they could get.
    Stuck,
}

/// Somebody who finds their way.
pub struct Walker {
    room: Room,
    pub goal: Option<Goal>,
    pub state: State,
    pub speed: f32,
    /// How near is near enough.
    pub near: f32,
    /// What they keep facing. Otherwise they look where they go.
    pub watch: Option<Goal>,
    way: Way,
    /// Where the way was meant to lead when it was searched.
    meant: Vec3,
    searching: bool,
    again: f32,
    velocity: Vec3,
    /// A push from a hit, which fades.
    push: Vec3,
    fall: f32,
    blocked: f32,
    tries: u32,
    seen_changes: u32,
}

#[derive(Default)]
pub struct Nav {
    grids: Vec<Grid>,
    soft: Soft,
    pub walkers: BTreeMap<u32, Walker>,
    searches: VecDeque<(u32, Option<Search>)>,
    /// Things that move, since when they are quiet, and the space they have been in.
    stirring: BTreeMap<u32, (f32, Vec3, Vec3)>,
    /// Parts of the level that are different after the next step of physics.
    changed: Vec<(Vec3, Vec3)>,
    changes: u32,
    /// For `perf` tests: places looked at, and the most in one step.
    pub looked: usize,
    pub most: usize,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl Nav {
    fn grid(grids: &mut Vec<Grid>, room: Room) -> &mut Grid {
        // A few sizes are enough, so that people of nearly the same size share what they know.
        let to = |v: f32, by: f32| ((v / by).round() * by).max(by);
        let room = Room {
            radius: to(room.radius, 0.05).clamp(0.2, 3.0),
            height: to(room.height, 0.25),
        };
        let i = grids
            .iter()
            .position(|g| g.room == room)
            .unwrap_or_else(|| {
                grids.push(Grid::new(room));
                grids.len() - 1
            });
        &mut grids[i]
    }
    fn active(&self) -> bool {
        !self.grids.is_empty()
    }
    /// A solid thing came, went or changed.
    pub fn change(&mut self, space: Option<(Vec3, Vec3)>) {
        if self.active()
            && let Some(s) = space
        {
            self.changed.push(s);
        }
    }
    /// A solid thing has moved. While it does, it is no part of the level.
    pub fn stir(&mut self, id: u32, now: f32, space: impl FnOnce() -> Option<(Vec3, Vec3)>) {
        if !self.active() || self.walkers.contains_key(&id) {
            return;
        }
        let Some((low, high)) = space() else { return };
        let nav = &mut *self;
        let s = nav.stirring.entry(id).or_insert_with(|| {
            nav.soft.insert(id as u128);
            nav.changed.push((low, high));
            (now, low, high)
        });
        *s = (now, s.1.min(low), s.2.max(high));
    }
    /// Where a thing that moves has got to.
    pub fn follow(&mut self, id: u32, space: impl FnOnce() -> Option<(Vec3, Vec3)>) {
        if let Some(s) = self.stirring.get_mut(&id)
            && let Some((low, high)) = space()
        {
            *s = (s.0, s.1.min(low), s.2.max(high));
        }
    }
    pub fn gone(&mut self, id: u32) {
        if self.active() {
            self.soft.remove(&(id as u128));
            self.stirring.remove(&id);
            self.walkers.remove(&id);
        }
    }
    /// After a step of physics, when rays find things where they are now.
    pub fn settle(&mut self, now: f32) {
        if !self.active() {
            return;
        }
        if !self.stirring.is_empty() {
            let (soft, changed) = (&mut self.soft, &mut self.changed);
            self.stirring.retain(|id, (since, low, high)| {
                let moves = now - *since < 0.3;
                if !moves {
                    soft.remove(&(*id as u128));
                    changed.push((*low, *high));
                }
                moves
            });
        }
        if !self.changed.is_empty() {
            self.changes += 1;
            for (low, high) in std::mem::take(&mut self.changed) {
                self.grids.iter_mut().for_each(|g| g.forget(low, high));
            }
        }
        for g in self.grids.iter_mut().filter(|g| g.columns.len() > MOST) {
            g.columns.clear();
        }
    }
}

/// Where somebody can hide, and where they look out from there.
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub hide: Vec3,
    pub peek: Vec3,
}

impl World {
    fn room_of(&self, id: u32) -> Option<Room> {
        let o = self.object(id)?;
        let h = o.scale() * 0.5;
        let thin = h.x.min(h.z);
        // As wide as the physical side of characters, whose arms are spread out in the file.
        let radius = if self.library.rig(o).is_some() {
            thin.max(h.y * 0.25).min(h.y)
        } else {
            h.x.max(h.z)
        };
        Some(Room {
            radius: radius.clamp(0.15, 3.0),
            height: self.tall(id)?,
        })
    }

    /// From the feet to the top of the head. The box of a figure has some air above it, for horns and crowns.
    pub fn tall(&self, id: u32) -> Option<f32> {
        let o = self.object(id)?;
        Some(
            o.size[1]
                * if self.library.rig(o).is_some() {
                    0.84
                } else {
                    1.0
                },
        )
    }

    /// Where an object stands.
    pub fn feet_of(&self, id: u32) -> Option<Vec3> {
        let i = self.at(id)?;
        Some(self.things[i].new.0 - Vec3::Y * self.scene.objects[i].size[1] * 0.5)
    }

    fn goal_at(&self, goal: Goal, player: Option<Vec3>) -> Option<Vec3> {
        match goal {
            Goal::Place(p) => Some(p),
            Goal::Object(id) => self.feet_of(id),
            Goal::Player => player,
        }
    }

    /// Whether this object walks by itself.
    pub fn walks(&self, id: u32) -> bool {
        self.nav.walkers.contains_key(&id)
    }

    /// This object walks by itself from now on.
    pub fn walker(&mut self, id: u32) -> Option<&mut Walker> {
        let room = self.room_of(id)?;
        if !self.nav.walkers.contains_key(&id) {
            Nav::grid(&mut self.nav.grids, room);
            self.nav.soft.insert(id as u128);
            self.nav.stirring.remove(&id);
            let space = self.space_of(id);
            self.nav.change(space);
            let new = Walker {
                room,
                goal: None,
                state: State::Arrived,
                speed: 2.5,
                near: 0.3,
                watch: None,
                way: Way::default(),
                meant: Vec3::ZERO,
                searching: false,
                again: 0.0,
                velocity: Vec3::ZERO,
                push: Vec3::ZERO,
                fall: 0.0,
                blocked: 0.0,
                tries: 0,
                seen_changes: 0,
            };
            self.nav.walkers.insert(id, new);
        }
        self.nav.walkers.get_mut(&id)
    }

    pub fn walk_to(&mut self, id: u32, goal: Goal, speed: f32, near: f32) {
        if let Some(w) = self.walker(id) {
            (w.speed, w.near) = (speed, near);
            if w.goal != Some(goal) {
                // A new place asks for a new way soon, but not for a hundred of them.
                (w.goal, w.state, w.tries, w.blocked) = (Some(goal), State::Walking, 0, 0.0);
                w.again = w.again.min(0.08);
            }
        }
    }
    pub fn stop_walking(&mut self, id: u32) {
        if let Some(w) = self.nav.walkers.get_mut(&id) {
            (w.goal, w.state) = (None, State::Arrived);
            w.way.points.clear();
        }
    }
    /// Push somebody who walks.
    pub fn shove(&mut self, id: u32, by: Vec3) {
        if let Some(w) = self.walker(id) {
            w.push = flat(by).clamp_length_max(20.0);
            w.fall = by.y.clamp(0.0, 10.0);
        }
    }

    /// A way for somebody of this size, all at once. For tools and scripts that want to know it.
    pub fn find_way(&mut self, room: Room, from: Vec3, to: Vec3) -> Way {
        let nav = &mut self.nav;
        let (grid, looked) = (Nav::grid(&mut nav.grids, room), Cell::new(0));
        let Some(mut s) = Search::new(grid, &self.physics, &nav.soft, from, to, &looked) else {
            return Way::default();
        };
        s.go_on(grid, &self.physics, &nav.soft, &looked, usize::MAX)
            .unwrap_or_default()
    }

    /// Whether nothing stands between two places. Those who walk, and what can't be seen, don't count.
    pub fn clear(&self, from: Vec3, to: Vec3, except: u32) -> bool {
        self.clear_but(from, to, [except; 2])
    }
    fn clear_but(&self, from: Vec3, to: Vec3, except: [u32; 2]) -> bool {
        let way = to - from;
        let skip = |d: u128| {
            d == PLAYER
                || except.iter().any(|e| d == *e as u128)
                || u32::try_from(d).is_ok_and(|id| {
                    self.nav.walkers.contains_key(&id)
                        || self.object(id).is_some_and(|o| !o.visible)
                })
        };
        way.length() < 0.01 || self.ray(from, way, way.length() - 0.02, skip).is_none()
    }

    /// Whether `id` sees somebody whose feet are at `to` and who is this tall: within `far` metres and an opening of `angle` degrees.
    pub fn sees(&self, id: u32, to: Vec3, tall: f32, far: f32, angle: f32, except: u32) -> bool {
        let Some(i) = self.at(id) else { return false };
        let (o, (at, turn)) = (&self.scene.objects[i], self.things[i].new);
        let eyes = at + Vec3::Y * (self.tall(id).unwrap_or(o.size[1]) * 0.92 - o.size[1] * 0.5);
        let way = to + Vec3::Y * tall * 0.6 - eyes;
        if way.length_squared() > far * far {
            return false;
        }
        let ahead = flat(turn * front(o.shape)).normalize_or(Vec3::Z);
        if angle < 360.0
            && flat(way).normalize_or(ahead).dot(ahead) < (angle.to_radians() * 0.5).cos()
        {
            return false;
        }
        // Head or middle. Somebody who ducks behind a low wall is hidden.
        [0.88, 0.5]
            .iter()
            .any(|up| self.clear_but(eyes, to + Vec3::Y * tall * *up, [id, except]))
    }

    /// A place nearby that `threat` can't see, with one beside it from which they can be seen.
    pub fn find_cover(&mut self, id: u32, threat: Vec3, far: f32) -> Option<Cover> {
        let (room, feet) = (self.room_of(id)?, self.feet_of(id)?);
        let looked = Cell::new(0);
        let eyes = threat + Vec3::Y * 1.6;
        let (chest, head) = (Vec3::Y * room.height * 0.45, Vec3::Y * room.height * 0.9);
        let taken: Vec<Vec3> = self
            .nav
            .walkers
            .iter()
            .filter(|(w, _)| **w != id)
            .filter_map(|(w, a)| match a.goal {
                Some(Goal::Place(p)) => Some(p),
                _ => self.feet_of(*w),
            })
            .collect();
        let mut spots = vec![];
        for ring in 0..5 {
            let r = far * (0.15 + 0.2 * ring as f32);
            let n = 8 + ring * 3;
            for i in 0..n {
                let a = (i as f32 + ring as f32 * 0.37) / n as f32 * std::f32::consts::TAU;
                let at = feet + Vec3::new(a.sin(), 0.0, a.cos()) * r;
                let gap = flat(at - threat).length();
                if gap < 3.0 || taken.iter().any(|t| t.distance_squared(at) < 2.2) {
                    continue;
                }
                // Near, and not past whoever they hide from.
                let price = r
                    + (6.0 - gap).max(0.0) * 1.5
                    + flat(at - feet)
                        .normalize_or_zero()
                        .dot(flat(threat - feet).normalize_or_zero())
                        .max(0.0)
                        * r
                        * 0.6;
                spots.push((price, at));
            }
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, at) in spots {
            let nav = &mut self.nav;
            let grid = Nav::grid(&mut nav.grids, room);
            let Some(y) = grid.floor(&self.physics, &nav.soft, grid.of(at), feet.y, &looked) else {
                continue;
            };
            let hide = grid.middle(grid.of(at), y);
            if self.clear(eyes, hide + chest, id) || self.clear(eyes, hide + head, id) {
                continue;
            }
            let side = flat(threat - hide).normalize_or(Vec3::X).cross(Vec3::Y);
            for by in [0.7, -0.7, 1.2, -1.2, 1.8, -1.8] {
                let peek = hide + side * by;
                let nav = &mut self.nav;
                let grid = Nav::grid(&mut nav.grids, room);
                if grid.straight(&self.physics, &nav.soft, hide, peek, false, &looked)
                    && self.clear(eyes, peek + chest, id)
                {
                    return Some(Cover { hide, peek });
                }
            }
        }
        None
    }

    /// Everybody who walks goes on a little. `player` is where the player stands, and how wide they are.
    pub fn walk(&mut self, player: Option<(Vec3, f32)>) {
        if self.nav.walkers.is_empty() {
            return;
        }
        let mut nav = std::mem::take(&mut self.nav);
        let looked = Cell::new(0);
        self.search(&mut nav, &looked);
        // Who is far away in an open world sleeps, along with the floors around them.
        let places: Vec<(u32, Vec3, f32, Vec3)> = nav
            .walkers
            .iter()
            .filter(|(id, _)| self.object(**id).is_some_and(|o| !o.asleep))
            .filter_map(|(id, w)| Some((*id, self.feet_of(*id)?, w.room.radius, w.velocity)))
            .collect();
        for (n, (id, feet, radius, _)) in places.iter().enumerate() {
            let Some(w) = nav.walkers.get_mut(id) else {
                continue;
            };
            self.walk_one(
                w,
                *id,
                n,
                *feet,
                *radius,
                &places,
                player,
                &mut nav.grids,
                &nav.soft,
                &mut nav.searches,
                nav.changes,
                &looked,
            );
        }
        nav.looked += looked.get();
        nav.most = nav.most.max(looked.get());
        // Nothing of this is touched by moving those who walk.
        self.nav = nav;
        for (id, pose) in std::mem::take(&mut self.walked) {
            self.set_pose(id, pose.0, pose.1, false);
        }
    }

    fn search(&self, nav: &mut Nav, looked: &Cell<usize>) {
        while let Some((id, search)) = nav.searches.pop_front() {
            let (Some(w), Some(feet)) = (nav.walkers.get_mut(&id), self.feet_of(id)) else {
                continue;
            };
            let grid = Nav::grid(&mut nav.grids, w.room);
            let Some(mut s) = search
                .or_else(|| Search::new(grid, &self.physics, &nav.soft, feet, w.meant, looked))
            else {
                (w.searching, w.again, w.way) = (false, 0.6, Way::default());
                w.state = State::Stuck;
                continue;
            };
            match s.go_on(grid, &self.physics, &nav.soft, looked, BUDGET) {
                Some(way) => {
                    w.searching = false;
                    if w.goal.is_some() {
                        // While it was searched, they may have gone on along the old way.
                        w.way = way;
                        while w.way.points.len() > 1
                            && flat(w.way.points[0] - feet).length() < w.room.radius
                        {
                            w.way.points.remove(0);
                        }
                    }
                }
                None => {
                    nav.searches.push_front((id, Some(s)));
                    return;
                }
            }
            if looked.get() >= BUDGET {
                return;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_one(
        &mut self,
        w: &mut Walker,
        id: u32,
        n: usize,
        feet: Vec3,
        radius: f32,
        others: &[(u32, Vec3, f32, Vec3)],
        player: Option<(Vec3, f32)>,
        grids: &mut Vec<Grid>,
        soft: &Soft,
        searches: &mut VecDeque<(u32, Option<Search>)>,
        changes: u32,
        looked: &Cell<usize>,
    ) {
        let Some(i) = self.at(id) else { return };
        let grid = Nav::grid(grids, w.room);
        let to = w.goal.and_then(|g| self.goal_at(g, player.map(|p| p.0)));
        let mut wish = Vec3::ZERO;
        w.again -= STEP;
        if let Some(to) = to {
            let gap = flat(to - feet).length();
            if gap <= w.near && (to.y - feet.y).abs() < 1.2 + w.near * 0.5 {
                w.state = State::Arrived;
                w.way.points.clear();
                (w.tries, w.blocked) = (0, 0.0);
            } else {
                let moved = w.meant.distance(to) > 0.35 + gap * 0.12;
                let need = w.way.points.is_empty() || moved || w.seen_changes != changes;
                if w.state == State::Arrived {
                    // Whoever they follow has gone on. A little room keeps them from stepping after every move.
                    if gap > w.near + 0.25 || matches!(w.goal, Some(Goal::Place(_))) {
                        w.state = State::Walking
                    }
                }
                if w.state != State::Arrived && need && !w.searching && w.again <= 0.0 {
                    (w.meant, w.searching, w.seen_changes) = (to, true, changes);
                    w.again = if w.state == State::Stuck {
                        2.0
                    } else {
                        (gap * 0.03).clamp(0.25, 1.2)
                    };
                    if moved {
                        w.tries = 0
                    }
                    searches.push_back((id, None));
                }
                if w.state != State::Arrived
                    && let Some(next) = w.way.points.first().copied()
                {
                    let last = w.way.points.len() == 1;
                    let way = flat(next - feet);
                    let left = way.length();
                    if left < if last { 0.06 } else { radius.min(0.35) } {
                        w.way.points.remove(0);
                        if last && !w.searching {
                            // The end of a way that doesn't lead all the way.
                            w.state = if w.way.whole && !moved {
                                State::Arrived
                            } else {
                                State::Stuck
                            };
                        }
                    } else {
                        w.state = State::Walking;
                        wish = way / left
                            * w.speed
                            * if last {
                                (left / 0.4).clamp(0.3, 1.0)
                            } else {
                                1.0
                            };
                    }
                }
            }
        }

        // Keep apart from each other, and go around whoever comes the other way.
        let mut aside = Vec3::ZERO;
        let ahead = wish.normalize_or_zero();
        for (m, (_, at, r, speed)) in others.iter().enumerate() {
            let gap = feet - *at;
            let near = radius + r + 0.9;
            if m == n || gap.x.abs() > near || gap.z.abs() > near || gap.y.abs() > 1.6 {
                continue;
            }
            let gap = flat(gap);
            let far = gap.length();
            let out = if far > 0.01 {
                gap / far
            } else {
                Quat::from_rotation_y(n as f32 * 2.4) * Vec3::X
            };
            let inside = radius + r + 0.06 - far;
            if inside > 0.0 {
                aside += out * (inside * 9.0).min(2.5);
            }
            if ahead != Vec3::ZERO
                && far < near
                && -out.dot(ahead) > 0.3
                && speed.dot(ahead) < w.speed * 0.6
            {
                let left = ahead.cross(Vec3::Y);
                // Past the nearer side, and to the same side for both when they meet head on.
                let side = if left.dot(-out).abs() < 0.12 {
                    1.0
                } else {
                    -left.dot(-out).signum()
                };
                aside += left * side * (1.0 - (far - radius - r).max(0.0) / 0.9) * w.speed * 0.8;
            }
        }
        if let Some((at, r)) = player {
            let gap = feet - at;
            let inside = radius + r + 0.05 - flat(gap).length();
            if inside > 0.0 && gap.y.abs() < 1.6 {
                aside += flat(gap).normalize_or(Vec3::X) * (inside * 9.0).min(2.5);
            }
        }
        let want = (wish + aside).clamp_length_max(w.speed.max(2.5));
        w.velocity += (want - w.velocity)
            * (1.0 - (-STEP * if want == Vec3::ZERO { 14.0 } else { 9.0 }).exp());
        if w.velocity.length_squared() < 1e-5 {
            w.velocity = Vec3::ZERO;
        }
        w.push *= 1.0 - 5.0 * STEP;
        if w.push.length_squared() < 0.01 {
            w.push = Vec3::ZERO;
        }

        let go = (w.velocity + w.push) * STEP;
        let mut at = feet;
        if go != Vec3::ZERO {
            let here = grid
                .floor(&self.physics, soft, grid.of(feet), feet.y, looked)
                .is_some();
            // Whoever stands badly, such as right beside a wall, may leave. Everybody else stays where there is room.
            let mut can = |to: Vec3| {
                grid.of(to) == grid.of(feet)
                    || !here
                    || grid
                        .floor(&self.physics, soft, grid.of(to), feet.y, looked)
                        .is_some()
            };
            let tries = [go, Vec3::new(go.x, 0.0, 0.0), Vec3::new(0.0, 0.0, go.z)];
            match tries
                .into_iter()
                .find(|t| *t != Vec3::ZERO && can(feet + *t))
            {
                Some(t) => at += t,
                None => (w.velocity, w.push) = (Vec3::ZERO, Vec3::ZERO),
            }
        }
        // Standing in the way of each other for too long asks for another way.
        if wish != Vec3::ZERO {
            let went = flat(at - feet).dot(ahead) / STEP;
            w.blocked = if went < w.speed * 0.15 {
                w.blocked + STEP
            } else {
                (w.blocked - STEP * 2.0).max(0.0)
            };
            if w.blocked > 0.7 {
                (w.blocked, w.again, w.tries) = (0.0, 0.0, w.tries + 1);
                w.way.points.clear();
                if w.tries > 3 {
                    (w.state, w.again) = (State::Stuck, 1.5);
                }
            }
        }

        // On the ground, and softly up and down steps.
        if at != feet || w.fall != 0.0 || n as u32 % 16 == (self.time / STEP) as u32 % 16 {
            let test = hard(soft);
            let filter = QueryFilter::default().predicate(&test);
            let ray = Ray::new(at + Vec3::Y * (STEP_UP + 0.05), Vec3::NEG_Y);
            let ground = self
                .physics
                .cast_ray(&ray, 60.0, true, filter)
                .map(|(_, far)| at.y + STEP_UP + 0.05 - far);
            match ground {
                Some(y) if w.fall <= 0.0 && y > at.y - 0.3 => {
                    let gap = y - at.y;
                    at.y = if gap.abs() < 0.002 {
                        y
                    } else {
                        at.y + gap * (1.0 - (-STEP * 20.0).exp())
                    };
                    w.fall = 0.0;
                }
                _ => {
                    // `fall` is the speed upwards.
                    w.fall -= 17.0 * STEP;
                    at.y += w.fall * STEP;
                    if let Some(y) = ground.filter(|y| at.y <= *y && w.fall < 0.0) {
                        (at.y, w.fall) = (y, 0.0);
                    }
                }
            }
        }

        let o = &self.scene.objects[i];
        let (old, turn) = self.things[i].new;
        let look = w
            .watch
            .and_then(|g| self.goal_at(g, player.map(|p| p.0)))
            .map(|p| flat(p - feet))
            .or_else(|| (w.velocity.length() > 0.3 && wish != Vec3::ZERO).then_some(w.velocity));
        let mut new = turn;
        if let Some(d) = look.and_then(Vec3::try_normalize) {
            let f = front(o.shape);
            let to = Quat::from_rotation_y(d.x.atan2(d.z) - f.x.atan2(f.z));
            new = if turn.dot(to).abs() > 0.999_99 {
                turn
            } else {
                turn.slerp(to, 1.0 - (-STEP * 10.0).exp())
            };
        }
        let middle = at + Vec3::Y * o.size[1] * 0.5;
        if middle.distance_squared(old) > 1e-10 || new != turn {
            self.walked.push((id, (middle, new)));
        }
    }
}

/// Models look towards +Z in their files. Plain shapes look towards -Z, as scripts turn them.
pub fn front(shape: Shape) -> Vec3 {
    if shape == Shape::Model {
        Vec3::Z
    } else {
        Vec3::NEG_Z
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Object, Scene};
    use std::rc::Rc;

    fn block(at: [f32; 3], size: [f32; 3]) -> Object {
        Object {
            position: at,
            size,
            ..Default::default()
        }
    }
    fn world(objects: Vec<Object>) -> World {
        let mut s = Scene::default();
        s.add(block([0.0, -0.5, 0.0], [60.0, 1.0, 60.0]));
        for o in objects {
            s.add(o);
        }
        let mut w = World::new(&s, Rc::default());
        w.physics.step();
        w
    }
    fn walker(w: &mut World, at: [f32; 3]) -> u32 {
        let id = w
            .spawn(Object {
                name: "Guard".into(),
                position: [at[0], at[1] + 0.9, at[2]],
                size: [0.6, 1.8, 0.6],
                ..Default::default()
            })
            .unwrap();
        w.walker(id);
        w.physics_step();
        id
    }
    fn go(w: &mut World, seconds: f32) {
        for _ in 0..(seconds / STEP) as usize {
            w.begin_step();
            w.walk(None);
            w.physics_step();
        }
    }
    const ROOM: Room = Room {
        radius: 0.3,
        height: 1.8,
    };

    #[test]
    fn goes_around_a_wall_and_through_a_door() {
        // A wall across everything, with a door far to the side.
        let mut w = world(vec![
            block([-16.0, 1.5, 0.0], [28.0, 3.0, 0.3]),
            block([16.0, 1.5, 0.0], [34.0, 3.0, 0.3]),
        ]);
        let way = w.find_way(ROOM, Vec3::new(5.0, 0.0, 4.0), Vec3::new(5.0, 0.0, -4.0));
        assert!(
            way.whole && way.length(Vec3::new(5.0, 0.0, 4.0)) < 17.0,
            "{way:?}"
        );
        assert!(
            way.points
                .iter()
                .any(|p| (-2.1..-0.9).contains(&p.x) && p.z.abs() < 1.5),
            "through the door: {way:?}"
        );
        assert!(way.points.len() <= 6, "with few turns: {way:?}");
        let id = walker(&mut w, [5.0, 0.0, 4.0]);
        w.walk_to(id, Goal::Place(Vec3::new(5.0, 0.0, -4.0)), 4.0, 0.3);
        go(&mut w, 6.0);
        let at = w.feet_of(id).unwrap();
        assert!(
            at.distance(Vec3::new(5.0, 0.0, -4.0)) < 0.35
                && w.nav.walkers[&id].state == State::Arrived,
            "{at}"
        );
    }

    #[test]
    fn walks_over_hills_and_sleeps_when_far_away() {
        let mut s = Scene::default();
        let land = |s: &mut Scene, op: serde_json::Value| drop(crate::land::apply(s, &op).unwrap());
        land(
            &mut s,
            serde_json::json!({"op": "land", "do": "make", "shape": "flat", "size": 128}),
        );
        land(
            &mut s,
            serde_json::json!({"op": "land", "do": "raise", "at": [0, 0], "radius": 14, "amount": 3, "soft": 1}),
        );
        let on = |w: &World, x: f32, z: f32| {
            Vec3::new(
                x,
                w.scene.land.as_ref().unwrap().height(glam::Vec2::new(x, z)),
                z,
            )
        };
        let mut w = World::new(&s, Rc::default());
        w.shape_land();
        w.physics.step();
        let (a, b) = (on(&w, 0.0, 18.0), on(&w, 0.0, 0.0));
        assert!(b.y > a.y + 2.0, "{a} {b}");
        let id = walker(&mut w, a.to_array());
        w.walk_to(id, Goal::Place(b), 4.0, 0.3);
        go(&mut w, 7.0);
        let at = w.feet_of(id).unwrap();
        assert!(at.distance(b) < 0.5, "up the hill: {at}, not {b}");
        // A ridge that grows in the middle of the game is in the way at once.
        let far = on(&w, 0.0, -30.0);
        assert!(w.find_way(ROOM, b, far).whole);
        land(
            &mut w.scene,
            serde_json::json!({"op": "land", "do": "raise", "along": [[-64, -22], [64, -22]], "radius": 4, "amount": 20, "soft": 0.2}),
        );
        w.shape_land();
        w.physics_step();
        assert!(!w.find_way(ROOM, b, far).whole);
        // Far away from the player they wait.
        w.walk_to(id, Goal::Place(a), 4.0, 0.3);
        w.scene.load_distance = 50.0;
        w.keep_near(Vec3::X * 1000.0);
        go(&mut w, 1.0);
        assert!(w.feet_of(id).unwrap().distance(at) < 0.01);
        w.keep_near(Vec3::ZERO);
        go(&mut w, 7.0);
        assert!(w.feet_of(id).unwrap().distance(a) < 0.5);
    }

    #[test]
    fn climbs_stairs_to_another_floor_and_comes_as_near_as_it_can() {
        let mut parts: Vec<Object> = (0..10)
            .map(|i| {
                block(
                    [0.0, 0.15 * (i + 1) as f32, -(i as f32) * 0.5],
                    [2.0, 0.3 * (i + 1) as f32, 0.5],
                )
            })
            .collect();
        // A floor above, with the same squares as the ground below it.
        parts.push(block([6.0, 2.9, -7.0], [14.0, 0.2, 4.5]));
        // And a place that can't be reached.
        parts.push(block([-15.0, 2.0, 10.0], [3.0, 4.0, 3.0]));
        let mut w = world(parts);
        let way = w.find_way(ROOM, Vec3::new(6.0, 0.0, -7.0), Vec3::new(8.0, 3.0, -7.0));
        assert!(
            way.whole
                && way.points.last().unwrap().y > 2.9
                && way.points.iter().any(|p| p.x.abs() < 1.2),
            "{way:?}"
        );
        let way = w.find_way(
            ROOM,
            Vec3::ZERO + Vec3::Z * 3.0,
            Vec3::new(-15.0, 4.0, 10.0),
        );
        let end = *way.points.last().unwrap();
        assert!(
            !way.whole && end.y < 0.1 && flat(end - Vec3::new(-15.0, 0.0, 10.0)).length() < 3.0,
            "{way:?}"
        );
    }

    #[test]
    fn a_door_that_opens_makes_a_new_way() {
        let mut w = world(vec![
            block([-15.6, 1.5, 0.0], [29.0, 3.0, 0.3]),
            block([15.6, 1.5, 0.0], [29.0, 3.0, 0.3]),
            Object {
                name: "Door".into(),
                ..block([0.0, 1.5, 0.0], [2.2, 3.0, 0.3])
            },
        ]);
        let door = w
            .scene
            .objects
            .iter()
            .find(|o| o.name == "Door")
            .unwrap()
            .id;
        let (from, to) = (Vec3::new(0.0, 0.0, 4.0), Vec3::new(0.0, 0.0, -4.0));
        assert!(!w.find_way(ROOM, from, to).whole);
        let id = walker(&mut w, [0.0, 0.0, 4.0]);
        w.walk_to(id, Goal::Place(to), 3.0, 0.3);
        go(&mut w, 3.0);
        assert!(w.nav.walkers[&id].state == State::Stuck && w.feet_of(id).unwrap().z > 0.0);
        // Up it goes, in a second.
        for i in 0..120 {
            w.begin_step();
            w.set_pose(
                door,
                Vec3::new(0.0, 1.5 + i as f32 / 40.0, 0.0),
                Quat::IDENTITY,
                false,
            );
            w.walk(None);
            w.physics_step();
        }
        go(&mut w, 6.0);
        assert!(
            w.feet_of(id).unwrap().distance(to) < 0.4,
            "{:?}",
            w.feet_of(id)
        );
        // And shut again.
        w.set_pose(door, Vec3::new(0.0, 1.5, 0.0), Quat::IDENTITY, false);
        go(&mut w, 1.0);
        assert!(!w.find_way(ROOM, from, to).whole);
    }

    #[test]
    fn two_who_meet_in_a_hall_get_past_each_other() {
        let mut w = world(vec![
            block([0.0, 1.5, 1.6], [30.0, 3.0, 0.3]),
            block([0.0, 1.5, -1.6], [30.0, 3.0, 0.3]),
        ]);
        let (a, b) = (
            walker(&mut w, [-6.0, 0.0, 0.0]),
            walker(&mut w, [6.0, 0.0, 0.0]),
        );
        w.walk_to(a, Goal::Place(Vec3::new(6.0, 0.0, 0.0)), 3.0, 0.3);
        w.walk_to(b, Goal::Place(Vec3::new(-6.0, 0.0, 0.0)), 3.0, 0.3);
        let mut nearest = f32::MAX;
        for _ in 0..50 {
            go(&mut w, 0.13);
            nearest = nearest.min(w.feet_of(a).unwrap().distance(w.feet_of(b).unwrap()));
        }
        assert!(
            w.feet_of(a).unwrap().x > 5.5 && w.feet_of(b).unwrap().x < -5.5,
            "{:?} {:?}",
            w.feet_of(a),
            w.feet_of(b)
        );
        assert!(nearest > 0.45, "they walked through each other: {nearest}");
    }

    #[test]
    fn sees_and_hides() {
        let mut w = world(vec![block([0.0, 1.5, 0.0], [3.0, 3.0, 0.4])]);
        let id = walker(&mut w, [0.0, 0.0, 3.0]);
        // A plain shape looks towards -Z, where the wall is.
        assert!(!w.sees(id, Vec3::new(0.0, 0.0, -3.0), 1.8, 20.0, 120.0, 0));
        assert!(w.sees(id, Vec3::new(5.0, 0.0, -3.0), 1.8, 20.0, 120.0, 0));
        assert!(
            !w.sees(id, Vec3::new(0.0, 0.0, 6.0), 1.8, 20.0, 120.0, 0),
            "behind its back"
        );
        assert!(
            !w.sees(id, Vec3::new(5.0, 0.0, -3.0), 1.8, 5.0, 120.0, 0),
            "too far"
        );
        w.set_pose(id, Vec3::new(5.0, 0.9, 3.0), Quat::IDENTITY, true);
        go(&mut w, 0.1);
        let threat = Vec3::new(0.0, 0.0, -8.0);
        let c = w
            .find_cover(id, threat, 12.0)
            .expect("there is a wall to hide behind");
        let eyes = threat + Vec3::Y * 1.6;
        assert!(
            !w.clear(eyes, c.hide + Vec3::Y, id) && w.clear(eyes, c.peek + Vec3::Y * 0.8, id),
            "{c:?}"
        );
    }

    #[test]
    fn searches_are_spread_over_steps() {
        let mut w = world(vec![block([0.0, 1.5, 0.0], [50.0, 3.0, 0.3])]);
        let ids: Vec<u32> = (0..12)
            .map(|i| walker(&mut w, [i as f32 * 1.5 - 9.0, 0.0, 6.0]))
            .collect();
        for id in &ids {
            w.walk_to(*id, Goal::Place(Vec3::new(0.0, 0.0, -9.0)), 4.0, 2.5);
        }
        let began = std::time::Instant::now();
        go(&mut w, 20.0);
        println!(
            "{:.3} ms a step for 12 who walk, {} places looked at, at most {} in a step",
            began.elapsed().as_secs_f32() * 1000.0 / 2400.0,
            w.nav.looked,
            w.nav.most
        );
        assert!(w.nav.most < BUDGET * 4, "{} in one step", w.nav.most);
        let there = ids
            .iter()
            .filter(|id| w.feet_of(**id).unwrap().z < -4.0)
            .count();
        assert_eq!(
            there,
            12,
            "{:?}",
            ids.iter()
                .map(|id| (
                    w.feet_of(*id).unwrap(),
                    w.nav.walkers[id].state,
                    w.nav.walkers[id].way.clone()
                ))
                .collect::<Vec<_>>()
        );
    }
}

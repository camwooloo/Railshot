//! Maps drawn as text: a few rows of letters, each letter a place of 4 x 4 m, become a whole place with walls, houses, stairs and cover.
//! The change `plan` makes one or changes the one that is there, and always answers with what matters in a map for two sides: how long the
//! ways are, how many lead to each goal and how far one can see.

use crate::assets::Library;
use crate::doc::apply;
use crate::scene::{Object, Scene, Shape};
use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use serde_json::{Value, json};
use std::collections::VecDeque;

/// What the change `plan` takes. AI tools read it.
pub const GUIDE: &str = "A plan is a map drawn as text. rows: lines of the same length from north (-Z) to south, one letter for each place of 4 x 4 m.
  #  building, with walls, windows and houses made by themselves. Everything outside is building too
  .  open ground    =  the same under a roof    A B C  ground of a goal    S T  where the two sides start, S attacks and T defends
  ^ v < >  stairs or a ramp that rise to that side. The place ahead is 1 m (ramp) or 2 m (stairs) higher than the one behind
  D  doorway    G  wide arch    W  window to look through. All three only between two buildings
  Cover on open ground: x crate, X large crate, s stacked crates, b barrier, l low wall, p planter, o column, g generator, r cable drum, c long case
heights: as many lines of digits 0 to 3, how many metres each place lies above the ground. Buildings and stairs don't need one. Leave it out for level maps.
colours: the variants 1 to 4 that walls may have, such as [1, 3]. seed: another number, other windows and decoration on the same plan.
A plan replaces the one before it in the scene and leaves every other object alone. Without rows it only answers with the plan that is there and its numbers.
What good maps for two teams have in common: the defenders reach each goal 3 to 8 seconds before the attackers. Two to four ways lead into each goal, one of them
narrow or roofed. A middle joins both halves, and whoever holds it can go either way. No view is longer than 45 m, and long views have cover every 8 to 12 m.
Corners are where fights happen: put cover so that it can be passed on two sides. Draw your own, never the layout of an existing game.
Play it with open_shooter on the map Scene, or with the op weapons and enemies.";

/// Metres of one place.
pub const CELL: f32 = 4.0;
/// How fast somebody runs with a rifle in the hands.
const PACE: f32 = 5.4;
const MOST: usize = 64;
/// Objects that belong to the plan carry this.
const MARK: &str = "plan";
/// Houses stand around it, so many places deep.
const AROUND: i32 = 2;
const COVER: &str = "xXsblpogrc";

#[derive(Clone)]
struct Plan {
    wide: i32,
    high: i32,
    kinds: Vec<char>,
    /// In metres. Of stairs the lower end.
    levels: Vec<i32>,
    /// Of stairs, how much they rise.
    rises: Vec<i32>,
}

const SIDES: [IVec2; 4] = [ivec2(0, -1), ivec2(1, 0), ivec2(0, 1), ivec2(-1, 0)];

fn way_of(k: char) -> Option<IVec2> {
    "^>v<".find(k).map(|i| SIDES[i])
}
/// The turn with which the front of a block looks to a side. Theirs is +Z.
fn facing(side: IVec2) -> f32 {
    (side.x as f32).atan2(side.y as f32).to_degrees()
}

impl Plan {
    fn read(rows: &[String], heights: &[String]) -> Result<Self, String> {
        let (high, wide) = (rows.len(), rows.first().map_or(0, |r| r.chars().count()));
        if !(3..=MOST).contains(&high) || !(3..=MOST).contains(&wide) {
            return Err(format!(
                "a plan has 3 to {MOST} rows with 3 to {MOST} letters each"
            ));
        }
        if let Some((i, r)) = rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.chars().count() != wide)
        {
            return Err(format!(
                "row {i} has {} letters, and the first one {wide}",
                r.chars().count()
            ));
        }
        if !heights.is_empty()
            && (heights.len() != high || heights.iter().any(|h| h.chars().count() != wide))
        {
            return Err("'heights' needs the same size as 'rows'".into());
        }
        let kinds: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
        if let Some(k) = kinds
            .iter()
            .find(|k| !"#.=ABCDSTGW^v<>".contains(**k) && !COVER.contains(**k))
        {
            return Err(format!("'{k}' means nothing in a plan"));
        }
        let levels = if heights.is_empty() {
            vec![0; kinds.len()]
        } else {
            heights
                .iter()
                .flat_map(|h| h.chars())
                .map(|c| c.to_digit(4).unwrap_or(0) as i32)
                .collect()
        };
        let mut p = Self {
            wide: wide as i32,
            high: high as i32,
            rises: vec![0; kinds.len()],
            kinds,
            levels,
        };
        for c in p.all() {
            let Some(way) = way_of(p.kind(c)) else {
                continue;
            };
            if !p.open(c + way)
                || !p.open(c - way)
                || way_of(p.kind(c + way)).is_some()
                || way_of(p.kind(c - way)).is_some()
            {
                return Err(format!(
                    "the stairs in row {}, place {} need open ground ahead and behind",
                    c.y, c.x
                ));
            }
            let (low, top) = (p.level(c - way), p.level(c + way));
            if !(1..=2).contains(&(top - low)) {
                return Err(format!(
                    "the stairs in row {}, place {} rise from {low} to {top}. They can rise 1 or 2",
                    c.y, c.x
                ));
            }
            let i = p.index(c).unwrap_or(0);
            (p.levels[i], p.rises[i]) = (low, top - low);
        }
        if let Some(c) = p.all().find(|c| p.is_door(*c) && p.across(*c).is_none()) {
            return Err(format!(
                "the {} in row {}, place {} has to stand between two buildings",
                p.kind(c),
                c.y,
                c.x
            ));
        }
        Ok(p)
    }
    fn index(&self, c: IVec2) -> Option<usize> {
        (c.x >= 0 && c.y >= 0 && c.x < self.wide && c.y < self.high)
            .then(|| (c.y * self.wide + c.x) as usize)
    }
    fn kind(&self, c: IVec2) -> char {
        self.index(c).map_or('#', |i| self.kinds[i])
    }
    fn level(&self, c: IVec2) -> i32 {
        self.index(c).map_or(0, |i| self.levels[i])
    }
    fn open(&self, c: IVec2) -> bool {
        self.kind(c) != '#'
    }
    fn all(&self) -> impl Iterator<Item = IVec2> + use<> {
        let wide = self.wide;
        (0..self.wide * self.high).map(move |i| ivec2(i % wide, i / wide))
    }
    /// The middle of a place, on its ground.
    fn at(&self, c: IVec2) -> Vec3 {
        vec3(
            (c.x as f32 + 0.5 - self.wide as f32 * 0.5) * CELL,
            self.level(c) as f32,
            (c.y as f32 + 0.5 - self.high as f32 * 0.5) * CELL,
        )
    }
    /// The side along which a wall with an opening stands here: from building to building.
    fn across(&self, c: IVec2) -> Option<IVec2> {
        [ivec2(1, 0), ivec2(0, 1)]
            .into_iter()
            .find(|s| !self.open(c + *s) && !self.open(c - *s))
    }
    fn is_door(&self, c: IVec2) -> bool {
        matches!(self.kind(c), 'D' | 'G' | 'W')
    }
    /// Whether one can go from a place to the one beside it.
    fn goes(&self, a: IVec2, side: IVec2) -> bool {
        let b = a + side;
        if !self.open(b) || self.kind(a) == 'W' || self.kind(b) == 'W' {
            return false;
        }
        // Stairs are open at both ends. From the sides one can only drop off them.
        let height = |c: IVec2, toward: IVec2| match way_of(self.kind(c)) {
            Some(w) if w == toward => self.level(c) + self.rises[self.index(c).unwrap_or(0)],
            _ => self.level(c),
        };
        if way_of(self.kind(b)).is_some_and(|w| w != side && w != -side)
            && self.level(b) > self.level(a)
        {
            return false;
        }
        height(b, -side) <= height(a, side)
    }
    /// Seconds to every place from the nearest of some.
    fn seconds(&self, from: &[IVec2], backwards: bool) -> Vec<f32> {
        let mut far = vec![f32::INFINITY; self.kinds.len()];
        let mut next: VecDeque<IVec2> = from.iter().copied().collect();
        from.iter()
            .filter_map(|c| self.index(*c))
            .for_each(|i| far[i] = 0.0);
        let goes = |a: IVec2, s: IVec2| {
            if backwards {
                self.goes(a + s, -s)
            } else {
                self.goes(a, s)
            }
        };
        while let Some(c) = next.pop_front() {
            let here = far[self.index(c).unwrap_or(0)];
            let mut go = |to: IVec2, long: f32| {
                let i = self.index(to).unwrap_or(0);
                if here + long < far[i] - 1e-3 {
                    far[i] = here + long;
                    next.push_back(to);
                }
            };
            for (k, s) in SIDES.into_iter().enumerate() {
                if !self.open(c + s) || !goes(c, s) {
                    continue;
                }
                go(c + s, CELL / PACE);
                // Across a corner, where both ways around it are free.
                let t = SIDES[(k + 1) % 4];
                if self.open(c + t)
                    && self.open(c + s + t)
                    && goes(c, t)
                    && goes(c + s, t)
                    && goes(c + t, s)
                {
                    go(c + s + t, CELL * std::f32::consts::SQRT_2 / PACE);
                }
            }
        }
        far
    }
    /// Whether somebody standing in the middle of a place sees somebody in another one.
    fn sees(&self, a: IVec2, b: IVec2) -> bool {
        const EYE: f32 = 1.6;
        let (p, q) = (self.at(a), self.at(b));
        let steps = (p.distance(q) / 0.5).ceil() as i32;
        (1..steps).all(|k| {
            let m = p.lerp(q, k as f32 / steps as f32) + Vec3::Y * EYE;
            let c = (vec2(m.x, m.z) / CELL + vec2(self.wide as f32, self.high as f32) * 0.5)
                .floor()
                .as_ivec2();
            let off = vec2(m.x, m.z) - vec2(self.at(c).x, self.at(c).z);
            let ground = self.level(c) as f32;
            let free = match self.kind(c) {
                '#' => false,
                // Only through the opening.
                'D' | 'G' | 'W' => {
                    let along = if self.across(c) == Some(ivec2(1, 0)) {
                        off
                    } else {
                        vec2(off.y, off.x)
                    };
                    along.y.abs() > 0.3
                        || along.x.abs() < if self.kind(c) == 'G' { 1.5 } else { 0.9 }
                }
                'X' | 's' | 'g' => off.length() > 1.0,
                'o' => off.length() > 0.5,
                _ => true,
            };
            free && m.y > ground + 0.1
        })
    }
    fn of(&self, kind: char) -> Vec<IVec2> {
        self.all().filter(|c| self.kind(*c) == kind).collect()
    }

    /// What one wants to know about a map before walking through it.
    fn report(&self) -> Value {
        let (one, two) = (self.of('S'), self.of('T'));
        let (attack, defend) = (self.seconds(&one, false), self.seconds(&two, false));
        let least = |all: &[IVec2], far: &[f32]| {
            all.iter()
                .filter_map(|c| self.index(*c))
                .map(|i| far[i])
                .fold(f32::INFINITY, f32::min)
        };
        let tenth = |s: f32| {
            if s.is_finite() {
                json!((f64::from(s) * 10.0).round() / 10.0)
            } else {
                Value::Null
            }
        };
        let (mut goals, mut notes) = (vec![], vec![]);
        for g in "ABC".chars() {
            let (ground, name) = (self.of(g), g);
            if ground.is_empty() {
                continue;
            }
            let (a, d, ways) = (
                least(&ground, &attack),
                least(&ground, &defend),
                self.ways(&ground),
            );
            if !one.is_empty() && !a.is_finite() || !two.is_empty() && !d.is_finite() {
                notes.push(format!("{name} can't be reached from every start"));
            } else if !one.is_empty() && !two.is_empty() {
                match a - d {
                    lead if lead < 2.0 => notes.push(format!("the attackers are at {name} {} the defenders. Let them go {:.0} m further", if lead < 0.0 { "before" } else { "almost as soon as" }, (3.5 - lead) * PACE)),
                    lead if lead > 8.5 => notes.push(format!("the defenders are at {name} {lead:.0} seconds early, which makes it hard to attack")),
                    _ => {}
                }
            }
            if ways < 2 {
                notes.push(format!("only one way leads to {name}"));
            }
            goals.push(json!({ "goal": name.to_string(), "attackers_seconds": tenth(a), "defenders_seconds": tenth(d), "ways_in": ways }));
        }
        let open: Vec<IVec2> = self.all().filter(|c| self.open(*c)).collect();
        let (mut longest, mut far) = (0.0f32, None);
        for (i, a) in open.iter().enumerate() {
            for b in &open[i + 1..] {
                let long = self.at(*a).distance(self.at(*b));
                if long > longest && self.sees(*a, *b) {
                    (longest, far) = (long, Some((*a, *b)));
                }
            }
        }
        if longest > 50.0 {
            notes.push(format!(
                "one can see {longest:.0} m far. Put a building, a door or a large crate in between"
            ));
        }
        let start = if one.is_empty() {
            open.first().copied().into_iter().collect()
        } else {
            one.clone()
        };
        let reach = self.seconds(&start, false);
        let lost: Vec<[i32; 2]> = open
            .iter()
            .filter(|c| self.kind(**c) != 'W' && !reach[self.index(**c).unwrap_or(0)].is_finite())
            .map(|c| [c.y, c.x])
            .collect();
        if !lost.is_empty() {
            notes.push(format!(
                "nobody can walk to these places, as [row, place]: {lost:?}"
            ));
        }
        // Where both sides meet when they run as fast as they can.
        let meet = open
            .iter()
            .map(|c| self.index(*c).unwrap_or(0))
            .map(|i| attack[i].max(defend[i]))
            .fold(f32::INFINITY, f32::min);
        json!({
            "size": [self.wide as f32 * CELL, self.high as f32 * CELL], "goals": goals, "both_sides_meet_after_seconds": tenth(meet),
            "longest_view": far.map(|(a, b)| json!({ "metres": longest.round(), "from": [a.y, a.x], "to": [b.y, b.x] })), "notes": notes,
        })
    }
    /// How many ways lead to some ground: the separate pieces of a ring around it.
    fn ways(&self, ground: &[IVec2]) -> usize {
        let far = self.seconds(ground, true);
        let at = |c: IVec2| self.index(c).map_or(f32::INFINITY, |i| far[i]);
        let ring = |c: IVec2| (4.0 * CELL / PACE..5.45 * CELL / PACE).contains(&at(c));
        let mut seen = vec![false; self.kinds.len()];
        let mut count = 0;
        for c in self.all().filter(|c| ring(*c)) {
            if std::mem::replace(&mut seen[self.index(c).unwrap_or(0)], true) {
                continue;
            }
            count += 1;
            let mut next = vec![c];
            while let Some(c) = next.pop() {
                for s in SIDES
                    .into_iter()
                    .flat_map(|s| [s, s + ivec2(-s.y, s.x)])
                    .map(|s| c + s)
                    .filter(|c| ring(*c))
                {
                    if !std::mem::replace(&mut seen[self.index(s).unwrap_or(0)], true) {
                        next.push(s);
                    }
                }
            }
        }
        count
    }
}

/// Chance that is the same for the same place.
struct Luck(u32);

impl Luck {
    fn at(&self, c: IVec2, what: u32) -> f32 {
        let mut h = self.0.wrapping_mul(0x9E37_79B9)
            ^ (c.x as u32).wrapping_mul(0x85EB_CA6B)
            ^ (c.y as u32).wrapping_mul(0xC2B2_AE35)
            ^ what.wrapping_mul(0x27D4_EB2F);
        h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
        ((h ^ h >> 15) >> 8) as f32 / 16_777_216.0
    }
}

struct Builder<'a> {
    p: &'a Plan,
    luck: Luck,
    colours: Vec<u64>,
    ops: Vec<Value>,
}

impl Builder<'_> {
    fn put(&mut self, block: &str, variant: u64, at: Vec3, yaw: f32) {
        self.ops.push(json!({ "op": "place", "block": block, "variant": variant, "at": at.to_array(), "yaw": yaw }));
    }
    /// Something that nobody runs into.
    fn hang(&mut self, block: &str, variant: u64, at: Vec3, yaw: f32) {
        self.put(block, variant, at, yaw);
        if let Some(o) = self.ops.last_mut() {
            o["object"] = json!({ "solid": false });
        }
    }
    fn boxed(&mut self, name: &str, material: &str, tint: &str, from: Vec3, to: Vec3) {
        self.ops.push(json!({ "op": "add", "object": { "name": name, "shape": "box", "material": material, "tint": tint, "size": (to - from).to_array(), "position": ((from + to) * 0.5).to_array(), "locked": true } }));
    }
    /// One colour for a stretch of houses.
    fn colour(&self, c: IVec2) -> u64 {
        let n = self.colours.len();
        self.colours
            [((self.luck.at(c.div_euclid(IVec2::splat(5)), 1) * n as f32) as usize).min(n - 1)]
    }
    /// Buildings of two floors. Only those with a front are, so that no bare wall looks over them.
    fn is_tall(&self, c: IVec2) -> bool {
        self.luck.at(c.div_euclid(IVec2::splat(3)), 2) < 0.45
            && !self.p.open(c)
            && SIDES.iter().any(|s| self.p.open(c + *s))
    }

    fn all(&mut self) {
        let p = self.p;
        let (w, h) = (p.wide as f32 * CELL * 0.5, p.high as f32 * CELL * 0.5);
        let edge = AROUND as f32 * CELL;
        self.boxed(
            "Ground",
            "flagstone",
            "#b9ab90",
            vec3(-w - edge, -1.0, -h - edge),
            vec3(w + edge, 0.0, h + edge),
        );
        for c in p.all().filter(|c| p.open(*c)) {
            self.ground(c);
            for side in SIDES {
                if !p.open(c + side) {
                    self.wall(c, side);
                }
            }
            self.thing(c);
        }
        self.corners();
        self.fill();
        for g in "ABC".chars() {
            let all = p.of(g);
            if all.is_empty() {
                continue;
            }
            let middle = all.iter().map(|c| c.as_vec2()).sum::<Vec2>() / all.len() as f32;
            if let Some(c) = all.iter().min_by(|a, b| {
                a.as_vec2()
                    .distance(middle)
                    .total_cmp(&b.as_vec2().distance(middle))
            }) {
                self.hang(
                    "tac-site",
                    "ABC".find(g).unwrap_or(0) as u64 + 1,
                    p.at(*c) + Vec3::Y * 0.012,
                    0.0,
                );
            }
        }
    }

    fn ground(&mut self, c: IVec2) {
        let (at, level, colour) = (self.p.at(c), self.p.level(c), self.colour(c));
        for k in 0..level {
            self.put("tac-platform", colour, vec3(at.x, k as f32, at.z), 0.0);
        }
        if let Some(way) = way_of(self.p.kind(c)) {
            let rise = self.p.rises[self.p.index(c).unwrap_or(0)];
            self.put(
                if rise == 1 { "tac-ramp" } else { "tac-stairs" },
                colour,
                at,
                facing(-way),
            );
        } else if level == 0 {
            self.hang("tac-floor", colour, at + Vec3::Y * 0.008, 0.0);
        }
        if self.p.kind(c) == '=' {
            self.boxed(
                "Roof",
                "plaster",
                "#cfc4b0",
                at + vec3(-2.0, 3.9, -2.0),
                at + vec3(2.0, 4.2, 2.0),
            );
            self.hang("tac-lamp", 1, at + vec3(0.0, 3.0, -1.78), 0.0);
        }
    }

    /// The front of a building, and what hangs on it.
    fn wall(&mut self, c: IVec2, side: IVec2) {
        let (p, house) = (self.p, c + side);
        let (yaw, colour) = (facing(-side), self.colour(house));
        let edge = p.at(c) + vec3(side.x as f32, 0.0, side.y as f32) * CELL * 0.5;
        let out = vec3(-side.x as f32, 0.0, -side.y as f32);
        let luck = self.luck.at(c * 4 + side, 3);
        let plain = way_of(p.kind(c)).is_some() || p.is_door(c) || p.kind(c) == '=';
        let block = match luck {
            l if l < 0.16 && !plain => "tac-window",
            l if l < 0.25 && !plain => "tac-shutter",
            _ => "tac-wall",
        };
        self.put(block, colour, edge, yaw);
        let tall = self.is_tall(house) && p.kind(c) != '=';
        if tall {
            self.put("tac-wall-upper", colour, edge + Vec3::Y * 4.0, yaw);
        }
        if plain || block != "tac-wall" {
            return;
        }
        let near = |kinds: &str| SIDES.iter().find_map(|s| kinds.find(p.kind(c + *s)));
        let goal = near("ABC").filter(|_| !"ABC".contains(p.kind(c)));
        match self.luck.at(c * 4 + side, 4) {
            _ if goal.is_some() && luck > 0.6 => self.hang(
                "tac-sign",
                goal.unwrap_or(0) as u64 + 1,
                edge + out * 0.22 + Vec3::Y * 2.9,
                yaw,
            ),
            l if l < 0.10 => self.hang("tac-pipes", 1 + (l * 20.0) as u64, edge + out * 0.2, yaw),
            l if l < 0.20 => self.hang("tac-cooler", 1, edge + out * 0.22 + Vec3::Y * 2.6, yaw),
            l if l < 0.36 => self.hang("tac-lamp", 1, edge + out * 0.22 + Vec3::Y * 3.0, yaw),
            l if l < 0.44 && p.kind(c) == '.' => {
                self.hang("tac-canopy", colour, edge + out * 0.2, yaw)
            }
            l if l < 0.54 && tall => {
                self.hang("tac-balcony", colour, edge + out * 0.2 + Vec3::Y * 4.3, yaw)
            }
            _ => {}
        }
    }

    /// What stands in a place.
    fn thing(&mut self, c: IVec2) {
        let (p, at) = (self.p, self.p.at(c));
        let luck = |k| self.luck.at(c, k);
        let (a, b, turn) = (luck(5) - 0.5, luck(6) - 0.5, (luck(7) - 0.5) * 50.0);
        let (off, variant) = (vec3(a, 0.0, b), 1 + (luck(8) * 4.0) as u64);
        // Walls to hide behind stand across the longer way.
        let free = |s: IVec2| {
            (1..6).take_while(|k| p.open(c + s * *k)).count()
                + (1..6).take_while(|k| p.open(c - s * *k)).count()
        };
        let across = if free(ivec2(0, 1)) >= free(ivec2(1, 0)) {
            0.0
        } else {
            90.0
        };
        match p.kind(c) {
            k @ ('D' | 'G' | 'W') => {
                let yaw = if p.across(c) == Some(ivec2(1, 0)) {
                    0.0
                } else {
                    90.0
                };
                self.put(
                    match k {
                        'D' => "tac-doorway",
                        'G' => "tac-gateway",
                        _ => "tac-window",
                    },
                    self.colour(c),
                    at,
                    yaw,
                );
            }
            'x' => {
                self.put("tac-crate", variant, at + off, turn);
                self.put(
                    "tac-crate",
                    variant % 4 + 1,
                    at + off + Vec3::X * if a > 0.0 { -1.25 } else { 1.25 } + Vec3::Z * b,
                    turn * 0.5 + 20.0,
                );
            }
            'X' => {
                self.put("tac-crate-large", variant, at + off * 0.6, turn);
                self.put(
                    "tac-crate",
                    variant % 4 + 1,
                    at + off * 0.6 + vec3(if a > 0.0 { -1.5 } else { 1.5 }, 0.0, b),
                    turn + 30.0,
                );
            }
            's' => self.put(
                "tac-crate-stack",
                variant,
                at + off * 0.4,
                across + turn * 0.4,
            ),
            'b' => {
                for x in [-1.05, 1.05] {
                    let along = if across == 0.0 { Vec3::X } else { Vec3::Z };
                    self.put(
                        "tac-barrier",
                        variant,
                        at + along * x + off * 0.3,
                        across + turn * 0.15,
                    );
                }
            }
            'l' => self.put("tac-low-wall", self.colour(c), at, across),
            'p' => self.put("tac-planter", variant, at + off * 0.6, across),
            'o' => self.put("tac-column", self.colour(c), at, 0.0),
            'g' => self.put(
                "tac-generator",
                variant,
                at + off * 0.5,
                across + turn * 0.3,
            ),
            'r' => {
                self.put("tac-reel", variant, at + off, turn);
                self.put(
                    "tac-barrel",
                    variant,
                    at + off + vec3(1.2, 0.0, 0.7 * b.signum()),
                    0.0,
                );
            }
            'c' => self.put("tac-case", variant, at + off, across + turn),
            k @ ('S' | 'T') => {
                // Everybody looks to the middle of the map.
                let yaw = at.x.atan2(at.z).to_degrees();
                self.ops.push(json!({ "op": "add", "object": { "name": if k == 'S' { "spawn attackers" } else { "spawn defenders" }, "shape": "none", "solid": false, "size": [1, 1, 1],
                    "position": [at.x, at.y + 0.05, at.z], "rotation": [0, yaw, 0] } }));
            }
            _ => {}
        }
    }

    /// Pillars where walls meet.
    fn corners(&mut self) {
        let p = self.p;
        for c in (0..=p.high).flat_map(|y| (0..=p.wide).map(move |x| ivec2(x, y))) {
            let four = [c - 1, c - ivec2(0, 1), c, c - ivec2(1, 0)];
            let open = four.map(|f| p.open(f));
            let count = open.iter().filter(|o| **o).count();
            if !(count == 1 || count == 3 || count == 2 && open[0] == open[2]) {
                continue;
            }
            let low = four
                .iter()
                .filter(|f| p.open(**f))
                .map(|f| p.level(*f))
                .min()
                .unwrap_or(0) as f32;
            let at = vec3(
                (c.x as f32 - p.wide as f32 * 0.5) * CELL,
                low,
                (c.y as f32 - p.high as f32 * 0.5) * CELL,
            );
            let house = four.into_iter().find(|f| !p.open(*f)).unwrap_or(c);
            let colour = self.colour(house);
            self.put("tac-corner", colour, at, 0.0);
            if four.iter().any(|f| !p.open(*f) && self.is_tall(*f)) {
                self.put("tac-corner", colour, at + Vec3::Y * 4.0, 0.0);
            }
        }
    }

    /// The buildings themselves: closed boxes behind the walls, and houses where nobody comes near.
    fn fill(&mut self) {
        let p = self.p;
        let near = |c: IVec2| (-1..=1).any(|y| (-1..=1).any(|x| p.open(c + ivec2(x, y))));
        // As high as the lowest wall in front of it.
        let top = |c: IVec2| {
            let all = SIDES
                .iter()
                .filter(|s| p.open(c + **s))
                .map(|s| p.level(c + *s))
                .min()
                .unwrap_or(0) as f32;
            all + if self.is_tall(c) { 7.95 } else { 3.95 }
        };
        let (mut boxes, mut uppers) = (vec![], vec![]);
        for c in p.all().filter(|c| self.is_tall(*c)) {
            for s in SIDES
                .into_iter()
                .filter(|s| !p.open(c + *s) && !self.is_tall(c + *s))
            {
                let edge = vec3(p.at(c).x, top(c) - 3.95, p.at(c).z)
                    + vec3(s.x as f32, 0.0, s.y as f32) * (CELL * 0.5 - 0.16);
                uppers.push((self.colour(c), edge, facing(s)));
            }
        }
        for y in 0..p.high {
            let mut x = 0;
            while x < p.wide {
                let c = ivec2(x, y);
                if p.open(c) || !near(c) {
                    x += 1;
                    continue;
                }
                let (high, start) = (top(c), x);
                while x < p.wide
                    && !p.open(ivec2(x, y))
                    && near(ivec2(x, y))
                    && top(ivec2(x, y)) == high
                {
                    x += 1;
                }
                // Inside of the walls, so that nothing flickers.
                let gap = |c: IVec2| if p.open(c) { 0.12 } else { 0.0 };
                let run = || start..x;
                let (north, south) = (
                    run().any(|x| p.open(ivec2(x, y - 1))),
                    run().any(|x| p.open(ivec2(x, y + 1))),
                );
                let (a, b) = (p.at(c), p.at(ivec2(x - 1, y)));
                boxes.push((
                    vec3(
                        a.x - 2.0 + gap(c - ivec2(1, 0)),
                        0.0,
                        a.z - 2.0 + if north { 0.12 } else { 0.0 },
                    ),
                    vec3(
                        b.x + 2.0 - gap(ivec2(x, y)),
                        high,
                        b.z + 2.0 - if south { 0.12 } else { 0.0 },
                    ),
                ));
            }
        }
        for (colour, at, yaw) in uppers {
            self.put("tac-wall-upper", colour, at, yaw);
        }
        for (from, to) in boxes {
            self.boxed("House", "plaster", "#b8a78c", from, to);
        }
        let mut taken = vec![];
        for y in -AROUND..p.high + AROUND - 1 {
            for x in -AROUND..p.wide + AROUND - 1 {
                let four = [
                    ivec2(x, y),
                    ivec2(x + 1, y),
                    ivec2(x, y + 1),
                    ivec2(x + 1, y + 1),
                ];
                if four.iter().any(|c| near(*c) || taken.contains(c))
                    || self.luck.at(ivec2(x, y), 9) < 0.25
                {
                    continue;
                }
                taken.extend(four);
                let middle = (p.at(four[0]) + p.at(four[3])) * 0.5 * vec3(1.0, 0.0, 1.0);
                // Towards the middle of the map.
                let side = if middle.x.abs() * p.high as f32 > middle.z.abs() * p.wide as f32 {
                    ivec2(-middle.x.signum() as i32, 0)
                } else {
                    ivec2(0, -middle.z.signum() as i32)
                };
                self.hang(
                    "tac-house",
                    1 + (self.luck.at(four[0], 10) * 4.0) as u64,
                    middle,
                    facing(side),
                );
            }
        }
    }
}

fn lines(v: &Value, what: &str) -> Result<Vec<String>, String> {
    match v {
        Value::Null => Ok(vec![]),
        Value::String(s) => Ok(s
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()),
        Value::Array(a) => a
            .iter()
            .map(|l| {
                l.as_str()
                    .map(String::from)
                    .ok_or(format!("'{what}' must be lines of text"))
            })
            .collect(),
        _ => Err(format!("'{what}' must be lines of text")),
    }
}

fn is_of_plan(o: &Object) -> bool {
    o.data.contains_key(MARK)
}

/// All changes that build the plan of an op.
fn build(op: &Value) -> Result<(Plan, Value, Vec<Value>), String> {
    let (rows, heights) = (
        lines(&op["rows"], "rows")?,
        lines(&op["heights"], "heights")?,
    );
    let plan = Plan::read(&rows, &heights)?;
    let seed = op["seed"].as_u64().unwrap_or(1);
    let mut colours: Vec<u64> = op["colours"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter(|v| (1..=4).contains(v))
        .collect();
    if colours.is_empty() {
        colours = vec![1, 2, 3];
    }
    let kept = json!({ "rows": rows, "heights": heights, "seed": seed, "colours": colours });
    let mut b = Builder {
        p: &plan,
        luck: Luck(seed as u32),
        colours,
        ops: vec![],
    };
    b.all();
    let ops = b.ops;
    Ok((plan, kept, ops))
}

/// Every block that it is built of, for loading it before.
pub fn models_of(op: &Value) -> Vec<String> {
    let ops = build(op).map_or(vec![], |b| b.2);
    let mut all: Vec<String> = ops.iter().flat_map(crate::doc::models_of).collect();
    all.sort();
    all.dedup();
    all
}

/// The change `plan`.
pub fn change(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    let known = scene
        .objects
        .iter()
        .find_map(|o| o.data.get(MARK).filter(|d| d.is_object()))
        .cloned();
    if op["rows"].is_null() {
        let k = known.ok_or("there is no plan in this scene yet. Give 'rows', see plan_guide")?;
        let p = Plan::read(
            &lines(&k["rows"], "rows")?,
            &lines(&k["heights"], "heights")?,
        )?;
        return Ok(json!({ "plan": k, "numbers": p.report() }));
    }
    let (plan, kept, ops) = build(op)?;
    scene.objects.retain(|o| !is_of_plan(o));
    for one in &ops {
        let id = apply(scene, one, library)?["added"]
            .as_u64()
            .ok_or("internal error")? as u32;
        if let Some(o) = scene.get_mut(id) {
            o.locked = true;
            o.data.insert(MARK.into(), json!(true));
        }
    }
    // The drawing itself stays in the scene, so that it can be changed later.
    let kept = Object {
        name: "Plan".into(),
        shape: Shape::None,
        solid: false,
        locked: true,
        size: [1.0; 3],
        data: [(MARK.to_string(), kept)].into_iter().collect(),
        ..Default::default()
    };
    scene.add(kept);
    if let Some(c) = plan.of('S').first().or(plan.of('T').first()) {
        let at = plan.at(*c);
        (scene.spawn, scene.spawn_yaw) = ([at.x, at.y + 0.05, at.z], at.x.atan2(at.z).to_degrees());
    }
    Ok(json!({ "objects": ops.len() + 1, "numbers": plan.report() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(t: &str) -> Vec<String> {
        lines(&json!(t), "rows").unwrap()
    }

    #[test]
    fn a_plan_knows_its_ways_and_views() {
        let p = Plan::read(
            &rows("#########\n#TT..A..#\n#.###.#.#\n#.#...D.#\n#.#.#.#.#\n#SS...D.#\n#########"),
            &[],
        )
        .unwrap();
        let r = p.report();
        assert_eq!(r["goals"][0]["goal"], "A");
        let time = |k: &str| r["goals"][0][k].as_f64().unwrap();
        assert!(
            (time("defenders_seconds") - 3.0 * 4.0 / 5.4).abs() < 0.1,
            "{r}"
        );
        assert!(time("attackers_seconds") > time("defenders_seconds"), "{r}");
        assert_eq!(r["longest_view"]["metres"], 24.0, "{r}");
    }

    #[test]
    fn stairs_join_heights_and_walls_part_them() {
        let p = Plan::read(
            &rows("#####\n#S^A#\n#...#\n#####"),
            &rows("00000\n00020\n00000\n00000"),
        )
        .err();
        assert!(p.unwrap().contains("open ground ahead and behind"));
        let p = Plan::read(
            &rows("#####\n#S>A#\n#...#\n#####"),
            &rows("00000\n00020\n00000\n00000"),
        )
        .unwrap();
        let far = p.seconds(&p.of('S'), false);
        assert!(
            (far[8] - 2.0 * 4.0 / 5.4).abs() < 0.01,
            "up the stairs: {far:?}"
        );
        assert!(
            !p.goes(ivec2(3, 2), ivec2(0, -1)) && p.goes(ivec2(3, 1), ivec2(0, 1)),
            "only down from the side"
        );
        assert!(Plan::read(&rows("####\n#??#\n####"), &[]).is_err());
    }

    #[test]
    fn a_plan_becomes_a_place_and_is_replaced_by_the_next() {
        let mut library = Library::default();
        let mut scene = Scene::default();
        let op = json!({ "op": "plan", "rows": "#######\n#S.X=T#\n###D###\n###A###\n#######" });
        let names = models_of(&op);
        library.make_blocks(names.iter().map(String::as_str));
        let before = scene.objects.len();
        let done = change(&mut scene, &op, &library).unwrap();
        let first = scene.objects.len();
        assert!(first - before > 20, "{done}");
        change(&mut scene, &op, &library).unwrap();
        assert_eq!(scene.objects.len(), first);
        assert_eq!(
            change(&mut scene, &json!({ "op": "plan" }), &library).unwrap()["numbers"],
            done["numbers"]
        );
    }
}

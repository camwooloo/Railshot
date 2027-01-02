//! Maps drawn from above: a few rows of letters, each letter a place of 4 x 4 m, become a whole place with walls, stairs, doors, cover and
//! everything to play with. People paint them on the page Map, and AI tools send the rows or single strokes with the change `plan`.
//! Either way it answers with what matters in a map: where one can walk, how long the ways are and how far one can see.
//! `plan/draw.rs` has the drawing and its brushes, `plan/build.rs` turns it into objects, and `plan/places.json` says what each kind of place is built of.

pub mod build;
pub mod draw;

use crate::assets::Library;
use crate::doc::apply;
use crate::scene::{Object, Scene, Shape};
use draw::Drawing;
use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Ground,
    Ways,
    Cover,
    Game,
}

/// One kind of place. The guide, the checks and the page all read this table.
pub struct Kind {
    pub letter: char,
    pub name: &'static str,
    pub about: &'static str,
    pub group: Group,
}

const fn k(letter: char, name: &'static str, about: &'static str, group: Group) -> Kind {
    Kind { letter, name, about, group }
}

pub const KINDS: [Kind; 40] = [
    k('.', "Ground", "Open ground to walk on. Walls stand around it by themselves", Group::Ground),
    k('#', "Solid", "Walls, houses or thick woods. Everything outside the map is solid too", Group::Ground),
    k('=', "Under a roof", "Ground with a roof over it", Group::Ground),
    k(',', "Green", "Ground with plants that nobody runs into", Group::Ground),
    k('~', "Danger", "Deep water, embers or acid. Who steps in gets hurt and starts again at the last checkpoint", Group::Ground),
    k('^', "Stairs north", "Stairs or a ramp that rise to the north. The place ahead is 1 m (ramp) or 2 m (stairs) higher than the one behind", Group::Ways),
    k('>', "Stairs east", "The same to the east", Group::Ways),
    k('v', "Stairs south", "The same to the south", Group::Ways),
    k('<', "Stairs west", "The same to the west", Group::Ways),
    k('D', "Door", "A doorway. It stands between two solid places", Group::Ways),
    k('G', "Gate", "A wide way through, between two solid places", Group::Ways),
    k('W', "Window", "To look through but not to walk through, between two solid places", Group::Ways),
    k('K', "Locked gate", "Opens for whoever has found the key, between two solid places", Group::Ways),
    k('x', "Crates", "Small crates, to jump on", Group::Cover),
    k('X', "Large crate", "Hides somebody who stands", Group::Cover),
    k('s', "Stack", "Crates in steps, to climb on", Group::Cover),
    k('b', "Barrier", "To crouch behind", Group::Cover),
    k('l', "Low wall", "To crouch behind, as wide as the place", Group::Cover),
    k('p', "Planter", "Low cover that looks friendly", Group::Cover),
    k('o', "Column", "Round and high", Group::Cover),
    k('g', "Machine", "Something large that belongs there: a generator, a shelf, a cart", Group::Cover),
    k('r', "Barrels", "Round and low", Group::Cover),
    k('c', "Chest", "A case or a chest", Group::Cover),
    k('t', "Tree", "A tree, or crystals below the ground", Group::Cover),
    k('i', "Light", "A lamp or a fire that stands on the ground", Group::Cover),
    k('S', "Start", "Where the player starts. In a game for two sides, where the attackers do", Group::Game),
    k('T', "Other side", "Where the other side starts, which defends", Group::Game),
    k('A', "Goal A", "Ground to attack and to hold. Several places beside each other are one goal", Group::Game),
    k('B', "Goal B", "The same for a second goal", Group::Game),
    k('C', "Goal C", "The same for a third goal", Group::Game),
    k('F', "Finish", "The game is won here, once all coins are found and all enemies beaten", Group::Game),
    k('!', "Checkpoint", "The player comes back here after a fall", Group::Game),
    k('$', "Coin", "Something to collect", Group::Game),
    k('k', "Key", "Opens every locked gate", Group::Game),
    k('h', "Heart", "Gives health back", Group::Game),
    k('e', "Fighter", "An enemy who comes near and strikes", Group::Game),
    k('E', "Brute", "A slow and strong enemy", Group::Game),
    k('q', "Scout", "A quick enemy", Group::Game),
    k('m', "Caster", "An enemy who throws light from far away", Group::Game),
    k('P', "Somebody", "Somebody to talk to", Group::Game),
];

pub fn kind(letter: char) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.letter == letter)
}

/// What the change `plan` takes. AI tools read it.
pub fn guide() -> String {
    let group = |g: Group| KINDS.iter().filter(|k| k.group == g).map(|k| format!("  {}  {}: {}", k.letter, k.name, k.about)).collect::<Vec<_>>().join("\n");
    let places = build::places().iter().map(|p| format!("  {}: {}. Fits the style {}", p.name, p.about, p.style)).collect::<Vec<_>>().join("\n");
    format!("A plan is a map drawn from above as text, for any kind of game. People paint the same plan on the page Map. Each letter is a place of 4 x 4 m.
rows: lines of the same length from north (-Z) to south, {FEWEST} to {MOST} lines and letters. The middle of the plan is the middle of the scene.
Ground:\n{}\nWays:\n{}\nCover and furniture, on open ground:\n{}\nFor the game:\n{}
heights: as many lines of digits 0 to 7, how many metres each place lies above the ground. Solid places and stairs don't need one. Leave it out for level maps.
place: what it is built of.\n{places}
closed: true puts a ceiling over everything, as new maps of dungeon and station have, false leaves it out. seed: another number, other windows, colours and decoration on the same plan. colours: for harbour, the variants 1 to 4 that walls may have.
Instead of rows, start with layout: {}. With seed and size {{\"places\": 24, \"rows\": 20}} each gives another map, which can be played at once. size alone makes the plan that is there wider or narrower, from its middle.
Change the plan that is there with paint, a list of strokes done in order. Places are [row, place], counted from 0 at the top left:
  {{\"kind\": \"D\", \"at\": [4, 7]}}    {{\"kind\": \".\", \"from\": [2, 2], \"to\": [6, 9]}} fills a rectangle, with \"frame\": true only its edge
  {{\"kind\": \".\", \"along\": [[2, 2], [2, 9], [8, 9]], \"wide\": 2}} draws a way    {{\"kind\": \",\", \"fill\": [5, 5]}} everything of the same kind that hangs together
  {{\"height\": 2, \"from\": [2, 2], \"to\": [4, 4]}} raises ground, also together with kind    {{\"kind\": \"/\", \"at\": [5, 3]}} stairs that turn by themselves to where it is higher
  {{\"rows\": [\"###\", \"#D#\"], \"at\": [3, 3]}} puts a piece of a plan there, spaces leave what is there
mirror: sides (west to east), ends (north to south) or turn (half a turn, the fairest for two teams) makes one half the mirror of the other, S and T change places. Inside a stroke it paints both halves at once.
names: [{{\"name\": \"Market\", \"at\": [5, 6]}}] calls places by a name, for maps and for talking about them. remove: true takes the plan away.
The answer has the numbers: running times of both sides, the ways into each goal, the longest view, how long the way to the finish is, and notes about what doesn't work. Without anything to change, {{\"op\": \"plan\"}} answers with the plan and its numbers.
Only what differs is built anew. Other objects stay, and so does what somebody has moved, changed or deleted by hand, until that place of the plan changes. fresh: true builds all of it again.
For two teams: the defenders should reach each goal 3 to 8 seconds before the attackers. Two to four ways lead into each goal, one of them narrow or roofed. A middle joins both halves, and whoever
holds it can go either way. Most views are 25 to 40 m long and the few longest 60, with cover every 8 to 12 m that can be passed on two sides. A full map for five against five has 300 to 400 open places in a
field of about 30 x 30, 20 to 30 seconds from start to start, lanes one to two places wide that open into yards of three to six, and grounds that lie 3 to 5 m apart in all.
For an adventure: one clear way with side rooms that are worth a look, a key before its gate, a calm place after each fight, and lights where one should go.
Draw your own, never the layout of an existing game. Then play it, look at pictures, and change the rows until it fits. Games with lanes as in a MOBA have the op lanes instead.",
        group(Group::Ground), group(Group::Ways), group(Group::Cover), group(Group::Game), draw::LAYOUTS.map(|l| format!("{} ({})", l.0, l.2)).join(", "))
}

/// Metres of one place.
pub const CELL: f32 = 4.0;
/// How fast somebody runs with a rifle in the hands.
const PACE: f32 = 5.4;
pub const MOST: usize = 64;
pub const FEWEST: usize = 3;
pub const HIGHEST: i32 = 7;
/// Objects that belong to the plan carry this.
pub const MARK: &str = "plan";
/// Goes up when the same plan is built differently than before. Older ones are then built anew at their next change.
const VERSION: u64 = 1;

/// A plan, looked at for walking and seeing.
#[derive(Clone)]
pub struct Plan {
    pub wide: i32,
    pub high: i32,
    kinds: Vec<char>,
    /// In metres. Of stairs the lower end.
    levels: Vec<i32>,
    /// Of stairs, how much they rise.
    rises: Vec<i32>,
}

/// Something that doesn't work, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub words: String,
    pub places: Vec<IVec2>,
}

pub const SIDES: [IVec2; 4] = [ivec2(0, -1), ivec2(1, 0), ivec2(0, 1), ivec2(-1, 0)];

pub fn way_of(k: char) -> Option<IVec2> {
    "^>v<".find(k).map(|i| SIDES[i])
}
/// The turn with which the front of a block looks to a side. Theirs is +Z.
fn facing(side: IVec2) -> f32 {
    (side.x as f32).atan2(side.y as f32).to_degrees()
}
pub fn is_opening(k: char) -> bool {
    matches!(k, 'D' | 'G' | 'W' | 'K')
}

impl Plan {
    /// Stairs and doors that can't be built where they are become plain ground, and are named.
    pub fn of(d: &Drawing) -> (Self, Vec<Trouble>) {
        let mut p = Self { wide: d.wide, high: d.high, kinds: d.kinds.clone(), levels: d.levels.clone(), rises: vec![0; d.kinds.len()] };
        let mut all = vec![];
        for c in p.all() {
            let Some(way) = way_of(p.kind(c)) else { continue };
            let i = p.index(c).unwrap_or(0);
            let (ahead, behind) = (d.kind(c + way), d.kind(c - way));
            let wrong = if [ahead, behind].iter().any(|k| *k == '#' || way_of(*k).is_some()) {
                "need open ground ahead and behind".to_string()
            } else {
                match (d.level(c - way), d.level(c + way)) {
                    (low, top) if (1..=2).contains(&(top - low)) => {
                        (p.levels[i], p.rises[i]) = (low, top - low);
                        continue;
                    }
                    (low, top) => format!("rise from {low} to {top} m. They can rise 1 or 2"),
                }
            };
            p.kinds[i] = '.';
            all.push(Trouble { words: format!("the stairs in row {}, place {} {wrong}", c.y, c.x), places: vec![c] });
        }
        for c in p.all().filter(|c| is_opening(d.kind(*c))) {
            if p.across(c).is_none() {
                let i = p.index(c).unwrap_or(0);
                p.kinds[i] = '.';
                all.push(Trouble { words: format!("the {} in row {}, place {} has to stand between two solid places", kind(d.kind(c)).map_or("door", |k| k.name).to_lowercase(), c.y, c.x), places: vec![c] });
            }
        }
        (p, all)
    }
    pub fn index(&self, c: IVec2) -> Option<usize> {
        (c.x >= 0 && c.y >= 0 && c.x < self.wide && c.y < self.high).then(|| (c.y * self.wide + c.x) as usize)
    }
    pub fn kind(&self, c: IVec2) -> char {
        self.index(c).map_or('#', |i| self.kinds[i])
    }
    pub fn level(&self, c: IVec2) -> i32 {
        self.index(c).map_or(0, |i| self.levels[i])
    }
    pub fn open(&self, c: IVec2) -> bool {
        self.kind(c) != '#'
    }
    pub fn all(&self) -> impl Iterator<Item = IVec2> + use<> {
        let wide = self.wide;
        (0..self.wide * self.high).map(move |i| ivec2(i % wide, i / wide))
    }
    /// The middle of a place, on its ground.
    pub fn at(&self, c: IVec2) -> Vec3 {
        vec3((c.x as f32 + 0.5 - self.wide as f32 * 0.5) * CELL, self.level(c) as f32, (c.y as f32 + 0.5 - self.high as f32 * 0.5) * CELL)
    }
    /// The place over which something is.
    pub fn place(&self, at: Vec2) -> IVec2 {
        (at / CELL + vec2(self.wide as f32, self.high as f32) * 0.5).floor().as_ivec2()
    }
    /// The side along which a wall with an opening stands here: from solid to solid.
    fn across(&self, c: IVec2) -> Option<IVec2> {
        [ivec2(1, 0), ivec2(0, 1)].into_iter().find(|s| !self.open(c + *s) && !self.open(c - *s))
    }
    /// Whether one can go from a place to the one beside it.
    pub fn goes(&self, a: IVec2, side: IVec2) -> bool {
        let b = a + side;
        if !self.open(b) || [a, b].iter().any(|c| matches!(self.kind(*c), 'W' | '~')) {
            return false;
        }
        // Stairs are open at both ends. From the sides one can only drop off them.
        let height = |c: IVec2, toward: IVec2| match way_of(self.kind(c)) {
            Some(w) if w == toward => self.level(c) + self.rises[self.index(c).unwrap_or(0)],
            _ => self.level(c),
        };
        if way_of(self.kind(b)).is_some_and(|w| w != side && w != -side) && self.level(b) > self.level(a) {
            return false;
        }
        height(b, -side) <= height(a, side)
    }
    /// Seconds to every place from the nearest of some.
    pub fn seconds(&self, from: &[IVec2], backwards: bool) -> Vec<f32> {
        let mut far = vec![f32::INFINITY; self.kinds.len()];
        let mut next: VecDeque<IVec2> = from.iter().copied().collect();
        from.iter().filter_map(|c| self.index(*c)).for_each(|i| far[i] = 0.0);
        let goes = |a: IVec2, s: IVec2| if backwards { self.goes(a + s, -s) } else { self.goes(a, s) };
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
                if self.open(c + t) && self.open(c + s + t) && goes(c, t) && goes(c + s, t) && goes(c + t, s) {
                    go(c + s + t, CELL * std::f32::consts::SQRT_2 / PACE);
                }
            }
        }
        far
    }
    /// Whether somebody standing in the middle of a place sees somebody in another one.
    pub fn sees(&self, a: IVec2, b: IVec2) -> bool {
        const EYE: f32 = 1.6;
        let (p, q) = (self.at(a), self.at(b));
        let steps = (p.distance(q) / 0.5).ceil() as i32;
        (1..steps).all(|k| {
            let m = p.lerp(q, k as f32 / steps as f32) + Vec3::Y * EYE;
            let c = self.place(vec2(m.x, m.z));
            let off = vec2(m.x, m.z) - vec2(self.at(c).x, self.at(c).z);
            let ground = self.level(c) as f32;
            let free = match self.kind(c) {
                '#' | 'K' => false,
                // Only through the opening.
                'D' | 'G' | 'W' => {
                    let along = if self.across(c) == Some(ivec2(1, 0)) { off } else { vec2(off.y, off.x) };
                    along.y.abs() > 0.3 || along.x.abs() < if self.kind(c) == 'G' { 1.5 } else { 0.9 }
                }
                'X' | 's' | 'g' => off.length() > 1.0,
                'o' | 't' => off.length() > 0.5,
                _ => true,
            };
            free && m.y > ground + 0.1
        })
    }
    pub fn all_of(&self, kind: char) -> Vec<IVec2> {
        self.all().filter(|c| self.kind(*c) == kind).collect()
    }
    /// Where somebody starts who starts in the middle of all places of this kind.
    pub fn middle_of(&self, kind: char) -> Option<IVec2> {
        let all = self.all_of(kind);
        let middle = all.iter().map(|c| c.as_vec2()).sum::<Vec2>() / all.len().max(1) as f32;
        all.into_iter().min_by(|a, b| a.as_vec2().distance(middle).total_cmp(&b.as_vec2().distance(middle)))
    }
    /// Degrees for looking along the longest free way.
    pub fn view_from(&self, c: IVec2) -> f32 {
        let long = |s: IVec2| (1..self.wide.max(self.high)).take_while(|k| self.open(c + s * *k)).count();
        let best = (0..4).rev().max_by_key(|i| long(SIDES[*i])).unwrap_or(0);
        [0.0, -90.0, 180.0, 90.0][best]
    }

    /// Where somebody looks who looks to the middle of the map. With a wall right in front of them, along the longest free way.
    pub fn towards_middle(&self, c: IVec2) -> f32 {
        let (at, dir) = (self.at(c), -self.at(c).normalize_or(Vec3::Z));
        let free = (1..=5).all(|k| self.open(self.place(vec2(at.x, at.z) + vec2(dir.x, dir.z) * k as f32 * 2.0)));
        if free { at.x.atan2(at.z).to_degrees() } else { self.view_from(c) }
    }
    /// What one wants to know about a map before walking through it, and what is wrong with it.
    pub fn report(&self) -> (Map<String, Value>, Vec<Trouble>) {
        let (one, two) = (self.all_of('S'), self.all_of('T'));
        let (attack, defend) = (self.seconds(&one, false), self.seconds(&two, false));
        let least = |all: &[IVec2], far: &[f32]| all.iter().filter_map(|c| self.index(*c)).map(|i| far[i]).fold(f32::INFINITY, f32::min);
        let tenth = |s: f32| if s.is_finite() { json!((f64::from(s) * 10.0).round() / 10.0) } else { Value::Null };
        let (mut goals, mut notes) = (vec![], vec![]);
        let mut note = |words: String, places: &[IVec2]| notes.push(Trouble { words, places: places.to_vec() });
        for name in "ABC".chars() {
            let ground = self.all_of(name);
            if ground.is_empty() {
                continue;
            }
            let (a, d, ways) = (least(&ground, &attack), least(&ground, &defend), self.ways(&ground));
            if !one.is_empty() && !a.is_finite() || !two.is_empty() && !d.is_finite() {
                note(format!("{name} can't be reached from every start"), &ground);
            } else if !one.is_empty() && !two.is_empty() {
                match a - d {
                    lead if lead < 2.0 => note(format!("the attackers are at {name} {} the defenders. Let them go {:.0} m further", if lead < 0.0 { "before" } else { "almost as soon as" }, (3.5 - lead) * PACE), &ground),
                    lead if lead > 8.5 => note(format!("the defenders are at {name} {lead:.0} seconds early, which makes it hard to attack"), &ground),
                    _ => {}
                }
            }
            if ways < 2 && !two.is_empty() {
                note(format!("only one way leads to {name}"), &ground);
            }
            goals.push(json!({ "goal": name.to_string(), "attackers_seconds": tenth(a), "defenders_seconds": tenth(d), "ways_in": ways }));
        }
        let open: Vec<IVec2> = self.all().filter(|c| self.open(*c)).collect();
        if one.is_empty() && !open.is_empty() {
            note("nobody knows where to start yet: paint a start, S".into(), &[]);
        }
        let (longest, far) = self.longest_view(&open);
        if longest > 65.0 && !two.is_empty() {
            note(format!("one can see {longest:.0} m far. Put something solid, a door or a large crate in between"), &far.map_or(vec![], |f| vec![f.0, f.1]));
        }
        let start = if one.is_empty() { open.first().copied().into_iter().collect() } else { one.clone() };
        let reach = self.seconds(&start, false);
        let seconds = |c: &IVec2| reach[self.index(*c).unwrap_or(0)];
        let lost: Vec<IVec2> = open.iter().filter(|c| !matches!(self.kind(**c), 'W' | '~') && !seconds(c).is_finite()).copied().collect();
        if !lost.is_empty() {
            let named: Vec<[i32; 2]> = lost.iter().take(12).map(|c| [c.y, c.x]).collect();
            note(format!("nobody can walk to {} of the places, as [row, place]: {named:?}{}", lost.len(), if lost.len() > 12 { " and more" } else { "" }), &lost);
        }
        // Gates are walls for whoever has no key yet.
        let locked = self.all_of('K');
        let keys = self.all_of('k');
        if !locked.is_empty() {
            let mut shut = self.clone();
            locked.iter().filter_map(|c| self.index(*c)).for_each(|i| shut.kinds[i] = '#');
            let before = shut.seconds(&start, false);
            if keys.is_empty() {
                note("there is a locked gate but no key, k".into(), &locked);
            } else if !least(&keys, &before).is_finite() {
                note("the key lies behind its own locked gate".into(), &keys);
            }
        }
        let mut all = Map::new();
        let mut add = |k: &str, v: Value| all.insert(k.into(), v);
        add("size", json!([self.wide as f32 * CELL, self.high as f32 * CELL]));
        add("open_places", json!(open.len()));
        add("goals", json!(goals));
        if !two.is_empty() {
            // Where both sides meet when they run as fast as they can.
            let meet = open.iter().map(|c| self.index(*c).unwrap_or(0)).map(|i| attack[i].max(defend[i])).fold(f32::INFINITY, f32::min);
            add("both_sides_meet_after_seconds", tenth(meet));
        }
        let finish = self.all_of('F');
        if !finish.is_empty() {
            add("seconds_to_the_finish", tenth(least(&finish, &reach)));
        }
        let far_off = reach.iter().copied().filter(|s| s.is_finite()).fold(0.0, f32::max);
        add("seconds_to_the_furthest_place", tenth(far_off));
        let enemies = open.iter().filter(|c| "eEqm".contains(self.kind(**c))).count();
        if enemies > 0 {
            add("enemies", json!(enemies));
        }
        let coins = self.all_of('$').len();
        if coins > 0 {
            add("coins", json!(coins));
        }
        add("longest_view", far.map_or(Value::Null, |(a, b)| json!({ "metres": longest.round(), "from": [a.y, a.x], "to": [b.y, b.x] })));
        (all, notes)
    }
    /// The two places that see each other from furthest away.
    fn longest_view(&self, open: &[IVec2]) -> (f32, Option<(IVec2, IVec2)>) {
        // On very large maps every third place has to do, or it takes too long.
        let some: Vec<IVec2> = open.iter().copied().step_by(if open.len() > 1200 { 3 } else { 1 }).collect();
        let ways = Self::apart(&some);
        self.next_view(&some, &ways, &mut 0).map_or((0.0, None), |v| ((v.1 - v.0).as_vec2().length() * CELL, Some(v)))
    }
    /// How far places can lie from each other, from the longest to the shortest.
    fn apart(some: &[IVec2]) -> Vec<IVec2> {
        let (from, to) = some.iter().fold((IVec2::MAX, IVec2::MIN), |(a, b), c| (a.min(*c), b.max(*c)));
        let most = (to - from).max(IVec2::ZERO);
        let mut ways: Vec<IVec2> = (0..=most.y).flat_map(|y| (-most.x..=most.x).map(move |x| ivec2(x, y))).filter(|d| d.y > 0 || d.x > 0).collect();
        ways.sort_by_key(|d| -d.length_squared());
        ways
    }
    /// The longest view from `from` on in the list. It goes on there, for somebody who closes one after the other.
    fn next_view(&self, some: &[IVec2], ways: &[IVec2], from: &mut usize) -> Option<(IVec2, IVec2)> {
        while let Some(d) = ways.get(*from) {
            if let Some(a) = some.iter().find(|a| self.open(**a) && self.open(**a + *d) && self.sees(**a, **a + *d)) {
                return Some((*a, *a + *d));
            }
            *from += 1;
        }
        None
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
                for s in SIDES.into_iter().flat_map(|s| [s, s + ivec2(-s.y, s.x)]).map(|s| c + s).filter(|c| ring(*c)) {
                    if !std::mem::replace(&mut seen[self.index(s).unwrap_or(0)], true) {
                        next.push(s);
                    }
                }
            }
        }
        count
    }
}

/// The drawing that is kept in the scene, and whether it was built by this version.
fn kept(scene: &Scene) -> Option<(&Value, bool)> {
    scene.objects.iter().find_map(|o| o.data.get(MARK).filter(|d| d.is_object())).map(|d| (d, d["version"] == VERSION))
}
/// The drawing of the map in this scene.
pub fn known(scene: &Scene) -> Option<Drawing> {
    kept(scene).and_then(|k| Drawing::read(k.0).ok())
}

/// Whether the drawing in this scene was built as it would be built now.
pub fn is_current(scene: &Scene) -> bool {
    kept(scene).is_some_and(|k| k.1)
}

/// The objects without the roofs of a map. None if there are no roofs.
pub fn without_roofs(objects: &[Object]) -> Option<Vec<Object>> {
    let roof = |o: &Object| o.name == "Roof" && o.data.contains_key(MARK);
    objects.iter().any(roof).then(|| objects.iter().filter(|o| !roof(o)).cloned().collect())
}

/// Every block that a change may need, for loading it before.
pub fn models_of(scene: &Scene, op: &Value) -> Vec<String> {
    let before = known(scene);
    // In one call, later changes go on from earlier ones, so a stroke alone may not fit the plan that is there now.
    let Ok((d, _)) = Drawing::after(before.as_ref(), op) else {
        return op["place"].as_str().or(before.as_ref().map(|d| d.place.as_str())).and_then(|n| build::place(n).ok()).map_or(vec![], build::Place::models);
    };
    let Ok(ops) = build::ops(&d) else { return vec![] };
    let all: HashSet<String> = ops.iter().flat_map(crate::doc::models_of).collect();
    let mut all: Vec<String> = all.into_iter().collect();
    all.sort();
    all
}

/// A name for each piece that stays the same as long as the piece does.
fn named(ops: Vec<Value>) -> Vec<(String, Value)> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut twice: HashMap<u64, u32> = HashMap::new();
    ops.into_iter().map(|op| {
        let mut h = DefaultHasher::new();
        op.to_string().hash(&mut h);
        let h = h.finish();
        let n = twice.entry(h).or_default();
        *n += 1;
        (format!("{h:016x}{}", if *n > 1 { format!("-{n}") } else { String::new() }), op)
    }).collect()
}

/// Build what differs between two plans. What people changed by hand stays as it is, as long as its place in the plan does.
pub fn rebuild(scene: &mut Scene, old: Option<&Drawing>, new: &Drawing, library: &Library) -> Result<usize, String> {
    let pieces = named(build::ops(new)?);
    let before: HashSet<String> = old.map_or(Ok(vec![]), build::ops).map_or(vec![], named).into_iter().map(|p| p.0).collect();
    let wanted: HashSet<&str> = pieces.iter().map(|p| p.0.as_str()).collect();
    let mut have: HashSet<String> = HashSet::new();
    scene.objects.retain_mut(|o| match o.data.get(MARK) {
        None => true,
        Some(Value::String(name)) if old.is_some() && wanted.contains(name.as_str()) => {
            // A copy that somebody made of a piece is their own.
            if !have.insert(name.clone()) {
                o.data.remove(MARK);
            }
            true
        }
        _ => false,
    });
    let mut built = 0;
    for (name, op) in &pieces {
        // What was there before and is gone was deleted by somebody.
        if have.contains(name) || before.contains(name) {
            continue;
        }
        let first = scene.objects.len();
        apply(scene, op, library)?;
        for o in &mut scene.objects[first..] {
            // Somebody who fights or can be picked up is chosen with a click, and walls are not.
            o.locked = o.script.is_none();
            o.data.insert(MARK.into(), json!(name));
        }
        built += 1;
    }
    // The drawing itself stays in the scene, so that it can be changed later.
    let mut kept = new.write();
    kept["version"] = json!(VERSION);
    scene.add(Object { name: "Plan".into(), shape: Shape::None, solid: false, locked: true, size: [1.0; 3], data: [(MARK.to_string(), kept)].into_iter().collect(), ..Default::default() });
    let p = Plan::of(new).0;
    let start = |p: &Plan| p.middle_of('S').or(p.middle_of('T')).map(|c| (p.at(c), if p.all_of('T').is_empty() { p.view_from(c) } else { p.towards_middle(c) }));
    // A start that was moved by hand stays there, unless the plan has another one.
    if let Some((at, yaw)) = start(&p)
        && old.and_then(|o| start(&Plan::of(o).0)) != Some((at, yaw))
    {
        (scene.spawn, scene.spawn_yaw) = ([at.x, at.y + 0.05, at.z], yaw);
    }
    if new.kinds.iter().any(|k| "$khF!~K".contains(*k)) && !scene.scripts.iter().any(|s| s == "rules") {
        scene.scripts.push("rules".into());
    }
    Ok(built)
}

/// The change `plan`.
pub fn change(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    let before = known(scene);
    if op["remove"] == true {
        let n = scene.objects.len();
        scene.objects.retain(|o| !o.data.contains_key(MARK));
        return Ok(json!({ "removed": n - scene.objects.len() }));
    }
    let (new, changes) = Drawing::after(before.as_ref(), op)?;
    let (p, wrong) = Plan::of(&new);
    let answer = |mut numbers: Map<String, Value>, mut notes: Vec<Trouble>, more: Value| {
        notes.splice(0..0, wrong.iter().cloned());
        numbers.insert("notes".into(), json!(notes.into_iter().map(|t| t.words).collect::<Vec<_>>()));
        let mut all = more;
        all["numbers"] = Value::Object(numbers);
        all
    };
    let (numbers, notes) = p.report();
    if !changes && op["fresh"] != true {
        return Ok(answer(numbers, notes, json!({ "plan": new.write() })));
    }
    if let Some(t) = wrong.first() {
        return Err(t.words.clone());
    }
    let same = is_current(scene) && op["fresh"] != true;
    let built = rebuild(scene, before.as_ref().filter(|_| same), &new, library)?;
    let pieces = scene.objects.iter().filter(|o| o.data.contains_key(MARK)).count();
    // Whoever sends the rows has them already.
    let more = if op["rows"].is_null() { json!({ "objects": pieces, "built_anew": built, "plan": new.write() }) } else { json!({ "objects": pieces, "built_anew": built }) };
    Ok(answer(numbers, notes, more))
}

#[cfg(test)]
mod tests;

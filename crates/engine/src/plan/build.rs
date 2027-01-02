//! Turns a drawing into objects. What each kind of place is built of stands in `places.json`. Whatever a place has no block for is made of plain boxes,
//! so a new one only needs the blocks that give it its look.

use super::draw::Drawing;
use super::{CELL, Plan, SIDES, facing, is_opening, way_of};
use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Houses or trees stand around it, so many places deep.
const AROUND: i32 = 2;
/// Height of walls and rooms.
const ROOM: f32 = 3.95;

/// A material and its colour.
type Paint = (String, Option<String>);

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Hang {
    /// It hangs where chance is below this, and above that of the one before.
    upto: f32,
    block: String,
    up: f32,
    out: f32,
    #[serde(default)]
    variants: Option<u64>,
    /// Only on houses of two floors.
    #[serde(default)]
    tall: bool,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Lamp {
    block: String,
    up: f32,
}
/// Block, metres along the longer and the shorter way, scale, and metres up.
#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum Piece {
    Simple(String, f32, f32),
    Sized(String, f32, f32, f32),
    Above(String, f32, f32, f32, f32),
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub name: String,
    pub label: String,
    pub about: String,
    /// The graphics style that a new map of it gets.
    pub style: String,
    /// New maps of it have a ceiling.
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    wall: Option<String>,
    /// Other walls, each up to a chance.
    #[serde(default)]
    walls: Vec<(f32, String)>,
    /// A wall for the second floor. Without one there is none.
    #[serde(default)]
    upper: Option<String>,
    #[serde(default)]
    corner: Option<String>,
    #[serde(default)]
    vine: Option<String>,
    #[serde(default)]
    door: Option<String>,
    #[serde(default)]
    arch: Option<String>,
    #[serde(default)]
    window: Option<String>,
    /// What closes a locked gate.
    #[serde(default)]
    bars: Option<String>,
    #[serde(default)]
    floor: Option<String>,
    /// Raised ground, one metre of it.
    #[serde(default)]
    raised: Option<String>,
    #[serde(default)]
    stairs: Option<String>,
    #[serde(default)]
    ramp: Option<String>,
    /// Ground with a letter, and a sign that leads there.
    #[serde(default)]
    goal: Option<String>,
    #[serde(default)]
    sign: Option<String>,
    ground: Paint,
    body: Paint,
    roof: Paint,
    gate: Paint,
    #[serde(default)]
    danger: Option<Paint>,
    #[serde(default)]
    lamp: Option<Lamp>,
    /// Strips of light below the ceiling, in this colour.
    #[serde(default)]
    strip: Option<String>,
    #[serde(default)]
    hang: Vec<Hang>,
    /// Houses behind the walls, 8 x 8 m.
    #[serde(default)]
    around: Option<String>,
    /// Woods in the place of walls, and what grows below them.
    #[serde(default)]
    thicket: Vec<String>,
    #[serde(default)]
    under: Vec<String>,
    /// The solid boxes aren't drawn.
    #[serde(default)]
    vanish: bool,
    #[serde(default)]
    green: Vec<String>,
    /// How many variants walls and floors mix. Without it they have the colours of the plan.
    #[serde(default)]
    variants: Option<u64>,
    things: HashMap<char, Vec<Piece>>,
}

pub fn places() -> &'static [Place] {
    static ALL: OnceLock<Vec<Place>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("places.json")).unwrap_or_else(|e| panic!("places.json: {e}")))
}
pub fn place(name: &str) -> Result<&'static Place, String> {
    places().iter().find(|p| p.name == name).ok_or_else(|| format!("there is no place '{name}'. There are: {}", places().iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")))
}

impl Place {
    /// What people need most to add to it by hand: one of each kind.
    pub fn favourites(&self) -> Vec<String> {
        let thing = |k: char| self.things.get(&k).and_then(|t| t.first()).map(|p| match p {
            Piece::Simple(b, ..) | Piece::Sized(b, ..) | Piece::Above(b, ..) => b,
        });
        let all = [self.wall.as_ref(), thing('x'), thing('X'), self.stairs.as_ref().or(thing('s')), self.lamp.as_ref().map(|l| &l.block), self.green.first(), self.door.as_ref(), thing('b'), thing('o'), self.floor.as_ref()];
        let mut out = vec![];
        for b in all.into_iter().flatten().filter(|b| has(b)) {
            if !out.contains(b) {
                out.push(b.clone());
            }
        }
        out
    }
    /// Every block that it may be built of.
    pub fn models(&self) -> Vec<String> {
        let one = [&self.wall, &self.upper, &self.corner, &self.vine, &self.door, &self.arch, &self.window, &self.bars, &self.floor, &self.raised, &self.stairs, &self.ramp, &self.goal, &self.sign, &self.around];
        let things = self.things.values().flatten().map(|p| match p {
            Piece::Simple(b, ..) | Piece::Sized(b, ..) | Piece::Above(b, ..) => b,
        });
        let all = one.into_iter().flatten().chain(self.walls.iter().map(|w| &w.1)).chain(self.hang.iter().map(|h| &h.block)).chain(self.lamp.iter().map(|l| &l.block));
        let all = all.chain(&self.thicket).chain(&self.under).chain(&self.green).chain(things).map(String::as_str).chain(["coin", "key", "heart", "goal-flag", "person"]);
        let mut all: Vec<String> = all.filter(|b| has(b)).flat_map(|b| (1..=4).map(move |v| crate::kit::model_name(b, v))).collect();
        all.sort();
        all.dedup();
        all
    }
}

fn has(block: &str) -> bool {
    crate::kit::find(block).is_some()
}
fn known(block: &Option<String>) -> Option<&str> {
    block.as_deref().filter(|b| has(b))
}

/// Chance that is the same for the same place.
struct Luck(u32);

impl Luck {
    fn at(&self, c: IVec2, what: u32) -> f32 {
        let mut h = self.0.wrapping_mul(0x9E37_79B9) ^ (c.x as u32).wrapping_mul(0x85EB_CA6B) ^ (c.y as u32).wrapping_mul(0xC2B2_AE35) ^ what.wrapping_mul(0x27D4_EB2F);
        h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
        ((h ^ h >> 15) >> 8) as f32 / 16_777_216.0
    }
    fn one<'a>(&self, all: &'a [String], c: IVec2, what: u32) -> Option<&'a str> {
        all.get((self.at(c, what) * all.len() as f32) as usize).map(String::as_str)
    }
}

struct Builder<'a> {
    p: &'a Plan,
    l: &'static Place,
    luck: Luck,
    colours: &'a [u64],
    closed: bool,
    ops: Vec<Value>,
}

/// All changes that build a drawing.
pub fn ops(d: &Drawing) -> Result<Vec<Value>, String> {
    let plan = Plan::of(d).0;
    let mut b = Builder { p: &plan, l: place(&d.place)?, luck: Luck(d.seed), colours: &d.colours, closed: d.closed, ops: vec![] };
    b.all();
    Ok(b.ops)
}

impl Builder<'_> {
    fn put(&mut self, block: &str, variant: u64, at: Vec3, yaw: f32) {
        self.ops.push(json!({ "op": "place", "block": block, "variant": variant, "at": at.to_array(), "yaw": yaw }));
    }
    fn last(&mut self, field: &str, v: Value) {
        if let Some(o) = self.ops.last_mut() {
            o[field] = v;
        }
    }
    /// Something that nobody runs into.
    fn hang(&mut self, block: &str, variant: u64, at: Vec3, yaw: f32) {
        self.put(block, variant, at, yaw);
        self.last("object", json!({ "solid": false }));
    }
    /// A block with a script.
    fn live(&mut self, block: &str, at: Vec3, yaw: f32, solid: bool, script: &str, data: Value) {
        self.put(block, 1, at, yaw);
        self.last("object", json!({ "solid": solid, "script": script, "data": data }));
    }
    fn boxed(&mut self, name: &str, paint: &Paint, from: Vec3, to: Vec3) {
        let mut o = json!({ "name": name, "shape": "box", "material": paint.0, "size": (to - from).to_array(), "position": ((from + to) * 0.5).to_array(), "locked": true });
        if let Some(t) = &paint.1 {
            o["tint"] = json!(t);
        }
        self.ops.push(json!({ "op": "add", "object": o }));
    }
    fn object(&mut self, field: &str, v: Value) {
        if let Some(o) = self.ops.last_mut() {
            o["object"][field] = v;
        }
    }
    /// A box that lies along a side: `across` metres beside the middle, `off` ahead of it.
    fn board(&mut self, name: &str, paint: &Paint, at: Vec3, along_x: bool, across: f32, up: f32, size: Vec3) {
        let (off, size) = if along_x { (vec3(across, 0.0, 0.0), size) } else { (vec3(0.0, 0.0, across), vec3(size.z, size.y, size.x)) };
        let from = at + off + vec3(-size.x * 0.5, up, -size.z * 0.5);
        self.boxed(name, paint, from, from + size);
    }

    /// One colour for a stretch of houses, or any of several builds of the same stone.
    fn colour(&self, c: IVec2) -> u64 {
        if let Some(n) = self.l.variants {
            return 1 + (self.luck.at(c, 1) * n as f32) as u64;
        }
        let n = self.colours.len();
        self.colours[((self.luck.at(c.div_euclid(IVec2::splat(5)), 1) * n as f32) as usize).min(n - 1)]
    }
    /// Buildings of two floors. Only those with a front are, so that no bare wall looks over them.
    fn is_tall(&self, c: IVec2) -> bool {
        known(&self.l.upper).is_some() && !self.closed && self.luck.at(c.div_euclid(IVec2::splat(3)), 2) < 0.45 && !self.p.open(c) && SIDES.iter().any(|s| self.p.open(c + *s))
    }
    /// How high the box of a building is: up to the walls in front of it, also on the side where the ground is highest.
    fn top(&self, c: IVec2) -> f32 {
        let all = SIDES.iter().filter(|s| self.p.open(c + **s)).map(|s| self.p.level(c + *s)).max().unwrap_or(0) as f32;
        all + if self.is_tall(c) { ROOM + 4.0 } else { ROOM }
    }

    fn all(&mut self) {
        let p = self.p;
        let (w, h) = (p.wide as f32 * CELL * 0.5, p.high as f32 * CELL * 0.5);
        let edge = AROUND as f32 * CELL;
        self.boxed("Ground", &self.l.ground, vec3(-w - edge, -1.0, -h - edge), vec3(w + edge, 0.0, h + edge));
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
        self.smooth();
        self.roofs();
        self.danger();
        for g in "ABC".chars() {
            if let Some(c) = p.middle_of(g) {
                let (i, at) = ("ABC".find(g).unwrap_or(0), p.at(c));
                match known(&self.l.goal) {
                    Some(b) => self.hang(b, i as u64 + 1, at + Vec3::Y * 0.012, 0.0),
                    None => {
                        let colour = ["#3d8bf5", "#ff6a38", "#35b25f"][i];
                        self.boxed(&format!("Goal {g}"), &("glowing".into(), Some(colour.into())), at + vec3(-1.6, 0.0, -1.6), at + vec3(1.6, 0.03, 1.6));
                        self.object("solid", json!(false));
                        self.object("glow", json!(0.4));
                    }
                }
            }
        }
    }

    fn ground(&mut self, c: IVec2) {
        let (at, level, colour) = (self.p.at(c), self.p.level(c), self.colour(c));
        if let Some(b) = known(&self.l.raised) {
            for k in 0..level {
                self.put(b, colour, vec3(at.x, k as f32, at.z), 0.0);
            }
        }
        if let Some(way) = way_of(self.p.kind(c)) {
            let rise = self.p.rises[self.p.index(c).unwrap_or(0)];
            match known(if rise == 1 { &self.l.ramp } else { &self.l.stairs }) {
                Some(b) => self.put(b, colour, at, facing(-way)),
                None => self.steps(at, way, rise as f32),
            }
        } else if self.p.kind(c) != '~'
            && (level == 0 || known(&self.l.raised).is_none())
            && let Some(b) = known(&self.l.floor)
        {
            self.hang(b, colour, at + Vec3::Y * 0.008, 0.0);
        }
        if self.p.kind(c) == ',' {
            for k in 0..4 {
                let off = vec2(self.luck.at(c, 20 + k) - 0.5, self.luck.at(c, 30 + k) - 0.5) * 3.2;
                let block = self.luck.one(&self.l.green, c, 40 + k).filter(|b| has(b));
                if let Some(b) = block {
                    self.hang(b, 1 + (self.luck.at(c, 50 + k) * 3.0) as u64, at + vec3(off.x, 0.0, off.y), (self.luck.at(c, 60 + k) * 360.0).round());
                }
            }
        }
    }

    /// Stairs of boxes.
    fn steps(&mut self, at: Vec3, way: IVec2, rise: f32) {
        let n = (rise / 0.2).round();
        let (long, d) = (CELL / n, vec3(way.x as f32, 0.0, way.y as f32));
        for i in 0..n as i32 {
            // Each goes on to the end, so that there is nothing to look under.
            let (from, to) = (at + d * (i as f32 * long - CELL * 0.5), at + d * CELL * 0.5);
            let wide = vec3(d.z.abs(), 0.0, d.x.abs()) * CELL * 0.5;
            let up = vec3(0.0, rise * (i + 1) as f32 / n, 0.0);
            self.boxed("Stairs", &self.l.ground, from.min(to) - wide, from.max(to) + wide + up);
        }
    }

    /// One even ground over raised places. Where they are made of blocks nobody sees it: those have gaps between them that feet and bots would catch on.
    fn smooth(&mut self) {
        let p = self.p;
        let seen = known(&self.l.raised).is_none();
        let raised = |c: IVec2| (p.open(c) && (seen || way_of(p.kind(c)).is_none()) && p.level(c) > 0).then(|| p.level(c));
        for y in 0..p.high {
            let mut x = 0;
            while x < p.wide {
                let (start, level) = (x, raised(ivec2(x, y)));
                while x < p.wide && raised(ivec2(x, y)) == level {
                    x += 1;
                }
                let Some(level) = level else { continue };
                let (a, b) = (p.at(ivec2(start, y)), p.at(ivec2(x - 1, y)));
                if seen {
                    self.boxed("Raised ground", &self.l.ground, vec3(a.x - 2.0, 0.0, a.z - 2.0), vec3(b.x + 2.0, level as f32, b.z + 2.0));
                } else {
                    self.boxed("Even ground", &self.l.ground, a + vec3(-2.0, -0.3, -2.0), b + vec3(2.0, -0.004, 2.0));
                    self.object("visible", json!(false));
                }
            }
        }
    }

    fn roofs(&mut self) {
        let p = self.p;
        let closed = self.closed;
        let roofed = |c: IVec2| (p.open(c) && (closed || p.kind(c) == '=')).then(|| p.level(c) + if way_of(p.kind(c)).is_some() { p.rises[p.index(c).unwrap_or(0)] } else { 0 });
        let mut all = vec![];
        for y in 0..p.high {
            let mut x = 0;
            while x < p.wide {
                let (start, level) = (x, roofed(ivec2(x, y)));
                while x < p.wide && roofed(ivec2(x, y)) == level {
                    x += 1;
                }
                if let Some(l) = level {
                    all.push((p.at(ivec2(start, y)), p.at(ivec2(x - 1, y)), l as f32));
                }
            }
        }
        for (a, b, level) in all {
            self.boxed("Roof", &self.l.roof, vec3(a.x - 2.0, level + 3.9, a.z - 2.0), vec3(b.x + 2.0, level + 4.2, b.z + 2.0));
        }
        // So many lamps that no roofed place is far from one.
        let mut lit: Vec<IVec2> = vec![];
        for c in p.all().filter(|c| roofed(*c).is_some() && !is_opening(p.kind(*c)) && way_of(p.kind(*c)).is_none()) {
            if lit.iter().any(|l| (*l - c).length_squared() < 8) {
                continue;
            }
            if let Some(color) = &self.l.strip {
                let at = p.at(c);
                self.boxed("Strip of light", &("glowing".into(), Some(color.clone())), at + vec3(-1.3, 3.8, -0.12), at + vec3(1.3, 3.9, 0.12));
                self.object("glow", json!(2.0));
                self.object("solid", json!(false));
                self.object("light", json!({ "color": color, "intensity": 45.0, "range": 16.0 }));
            } else if let (Some(l), Some(s)) = (self.l.lamp.as_ref().filter(|l| has(&l.block)), SIDES.into_iter().find(|s| !p.open(c + *s))) {
                self.hang(&l.block, 1, p.at(c) + vec3(s.x as f32 * 1.6, l.up, s.y as f32 * 1.6), facing(-s));
            } else {
                continue;
            }
            lit.push(c);
        }
    }

    /// What hurts lies a little lower than the ground around it, as far as one can see.
    fn danger(&mut self) {
        let p = self.p;
        let paint = self.l.danger.clone().unwrap_or_else(|| ("ceramic".into(), Some("#2f7f93".into())));
        for c in p.all().filter(|c| p.kind(*c) == '~') {
            let at = p.at(c);
            self.boxed("Danger", &paint, at + vec3(-2.0, 0.0, -2.0), at + vec3(2.0, 0.06, 2.0));
            self.object("glow", json!(0.5));
            self.boxed("Hurts", &paint, at + vec3(-1.9, 0.0, -1.9), at + vec3(1.9, 0.5, 1.9));
            for (k, v) in [("visible", json!(false)), ("solid", json!(false)), ("script", json!("hazard"))] {
                self.object(k, v);
            }
        }
    }

    /// The front of a building, and what hangs on it.
    fn wall(&mut self, c: IVec2, side: IVec2) {
        let (p, l, house) = (self.p, self.l, c + side);
        let Some(usual) = known(&l.wall) else { return };
        let (yaw, colour) = (facing(-side), self.colour(if l.variants.is_some() { c * 4 + side } else { house }));
        let edge = p.at(c) + vec3(side.x as f32, 0.0, side.y as f32) * CELL * 0.5;
        let out = vec3(-side.x as f32, 0.0, -side.y as f32);
        let luck = self.luck.at(c * 4 + side, 3);
        let plain = way_of(p.kind(c)).is_some() || is_opening(p.kind(c)) || p.kind(c) == '=';
        let block = l.walls.iter().find(|w| luck < w.0).map(|w| w.1.as_str()).filter(|b| !plain && has(b)).unwrap_or(usual);
        self.put(block, colour, edge, yaw);
        let tall = self.is_tall(house);
        if let Some(upper) = known(&l.upper) {
            // On a slope one house has more wall on its lower side. That starts behind the cornice, a little further in.
            let more = self.top(house) - if tall { ROOM + 4.0 } else { ROOM } - p.level(c) as f32;
            if more > 0.1 {
                self.put(upper, colour, edge - out * 0.05 + Vec3::Y * if tall { 4.0 + more } else { more }, yaw);
            }
            if tall {
                self.put(upper, colour, edge + Vec3::Y * 4.0, yaw);
            }
        }
        // Flowers fall over the top of some walls, whatever is in them.
        if let Some(vine) = known(&l.vine)
            && !plain && !tall && self.luck.at(c * 4 + side, 9) < 0.3
        {
            self.hang(vine, 1 + (self.luck.at(house / 4, 12) * 4.0) as u64, edge + out * 0.2 + Vec3::Y * 4.0, yaw);
        }
        if plain || block != usual {
            return;
        }
        let near = |kinds: &str| SIDES.iter().find_map(|s| kinds.find(p.kind(c + *s)));
        let goal = near("ABC").filter(|_| !"ABC".contains(p.kind(c)));
        if let (Some(g), Some(sign)) = (goal.filter(|_| luck > 0.75), known(&l.sign)) {
            return self.hang(sign, g as u64 + 1, edge + out * 0.22 + Vec3::Y * 2.9, yaw);
        }
        let chance = self.luck.at(c * 4 + side, 4);
        let Some(h) = l.hang.iter().find(|h| chance < h.upto) else { return };
        // Cloth roofs need free ground below them.
        // Below a ceiling there are lamps already.
        if self.closed && self.l.lamp.as_ref().is_some_and(|l| l.block == h.block) {
            return;
        }
        if !has(&h.block) || h.tall && !tall || h.block == "tac-canopy" && p.kind(c) != '.' || self.closed && h.up > 3.5 {
            return;
        }
        let variant = h.variants.map_or(if h.block == "tac-pipes" { 1 + (chance * 20.0) as u64 } else { colour }, |_| 1);
        self.hang(&h.block, variant, edge + out * h.out + Vec3::Y * h.up, yaw);
    }

    /// A wall with a way through it, or something to look through.
    fn opening(&mut self, c: IVec2, k: char) {
        let (p, at, colour) = (self.p, self.p.at(c), self.colour(c));
        let along_x = p.across(c) == Some(ivec2(1, 0));
        let yaw = if along_x { 0.0 } else { 90.0 };
        let l = self.l;
        let body = if l.vanish { &l.gate } else { &l.body };
        match known(match k { 'D' => &l.door, 'W' => &l.window, _ => &l.arch }) {
            Some(b) => self.put(b, colour, at, yaw),
            // Two sides, a top, and below a window something to stand behind.
            None => {
                let (wide, high) = match k { 'D' => (1.8, 2.7), 'W' => (2.4, 2.4), _ => (3.0, 3.2) };
                let side = (CELL - wide) * 0.5;
                for s in [-1.0, 1.0] {
                    self.board("Wall", body, at, along_x, s * (wide + side) * 0.5, 0.0, vec3(side, ROOM, 0.4));
                }
                self.board("Wall", body, at, along_x, 0.0, high, vec3(wide, ROOM - high, 0.4));
                if k == 'W' {
                    self.board("Wall", body, at, along_x, 0.0, 0.0, vec3(wide, 1.2, 0.4));
                }
            }
        }
        if k == 'K' {
            let data = json!({ "key": "key" });
            match known(&l.bars) {
                Some(b) => self.live(b, at, yaw, true, "door", data),
                None => {
                    self.board("Locked gate", &l.gate, at, along_x, 0.0, 0.0, vec3(3.3, 3.3, 0.2));
                    self.object("script", json!("door"));
                    self.object("data", data);
                    self.object("locked", json!(false));
                }
            }
        }
    }

    /// What stands in a place.
    fn thing(&mut self, c: IVec2) {
        let (p, at) = (self.p, self.p.at(c));
        let luck = |k| self.luck.at(c, k);
        let (a, b, turn) = (luck(5) - 0.5, luck(6) - 0.5, (luck(7) - 0.5) * 50.0);
        let variant = 1 + (luck(8) * 4.0) as u64;
        // Towards the longest free way, for those who wait for somebody.
        let yaw = p.view_from(c) + 180.0;
        match p.kind(c) {
            k if is_opening(k) => self.opening(c, k),
            k @ ('S' | 'T') => {
                // Everybody looks to the middle of the map.
                let yaw = p.towards_middle(c);
                self.ops.push(json!({ "op": "add", "object": { "name": if k == 'S' { "spawn attackers" } else { "spawn defenders" }, "shape": "none", "solid": false, "size": [1, 1, 1],
                    "position": [at.x, at.y + 0.05, at.z], "rotation": [0, yaw, 0] } }));
            }
            'F' => self.live("goal-flag", at, yaw, false, "goal", json!({ "needs_all": true, "words": "You made it!" })),
            '!' => {
                self.ops.push(json!({ "op": "add", "object": { "name": "Checkpoint", "shape": "none", "solid": false, "size": [3.6, 3, 3.6], "position": [at.x, at.y + 1.5, at.z], "script": "checkpoint" } }));
            }
            '$' => self.live("coin", at + Vec3::Y * 0.5, (luck(7) * 360.0).round(), false, "coin", json!({})),
            'k' => self.live("key", at + Vec3::Y * 1.0, 0.0, false, "key", json!({ "key": "key" })),
            'h' => self.live("heart", at + Vec3::Y * 0.5, 0.0, false, "heart", json!({})),
            'P' => {
                self.put("person", variant, at, yaw);
                self.last("object", json!({ "script": "talk", "data": { "who": "Somebody", "lines": ["Hello! Change what I say in my settings."] } }));
            }
            k if "eEqm".contains(k) => {
                let kind = match k { 'E' => "brute", 'q' => "scout", 'm' => "caster", _ => "fighter" };
                self.ops.push(json!({ "op": "enemy", "kind": kind, "at": at.to_array(), "yaw": yaw, "roams": 3 }));
            }
            k if super::kind(k).is_some_and(|k| k.group == super::Group::Cover) => self.cover(c, k, vec2(a, b), turn, variant),
            _ => {}
        }
    }

    fn cover(&mut self, c: IVec2, k: char, off: Vec2, turn: f32, variant: u64) {
        let (p, at) = (self.p, self.p.at(c));
        // Walls to hide behind stand across the longer way.
        let free = |s: IVec2| (1..6).take_while(|k| p.open(c + s * *k)).count() + (1..6).take_while(|k| p.open(c - s * *k)).count();
        let along_x = free(ivec2(0, 1)) >= free(ivec2(1, 0));
        let across = if along_x { 0.0 } else { 90.0 };
        // How far from the middle, and how much it is turned. What is long stands straight.
        let (stray, wild) = match k {
            'x' | 'r' | 'c' => (1.0, 1.0),
            'X' | 'p' | 'g' | 't' => (0.6, 0.4),
            's' | 'b' => (0.35, 0.3),
            _ => (0.0, 0.0),
        };
        let at = at + vec3(off.x, 0.0, off.y) * stray;
        let Some(pieces) = self.l.things.get(&k) else { return self.plain(k, at, along_x) };
        for (i, piece) in pieces.iter().enumerate() {
            let (block, x, z, scale, up) = match piece {
                Piece::Simple(b, x, z) => (b, *x, *z, 1.0, 0.0),
                Piece::Sized(b, x, z, s) => (b, *x, *z, *s, 0.0),
                Piece::Above(b, x, z, s, u) => (b, *x, *z, *s, *u),
            };
            if !has(block) {
                return self.plain(k, at, along_x);
            }
            let beside = if along_x { vec3(x, up, z) } else { vec3(z, up, x) };
            let turned = if matches!(k, 'x' | 'X' | 'r') { turn + i as f32 * 27.0 } else { across + turn * wild };
            self.put(block, (variant + i as u64 - 1) % 4 + 1, at + beside, turned);
            if scale != 1.0 {
                self.last("scale", json!(scale));
            }
        }
    }

    /// Cover made of simple shapes.
    fn plain(&mut self, k: char, at: Vec3, along_x: bool) {
        let (x, y, z) = match k {
            'x' => (1.0, 1.0, 1.0),
            'X' => (2.0, 2.0, 2.0),
            's' => (1.3, 1.9, 1.3),
            'b' => (3.6, 1.1, 0.5),
            'l' => (4.0, 1.1, 0.4),
            'p' => (2.0, 0.9, 1.0),
            'g' => (2.4, 1.7, 1.2),
            'c' => (1.5, 0.7, 0.7),
            'o' => (0.9, 4.0, 0.9),
            'r' => (1.1, 1.1, 1.1),
            't' => (0.5, 4.0, 0.5),
            _ => (0.3, 2.6, 0.3),
        };
        let paint = ("plaster".to_string(), Some(if k == 't' { "#7d9a5c" } else { "#c9a46a" }.to_string()));
        let paint = if self.l.things.is_empty() { paint } else { (self.l.ground.0.clone(), self.l.ground.1.clone()) };
        self.board(super::kind(k).map_or("Cover", |k| k.name), &paint, at, along_x, 0.0, 0.0, vec3(x, y, z));
        match k {
            'o' | 'r' | 't' => self.object("shape", json!("cylinder")),
            's' => self.board("Step", &paint, at, along_x, 1.25, 0.0, vec3(1.2, 1.0, 1.3)),
            'i' => self.object("light", json!({ "color": "#ffdca8", "intensity": 6.0, "range": 12.0 })),
            _ => {}
        }
        if k == 't' {
            self.board("Leaves", &paint, at, along_x, 0.0, 3.0, vec3(3.0, 3.0, 3.0));
            self.object("shape", json!("sphere"));
        }
    }

    /// Pillars where walls meet.
    fn corners(&mut self) {
        let p = self.p;
        let Some(block) = known(&self.l.corner) else { return };
        for c in (0..=p.high).flat_map(|y| (0..=p.wide).map(move |x| ivec2(x, y))) {
            let four = [c - 1, c - ivec2(0, 1), c, c - ivec2(1, 0)];
            let open = four.map(|f| p.open(f));
            let count = open.iter().filter(|o| **o).count();
            if !(count == 1 || count == 3 || count == 2 && open[0] == open[2]) {
                continue;
            }
            let low = four.iter().filter(|f| p.open(**f)).map(|f| p.level(*f)).min().unwrap_or(0) as f32;
            let at = vec3((c.x as f32 - p.wide as f32 * 0.5) * CELL, low, (c.y as f32 - p.high as f32 * 0.5) * CELL);
            let house = four.into_iter().find(|f| !p.open(*f)).unwrap_or(c);
            let colour = self.colour(house);
            self.put(block, colour, at, 0.0);
            if four.iter().any(|f| !p.open(*f) && self.is_tall(*f)) {
                self.put(block, colour, at + Vec3::Y * 4.0, 0.0);
            }
        }
    }

    /// The buildings themselves: closed boxes behind the walls, and houses or woods where nobody comes near.
    fn fill(&mut self) {
        let p = self.p;
        let near = |c: IVec2| (-1..=1).any(|y| (-1..=1).any(|x| p.open(c + ivec2(x, y))));
        let top = |c: IVec2| self.top(c);
        let (mut boxes, mut uppers) = (vec![], vec![]);
        if known(&self.l.upper).is_some() {
            for c in p.all().filter(|c| !p.open(*c) && near(*c)) {
                for s in SIDES.into_iter().filter(|s| !p.open(c + *s)) {
                    // How much of this side looks over the building next to it.
                    let over = if near(c + s) { top(c) - top(c + s) } else if self.is_tall(c) { 4.0 } else { 0.0 };
                    for k in 0..(over / 4.0 - 0.05).ceil().max(0.0) as i32 {
                        let edge = vec3(p.at(c).x, top(c) - 3.95 - 4.0 * k as f32, p.at(c).z) + vec3(s.x as f32, 0.0, s.y as f32) * (CELL * 0.5 - 0.16);
                        uppers.push((self.colour(c), edge, facing(s)));
                    }
                }
            }
        }
        // Inside of the walls, so that nothing flickers.
        let inset = if known(&self.l.wall).is_some() { 0.12 } else { 0.0 };
        // Open ground may reach to the edge of the drawing, and the wall around it stands outside.
        for y in -1..=p.high {
            let mut x = -1;
            while x <= p.wide {
                let c = ivec2(x, y);
                if p.open(c) || !near(c) {
                    x += 1;
                    continue;
                }
                let (high, start) = (top(c), x);
                while x <= p.wide && !p.open(ivec2(x, y)) && near(ivec2(x, y)) && top(ivec2(x, y)) == high {
                    x += 1;
                }
                let gap = |c: IVec2| if p.open(c) { inset } else { 0.0 };
                let run = || start..x;
                let (north, south) = (run().any(|x| p.open(ivec2(x, y - 1))), run().any(|x| p.open(ivec2(x, y + 1))));
                let (a, b) = (p.at(c), p.at(ivec2(x - 1, y)));
                boxes.push((vec3(a.x - 2.0 + gap(c - ivec2(1, 0)), 0.0, a.z - 2.0 + if north { inset } else { 0.0 }), vec3(b.x + 2.0 - gap(ivec2(x, y)), high, b.z + 2.0 - if south { inset } else { 0.0 })));
            }
        }
        for (colour, at, yaw) in uppers {
            if let Some(b) = known(&self.l.upper) {
                self.put(b, colour, at, yaw);
            }
        }
        for (from, to) in boxes {
            self.boxed("House", &self.l.body, from, to);
            if self.l.vanish {
                self.object("visible", json!(false));
            }
        }
        let around = (-AROUND..p.high + AROUND).flat_map(|y| (-AROUND..p.wide + AROUND).map(move |x| ivec2(x, y)));
        if !self.l.thicket.is_empty() {
            // Dense where one stands in front of it, and thinner where nobody gets to.
            for c in around.clone().filter(|c| !p.open(*c)) {
                let (at, close) = (p.at(c) * vec3(1.0, 0.0, 1.0), near(c));
                let level = if close { self.top(c) - ROOM } else { 0.0 };
                let spot = |k: u32, far: f32| vec3((self.luck.at(c, k) - 0.5) * far, level, (self.luck.at(c, k + 1) - 0.5) * far);
                let (tree, under, off, low) = (self.luck.one(&self.l.thicket, c, 70), self.luck.one(&self.l.under, c, 71), spot(72, 2.2), spot(74, 2.6));
                let (size, turn, v) = (0.75 + self.luck.at(c, 76) * 0.35, (self.luck.at(c, 77) * 360.0).round(), 1 + (self.luck.at(c, 78) * 3.0) as u64);
                if let Some(t) = tree.filter(|_| close || self.luck.at(c, 79) < 0.6) {
                    self.hang(t, v, at + off, turn);
                    self.last("scale", json!((size * 100.0).round() / 100.0));
                }
                if let Some(u) = under.filter(|_| close) {
                    self.hang(u, v, at + low, turn + 90.0);
                }
            }
        }
        let Some(block) = known(&self.l.around) else { return };
        let mut taken = vec![];
        for y in -AROUND..p.high + AROUND - 1 {
            for x in -AROUND..p.wide + AROUND - 1 {
                let four = [ivec2(x, y), ivec2(x + 1, y), ivec2(x, y + 1), ivec2(x + 1, y + 1)];
                if four.iter().any(|c| near(*c) || taken.contains(c)) || self.luck.at(ivec2(x, y), 9) < 0.25 {
                    continue;
                }
                taken.extend(four);
                let middle = (p.at(four[0]) + p.at(four[3])) * 0.5 * vec3(1.0, 0.0, 1.0);
                // Towards the middle of the map.
                let side = if middle.x.abs() * p.high as f32 > middle.z.abs() * p.wide as f32 { ivec2(-middle.x.signum() as i32, 0) } else { ivec2(0, -middle.z.signum() as i32) };
                self.hang(block, 1 + (self.luck.at(four[0], 10) * 4.0) as u64, middle, facing(side));
            }
        }
    }
}

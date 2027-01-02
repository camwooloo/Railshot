//! The drawing of a map and its brushes, the same for the mouse and for AI tools, and layouts to start from.

use super::{CELL, FEWEST, HIGHEST, MOST, Plan, SIDES, build, kind, way_of};
use glam::{IVec2, ivec2};
use serde_json::{Value, json};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub wide: i32,
    pub high: i32,
    pub kinds: Vec<char>,
    /// In metres.
    pub levels: Vec<i32>,
    pub place: String,
    pub seed: u32,
    pub colours: Vec<u64>,
    /// A ceiling over everything.
    pub closed: bool,
    pub names: Vec<(String, IVec2)>,
}

/// Which half of a map is the mirror of the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mirror {
    #[default]
    None,
    /// West and east.
    Sides,
    /// North and south.
    Ends,
    /// Half a turn.
    Turn,
}

impl Mirror {
    pub fn read(v: &Value) -> Result<Self, String> {
        Ok(match v.as_str() {
            None if v.is_null() => Self::None,
            Some("none") => Self::None,
            Some("sides") => Self::Sides,
            Some("ends") => Self::Ends,
            Some("turn") => Self::Turn,
            _ => return Err("'mirror' is sides, ends or turn".into()),
        })
    }
}

/// Name, label and what it is.
pub const LAYOUTS: [(&str, &str, &str); 5] = [
    ("empty", "One yard", "an open yard with a start, to draw your own"),
    ("rooms", "Rooms", "an adventure: rooms and ways with enemies, coins, a key and a gate before the finish"),
    ("arena", "Arena", "a yard that is the same for both sides, with cover and a raised middle"),
    ("teams", "Two teams", "two goals and three lanes, for attackers and defenders"),
    ("maze", "Maze", "narrow ways with coins in the dead ends"),
];

fn lines(v: &Value, what: &str) -> Result<Vec<String>, String> {
    match v {
        Value::Null => Ok(vec![]),
        Value::String(s) => Ok(s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()),
        Value::Array(a) => a.iter().map(|l| l.as_str().map(String::from).ok_or(format!("'{what}' must be lines of text"))).collect(),
        _ => Err(format!("'{what}' must be lines of text")),
    }
}

fn spot(v: &Value, what: &str) -> Result<IVec2, String> {
    match v.as_array().map(|a| a.iter().filter_map(|n| n.as_i64().and_then(|n| i32::try_from(n).ok())).collect::<Vec<_>>()).as_deref() {
        Some([row, place]) => Ok(ivec2(*place, *row)),
        _ => Err(format!("'{what}' must be [row, place], counted from 0 at the top left")),
    }
}

fn letter(v: &Value) -> Result<Option<char>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let mut all = v.as_str().unwrap_or("").chars();
    match (all.next(), all.next()) {
        (Some(k), None) if k == '/' || kind(k).is_some() => Ok(Some(k)),
        _ => Err(format!("{v} is no kind of place. It is one letter, see plan_guide")),
    }
}

/// Chance that gives the same again for the same number.
pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u32) -> Self {
        Self((u64::from(seed) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }
    pub fn below(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ z >> 31) >> 33) as i32 % n.max(1)
    }
    fn from(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high - low + 1)
    }
    fn one<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        all.get(self.below(all.len() as i32) as usize).copied()
    }
}

impl Drawing {
    pub fn solid(wide: i32, high: i32) -> Self {
        let n = (wide * high) as usize;
        Self { wide, high, kinds: vec!['#'; n], levels: vec![0; n], place: "harbour".into(), seed: 1, colours: vec![1, 2, 3], closed: false, names: vec![] }
    }

    fn of_rows(rows: &[String], heights: &[String]) -> Result<Self, String> {
        let (high, wide) = (rows.len(), rows.first().map_or(0, |r| r.chars().count()));
        if !(FEWEST..=MOST).contains(&high) || !(FEWEST..=MOST).contains(&wide) {
            return Err(format!("a plan has {FEWEST} to {MOST} rows with {FEWEST} to {MOST} letters each"));
        }
        if let Some((i, r)) = rows.iter().enumerate().find(|(_, r)| r.chars().count() != wide) {
            return Err(format!("row {i} has {} letters, and the first one {wide}", r.chars().count()));
        }
        if !heights.is_empty() && (heights.len() != high || heights.iter().any(|h| h.chars().count() != wide)) {
            return Err("'heights' needs the same size as 'rows'".into());
        }
        let kinds: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
        if let Some(k) = kinds.iter().find(|k| kind(**k).is_none()) {
            return Err(format!("'{k}' means nothing in a plan, see plan_guide"));
        }
        let mut d = Self::solid(wide as i32, high as i32);
        d.kinds = kinds;
        if !heights.is_empty() {
            d.levels = heights.iter().flat_map(|h| h.chars()).map(|c| c.to_digit(HIGHEST as u32 + 1).map(|d| d as i32)).collect::<Option<_>>().ok_or("'heights' are digits from 0 to 7")?;
        }
        Ok(d)
    }

    /// As it is kept in a scene.
    pub fn read(v: &Value) -> Result<Self, String> {
        let mut d = Self::of_rows(&lines(&v["rows"], "rows")?, &lines(&v["heights"], "heights")?)?;
        d.settings(v)?;
        Ok(d)
    }
    pub fn write(&self) -> Value {
        let of = |f: &dyn Fn(usize) -> char| -> Vec<String> { (0..self.high).map(|y| (0..self.wide).map(|x| f((y * self.wide + x) as usize)).collect()).collect() };
        let mut v = json!({ "rows": of(&|i| self.kinds[i]), "heights": [], "place": self.place, "seed": self.seed, "colours": self.colours });
        if self.levels.iter().any(|l| *l != 0) {
            v["heights"] = json!(of(&|i| char::from_digit(self.levels[i] as u32, 10).unwrap_or('0')));
        }
        if self.closed {
            v["closed"] = json!(true);
        }
        if !self.names.is_empty() {
            v["names"] = json!(self.names.iter().map(|(n, c)| json!({ "name": n, "at": [c.y, c.x] })).collect::<Vec<_>>());
        }
        v
    }

    fn settings(&mut self, op: &Value) -> Result<(), String> {
        if let Some(p) = op["place"].as_str() {
            build::place(p)?;
            self.place = p.into();
        }
        if !op["seed"].is_null() {
            self.seed = op["seed"].as_u64().ok_or("'seed' must be a whole number")? as u32;
        }
        if let Some(all) = op["colours"].as_array() {
            let good: Vec<u64> = all.iter().filter_map(Value::as_u64).filter(|v| (1..=4).contains(v)).collect();
            self.colours = if good.is_empty() { vec![1, 2, 3] } else { good };
        }
        if let Some(c) = op["closed"].as_bool() {
            self.closed = c;
        }
        if let Some(all) = op["names"].as_array() {
            self.names = all.iter().map(|n| {
                let words = n["name"].as_str().map(str::trim).filter(|w| !w.is_empty() && w.chars().count() <= 40).ok_or("a name has 1 to 40 letters")?;
                let at = spot(&n["at"], "at")?;
                if !self.covers(at) { Err(format!("the name {words} lies outside the plan")) } else { Ok((words.to_string(), at)) }
            }).collect::<Result<_, String>>()?;
        }
        Ok(())
    }

    /// The plan after a change, and whether there was anything to change.
    pub fn after(before: Option<&Self>, op: &Value) -> Result<(Self, bool), String> {
        let (wide, high) = match &op["size"] {
            Value::Null => (None, None),
            v => (v["places"].as_i64(), v["rows"].as_i64()),
        };
        for n in [wide, high].into_iter().flatten() {
            if !(FEWEST as i64..=MOST as i64).contains(&n) {
                return Err(format!("'size' is {{\"places\": .., \"rows\": ..}}, each {FEWEST} to {MOST}"));
            }
        }
        let mut d = if !op["rows"].is_null() {
            let mut d = Self::of_rows(&lines(&op["rows"], "rows")?, &lines(&op["heights"], "heights")?)?;
            if let Some(b) = before {
                (d.place, d.closed) = (b.place.clone(), b.closed);
            }
            d
        } else if let Some(name) = op["layout"].as_str() {
            let seed = op["seed"].as_u64().unwrap_or(1) as u32;
            let size = before.map_or((24, 20), |b| (b.wide, b.high));
            let mut d = Self::layout(name, seed, wide.map_or(size.0, |w| w as i32), high.map_or(size.1, |h| h as i32))?;
            if let Some(b) = before {
                (d.place, d.closed, d.colours) = (b.place.clone(), b.closed, b.colours.clone());
            }
            d
        } else {
            let mut d = before.cloned().ok_or("there is no plan in this scene yet. Give 'rows' or a 'layout', see plan_guide")?;
            if wide.is_some() || high.is_some() {
                d = d.resized(wide.map_or(d.wide, |w| w as i32), high.map_or(d.high, |h| h as i32));
            }
            if !op["heights"].is_null() {
                let rows: Vec<String> = d.write()["rows"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(String::from)).collect();
                d.levels = Self::of_rows(&rows, &lines(&op["heights"], "heights")?)?.levels;
            }
            d
        };
        d.settings(op)?;
        // A new map, or one of something else, has the ceiling that belongs there.
        if op["closed"].is_null() && before.is_none_or(|b| b.place != d.place) {
            d.closed = build::place(&d.place)?.closed;
        }
        for stroke in op["paint"].as_array().into_iter().flatten() {
            d.stroke(stroke)?;
        }
        if !op["paint"].is_null() && !op["paint"].is_array() {
            return Err("'paint' must be a list of strokes".into());
        }
        d.mirror(Mirror::read(&op["mirror"])?);
        let changes = ["rows", "layout", "heights", "size", "place", "seed", "colours", "closed", "names", "paint", "mirror"].iter().any(|k| !op[*k].is_null());
        Ok((d, changes))
    }

    /// One stroke, as AI tools write it.
    fn stroke(&mut self, s: &Value) -> Result<(), String> {
        let (k, height) = (letter(&s["kind"])?, s["height"].as_i64().map(|h| h as i32));
        if height.is_some_and(|h| !(0..=HIGHEST).contains(&h)) {
            return Err(format!("'height' is 0 to {HIGHEST}"));
        }
        let mirror = Mirror::read(&s["mirror"])?;
        if !s["rows"].is_null() {
            let (rows, at) = (lines(&s["rows"], "rows")?, spot(&s["at"], "at")?);
            for (y, r) in rows.iter().enumerate() {
                for (x, l) in r.chars().enumerate().filter(|(_, l)| *l != ' ') {
                    let l = letter(&json!(l.to_string()))?;
                    self.set(&[at + ivec2(x as i32, y as i32)], l, height, mirror);
                }
            }
            return Ok(());
        }
        if k.is_none() && height.is_none() {
            return Err("a stroke needs a 'kind' or a 'height'".into());
        }
        let spot = |v: &Value, what: &str| {
            let c = spot(v, what)?;
            if self.covers(c) { Ok(c) } else { Err(format!("row {}, place {} lies outside the plan of {} rows with {} places", c.y, c.x, self.high, self.wide)) }
        };
        let places = if !s["fill"].is_null() {
            self.same(spot(&s["fill"], "fill")?)
        } else if let Some(way) = s["along"].as_array() {
            let way: Vec<IVec2> = way.iter().map(|p| spot(p, "along")).collect::<Result<_, _>>()?;
            let wide = s["wide"].as_i64().unwrap_or(1).clamp(1, 9) as i32;
            let mut all = vec![];
            way.first().into_iter().for_each(|p| all.extend(brush(*p, wide)));
            for w in way.windows(2) {
                // Ways turn at right angles, so that nobody gets stuck in a corner.
                let corner = ivec2(w[1].x, w[0].y);
                all.extend(line(w[0], corner).into_iter().chain(line(corner, w[1])).flat_map(|p| brush(p, wide)));
            }
            all
        } else if !s["from"].is_null() {
            rectangle(spot(&s["from"], "from")?, spot(&s["to"], "to")?, s["frame"] == true)
        } else {
            vec![spot(&s["at"], "at")?]
        };
        self.set(&places, k, height, mirror);
        Ok(())
    }

    pub fn covers(&self, c: IVec2) -> bool {
        c.x >= 0 && c.y >= 0 && c.x < self.wide && c.y < self.high
    }
    fn index(&self, c: IVec2) -> Option<usize> {
        self.covers(c).then(|| (c.y * self.wide + c.x) as usize)
    }
    pub fn kind(&self, c: IVec2) -> char {
        self.index(c).map_or('#', |i| self.kinds[i])
    }
    pub fn level(&self, c: IVec2) -> i32 {
        self.index(c).map_or(0, |i| self.levels[i])
    }

    /// The place on the other half that belongs to this one.
    pub fn other(&self, c: IVec2, m: Mirror) -> IVec2 {
        match m {
            Mirror::None => c,
            Mirror::Sides => ivec2(self.wide - 1 - c.x, c.y),
            Mirror::Ends => ivec2(c.x, self.high - 1 - c.y),
            Mirror::Turn => ivec2(self.wide - 1 - c.x, self.high - 1 - c.y),
        }
    }

    /// Paint places. The kind '/' stands for stairs that turn by themselves.
    pub fn set(&mut self, places: &[IVec2], k: Option<char>, height: Option<i32>, m: Mirror) {
        for c in places {
            for (c, k) in [(self.other(*c, m), k.map(|k| mirrored(k, m))), (*c, k)] {
                let Some(i) = self.index(c) else { continue };
                if let Some(h) = height {
                    self.levels[i] = h.clamp(0, HIGHEST);
                }
                if let Some(k) = k {
                    // New ground continues at the height of what is beside it.
                    if self.kinds[i] == '#' && k != '#' && height.is_none() && self.levels[i] == 0 {
                        let beside: Vec<i32> = SIDES.iter().map(|s| c + *s).filter(|n| self.kind(*n) != '#' && way_of(self.kind(*n)).is_none()).map(|n| self.level(n)).collect();
                        if let Some(l) = beside.first().filter(|l| beside.iter().all(|b| b == *l)) {
                            self.levels[i] = *l;
                        }
                    }
                    let stairs = if k == '/' { self.stairs(c) } else { k };
                    self.kinds[i] = stairs;
                    if k == '#' {
                        self.levels[i] = 0;
                    }
                }
            }
        }
        let gone = |d: &Self, c: IVec2| d.kind(c) == '#';
        let names = std::mem::take(&mut self.names);
        self.names = names.into_iter().filter(|(_, c)| !gone(self, *c)).collect();
    }

    /// The stairs that fit here: up to where the ground is one or two metres higher.
    fn stairs(&self, c: IVec2) -> char {
        let free = |c: IVec2| !matches!(self.kind(c), '#') && way_of(self.kind(c)).is_none();
        let fits = |s: &IVec2| free(c + *s) && free(c - *s) && (1..=2).contains(&(self.level(c + *s) - self.level(c - *s)));
        // Without a place where they would fit, they look along the way, and the page says what is missing.
        let along = |s: &IVec2| free(c + *s) && free(c - *s);
        let i = SIDES.iter().position(fits).or(SIDES.iter().position(along)).unwrap_or(0);
        ['^', '>', 'v', '<'][i]
    }

    /// Everything of the same kind and height that hangs together with a place.
    pub fn same(&self, c: IVec2) -> Vec<IVec2> {
        let Some(i) = self.index(c) else { return vec![] };
        let what = (self.kinds[i], self.levels[i]);
        let mut seen = vec![false; self.kinds.len()];
        seen[i] = true;
        let (mut all, mut at) = (vec![c], 0);
        while at < all.len() {
            let c = all[at];
            at += 1;
            for n in SIDES.iter().map(|s| c + *s) {
                if let Some(i) = self.index(n).filter(|i| (self.kinds[*i], self.levels[*i]) == what)
                    && !std::mem::replace(&mut seen[i], true)
                {
                    all.push(n);
                }
            }
        }
        all
    }

    /// Make the east or south half the mirror of the other one.
    pub fn mirror(&mut self, m: Mirror) {
        if m == Mirror::None {
            return;
        }
        let was = self.clone();
        for c in (0..self.high).flat_map(|y| (0..self.wide).map(move |x| ivec2(x, y))) {
            let o = self.other(c, m);
            let first = match m {
                Mirror::Sides => c.x <= o.x,
                _ => (c.y, c.x) <= (o.y, o.x),
            };
            if let Some(i) = self.index(c).filter(|_| !first) {
                (self.kinds[i], self.levels[i]) = (mirrored(was.kind(o), m), was.level(o));
            }
        }
    }

    /// Wider or narrower, from the middle.
    pub fn resized(&self, wide: i32, high: i32) -> Self {
        let mut d = Self { kinds: vec![], levels: vec![], ..self.clone() };
        (d.wide, d.high) = (wide, high);
        let by = ivec2((wide - self.wide).div_euclid(2), (high - self.high).div_euclid(2));
        for c in (0..high).flat_map(|y| (0..wide).map(move |x| ivec2(x, y))) {
            d.kinds.push(self.kind(c - by));
            d.levels.push(self.level(c - by));
        }
        d.names = self.names.iter().map(|(n, c)| (n.clone(), *c + by)).filter(|(_, c)| d.covers(*c)).collect();
        d
    }

    /// A map to start from.
    pub fn layout(name: &str, seed: u32, wide: i32, high: i32) -> Result<Self, String> {
        if !LAYOUTS.iter().any(|l| l.0 == name) {
            return Err(format!("there is no layout '{name}'. There are: {}", LAYOUTS.map(|l| l.0).join(", ")));
        }
        let least = if name == "empty" { FEWEST as i32 } else { 14 };
        let (wide, high) = (wide.clamp(least, MOST as i32), high.clamp(least, MOST as i32));
        let mut d = Self::solid(wide, high);
        d.seed = seed;
        let dice = &mut Dice::new(seed);
        match name {
            "rooms" => d.rooms(dice),
            "arena" => d.arena(dice),
            "teams" => d.teams(dice),
            "maze" => d.maze(dice),
            _ => {
                let (w, h) = (wide / 4, high / 4);
                d.set(&rectangle(ivec2(w, h), ivec2(wide - 1 - w, high - 1 - h), false), Some('.'), None, Mirror::None);
                d.set(&[ivec2(wide / 2, high - 1 - h)], Some('S'), None, Mirror::None);
            }
        }
        Ok(d)
    }

    fn put(&mut self, c: IVec2, k: char) {
        self.set(&[c], Some(k), None, Mirror::None);
    }
    fn free(&self) -> Vec<IVec2> {
        (0..self.high).flat_map(|y| (0..self.wide).map(move |x| ivec2(x, y))).filter(|c| self.kind(*c) == '.').collect()
    }
    fn around(&self, c: IVec2) -> usize {
        SIDES.iter().filter(|s| self.kind(c + **s) != '#').count()
    }

    fn rooms(&mut self, dice: &mut Dice) {
        let (wide, high) = (self.wide, self.high);
        let mut rooms: Vec<(IVec2, IVec2)> = vec![];
        for _ in 0..400 {
            if rooms.len() as i32 >= (wide * high / 55).clamp(4, 24) {
                break;
            }
            let size = ivec2(dice.from(3, 6), dice.from(3, 5));
            let a = ivec2(dice.from(1, wide - 1 - size.x), dice.from(1, high - 1 - size.y));
            let b = a + size - 1;
            // Two solid places between rooms leave room for a way with walls.
            if rooms.iter().all(|(c, d)| a.x > d.x + 2 || b.x < c.x - 2 || a.y > d.y + 2 || b.y < c.y - 2) {
                rooms.push((a, b));
            }
        }
        // From the south to the north, so that the way through has a direction.
        rooms.sort_by_key(|(a, b)| -(a.y + b.y));
        for (a, b) in &rooms {
            self.set(&rectangle(*a, *b, false), Some('.'), None, Mirror::None);
        }
        let middle = |r: &(IVec2, IVec2)| (r.0 + r.1) / 2;
        for i in 1..rooms.len() {
            // To the nearest room that is joined already.
            let (to, from) = (middle(&rooms[i]), rooms[..i].iter().map(middle).min_by_key(|m| (*m - middle(&rooms[i])).abs().element_sum()).unwrap_or_default());
            let corner = if dice.below(2) == 0 { ivec2(to.x, from.y) } else { ivec2(from.x, to.y) };
            for c in line(from, corner).into_iter().chain(line(corner, to)) {
                if self.kind(c) == '#' {
                    self.put(c, '.');
                }
            }
        }
        let Some(start) = rooms.first().map(middle) else { return };
        let seconds = |d: &Self| Plan::of(d).0.seconds(&[start], false);
        let far = seconds(self);
        let time = |far: &[f32], c: IVec2| far[(c.y * wide + c.x) as usize];
        let Some(end) = rooms.iter().map(middle).filter(|m| *m != start).max_by(|a, b| time(&far, *a).total_cmp(&time(&far, *b))) else { return };
        self.put(start, 'S');
        self.put(end, 'F');
        // A gate on the last narrow piece of the way, and its key where one comes without passing it.
        let p = Plan::of(self).0;
        let mut way = vec![end];
        while let Some(next) = way.last().and_then(|c| SIDES.iter().map(|s| *c + *s).filter(|n| p.open(*n)).min_by(|a, b| time(&far, *a).total_cmp(&time(&far, *b))))
            && next != start && way.len() < 4000
        {
            way.push(next);
        }
        let narrow = |d: &Self, c: IVec2| [ivec2(1, 0), ivec2(0, 1)].iter().any(|s| d.kind(c + *s) == '#' && d.kind(c - *s) == '#');
        for gate in way.iter().copied().filter(|c| self.kind(*c) == '.' && narrow(self, *c)) {
            let mut shut = self.clone();
            shut.put(gate, '#');
            let reach = seconds(&shut);
            if time(&reach, end).is_finite() {
                continue;
            }
            let key = rooms.iter().map(middle).filter(|m| self.kind(*m) == '.' && time(&reach, *m).is_finite()).max_by(|a, b| time(&reach, *a).total_cmp(&time(&reach, *b)));
            if let Some(key) = key {
                self.put(gate, 'K');
                self.put(key, 'k');
            }
            break;
        }
        for (i, r) in rooms.iter().enumerate() {
            let inside: Vec<IVec2> = rectangle(r.0, r.1, false).into_iter().filter(|c| self.kind(*c) == '.').collect();
            // Things stand along the walls, where nobody has to pass them.
            let mut edge: Vec<IVec2> = inside.iter().copied().filter(|c| self.around(*c) == 2 && !narrow(self, *c)).collect();
            let take = |dice: &mut Dice, all: &mut Vec<IVec2>| if all.is_empty() { None } else { Some(all.swap_remove(dice.below(all.len() as i32) as usize)) };
            for k in ['i', dice.one(&['x', 'r', 'c', 'g']).unwrap_or('x')] {
                if let Some(c) = take(dice, &mut edge) {
                    self.put(c, k);
                }
            }
            let mut rest: Vec<IVec2> = inside.into_iter().filter(|c| self.kind(*c) == '.').collect();
            if let Some(c) = take(dice, &mut rest) {
                self.put(c, '$');
            }
            let fighters = if i == 0 { 0 } else { 1 + dice.below(2) };
            for _ in 0..fighters {
                let (k, c) = (dice.one(&['e', 'e', 'q', 'm', 'E']).unwrap_or('e'), take(dice, &mut rest));
                if let Some(c) = c {
                    self.put(c, k);
                }
            }
            if i % 3 == 2
                && let Some(c) = take(dice, &mut rest)
            {
                self.put(c, 'h');
            }
        }
    }

    fn arena(&mut self, dice: &mut Dice) {
        let (w, h) = (self.wide, self.high);
        let m = Mirror::Turn;
        self.set(&rectangle(ivec2(1, 1), ivec2(w - 2, h - 2), false), Some('.'), None, Mirror::None);
        let (c, half) = (ivec2(w, h) / 2, if w % 2 == 0 { 1 } else { 0 });
        let (a, b) = (c - ivec2(1 + half, 1 + (h + 1) % 2), c + ivec2(1, 1));
        self.set(&rectangle(a, b, false), Some('.'), Some(1), m);
        // A ramp to the raised middle from every side.
        for at in [ivec2(c.x - half, a.y - 1), ivec2(a.x - 1, c.y - (h + 1) % 2)] {
            self.set(&[at], Some('/'), Some(0), m);
        }
        let keep = |c: IVec2| c.y >= 3 && c.x >= a.x - 2 && c.x <= b.x + 2 && c.y >= a.y - 2;
        for _ in 0..(w * h / 60).max(2) {
            let size = ivec2(dice.from(1, 3), dice.from(1, 3));
            let at = ivec2(dice.from(3, w - 4 - size.x), dice.from(4, (h / 2 - size.y).max(4)));
            let all = rectangle(at, at + size - 1, false);
            // One can walk around every block, and it leaves the other half's twin alone.
            let wider = rectangle(at - 1, at + size, false);
            if wider.iter().all(|p| self.kind(*p) != '#' && self.level(*p) == 0 && way_of(self.kind(*p)).is_none() && !keep(*p)) && at.y + size.y < h / 2 {
                self.set(&all, Some('#'), None, m);
            }
        }
        for _ in 0..(w * h / 40).max(4) {
            let at = ivec2(dice.from(2, w - 3), dice.from(3, h / 2));
            let alone = rectangle(at - 1, at + 1, false).iter().all(|p| matches!(self.kind(*p), '.' | '#'));
            if self.kind(at) == '.' && alone && self.level(at) == 0 {
                let k = dice.one(&['x', 'X', 's', 'b', 'l', 'p', 'o']).unwrap_or('x');
                self.set(&[at], Some(k), None, m);
            }
        }
        for x in [c.x - half, c.x] {
            self.set(&[ivec2(x, 1)], Some('T'), None, m);
        }
        // Corners that nobody can walk to become part of the walls.
        let p = Plan::of(self).0;
        let far = p.seconds(&p.all_of('S'), false);
        let shut: Vec<IVec2> = p.all().filter(|c| p.open(*c) && p.index(*c).is_some_and(|i| far[i].is_infinite())).collect();
        self.set(&shut, Some('#'), None, Mirror::None);
        self.break_views('#', m);
    }

    /// Nobody should see from one end to the other, so something stands in the longest views.
    fn break_views(&mut self, k: char, m: Mirror) {
        let p = Plan::of(self).0;
        let some: Vec<IVec2> = p.all().filter(|c| p.open(*c)).collect();
        let (ways, mut next) = (Plan::apart(&some), 0);
        for _ in 0..60 {
            let p = Plan::of(self).0;
            let Some((from, to)) = p.next_view(&some, &ways, &mut next) else { break };
            if (to - from).as_vec2().length() * CELL <= 60.0 {
                break;
            }
            let cover = |c: IVec2| matches!(self.kind(c), '.' | '#') || kind(self.kind(c)).is_some_and(|k| k.group == super::Group::Cover);
            let free = |c: IVec2| rectangle(c - 1, c + 1, false).iter().all(|p| self.covers(*p) && self.level(*p) == 0 && way_of(self.kind(*p)).is_none()) && self.kind(c) != '#' && cover(c);
            let on = |k: i32| (from.as_vec2().lerp(to.as_vec2(), k as f32 / 20.0) + 0.01).round().as_ivec2();
            let way = to - from;
            let side = if way.x.abs() > way.y.abs() { ivec2(0, 1) } else { ivec2(1, 0) };
            // Walls are wider than a crate. Neither may cut anything off.
            let whole = |d: &Self| {
                let p = Plan::of(d).0;
                let far = p.seconds(&p.all_of('S'), false);
                p.all().all(|c| !p.open(c) || p.index(c).is_some_and(|i| far[i].is_finite()))
            };
            let Some(better) = (0..10).flat_map(|k| [on(10 - k), on(10 + k)]).filter(|c| free(*c)).find_map(|at| {
                let bars = if k == '#' { vec![vec![at - side, at, at + side], vec![at, at + side], vec![at]] } else { vec![vec![at]] };
                bars.into_iter().filter(|b| b.iter().all(|c| free(*c))).find_map(|b| {
                    let mut d = self.clone();
                    d.set(&b, Some(k), None, m);
                    whole(&d).then_some(d)
                })
            }) else { break };
            *self = better;
        }
    }

    /// Our own map for two teams, with other cover and the sides changed for other numbers.
    fn teams(&mut self, dice: &mut Dice) {
        const ROWS: [&str; 24] = [
            "##########################",
            "##########..TT..##########",
            "###......D......D......###",
            "#......#####..#####......#",
            "#......####....####......#",
            "#.AAA..D....##....D..BBB.#",
            "#.AAA..####.##.####..BBB.#",
            "#.AAA..####....####..BBB.#",
            "##..#######....#######..##",
            "##..###...G....G...###..##",
            "##..###.###....###.###..##",
            "##..D...##..##..##...D..##",
            "##..###.##..##..##.###..##",
            "#....##....====....##....#",
            "#.##.######.==.######.##.#",
            "#....#####......#####....#",
            "##..######......######..##",
            "##..#######D##D#######..##",
            "##..######......######..##",
            "##......D........D......##",
            "###....###SSSSSS###....###",
            "##########SSSSSS##########",
            "##########################",
            "##########################",
        ];
        let (wide, high) = (self.wide.max(26), self.high.max(24));
        let mut all = Self::solid(26, 24);
        all.kinds = ROWS.iter().flat_map(|r| r.chars()).collect();
        let seed = self.seed;
        if seed % 2 == 0 {
            let was = all.clone();
            for c in (0..24).flat_map(|y| (0..26).map(move |x| ivec2(x, y))) {
                let i = (c.y * 26 + c.x) as usize;
                all.kinds[i] = match was.kind(ivec2(25 - c.x, c.y)) {
                    'A' => 'B',
                    'B' => 'A',
                    k => k,
                };
            }
        }
        // Cover in the yards, never where it would close a way.
        for _ in 0..90 {
            let Some(c) = dice.one(&all.free()) else { break };
            let near = rectangle(c - 1, c + 1, false);
            let wide_enough = near.iter().filter(|p| all.kind(**p) != '#').count() >= 6;
            if wide_enough && near.iter().all(|p| matches!(all.kind(*p), '.' | '#' | 'A' | 'B')) {
                let k = dice.one(&['x', 'X', 's', 'b', 'l', 'p', 'c', 'r']).unwrap_or('x');
                all.put(c, k);
            }
        }
        all.break_views('X', Mirror::None);
        *self = all.resized(wide, high);
        self.seed = seed;
    }

    fn maze(&mut self, dice: &mut Dice) {
        // Ways lie on odd places, walls between them.
        let (w, h) = ((self.wide - 1) / 2, (self.high - 1) / 2);
        let at = |c: IVec2| c * 2 + 1;
        let mut way = vec![ivec2(w / 2, h - 1)];
        let start = way[0];
        self.put(at(start), '.');
        while let Some(c) = way.last().copied() {
            let next: Vec<IVec2> = SIDES.iter().copied().filter(|s| (c + *s).cmpge(IVec2::ZERO).all() && (c + *s).cmplt(ivec2(w, h)).all() && self.kind(at(c + *s)) == '#').collect();
            match dice.one(&next) {
                Some(s) => {
                    self.put(at(c) + s, '.');
                    self.put(at(c + s), '.');
                    way.push(c + s);
                }
                None => drop(way.pop()),
            }
        }
        // A few ways around, so that one isn't always sent back.
        for _ in 0..(w * h / 12).max(2) {
            let c = at(ivec2(dice.from(0, w - 2), dice.from(0, h - 1))) + ivec2(1, 0);
            if self.kind(c) == '#' {
                self.put(c, '.');
            }
        }
        let far = Plan::of(self).0.seconds(&[at(start)], false);
        let mut ends: Vec<IVec2> = self.free().into_iter().filter(|c| self.around(*c) == 1 && *c != at(start)).collect();
        ends.sort_by(|a, b| far[(b.y * self.wide + b.x) as usize].total_cmp(&far[(a.y * self.wide + a.x) as usize]));
        self.put(at(start), 'S');
        for (i, c) in ends.into_iter().enumerate() {
            self.put(c, if i == 0 { 'F' } else if i % 3 == 2 { 'i' } else { '$' });
        }
    }

    pub fn metres(&self) -> (f32, f32) {
        (self.wide as f32 * CELL, self.high as f32 * CELL)
    }
}

/// What a kind becomes on the other half.
fn mirrored(k: char, m: Mirror) -> char {
    match (k, m) {
        (_, Mirror::None) => k,
        ('S', _) => 'T',
        ('T', _) => 'S',
        ('<', Mirror::Sides | Mirror::Turn) => '>',
        ('>', Mirror::Sides | Mirror::Turn) => '<',
        ('^', Mirror::Ends | Mirror::Turn) => 'v',
        ('v', Mirror::Ends | Mirror::Turn) => '^',
        _ => k,
    }
}

/// The places of a brush that is so many places wide.
pub fn brush(c: IVec2, wide: i32) -> Vec<IVec2> {
    let a = c - (wide - 1) / 2;
    rectangle(a, a + wide - 1, false)
}

pub fn rectangle(a: IVec2, b: IVec2, frame: bool) -> Vec<IVec2> {
    let (a, b) = (a.min(b), a.max(b));
    (a.y..=b.y).flat_map(|y| (a.x..=b.x).map(move |x| ivec2(x, y))).filter(|c| !frame || c.x == a.x || c.x == b.x || c.y == a.y || c.y == b.y).collect()
}

/// Every place on the way from one to another, without gaps, also for a quick movement of the mouse.
pub fn line(a: IVec2, b: IVec2) -> Vec<IVec2> {
    let d = b - a;
    let (n, mut all, mut c) = (d.abs(), VecDeque::from([a]), a);
    let step = d.signum();
    let (mut x, mut y) = (0, 0);
    while x < n.x || y < n.y {
        if (1 + 2 * x) * n.y < (1 + 2 * y) * n.x {
            (c.x, x) = (c.x + step.x, x + 1);
        } else {
            (c.y, y) = (c.y + step.y, y + 1);
        }
        all.push_back(c);
    }
    all.into()
}

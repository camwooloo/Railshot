//! Finds the types of an Unreal game in its program: classes, structures, their settings and lists of choices.
//!
//! The program describes its own types to the engine when it starts. Those descriptions lie ready in its data, so they can be
//! read from the file alone. The game is never started, and nothing protected is opened: a program that was made unreadable stays so.

use crate::exe::Exe;
use crate::usmap::{Enum, Kind, Mappings, Property, Struct};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Found {
    pub mappings: Mappings,
    /// The engine's version, such as 5.5.
    pub engine: Option<(u32, u32)>,
    /// Types that were found without a name.
    pub nameless: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Struct,
    Class,
    Enum,
}

struct Raw {
    what: What,
    at: u32,
    /// Its own name, which classes don't have here.
    name: Option<String>,
    /// For classes, the function that gives the class.
    own: u32,
    parent: Option<u32>,
    config: Option<u32>,
    properties: Vec<u32>,
    values: Vec<(i64, String)>,
}

/// How the descriptions are laid out. That changed a few times over the years.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Layout {
    /// Settings have functions of their own for reading and writing.
    accessors: bool,
    /// Counts are kept in as little room as possible.
    small: bool,
}

const LAYOUTS: [Layout; 3] = [Layout { accessors: false, small: false }, Layout { accessors: true, small: true }, Layout { accessors: true, small: false }];

fn word(t: &str) -> bool {
    !t.is_empty() && t.len() < 256 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b >= 128)
}

struct Search<'a> {
    exe: &'a Exe,
    layout: Layout,
}

impl Search<'_> {
    fn code(&self, at: u32) -> Option<u32> {
        self.exe.pointer(at).filter(|p| self.exe.is_code(*p))
    }
    /// Nothing, or a pointer that `ok` agrees with.
    fn maybe(&self, at: u32, ok: impl Fn(u32) -> bool) -> Option<Option<u32>> {
        match self.exe.u64(at)? {
            0 => Some(None),
            v => self.exe.place(v).filter(|p| ok(*p)).map(Some),
        }
    }
    fn word_at(&self, at: u32) -> Option<String> {
        self.exe.text(self.exe.pointer(at)?).filter(|t| word(t)).map(String::from)
    }
    fn u16(&self, at: u32) -> Option<u32> {
        self.exe.bytes(at, 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32)
    }

    /// The name of a setting, its kind, how many values, and the function it refers to.
    fn property(&self, at: u32) -> Option<(&str, u8, u32, Option<u32>)> {
        let name = self.exe.text(self.exe.pointer(at)?).filter(|t| !t.is_empty() && t.len() < 256)?;
        let kind = self.exe.bytes(at + 24, 1)?[0];
        let (count, more) = if self.layout.accessors {
            self.maybe(at + 32, |p| self.exe.is_code(p))?;
            self.maybe(at + 40, |p| self.exe.is_code(p))?;
            (self.u16(at + 48)?, at + 56)
        } else {
            (self.exe.u32(at + 32)?, at + 40)
        };
        (1..=4096).contains(&count).then(|| (name, kind, count, self.code(more)))
    }
    fn list(&self, at: Option<u32>, count: u32) -> Option<Vec<u32>> {
        if count > 4096 || at.is_none() != (count == 0) {
            return None;
        }
        (0..count).map(|i| self.exe.pointer(at? + i * 8).filter(|p| self.property(*p).is_some())).collect()
    }

    fn structure(&self, at: u32) -> Option<Raw> {
        self.code(at)?;
        let parent = self.maybe(at + 8, |p| self.exe.is_code(p))?;
        self.maybe(at + 16, |p| self.exe.is_code(p))?;
        let name = self.word_at(at + 24)?;
        let (list, count) = if self.layout.small {
            let align = self.exe.bytes(at + 44, 1)?[0];
            if !align.is_power_of_two() {
                return None;
            }
            (self.maybe(at + 32, |_| true)?, self.u16(at + 40)?)
        } else {
            let align = self.exe.u64(at + 40)?;
            if !align.is_power_of_two() || align > 4096 || self.exe.u64(at + 32)? > 1 << 28 {
                return None;
            }
            (self.maybe(at + 48, |_| true)?, self.exe.u32(at + 56)?)
        };
        let properties = self.list(list, count)?;
        Some(Raw { what: What::Struct, at, name: Some(name), own: 0, parent, config: None, properties, values: vec![] })
    }

    fn choices(&self, at: u32) -> Option<Raw> {
        self.code(at)?;
        self.maybe(at + 8, |p| self.exe.is_code(p))?;
        let name = self.word_at(at + 16)?;
        self.exe.text(self.exe.pointer(at + 24)?)?;
        let list = self.maybe(at + 32, |_| true)?;
        let count = if self.layout.small { self.u16(at + 44)? } else { self.exe.u32(at + 40)? };
        if count > 20_000 || list.is_none() != (count == 0) {
            return None;
        }
        let values = (0..count)
            .map(|i| {
                let e = list? + i * 16;
                let full = self.exe.text(self.exe.pointer(e)?)?;
                Some((self.exe.u64(e + 8)? as i64, full.rsplit("::").next()?.to_string()))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Raw { what: What::Enum, at, name: Some(name), own: 0, parent: None, config: None, properties: vec![], values })
    }

    fn class(&self, at: u32) -> Option<Raw> {
        let own = self.code(at)?;
        let data = |p: u32| !self.exe.is_code(p);
        let config = self.maybe(at + 8, |p| self.exe.text(p).is_some_and(word))?;
        self.exe.pointer(at + 16).filter(|p| data(*p))?;
        let parents = self.maybe(at + 24, data)?;
        self.maybe(at + 32, data)?;
        let list = self.maybe(at + 40, data)?;
        self.maybe(at + 48, data)?;
        let n = self.exe.u32(at + 56)?;
        let (parent_count, count) = if self.layout.small { (n & 15, n >> 15 & 0x7ff) } else { (n, self.exe.u32(at + 64)?) };
        // It depends on its parent and its package.
        if parent_count > 2 || parents.is_none() != (parent_count == 0) {
            return None;
        }
        for i in 0..parent_count {
            self.code(parents? + i * 8)?;
        }
        let parent = if parent_count == 2 { self.code(parents?) } else { None };
        let properties = self.list(list, count)?;
        Some(Raw { what: What::Class, at, name: None, own, parent, config, properties, values: vec![] })
    }

    fn all(&self, places: &[u32]) -> Vec<Raw> {
        // Structures come first: what fits both is never a class, whose second pointer leads to a text.
        places.iter().filter_map(|a| self.structure(*a).or_else(|| self.choices(*a)).or_else(|| self.class(*a))).collect()
    }
}

/// Look through a program. `told` hears how far it is, from 0 to 1.
pub fn find(exe: &Exe, told: &mut dyn FnMut(f32)) -> Result<Found, String> {
    // Every description begins with a pointer to code.
    let places: Vec<u32> = exe.words().filter(|(_, v)| exe.place(*v).is_some_and(|p| exe.is_code(p))).map(|(at, _)| at).collect();
    told(0.2);
    let best = LAYOUTS.iter().map(|l| Search { exe, layout: *l }.all(&places).into_iter().map(|r| (r, *l)).collect::<Vec<_>>()).enumerate().map(|(i, v)| {
        told(0.3 + i as f32 * 0.1);
        v
    });
    // What counts is how many settings were understood, since an empty description fits almost anything.
    let best = best.max_by_key(|v| v.iter().map(|(r, _)| r.properties.len() + r.values.len()).sum::<usize>()).unwrap_or_default();
    let layout = best.first().map_or(LAYOUTS[0], |b| b.1);
    let raws: Vec<Raw> = best.into_iter().map(|b| b.0).collect();
    if raws.iter().filter(|r| r.what == What::Class).count() < 50 {
        return Err("no Unreal types were found in this program. Choose the large .exe in the folder Binaries/Win64 of a packaged game, not the small one beside the game's folder. \
                    Programs that are protected or packed can't be read"
            .into());
    }
    let search = Search { exe, layout };

    // Which function makes which type: the one that takes the address of its description.
    let at: HashMap<u32, usize> = raws.iter().enumerate().map(|(i, r)| (r.at, i)).collect();
    let takers = exe.takers(&at);
    let mut times: HashMap<usize, usize> = HashMap::new();
    takers.iter().for_each(|t| *times.entry(t.1).or_default() += 1);
    // One function can have swallowed another. The type that no other function makes is its own.
    let mut maker: HashMap<u32, usize> = HashMap::new();
    for (f, i) in &takers {
        let own = |i: usize| (raws[i].own == *f, std::cmp::Reverse(times[&i]));
        let m = maker.entry(*f).or_insert(*i);
        if own(*i) > own(*m) {
            *m = *i;
        }
    }
    told(0.8);
    for (i, r) in raws.iter().enumerate() {
        if r.what == What::Class {
            maker.entry(r.own).or_insert(i);
        }
    }
    let names = class_names(exe, &raws, &places, &maker);
    told(0.9);
    let name = |i: usize| raws[i].name.clone().or_else(|| names.get(&i).cloned());
    let of = |f: u32| maker.get(&f).or_else(|| maker.get(&exe.follow(f))).copied();

    let (mut structs, mut enums, mut seen, mut nameless) = (vec![], vec![], HashSet::new(), 0);
    for (i, r) in raws.iter().enumerate().filter(|(i, _)| times.contains_key(i)) {
        let Some(called) = name(i) else {
            nameless += 1;
            continue;
        };
        if r.what == What::Enum {
            enums.push(Enum { name: called, values: r.values.clone() });
            continue;
        }
        let mut s = Struct { name: called, parent: r.parent.and_then(of).and_then(name), places: 0, properties: vec![] };
        // What a list or a table holds stands before it, so the way goes from the end to the beginning.
        let mut left = &r.properties[..];
        let mut own = vec![];
        while let Some((n, count, kind)) = search.take(&mut left, &of, &name, 0) {
            own.push((n, count, kind));
        }
        for (n, count, kind) in own.into_iter().rev() {
            s.properties.push(Property { name: n, index: s.places, count: count.min(255) as u8, kind });
            s.places += count as u16;
        }
        if seen.insert((s.name.clone(), r.what == What::Class, s.properties.len())) {
            structs.push(s);
        }
    }
    told(1.0);
    Ok(Found { mappings: Mappings::new(structs, enums), engine: exe.engine_version(), nameless })
}

impl Search<'_> {
    /// The last setting of the list, with what it holds.
    fn take(&self, left: &mut &[u32], of: &impl Fn(u32) -> Option<usize>, name: &impl Fn(usize) -> Option<String>, deep: usize) -> Option<(String, u32, Kind)> {
        let (last, rest) = left.split_last()?;
        *left = rest;
        let (called, kind, count, refers) = self.property(*last)?;
        let refers = refers.and_then(of).and_then(name);
        let mut inner = || if deep > 8 { Kind::Unknown } else { self.take(left, of, name, deep + 1).map_or(Kind::Unknown, |k| k.2) };
        let plain = match kind {
            // 32 and 64 mark the same kinds in another way of writing them in C++.
            44 | 76 => 12,
            82 => 18,
            81 => 17,
            32 => 11,
            k => k,
        };
        let kind = match plain {
            0 => refers.map_or(Kind::Byte, |e| Kind::Enum(Box::new(Kind::Byte), e)),
            1 => Kind::Int8,
            2 => Kind::Int16,
            3 | 8 => Kind::Int,
            4 => Kind::Int64,
            5 => Kind::UInt16,
            6 | 9 => Kind::UInt32,
            7 => Kind::UInt64,
            10 => Kind::Float,
            11 => Kind::Double,
            12 => Kind::Bool,
            13 | 16 => Kind::SoftObject,
            14 => Kind::WeakObject,
            15 => Kind::LazyObject,
            17 | 18 => Kind::Object,
            19 => Kind::Interface,
            20 => Kind::Name,
            21 => Kind::Str,
            22 => Kind::Array(Box::new(inner())),
            23 => {
                let key = inner();
                Kind::Map(Box::new(key), Box::new(inner()))
            }
            24 => Kind::Set(Box::new(inner())),
            25 => Kind::Struct(refers.unwrap_or_default()),
            26 => Kind::Delegate,
            27 | 28 => Kind::MulticastDelegate,
            29 => Kind::Text,
            30 => Kind::Enum(Box::new(inner()), refers.unwrap_or_default()),
            31 => Kind::FieldPath,
            33 => Kind::Optional(Box::new(inner())),
            35 => Kind::Utf8Str,
            36 => Kind::AnsiStr,
            _ => Kind::Unknown,
        };
        Some((called.to_string(), count, kind))
    }
}

/// Classes don't carry their names in their descriptions.
fn class_names(exe: &Exe, raws: &[Raw], places: &[u32], maker: &HashMap<u32, usize>) -> HashMap<usize, String> {
    let mut out: BTreeMap<usize, String> = BTreeMap::new();
    let wide = |at: u32| exe.wide(at).filter(|t| word(t));
    // Newer programs keep a list of their types: a function that gives the type, and then the name.
    for a in places {
        let Some(i) = exe.pointer(*a).and_then(|f| maker.get(&f).or_else(|| maker.get(&exe.follow(f)))) else { continue };
        if raws[*i].what != What::Class || out.contains_key(i) || raws[*i].at == *a {
            continue;
        }
        // After it comes the place where the engine remembers the type. The name begins with the letter that C++ gives to classes.
        if let Some(n) = exe.pointer(a + 8).and_then(wide)
            && exe.u64(a + 16).is_some_and(|v| exe.can_change(v))
            && let Some(plain) = n.strip_prefix(['A', 'U'])
        {
            out.insert(*i, plain.strip_prefix("DEPRECATED_").unwrap_or(plain).to_string());
        }
    }
    // In older ones, the function that gives the class hands the name over in code, as its second value.
    for (i, r) in raws.iter().enumerate() {
        if r.what != What::Class || out.contains_key(&i) {
            continue;
        }
        let config = r.config.and_then(|c| exe.text(c));
        let taken: Vec<(u8, String)> = exe.taken_by(exe.follow(r.own)).into_iter().filter_map(|(reg, to)| wide(to).map(|t| (reg, t))).collect();
        let name = taken.iter().find(|t| t.0 == 2).or_else(|| taken.iter().find(|t| Some(t.1.as_str()) != config)).or(taken.first());
        if let Some(n) = name {
            out.insert(i, n.1.clone());
        }
    }
    out.into_iter().collect()
}

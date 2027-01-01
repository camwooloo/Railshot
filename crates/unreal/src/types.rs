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
    /// The same types as their makers declared them in C++, with the functions that the engine knows.
    pub declared: Vec<Declared>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    Class,
    Struct,
    Enum,
}

/// A type as it was declared in C++.
#[derive(Clone, Debug)]
pub struct Declared {
    pub form: Form,
    /// Without the letter that C++ puts in front.
    pub name: String,
    /// The part of the game or the engine that it is in. Empty if it can't be told.
    pub module: String,
    pub parent: Option<String>,
    pub settings: Vec<Setting>,
    pub functions: Vec<Function>,
    pub values: Vec<(i64, String)>,
}

/// A variable of a type, or something that a function takes or gives back.
#[derive(Clone, Debug)]
pub struct Setting {
    pub name: String,
    /// Its type as in C++.
    pub kind: String,
    pub count: u32,
    /// Unreal's own marks, such as 0x20 for what is sent to other players.
    pub flags: u64,
    /// The function that is called when a new value arrives from the server.
    pub notify: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub flags: u32,
    /// What it takes and what it gives back.
    pub takes: Vec<Setting>,
}

/// One setting that was read, with all that it holds.
struct Taken {
    name: String,
    count: u32,
    kind: Kind,
    /// The kind as in C++.
    words: String,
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
    /// The function that gives the package of this type.
    package: Option<u32>,
    /// The list of a class's functions, and how many.
    functions: (u32, u32),
}

/// Where a setting has its functions for reading and writing: before how many values it has, or behind, as in 5.1 and 5.2.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Accessors {
    None,
    Behind,
    Before,
}

/// How the descriptions are laid out. That changed a few times over the years.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Layout {
    accessors: Accessors,
    /// Counts are kept in as little room as possible.
    small: bool,
}

const LAYOUTS: [Layout; 4] = [
    Layout { accessors: Accessors::None, small: false },
    Layout { accessors: Accessors::Behind, small: false },
    Layout { accessors: Accessors::Before, small: true },
    Layout { accessors: Accessors::Before, small: false },
];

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
        let both = |at: u32| self.maybe(at, |p| self.exe.is_code(p)).and(self.maybe(at + 8, |p| self.exe.is_code(p)));
        let (count, more) = match self.layout.accessors {
            Accessors::None => (self.exe.u32(at + 32)?, at + 40),
            Accessors::Behind => {
                both(at + 40)?;
                (self.exe.u32(at + 32)?, at + 64)
            }
            Accessors::Before => {
                both(at + 32)?;
                (self.u16(at + 48)?, at + 56)
            }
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
        Some(Raw { what: What::Struct, at, name: Some(name), own: 0, parent, config: None, properties, values: vec![], package: self.code(at), functions: (0, 0) })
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
        Some(Raw { what: What::Enum, at, name: Some(name), own: 0, parent: None, config: None, properties: vec![], values, package: self.code(at), functions: (0, 0) })
    }

    fn class(&self, at: u32) -> Option<Raw> {
        let own = self.code(at)?;
        let data = |p: u32| !self.exe.is_code(p);
        let config = self.maybe(at + 8, |p| self.exe.text(p).is_some_and(word))?;
        self.exe.pointer(at + 16).filter(|p| data(*p))?;
        let parents = self.maybe(at + 24, data)?;
        let functions = self.maybe(at + 32, data)?;
        let list = self.maybe(at + 40, data)?;
        self.maybe(at + 48, data)?;
        let n = self.exe.u32(at + 56)?;
        let (parent_count, function_count, count) = if self.layout.small { (n & 15, n >> 4 & 0x7ff, n >> 15 & 0x7ff) } else { (n, self.exe.u32(at + 60)?, self.exe.u32(at + 64)?) };
        // It depends on its parent and its package.
        if parent_count > 2 || parents.is_none() != (parent_count == 0) {
            return None;
        }
        for i in 0..parent_count {
            self.code(parents? + i * 8)?;
        }
        let parent = if parent_count == 2 { self.code(parents?) } else { None };
        let package = if parent_count == 0 { None } else { self.code(parents? + (parent_count - 1) * 8) };
        let properties = self.list(list, count)?;
        Some(Raw { what: What::Class, at, name: None, own, parent, config, properties, values: vec![], package, functions: functions.map_or((0, 0), |f| (f, function_count.min(4096))) })
    }

    fn all(&self, places: &[u32]) -> Vec<Raw> {
        // Structures come first: what fits both is never a class, whose second pointer leads to a text.
        places.iter().filter_map(|a| self.structure(*a).or_else(|| self.choices(*a)).or_else(|| self.class(*a))).collect()
    }
}

/// Look through a program. `told` hears how far it is, from 0 to 1, and ends the search with an error.
pub fn find(exe: &Exe, told: &mut dyn FnMut(f32) -> Result<(), String>) -> Result<Found, String> {
    told(0.0)?;
    // Every description begins with a pointer to code.
    let places: Vec<u32> = exe.words().filter(|(_, v)| exe.place(*v).is_some_and(|p| exe.is_code(p))).map(|(at, _)| at).collect();
    told(0.1)?;
    let mut tried = vec![];
    for (i, l) in LAYOUTS.iter().enumerate() {
        let search = Search { exe, layout: *l };
        let mut all = vec![];
        let part = places.len().div_ceil(8).max(1);
        for (k, some) in places.chunks(part).enumerate() {
            all.extend(search.all(some).into_iter().map(|r| (r, *l)));
            told(0.1 + 0.4 * (i as f32 + (k + 1) as f32 / 8.0) / LAYOUTS.len() as f32)?;
        }
        tried.push(all);
    }
    // What counts is how many settings were understood, since an empty description fits almost anything.
    // A setting that holds a structure has to say which, and that only stands where it should in the right one.
    let known = |v: &Vec<(Raw, Layout)>| -> usize {
        v.iter().map(|(r, l)| {
            let search = Search { exe, layout: *l };
            r.values.len() + r.properties.iter().filter_map(|p| search.property(*p)).map(|p| 1 + (p.1 & 63 == 25 && p.3.is_some()) as usize).sum::<usize>()
        }).sum()
    };
    let best = tried.into_iter().max_by_key(known).unwrap_or_default();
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
    let takers = exe.takers(&at, &mut |p| told(0.5 + 0.2 * p))?;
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
    told(0.7)?;
    for (i, r) in raws.iter().enumerate() {
        if r.what == What::Class {
            maker.entry(r.own).or_insert(i);
        }
    }
    let names = class_names(exe, &raws, &places, &maker);
    told(0.8)?;
    let name = |i: usize| raws[i].name.clone().or_else(|| names.get(&i).cloned());
    let of = |f: u32| maker.get(&f).or_else(|| maker.get(&exe.follow(f))).copied();

    // The names of types in C++ begin with a letter that tells what they are.
    let parent_of = |i: usize| raws[i].parent.and_then(of);
    let letter = |i: usize| match raws[i].what {
        What::Enum => "",
        What::Struct => "F",
        What::Class => {
            let mut at = Some(i);
            for _ in 0..60 {
                let Some(now) = at else { break };
                if name(now).as_deref() == Some("Actor") {
                    return "A";
                }
                at = parent_of(now);
            }
            "U"
        }
    };
    let code = Code { search: &search, of: &of, name: &name, letter: &letter };
    let mut modules: HashMap<u32, String> = HashMap::new();

    let (mut structs, mut enums, mut seen, mut nameless) = (vec![], vec![], HashSet::new(), 0);
    let mut declared = vec![];
    for (i, r) in raws.iter().enumerate().filter(|(i, _)| times.contains_key(i)) {
        if i % 512 == 0 {
            told(0.8 + 0.2 * i as f32 / raws.len() as f32)?;
        }
        let Some(called) = name(i) else {
            nameless += 1;
            continue;
        };
        let module = r.package.map(|p| modules.entry(p).or_insert_with(|| search.module(p).unwrap_or_default()).clone()).unwrap_or_default();
        let mut own = Declared { form: Form::Enum, name: called.clone(), module, parent: None, settings: vec![], functions: vec![], values: vec![] };
        if r.what == What::Enum {
            own.values = r.values.clone();
            declared.push(own);
            enums.push(Enum { name: called, values: r.values.clone() });
            continue;
        }
        let mut s = Struct { name: called, parent: r.parent.and_then(of).and_then(name), places: 0, properties: vec![] };
        // What a list or a table holds stands before it, so the way goes from the end to the beginning.
        for (t, setting) in code.settings(&r.properties) {
            s.properties.push(Property { name: t.name, index: s.places, count: t.count.min(255) as u8, kind: t.kind });
            s.places += t.count as u16;
            own.settings.push(setting);
        }
        if seen.insert((s.name.clone(), r.what == What::Class, s.properties.len())) {
            own.form = if r.what == What::Class { Form::Class } else { Form::Struct };
            own.parent = parent_of(i).and_then(|p| Some(format!("{}{}", letter(p), name(p)?)));
            own.functions = code.functions(r.functions);
            own.name = format!("{}{}", letter(i), own.name);
            declared.push(own);
            structs.push(s);
        }
    }
    told(1.0)?;
    Ok(Found { mappings: Mappings::new(structs, enums), engine: exe.engine_version(), nameless, declared })
}

impl Search<'_> {
    /// The name of the package that a function gives, without the `/Script/` in front.
    fn module(&self, package: u32) -> Option<String> {
        let taken = self.exe.taken_by(self.exe.follow(package));
        taken.into_iter().find_map(|(_, to)| Some(self.exe.text(self.exe.pointer(to)?)?.strip_prefix("/Script/")?.to_string()))
    }

    /// A function's description: its name, its marks, and what it takes. It became shorter twice.
    fn function(&self, at: u32) -> Option<(String, u32, Vec<u32>)> {
        self.code(at)?;
        self.maybe(at + 8, |p| self.exe.is_code(p))?;
        let name = self.word_at(at + 16)?;
        let data = |p: u32| !self.exe.is_code(p);
        let text = |p: u32| self.exe.text(p).is_some();
        // Where the list is, where its length is, and whether the length takes four bytes.
        for (list, count, wide, marks) in [(24, 32, false, 36), (40, 48, false, 52), (48, 56, true, 60)] {
            let read = || {
                if list > 24 {
                    self.maybe(at + 24, text)?;
                    self.maybe(at + 32, text)?;
                }
                let n = if wide { self.exe.u32(at + count)? } else { self.u16(at + count)? };
                // Every one of them is public and comes with the program.
                (self.exe.u32(at + marks)? & !0x80 == 0x45).then_some(())?;
                Some((self.exe.u32(at + marks + 4)?, self.list(self.maybe(at + list, data)?, n)?))
            };
            if let Some((flags, takes)) = read() {
                return Some((name, flags, takes));
            }
        }
        None
    }
}

/// Puts together how things were declared.
struct Code<'a, O, N, L> {
    search: &'a Search<'a>,
    of: &'a O,
    name: &'a N,
    letter: &'a L,
}

impl<O: Fn(u32) -> Option<usize>, N: Fn(usize) -> Option<String>, L: Fn(usize) -> &'static str> Code<'_, O, N, L> {
    /// What a list of settings holds stands before each of them, so the way goes from the end to the beginning.
    fn settings(&self, list: &[u32]) -> Vec<(Taken, Setting)> {
        let mut left = list;
        let mut out = vec![];
        while let Some(at) = left.last().copied()
            && let Some(t) = self.take(&mut left, 0)
        {
            let exe = self.search.exe;
            let notify = exe.pointer(at + 8).and_then(|p| exe.text(p)).filter(|t| word(t)).map(String::from);
            let setting = Setting { name: t.name.clone(), kind: t.words.clone(), count: t.count, flags: exe.u64(at + 16).unwrap_or(0), notify };
            out.push((t, setting));
        }
        out.reverse();
        out
    }

    fn functions(&self, (list, count): (u32, u32)) -> Vec<Function> {
        let one = |i: u32| {
            let named = self.search.word_at(list + i * 16 + 8)?;
            let found = self.described(self.search.code(list + i * 16)?);
            Some(match found {
                Some((name, flags, takes)) if name == named => Function { name, flags, takes },
                _ => Function { name: named, flags: 0, takes: vec![] },
            })
        };
        (0..count).filter_map(one).collect()
    }
    /// What the function that makes a function says about it.
    fn described(&self, maker: u32) -> Option<(String, u32, Vec<Setting>)> {
        let exe = self.search.exe;
        let (name, flags, takes) = exe.taken_by(exe.follow(maker)).into_iter().find_map(|(_, to)| self.search.function(to))?;
        Some((name, flags, self.settings(&takes).into_iter().map(|s| s.1).collect()))
    }

    /// The last setting of the list, with what it holds.
    fn take(&self, left: &mut &[u32], deep: usize) -> Option<Taken> {
        let (last, rest) = left.split_last()?;
        *left = rest;
        let (called, kind, count, points) = self.search.property(*last)?;
        let refers = points.and_then(self.of).and_then(self.name);
        let typed = points.and_then(self.of).and_then(|i| Some(format!("{}{}", (self.letter)(i), (self.name)(i)?)));
        let mut inner = || if deep > 8 { (Kind::Unknown, "?".to_string()) } else { self.take(left, deep + 1).map_or((Kind::Unknown, "?".into()), |t| (t.kind, t.words)) };
        let plain = match kind {
            // 32 and 64 mark the same kinds in another way of writing them in C++.
            44 | 76 => 12,
            82 => 18,
            81 => 17,
            32 => 11,
            k => k,
        };
        let object = |of: &str| match (of, &typed) {
            ("", Some(t)) => format!("{t}*"),
            ("", None) => "UObject*".into(),
            (of, t) => format!("{of}<{}>", t.as_deref().unwrap_or("UObject")),
        };
        let (kind, words) = match plain {
            0 => match refers {
                Some(e) => (Kind::Enum(Box::new(Kind::Byte), e.clone()), e),
                None => (Kind::Byte, "uint8".into()),
            },
            1 => (Kind::Int8, "int8".into()),
            2 => (Kind::Int16, "int16".into()),
            3 | 8 => (Kind::Int, "int32".into()),
            4 => (Kind::Int64, "int64".into()),
            5 => (Kind::UInt16, "uint16".into()),
            6 | 9 => (Kind::UInt32, "uint32".into()),
            7 => (Kind::UInt64, "uint64".into()),
            10 => (Kind::Float, "float".into()),
            11 => (Kind::Double, "double".into()),
            12 => (Kind::Bool, "bool".into()),
            13 | 16 => (Kind::SoftObject, object(if plain == 16 { "TSoftObjectPtr" } else { "TSoftClassPtr" })),
            14 => (Kind::WeakObject, object("TWeakObjectPtr")),
            15 => (Kind::LazyObject, object("TLazyObjectPtr")),
            17 => (Kind::Object, object("TSubclassOf")),
            18 => (Kind::Object, object("")),
            19 => (Kind::Interface, object("TScriptInterface")),
            20 => (Kind::Name, "FName".into()),
            21 => (Kind::Str, "FString".into()),
            22 => {
                let (k, w) = inner();
                (Kind::Array(Box::new(k)), format!("TArray<{w}>"))
            }
            23 => {
                let (key, a) = inner();
                let (k, b) = inner();
                (Kind::Map(Box::new(key), Box::new(k)), format!("TMap<{a}, {b}>"))
            }
            24 => {
                let (k, w) = inner();
                (Kind::Set(Box::new(k)), format!("TSet<{w}>"))
            }
            25 => (Kind::Struct(refers.unwrap_or_default()), typed.unwrap_or_else(|| "struct".into())),
            26..=28 => {
                let takes = if deep > 4 { None } else { points.and_then(|p| self.described(p)) };
                let takes: Vec<String> = takes.map(|t| t.2.iter().map(|s| format!("{} {}", s.kind, s.name)).collect()).unwrap_or_default();
                match plain {
                    26 => (Kind::Delegate, format!("delegate({})", takes.join(", "))),
                    _ => (Kind::MulticastDelegate, format!("multicast delegate({})", takes.join(", "))),
                }
            }
            29 => (Kind::Text, "FText".into()),
            30 => {
                let e = refers.unwrap_or_default();
                (Kind::Enum(Box::new(inner().0), e.clone()), e)
            }
            31 => (Kind::FieldPath, "TFieldPath".into()),
            33 => {
                let (k, w) = inner();
                (Kind::Optional(Box::new(k)), format!("TOptional<{w}>"))
            }
            35 => (Kind::Utf8Str, "FUtf8String".into()),
            36 => (Kind::AnsiStr, "FAnsiString".into()),
            _ => (Kind::Unknown, "?".into()),
        };
        Some(Taken { name: called.to_string(), count, kind, words })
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

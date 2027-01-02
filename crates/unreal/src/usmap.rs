//! The list of an Unreal game's types. Packaged files leave the names of their settings out, and this says what they were.
//! As a file it is a "usmap", which other tools read too.

use crate::bytes::Reader;
use crate::packed;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Byte,
    Bool,
    Int,
    Float,
    Object,
    Name,
    Delegate,
    Double,
    Array(Box<Kind>),
    Struct(String),
    Str,
    Text,
    Interface,
    MulticastDelegate,
    WeakObject,
    LazyObject,
    SoftObject,
    UInt64,
    UInt32,
    UInt16,
    Int64,
    Int16,
    Int8,
    Map(Box<Kind>, Box<Kind>),
    Set(Box<Kind>),
    Enum(Box<Kind>, String),
    FieldPath,
    Optional(Box<Kind>),
    Utf8Str,
    AnsiStr,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub name: String,
    /// Its place in the list of its type. One with several values takes as many places.
    pub index: u16,
    pub count: u8,
    pub kind: Kind,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Struct {
    pub name: String,
    pub parent: Option<String>,
    /// How many places its own properties take.
    pub places: u16,
    pub properties: Vec<Property>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Enum {
    pub name: String,
    pub values: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mappings {
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    by_name: HashMap<String, usize>,
    enum_by_name: HashMap<String, usize>,
}

const MAGIC: u16 = 0x30c4;
const NONE: u32 = u32::MAX;

impl Mappings {
    pub fn new(structs: Vec<Struct>, enums: Vec<Enum>) -> Self {
        let by_name = structs.iter().enumerate().map(|(i, s)| (s.name.to_lowercase(), i)).collect();
        let enum_by_name = enums.iter().enumerate().rev().map(|(i, e)| (e.name.to_lowercase(), i)).collect();
        Self { structs, enums, by_name, enum_by_name }
    }
    /// A type that a game brings along itself.
    pub fn add(&mut self, new: Struct) {
        self.by_name.insert(new.name.to_lowercase(), self.structs.len());
        self.structs.push(new);
    }
    pub fn find(&self, name: &str) -> Option<&Struct> {
        self.by_name.get(name).or_else(|| self.by_name.get(&name.to_lowercase())).map(|i| &self.structs[*i])
    }
    pub fn find_enum(&self, name: &str) -> Option<&Enum> {
        self.enum_by_name.get(&name.to_lowercase()).map(|i| &self.enums[*i])
    }
    pub fn properties(&self) -> usize {
        self.structs.iter().map(|s| s.properties.len()).sum()
    }

    pub fn write(&self) -> Vec<u8> {
        let mut names = Names::default();
        let mut body = vec![];
        let put = |b: &mut Vec<u8>, v: u32| b.extend(v.to_le_bytes());
        put(&mut body, self.enums.len() as u32);
        for e in &self.enums {
            let n = names.of(&e.name);
            put(&mut body, n);
            let count = e.values.len().min(u16::MAX as usize);
            body.extend((count as u16).to_le_bytes());
            for (value, name) in &e.values[..count] {
                body.extend(value.to_le_bytes());
                let n = names.of(name);
                put(&mut body, n);
            }
        }
        put(&mut body, self.structs.len() as u32);
        for s in &self.structs {
            let n = names.of(&s.name);
            put(&mut body, n);
            let n = s.parent.as_ref().map_or(NONE, |p| names.of(p));
            put(&mut body, n);
            body.extend(s.places.to_le_bytes());
            body.extend((s.properties.len() as u16).to_le_bytes());
            for p in &s.properties {
                body.extend(p.index.to_le_bytes());
                body.push(p.count);
                let n = names.of(&p.name);
                put(&mut body, n);
                write_kind(&p.kind, &mut body, &mut names);
            }
        }
        let mut all = vec![];
        put(&mut all, names.list.len() as u32);
        for n in &names.list {
            all.extend((n.len() as u16).to_le_bytes());
            all.extend(n.as_bytes());
        }
        all.extend(body);
        let mut out = MAGIC.to_le_bytes().to_vec();
        out.push(4);
        // No versions follow, and nothing is packed: that is what the most tools can read.
        put(&mut out, 0);
        out.push(0);
        put(&mut out, all.len() as u32);
        put(&mut out, all.len() as u32);
        out.extend(all);
        out
    }

    pub fn read(data: &[u8]) -> Result<Self, String> {
        let r = &mut Reader::new(data);
        if r.u16().ok() != Some(MAGIC) {
            return Err("this is not a usmap file".into());
        }
        let version = r.u8()?;
        if version > 5 {
            return Err(format!("this usmap has the newer format {version}, which Railshot doesn't know yet"));
        }
        if version >= 1 && r.u32()? != 0 {
            if version >= 5 {
                r.skip(10)?;
                r.string()?;
            }
            r.skip(8)?;
            let n = r.count(20)?;
            r.skip(n * 20 + 4)?;
        }
        let method = match r.u8()? {
            0 => "",
            1 => "Oodle",
            2 => "Brotli",
            3 => "Zstd",
            m => return Err(format!("this usmap is packed in an unknown way ({m})")),
        };
        let (small, full) = (r.u32()? as usize, r.u32()? as usize);
        let small = r.take(small)?;
        let body = if method.is_empty() { small.to_vec() } else { packed::unpack(method, small, full)? };
        let r = &mut Reader::new(&body);
        let mut names = vec![];
        for _ in 0..r.count(1)? {
            let n = if version >= 2 { r.u16()? as usize } else { r.u8()? as usize };
            names.push(String::from_utf8_lossy(r.take(n)?).trim_end_matches('\0').to_string());
        }
        let name = |r: &mut Reader| -> Result<Option<String>, String> {
            let i = r.u32()?;
            if i == NONE { Ok(None) } else { names.get(i as usize).cloned().map(Some).ok_or_else(|| "this usmap is damaged".into()) }
        };
        let mut enums = vec![];
        for _ in 0..r.count(5)? {
            let mut e = Enum { name: name(r)?.unwrap_or_default(), values: vec![] };
            let n = if version >= 3 { r.u16()? as i64 } else { r.u8()? as i64 };
            for i in 0..n {
                let value = if version >= 4 { r.u64()? as i64 } else { i };
                e.values.push((value, name(r)?.unwrap_or_default()));
            }
            enums.push(e);
        }
        let mut structs = vec![];
        for _ in 0..r.count(12)? {
            let mut s = Struct { name: name(r)?.unwrap_or_default(), parent: name(r)?, places: r.u16()?, properties: vec![] };
            for _ in 0..r.u16()? {
                let (index, count) = (r.u16()?, r.u8()?);
                let called = name(r)?.unwrap_or_default();
                s.properties.push(Property { name: called, index, count, kind: read_kind(r, &name, 0)? });
            }
            structs.push(s);
        }
        Ok(Self::new(structs, enums))
    }
}

#[derive(Default)]
struct Names {
    list: Vec<String>,
    index: HashMap<String, u32>,
}
impl Names {
    fn of(&mut self, n: &str) -> u32 {
        *self.index.entry(n.to_string()).or_insert_with(|| {
            self.list.push(n.to_string());
            self.list.len() as u32 - 1
        })
    }
}

/// The kinds that hold nothing else, with their number in the file.
const PLAIN: [(u8, Kind); 24] = [
    (0, Kind::Byte),
    (1, Kind::Bool),
    (2, Kind::Int),
    (3, Kind::Float),
    (4, Kind::Object),
    (5, Kind::Name),
    (6, Kind::Delegate),
    (7, Kind::Double),
    (10, Kind::Str),
    (11, Kind::Text),
    (12, Kind::Interface),
    (13, Kind::MulticastDelegate),
    (14, Kind::WeakObject),
    (15, Kind::LazyObject),
    (17, Kind::SoftObject),
    (18, Kind::UInt64),
    (19, Kind::UInt32),
    (20, Kind::UInt16),
    (21, Kind::Int64),
    (22, Kind::Int16),
    (23, Kind::Int8),
    (27, Kind::FieldPath),
    (29, Kind::Utf8Str),
    (30, Kind::AnsiStr),
];

fn write_kind(k: &Kind, out: &mut Vec<u8>, names: &mut Names) {
    match k {
        Kind::Array(a) => {
            out.push(8);
            write_kind(a, out, names);
        }
        Kind::Struct(n) => {
            out.push(9);
            out.extend(names.of(n).to_le_bytes());
        }
        Kind::Map(a, b) => {
            out.push(24);
            write_kind(a, out, names);
            write_kind(b, out, names);
        }
        Kind::Set(a) => {
            out.push(25);
            write_kind(a, out, names);
        }
        Kind::Enum(a, n) => {
            out.push(26);
            write_kind(a, out, names);
            out.extend(names.of(n).to_le_bytes());
        }
        Kind::Optional(a) => {
            out.push(28);
            write_kind(a, out, names);
        }
        k => out.push(PLAIN.iter().find(|p| p.1 == *k).map_or(255, |p| p.0)),
    }
}

fn read_kind(r: &mut Reader, name: &impl Fn(&mut Reader) -> Result<Option<String>, String>, deep: usize) -> Result<Kind, String> {
    if deep > 16 {
        return Err("this usmap is damaged".into());
    }
    let inner = |r: &mut Reader| read_kind(r, name, deep + 1).map(Box::new);
    Ok(match r.u8()? {
        8 => Kind::Array(inner(r)?),
        9 => Kind::Struct(name(r)?.unwrap_or_default()),
        16 => Kind::SoftObject,
        24 => Kind::Map(inner(r)?, inner(r)?),
        25 => Kind::Set(inner(r)?),
        26 => Kind::Enum(inner(r)?, name(r)?.unwrap_or_default()),
        28 => Kind::Optional(inner(r)?),
        n => PLAIN.iter().find(|p| p.0 == n).map_or(Kind::Unknown, |p| p.1.clone()),
    })
}

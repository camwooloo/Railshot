//! A packaged game as a whole: finds what objects refer to, and learns the types that were made in the editor.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use crate::archive::Game;
use crate::bytes::Reader;
use crate::package::{Bulk, Package, Scripts, Version};
use crate::usmap::{Kind, Mappings, Property, Struct};
use crate::value::{Objects, Settings};

/// More than this many bytes of opened packages aren't kept.
const KEPT: usize = 400 << 20;

/// An object by its package's file and its place in there, counted from 0.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub path: String,
    pub at: usize,
}

pub struct Project {
    pub game: Game,
    pub version: Version,
    scripts: Scripts,
    maps: Mappings,
    open: HashMap<String, Arc<Package>>,
    size: usize,
    learned: HashSet<String>,
}

/// An object that was found: its package, and its place in there.
pub type Found = (Arc<Package>, usize);

impl Project {
    pub fn open(at: &Path, key: Option<&str>, maps: Mappings, version: Version) -> Result<Self, String> {
        let game = Game::open(at, key)?;
        let scripts = Scripts::open(&game, version)?;
        Ok(Self { game, version, scripts, maps, open: HashMap::new(), size: 0, learned: HashSet::new() })
    }

    pub(crate) fn maps(&self) -> &Mappings {
        &self.maps
    }

    /// Every package of the game, as paths of their files.
    pub fn packages(&self) -> Vec<String> {
        self.game.files().filter(|f| f.ends_with(".uasset") || f.ends_with(".umap")).map(String::from).collect()
    }

    /// What a package holds by itself: the place, name and type of each object that stands in no other.
    /// Keeps nothing, so several threads can go through a whole game at once.
    pub fn contents(&self, path: &str) -> Result<Vec<(usize, String, String)>, String> {
        let p = Package::open(&self.game, path, self.version, &self.scripts)?;
        Ok(p.exports.iter().enumerate().filter(|(_, e)| e.outer == 0).map(|(i, e)| (i, e.name.clone(), p.class(e).to_string())).collect())
    }

    pub fn package(&mut self, path: &str) -> Result<Arc<Package>, String> {
        if let Some(p) = self.open.get(path) {
            return Ok(p.clone());
        }
        let p = Arc::new(Package::open(&self.game, path, self.version, &self.scripts)?);
        self.size += p.data.len();
        if self.size > KEPT {
            self.open.clear();
            self.size = p.data.len();
        }
        self.open.insert(path.into(), p.clone());
        Ok(p)
    }

    /// Where an object of a package, or one that it uses, really is. Nothing for those of the engine itself.
    pub fn locate(&mut self, p: &Arc<Package>, index: i32) -> Option<Found> {
        if let Some(at) = usize::try_from(index).ok().and_then(|i| i.checked_sub(1)) {
            return (at < p.exports.len()).then(|| (p.clone(), at));
        }
        let import = p.import(index)?;
        let home = p.home(index)?;
        if home.starts_with("/Script/") {
            return None;
        }
        let path = if self.game.has(home) { home.to_string() } else { self.game.file_of(home)?.to_string() };
        let (name, number) = (import.name.clone(), import.number);
        let outer = p.import(import.outer).filter(|o| o.outer != 0).map(|o| o.name.clone());
        let other = self.package(&path).ok()?;
        let at = other.exports.iter().position(|e| {
            if number != 0 {
                return e.number == number;
            }
            e.name.eq_ignore_ascii_case(&name) && outer.as_deref().is_none_or(|o| other.name(e.outer).eq_ignore_ascii_case(o))
        })?;
        Some((other, at))
    }

    /// An object by a path such as `/Game/Maps/Town.Town`.
    pub fn at_path(&mut self, path: &str) -> Option<Found> {
        let (package, name) = path.rsplit_once('.').unwrap_or((path, path.rsplit('/').next().unwrap_or(path)));
        let file = self.game.file_of(package)?.to_string();
        let p = self.package(&file).ok()?;
        let at = p.exports.iter().position(|e| e.name.eq_ignore_ascii_case(name) && p.export(e.outer).is_none())?;
        Some((p, at))
    }

    pub fn place(found: &Found) -> Place {
        Place { path: found.0.path.clone(), at: found.1 }
    }

    /// The name under which a type is known here. Types of the game itself are learned on the way.
    pub(crate) fn kind(&mut self, p: &Arc<Package>, index: i32) -> Result<String, String> {
        if index == 0 {
            return Ok("Class".into());
        }
        let Some((home, at)) = self.locate(p, index) else { return Ok(p.name(index).to_string()) };
        let key = format!("{}:{}", home.path, home.exports[at].name);
        if self.learned.insert(key.clone())
            && let Err(e) = self.learn(&home, at, &key)
        {
            return Err(format!("the type {} can't be read: {e}", home.exports[at].name));
        }
        Ok(key)
    }

    /// Reads the list of settings out of a Blueprint or a struct that was made in the editor.
    fn learn(&mut self, p: &Arc<Package>, at: usize, key: &str) -> Result<(), String> {
        let e = &p.exports[at];
        let class = p.class(e).to_string();
        let mut o = Objects::new(p, &self.maps, e)?;
        o.object(&class, e)?;
        let mut r = Reader { data: &p.data[..e.at + e.size], at: o.r.at };
        let (parent, fields) = self.fields(p, &mut r)?;
        let mut properties = vec![];
        let mut places = 0u16;
        for f in fields {
            properties.push(Property { name: f.name, index: places, count: f.count, kind: f.kind });
            places += f.count.max(1) as u16;
        }
        let parent = if parent == 0 { None } else { Some(self.kind(p, parent)?) };
        self.maps.add(Struct { name: key.into(), parent, places, properties });
        Ok(())
    }

    /// What a type or a function is built on, and the settings that it declares.
    pub(crate) fn fields(&mut self, p: &Arc<Package>, r: &mut Reader) -> Result<(i32, Vec<Field>), String> {
        let parent = r.i32()?;
        let n = r.count(4)?;
        r.skip(n * 4)?;
        let mut out = vec![];
        for _ in 0..r.count(20)? {
            let kind = crate::package::name(&p.names, r)?;
            out.extend(self.field(p, r, &kind, 0)?);
        }
        Ok((parent, out))
    }

    fn field(&mut self, p: &Arc<Package>, r: &mut Reader, kind: &str, deep: usize) -> Result<Option<Field>, String> {
        if kind == "None" {
            return Ok(None);
        }
        if deep > 20 {
            return Err("a setting goes too deep".into());
        }
        let name = crate::package::name(&p.names, r)?;
        if !self.version.five(8) {
            r.skip(4)?;
        }
        let count = r.i32()?;
        r.skip(4)?;
        let flags = r.u64()?;
        r.skip(2)?;
        let notify = crate::package::name(&p.names, r)?;
        r.skip(1)?;
        let inner = |s: &mut Self, r: &mut Reader| -> Result<(Box<Kind>, String), String> {
            let kind = crate::package::name(&p.names, r)?;
            Ok(s.field(p, r, &kind, deep + 1)?.map_or((Box::new(Kind::Unknown), "?".into()), |f| (Box::new(f.kind), f.words)))
        };
        let (kind, words) = match kind {
            "ArrayProperty" => {
                let (k, w) = inner(self, r)?;
                (Kind::Array(k), format!("array of {w}"))
            }
            "SetProperty" => {
                let (k, w) = inner(self, r)?;
                (Kind::Set(k), format!("set of {w}"))
            }
            "OptionalProperty" => {
                let (k, w) = inner(self, r)?;
                (Kind::Optional(k), format!("optional {w}"))
            }
            "MapProperty" => {
                let (key, a) = inner(self, r)?;
                let (k, b) = inner(self, r)?;
                (Kind::Map(key, k), format!("map from {a} to {b}"))
            }
            "BoolProperty" => {
                r.skip(6)?;
                (Kind::Bool, "bool".into())
            }
            "ByteProperty" => match r.i32()? {
                0 => (Kind::Byte, "byte".into()),
                i => (Kind::Enum(Box::new(Kind::Byte), p.name(i).into()), p.name(i).into()),
            },
            "EnumProperty" => {
                let of = p.name(r.i32()?).to_string();
                (Kind::Enum(inner(self, r)?.0, of.clone()), of)
            }
            "StructProperty" => {
                let of = r.i32()?;
                (Kind::Struct(self.kind(p, of)?), p.name(of).to_string())
            }
            "ClassProperty" | "SoftClassProperty" => {
                r.skip(4)?;
                (crate::value::simple(kind), format!("class of {}", p.name(r.i32()?)))
            }
            "ObjectProperty" | "ObjectPtrProperty" | "SoftObjectProperty" | "WeakObjectProperty" | "LazyObjectProperty" | "InterfaceProperty" => (crate::value::simple(kind), p.name(r.i32()?).to_string()),
            "DelegateProperty" | "MulticastDelegateProperty" | "MulticastInlineDelegateProperty" | "MulticastSparseDelegateProperty" => {
                let of = p.name(r.i32()?);
                (crate::value::simple(kind), format!("event {}", of.trim_end_matches("__DelegateSignature")))
            }
            "FieldPathProperty" => {
                r.skip(8)?;
                (Kind::FieldPath, "setting".into())
            }
            other => match crate::value::simple(other) {
                Kind::Unknown => return Err(format!("settings of the kind {other} aren't known")),
                kind => (kind, other.trim_end_matches("Property").to_lowercase()),
            },
        };
        Ok(Some(Field { name, count: count.clamp(1, 255) as u8, kind, flags, words, notify: Some(notify).filter(|n| n != "None") }))
    }

    /// The settings of an object that differ from its template, and where the rest of its data starts.
    pub fn read(&mut self, p: &Arc<Package>, at: usize) -> Result<(Settings, usize), String> {
        let e = p.exports.get(at).ok_or("there is no such object")?;
        let class = if p.short { self.kind(p, e.class)? } else { p.class(e).to_string() };
        let mut o = Objects::new(p, &self.maps, e)?;
        let s = o.object(&class, e).map_err(|m| format!("{} in {}: {m}", e.name, p.path))?;
        Ok((s, o.r.at))
    }

    /// A group of settings that follows somewhere behind those of an object.
    pub(crate) fn settings_at(&self, p: &Arc<Package>, at: usize, from: usize, of: &str) -> Result<Settings, String> {
        let mut o = Objects::new(p, &self.maps, &p.exports[at])?;
        o.r.at = from;
        o.settings(of)
    }

    /// The name of an object's class, and of the engine's class that it is built on.
    pub fn class(&mut self, p: &Arc<Package>, at: usize) -> (String, String) {
        let e = &p.exports[at];
        let own = p.class(e).to_string();
        let (mut p, mut index) = (p.clone(), e.class);
        for _ in 0..50 {
            let Some((home, at)) = self.locate(&p, index) else { break };
            index = home.exports[at].parent;
            p = home;
        }
        let base = p.name(index).to_string();
        (own, if base.is_empty() { p.class(e).to_string() } else { base })
    }

    /// The settings of an object together with those that its templates in the game give it.
    /// Each group says in which package its objects are to be looked for.
    pub fn whole(&mut self, p: &Arc<Package>, at: usize) -> Result<Whole, String> {
        let mut all = vec![];
        let mut here = Some((p.clone(), at));
        while let Some((p, at)) = here {
            if all.len() > 20 {
                break;
            }
            let (s, _) = match self.read(&p, at) {
                Ok(s) => s,
                Err(e) if all.is_empty() => return Err(e),
                Err(_) => break,
            };
            let template = p.exports[at].template;
            all.push((p.clone(), s));
            here = self.locate(&p, template);
        }
        Ok(Whole(all))
    }

    /// Reads what tells where large data is, and steps over the data itself when it follows right there.
    pub fn large(p: &Package, r: &mut Reader) -> Result<Large, String> {
        let b;
        if !p.bulk.is_empty() {
            let i = r.i32()?;
            b = *usize::try_from(i).ok().and_then(|i| p.bulk.get(i)).ok_or("large data isn't where it should be")?;
        } else {
            let flags = r.u32()?;
            let wide = flags & 0x2000 != 0;
            r.skip(if wide { 8 } else { 4 })?;
            let size = if wide { r.i64()? } else { r.u32()? as i64 };
            let mut at = r.i64()?;
            if flags & 0x10000 == 0 {
                at += p.bulk_start;
            }
            if flags & 0x8000 != 0 {
                r.skip(2)?;
            }
            if flags & 0x4000 != 0 {
                r.skip(if wide { 20 } else { 16 })?;
            }
            b = Bulk { flags, at, size };
        }
        let size = if b.flags & 0x20 != 0 { 0 } else { usize::try_from(b.size).map_err(|_| "large data has a wrong size")? };
        let mut at = usize::try_from(b.at).map_err(|_| "large data is in a wrong place");
        let file = match b.flags {
            _ if size == 0 => None,
            f if f & 0x2 != 0 => return Err("large data is packed in a way that Railshot doesn't know".into()),
            f if f & 0x800 != 0 => Some("uptnl"),
            f if f & 0x1100 == 0x1100 => Some("m.ubulk"),
            f if f & 0x100 != 0 => Some("ubulk"),
            f if f & 0x1 != 0 => None,
            _ => {
                at = Ok(r.at);
                r.skip(size)?;
                None
            }
        };
        Ok(Large { file, at: if size == 0 { 0 } else { at? }, size })
    }

    pub fn load(&self, p: &Package, l: &Large) -> Result<Vec<u8>, String> {
        let part = |data: &[u8]| l.at.checked_add(l.size).and_then(|e| data.get(l.at..e)).map(<[u8]>::to_vec).ok_or("large data reaches past the end of its file");
        Ok(match l.file {
            None => part(&p.data)?,
            Some(kind) => {
                let stem = p.path.rsplit_once('.').map_or(p.path.as_str(), |s| s.0);
                part(&self.game.read(&format!("{stem}.{kind}"))?)?
            }
        })
    }

    pub fn bulk(&self, p: &Package, r: &mut Reader) -> Result<Vec<u8>, String> {
        self.load(p, &Self::large(p, r)?)
    }
}

/// A setting that a type or a function of the game's own declares.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub count: u8,
    pub kind: Kind,
    /// Unreal's own marks, the same as in [`crate::types::Setting`].
    pub flags: u64,
    /// The kind in words.
    pub words: String,
    pub notify: Option<String>,
}

/// Where large data is: in the package itself, or in a file beside it with this ending.
#[derive(Clone, Debug)]
pub struct Large {
    pub file: Option<&'static str>,
    pub at: usize,
    pub size: usize,
}

/// The settings of an object, its template, the template of that, and so on.
pub struct Whole(pub Vec<(Arc<Package>, Settings)>);

impl Whole {
    /// The first that says something, with the package that it says it in.
    pub fn first<T>(&self, get: impl Fn(&Settings) -> Option<T>) -> Option<T> {
        self.0.iter().find_map(|(_, s)| get(s))
    }
    pub fn number(&self, name: &str) -> Option<f64> {
        self.first(|s| s.number(name))
    }
    pub fn yes(&self, name: &str) -> Option<bool> {
        self.first(|s| s.yes(name))
    }
    pub fn numbers<const N: usize>(&self, name: &str) -> Option<[f64; N]> {
        self.first(|s| s.numbers(name))
    }
    pub fn text(&self, name: &str) -> Option<String> {
        self.first(|s| s.text(name).map(String::from))
    }
    pub fn object(&self, name: &str) -> Option<(Arc<Package>, i32)> {
        self.0.iter().find_map(|(p, s)| s.object(name).map(|i| (p.clone(), i)))
    }
}

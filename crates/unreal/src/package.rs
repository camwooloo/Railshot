//! Packages: the `.uasset` and `.umap` files of a packaged game. Each holds a few objects and says which others they use.
//!
//! There are two ways in which they are written: the older one, in `.pak` archives and as files of their own,
//! and a shorter one in `.ucas` archives. Both end up as the same [`Package`] here.

use std::collections::HashMap;

use crate::archive::{Game, Part};
use crate::bytes::Reader;

/// The Unreal Engine a game was made with, such as 5.5. It decides how nearly everything is written.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub u32, pub u32);

impl Version {
    pub fn five(self, minor: u32) -> bool {
        self >= Version(5, minor)
    }
    pub fn four(self, minor: u32) -> bool {
        self >= Version(4, minor)
    }
    /// The numbers that files of this engine carry, for those that leave them out.
    fn files(self) -> (u32, u32) {
        match self {
            Version(5, n) => (522, [1004, 1008, 1009, 1009, 1012, 1013, 1017, 1018].get(n as usize).copied().unwrap_or(1018)),
            Version(4, 27) => (522, 0),
            Version(4, 25 | 26) => (if self.1 == 26 { 522 } else { 518 }, 0),
            Version(4, 24) => (518, 0),
            Version(4, 21..=23) => (517, 0),
            _ => (516, 0),
        }
    }
}

/// An object of another package.
#[derive(Clone, Debug, Default)]
pub struct Import {
    pub name: String,
    pub class: String,
    pub outer: i32,
    /// The name of its package, such as `/Script/Engine`, or the path of its file in `.ucas` archives.
    pub package: String,
    /// In `.ucas` archives objects go by a number and not by their name.
    pub number: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Export {
    pub name: String,
    /// Above zero an object of this package, counted from 1. Below zero one of another.
    pub class: i32,
    pub parent: i32,
    pub template: i32,
    pub outer: i32,
    pub at: usize,
    pub size: usize,
    pub flags: u32,
    pub number: u64,
}

/// Where a large piece of data is, as newer packages list them in front.
#[derive(Clone, Copy, Debug)]
pub struct Bulk {
    pub flags: u32,
    pub at: i64,
    pub size: i64,
}

#[derive(Debug)]
pub struct Package {
    pub path: String,
    pub version: Version,
    /// The numbers of the file format, for Unreal 4 and 5.
    pub files: (u32, u32),
    pub names: Vec<String>,
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
    pub bulk: Vec<Bulk>,
    /// Are the names of settings left out?
    pub short: bool,
    pub data: Vec<u8>,
    /// Where data of `.ubulk` files starts when it is counted from the start of the package.
    pub bulk_start: i64,
    pub in_store: bool,
}

const SHORT: u32 = 0x2000;

impl Package {
    pub fn open(game: &Game, path: &str, version: Version, scripts: &Scripts) -> Result<Self, String> {
        let data = game.read(path)?;
        let wrong = |e: String| format!("{path}: {e}");
        if game.in_store(path) { zen(game, path, data, version, scripts) } else { old(game, path, data, version) }.map_err(wrong)
    }

    pub fn import(&self, index: i32) -> Option<&Import> {
        (index < 0).then(|| self.imports.get((-(index + 1)) as usize)).flatten()
    }
    pub fn export(&self, index: i32) -> Option<&Export> {
        (index > 0).then(|| self.exports.get(index as usize - 1)).flatten()
    }
    /// The name of an object in this package or another.
    pub fn name(&self, index: i32) -> &str {
        self.export(index).map(|e| e.name.as_str()).or(self.import(index).map(|i| i.name.as_str())).unwrap_or("")
    }
    pub fn class(&self, export: &Export) -> &str {
        self.name(export.class)
    }
    /// The package that an object of another package is in.
    pub fn home(&self, index: i32) -> Option<&str> {
        let mut import = self.import(index)?;
        if !import.package.is_empty() {
            return Some(&import.package);
        }
        for _ in 0..20 {
            if import.outer == 0 {
                return Some(&import.name);
            }
            import = self.import(import.outer)?;
        }
        None
    }
}

/// A name in a file: its place in the list of names, and a number behind it.
pub(crate) fn name(names: &[String], r: &mut Reader) -> Result<String, String> {
    let (index, number) = (r.u32()?, r.u32()?);
    numbered(names, index, number).ok_or_else(|| format!("there is no name {index} at {}", r.at - 8))
}

fn numbered(names: &[String], index: u32, number: u32) -> Option<String> {
    let name = names.get(index as usize)?;
    Some(if number == 0 { name.clone() } else { format!("{name}_{}", number - 1) })
}

fn sized(r: &mut Reader, n: i32, each: usize) -> Result<usize, String> {
    if n < 0 || n as usize > r.data.len() / each {
        return Err(format!("{n} entries can't be right"));
    }
    Ok(n as usize)
}

fn old(game: &Game, path: &str, mut data: Vec<u8>, version: Version) -> Result<Package, String> {
    let head = data.clone();
    let mut r = Reader::new(&head);
    if r.u32()? != 0x9E2A83C1 {
        return Err("this isn't a package of Unreal".into());
    }
    let legacy = r.i32()?;
    if !(-9..=-6).contains(&legacy) {
        return Err("this package is from a version of Unreal that Railshot doesn't know".into());
    }
    r.skip(4)?;
    let mut files = (r.u32()?, if legacy <= -8 { r.u32()? } else { 0 });
    let licensee = r.u32()?;
    if files == (0, 0) && licensee == 0 {
        files = version.files();
    }
    let (four, five) = files;
    let mut header = 0;
    if five >= 1016 {
        r.skip(20)?;
        header = r.i32()?;
    }
    for _ in 0..r.count(20)? {
        r.skip(20)?;
    }
    if five < 1016 {
        header = r.i32()?;
    }
    r.string()?;
    let flags = r.u32()?;
    let cooked = flags & 0x8000_0000 != 0;
    let (n_names, at_names) = (r.i32()?, r.i32()?);
    if five >= 1008 {
        r.skip(8)?;
    }
    if !cooked && four >= 516 {
        r.string()?;
    }
    r.skip(8)?;
    let (n_exports, at_exports) = (r.i32()?, r.i32()?);
    let (n_imports, at_imports) = (r.i32()?, r.i32()?);
    if five >= 1015 {
        r.skip(16)?;
    }
    if five >= 1014 {
        r.skip(4)?;
    }
    // Dependencies, soft references, searchable names and thumbnails.
    r.skip(4 + 8 + 4 + 4)?;
    if five >= 1018 {
        r.skip(8)?;
    }
    if five < 1016 {
        r.skip(16)?;
    }
    if !cooked && four >= 518 {
        r.skip(if four == 518 || four == 519 { 32 } else { 16 })?;
    }
    for _ in 0..r.count(8)? {
        r.skip(8)?;
    }
    for _ in 0..2 {
        r.skip(6 + 4)?;
        r.string()?;
    }
    r.skip(4)?;
    for _ in 0..r.count(16)? {
        r.skip(16)?;
    }
    r.skip(4)?;
    for _ in 0..r.count(4)? {
        r.string()?;
    }
    r.skip(4)?;
    let bulk_start = r.i64()?;
    r.skip(4)?;
    let chunks = r.count(4)?;
    r.skip(chunks * 4)?;
    r.skip(8)?;
    if five >= 1001 {
        r.skip(4)?;
    }
    if five >= 1002 {
        r.skip(8)?;
    }
    let at_bulk = if five >= 1009 { r.i32()? } else { -1 };

    r.seek(at_names.max(0) as usize)?;
    let mut names = vec![];
    for _ in 0..sized(&mut r, n_names, 8)? {
        names.push(r.string()?);
        r.skip(4)?;
    }
    r.seek(at_imports.max(0) as usize)?;
    let mut imports = vec![];
    for _ in 0..sized(&mut r, n_imports, 28)? {
        r.skip(8)?;
        let class = name(&names, &mut r)?;
        let outer = r.i32()?;
        let own = name(&names, &mut r)?;
        if !cooked && four >= 520 {
            r.skip(8)?;
        }
        if five >= 1003 {
            r.skip(4)?;
        }
        imports.push(Import { name: own, class, outer, ..Default::default() });
    }
    r.seek(at_exports.max(0) as usize)?;
    let mut exports = vec![];
    for _ in 0..sized(&mut r, n_exports, 60)? {
        let (class, parent, template, outer) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
        let own = name(&names, &mut r)?;
        let flags_of = r.u32()?;
        let (size, at) = (r.i64()?, r.i64()?);
        r.skip(12)?;
        if five < 1005 {
            r.skip(16)?;
        }
        if five >= 1006 {
            r.skip(4)?;
        }
        r.skip(4 + 4 + 4)?;
        if five >= 1003 {
            r.skip(4)?;
        }
        r.skip(20)?;
        if flags & SHORT == 0 && five >= 1010 {
            r.skip(16)?;
        }
        if size < 0 || at < 0 {
            return Err("an object has no place".into());
        }
        exports.push(Export { name: own, class, parent, template, outer, at: at as usize, size: size as usize, flags: flags_of, number: 0 });
    }
    let mut bulk = vec![];
    if at_bulk > 0 {
        r.seek(at_bulk as usize)?;
        let list = r.u32()?;
        for _ in 0..r.count(40)? {
            r.skip(if list >= 2 { 5 } else { 4 })?;
            let at = r.i64()?;
            r.skip(8)?;
            let size = r.i64()?;
            r.skip(8 + 4)?;
            bulk.push(Bulk { flags: r.u32()?, at, size });
        }
    }
    // Packaged games keep the objects themselves in a second file.
    let second = format!("{}.uexp", path.rsplit_once('.').map_or(path, |p| p.0));
    if game.has(&second) {
        data.truncate(header.max(0) as usize);
        data.extend(game.read(&second)?);
    }
    Ok(Package { path: path.into(), version, files, names, imports, exports, bulk, short: flags & SHORT != 0, data, bulk_start, in_store: false })
}

/// What the engine itself brings along, by the number that `.ucas` archives use.
#[derive(Default)]
pub struct Scripts {
    names: HashMap<u64, (String, u64)>,
    /// For Unreal 5.0 to 5.2, where the list of packages that a package uses is kept with the archive.
    uses: HashMap<u64, Vec<u64>>,
}

impl Scripts {
    pub fn open(game: &Game, version: Version) -> Result<Self, String> {
        let Some(data) = game.chunk((0, 0, Part::ScriptObjects)) else { return Ok(Self::default()) };
        let data = data?;
        let mut r = Reader::new(&data);
        let names = batch(&mut r)?;
        let mut out = Self::default();
        for _ in 0..r.count(32)? {
            let own = mapped(&names, &mut r)?;
            let (number, outer) = (r.u64()?, r.u64()?);
            r.skip(8)?;
            out.names.insert(number, (own, outer));
        }
        if !version.five(3) {
            for data in game.headers() {
                out.read_uses(&data?)?;
            }
        }
        Ok(out)
    }
    fn read_uses(&mut self, data: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(data);
        if r.u32()? != 0x496f436e {
            return Err("the list of packages in this game is damaged".into());
        }
        let kind = r.u32()?;
        if kind > 2 {
            return Ok(());
        }
        r.skip(if kind == 2 { 8 } else { 8 + 4 })?;
        let mut ids = vec![];
        for _ in 0..r.count(8)? {
            ids.push(r.u64()?);
        }
        r.skip(4)?;
        let start = r.at;
        for (i, id) in ids.into_iter().enumerate() {
            let at = start + i * 24 + 8;
            r.seek(at)?;
            let (n, far) = (r.count(8)?, r.u32()? as usize);
            r.seek(at + far)?;
            self.uses.insert(id, (0..n).map(|_| r.u64()).collect::<Result<_, _>>()?);
        }
        Ok(())
    }
    fn import(&self, number: u64) -> Import {
        let Some(&(ref name, mut outer)) = self.names.get(&number) else { return Import { name: format!("unknown {number:x}"), ..Default::default() } };
        let mut package = String::new();
        for _ in 0..20 {
            let Some((name, next)) = self.names.get(&outer) else { break };
            package.clone_from(name);
            outer = *next;
        }
        Import { name: name.clone(), package, ..Default::default() }
    }
}

/// A list of names as `.ucas` archives keep them.
fn batch(r: &mut Reader) -> Result<Vec<String>, String> {
    let n = r.count(10)?;
    if n == 0 {
        return Ok(vec![]);
    }
    r.skip(4 + 8 + n * 8)?;
    let mut lengths = vec![];
    for _ in 0..n {
        let b = r.take(2)?;
        lengths.push((b[0] >> 7 != 0, (b[0] as usize & 0x7f) << 8 | b[1] as usize));
    }
    lengths
        .into_iter()
        .map(|(wide, n)| {
            Ok(if wide {
                let all: Vec<u16> = r.take(n * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                String::from_utf16_lossy(&all)
            } else {
                String::from_utf8_lossy(r.take(n)?).to_string()
            })
        })
        .collect()
}

fn mapped(names: &[String], r: &mut Reader) -> Result<String, String> {
    let (index, number) = (r.u32()? & 0x3fff_ffff, r.u32()?);
    numbered(names, index, number).ok_or_else(|| format!("there is no name {index}"))
}

fn zen(game: &Game, path: &str, data: Vec<u8>, version: Version, scripts: &Scripts) -> Result<Package, String> {
    if !version.five(0) {
        return Err("this game keeps its files in the .ucas archives of Unreal 4, which Railshot can't read. Turn off \"Use Io Store\" in the packaging settings of your project and package it again".into());
    }
    let mut r = Reader::new(&data);
    let versioned = r.u32()? != 0;
    let header = r.u32()? as usize;
    r.skip(8)?;
    let flags = r.u32()?;
    let cooked_header = r.u32()? as usize;
    let (at_hashes, at_imports, at_exports, at_bundles) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
    let mut at_packages = 0;
    let mut at_graph = 0;
    if version.five(3) {
        r.skip(8)?;
        at_packages = r.i32()?;
    } else {
        at_graph = r.i32()?;
    }
    let mut files = version.files();
    if versioned {
        r.skip(4)?;
        files = (r.u32()?, r.u32()?);
        r.skip(4)?;
        for _ in 0..r.count(20)? {
            r.skip(20)?;
        }
    }
    let mut end = at_bundles;
    if files.1 >= 1015 {
        end = r.i32()?;
        r.skip(4)?;
    }
    let names = batch(&mut r)?;
    let mut bulk = vec![];
    if files.1 >= 1009 {
        if version.five(4) {
            let n = r.u64()?;
            r.skip(n as usize)?;
        }
        for _ in 0..r.u64()? / 32 {
            let at = r.i64()?;
            r.skip(8)?;
            let (size, flags) = (r.i64()?, r.u32()?);
            r.skip(4)?;
            bulk.push(Bulk { flags, at, size });
        }
    }
    let between = |from: i32, to: i32, each: usize| (to.saturating_sub(from).max(0) as usize) / each;
    let list = |at: i32, n: usize| -> Result<Vec<u64>, String> {
        let mut r = Reader { data: &data, at: 0 };
        r.seek(at.max(0) as usize)?;
        (0..n.min(data.len() / 8 + 1)).map(|_| r.u64()).collect()
    };
    let hashes = list(at_hashes, between(at_hashes, at_imports, 8))?;
    let imported = list(at_imports, between(at_imports, at_exports, 8))?;
    // The packages this one uses, as paths of their files.
    let mut packages = vec![];
    if version.five(3) {
        r.seek(at_packages.max(0) as usize)?;
        let all = batch(&mut r)?;
        for package in all {
            let number = r.i32()?;
            let package = if number == 0 { package } else { format!("{package}_{}", number - 1) };
            packages.push(game.file_of(&package).map_or(package.clone(), String::from));
        }
    } else if let Some(uses) = game.number(path).and_then(|n| scripts.uses.get(&n)) {
        packages.extend(uses.iter().map(|n| game.package(*n).unwrap_or_default().to_string()));
    }
    let kind = |n: u64| (n >> 62, n & !(3 << 62));
    let import = |n: u64| match kind(n) {
        (1, _) => scripts.import(n),
        (2, rest) => {
            let package = packages.get((rest >> 32) as usize).cloned().unwrap_or_default();
            let short = package.rsplit('/').next().unwrap_or_default();
            let name = short.split('.').next().unwrap_or_default().to_string();
            Import { name, package, number: hashes.get(rest as u32 as usize).copied().unwrap_or_default(), ..Default::default() }
        }
        _ => Import::default(),
    };
    let mut imports: Vec<Import> = imported.iter().map(|n| import(*n)).collect();
    let mut places: HashMap<u64, i32> = imported.iter().enumerate().map(|(i, n)| (*n, -(i as i32) - 1)).collect();
    let mut index = |n: u64| match kind(n) {
        (0, n) => n as i32 + 1,
        (3, _) => 0,
        _ => *places.entry(n).or_insert_with(|| {
            imports.push(import(n));
            -(imports.len() as i32)
        }),
    };
    let mut exports = vec![];
    r.seek(at_exports.max(0) as usize)?;
    for _ in 0..between(at_exports, end, 72) {
        let (at, size) = (r.u64()? as usize, r.u64()? as usize);
        let name = mapped(&names, &mut r)?;
        let (outer, class, parent, template) = (index(r.u64()?), index(r.u64()?), index(r.u64()?), index(r.u64()?));
        let (number, flags) = (r.u64()?, r.u32()?);
        r.skip(4)?;
        exports.push(Export { name, class, parent, template, outer, at: at.saturating_add(header), size, flags, number });
    }
    let mut bulk_start = 0;
    if !version.five(3) {
        // Objects follow each other in the order in which they get loaded.
        let mut at = header;
        r.seek(at_bundles.max(0) as usize)?;
        for _ in 0..between(at_bundles, at_graph, 8) {
            let (which, what) = (r.u32()? as usize, r.u32()?);
            if let (1, Some(e)) = (what, exports.get_mut(which)) {
                e.at = at;
                at = at.saturating_add(e.size);
            }
        }
        bulk_start = (at - header + cooked_header) as i64;
    }
    Ok(Package { path: path.into(), version, files, names, imports, exports, bulk, short: flags & SHORT != 0, data, bulk_start, in_store: true })
}

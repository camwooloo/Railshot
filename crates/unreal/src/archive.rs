//! The files of a packaged game: single ones, `.pak` archives, and `.utoc` with `.ucas`.
//!
//! An archive that is encrypted needs the key its maker chose when packaging it. Nothing here looks for keys.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aes::cipher::{BlockDecrypt, KeyInit};

use crate::bytes::Reader;
use crate::packed::unpack;

/// What a part of an `.ucas` file is. The numbers changed with Unreal 5, so they are told apart when reading.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    Package,
    Bulk,
    Optional,
    Mapped,
    ScriptObjects,
    Header,
    Shaders,
    Shader,
    Other(u8),
}

impl Part {
    fn new(n: u8, five: bool) -> Self {
        let n = if five { n } else { [0, 20, 1, 2, 3, 4, 21, 22, 23, 24, 6, 8, 9].get(n as usize).copied().unwrap_or(25) };
        match n {
            1 => Part::Package,
            2 => Part::Bulk,
            3 => Part::Optional,
            4 => Part::Mapped,
            5 => Part::ScriptObjects,
            6 => Part::Header,
            8 => Part::Shaders,
            9 => Part::Shader,
            n => Part::Other(n),
        }
    }
}

pub type Key = aes::Aes256;

/// A key as Unreal writes it: `0x` and 64 digits, or base64 as in a project's `DefaultCrypto.ini`.
pub fn key(text: &str) -> Result<Key, String> {
    let text = text.trim();
    let hex = text.strip_prefix("0x").or(text.strip_prefix("0X")).unwrap_or(text);
    let bytes: Option<Vec<u8>> = if hex.len() == 64 && hex.is_ascii() {
        (0..32).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
    } else {
        base64(text)
    };
    let bytes = bytes.filter(|b| b.len() == 32).ok_or(BAD_KEY)?;
    Ok(Key::new_from_slice(&bytes).unwrap())
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let (mut held, mut bits) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = held << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn decrypt(key: &Key, data: &mut [u8]) {
    for block in data.chunks_exact_mut(16) {
        key.decrypt_block(aes::Block::from_mut_slice(block));
    }
}

fn round16(n: u64) -> u64 {
    n.saturating_add(15) & !15
}

/// The three things that a key can fix. Whoever asks for the key compares with them.
pub const NEEDS_KEY: &str = "this game is encrypted, and opens only with the key that its maker chose for it in Unreal";
pub const WRONG_KEY: &str = "this key doesn't fit this game. Nothing was opened with it";
pub const BAD_KEY: &str = "this isn't a key from Unreal. One has 64 digits after 0x, or 44 letters that end in =";
/// What belongs to somebody who doesn't want it opened. No key is asked for.
pub const PROTECTED: &str = "this game is protected, and Railshot doesn't open protected games";

struct Source {
    file: Mutex<File>,
    size: u64,
    name: String,
}

impl Source {
    fn open(path: &Path) -> Result<Self, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let file = File::open(path).map_err(|e| format!("{name} can't be opened: {e}"))?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        Ok(Self { file: Mutex::new(file), size, name })
    }
    fn read(&self, at: u64, n: u64) -> Result<Vec<u8>, String> {
        if at.checked_add(n).is_none_or(|end| end > self.size) {
            return Err(format!("{} ends too early", self.name));
        }
        let mut out = vec![0; n as usize];
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        file.seek(SeekFrom::Start(at)).and_then(|_| file.read_exact(&mut out)).map_err(|e| format!("{} can't be read: {e}", self.name))?;
        Ok(out)
    }
}

// .pak

struct Pak {
    source: Source,
    version: u32,
    /// In version 8 there are two ways to write an entry. This is the first.
    early: bool,
    methods: Vec<String>,
    encrypted: bool,
}

#[derive(Clone, Debug)]
struct Entry {
    at: u64,
    full: u64,
    method: u32,
    blocks: Vec<(u64, u64)>,
    block: u64,
    encrypted: bool,
    /// The length of the copy of this entry that stands in front of the file itself.
    head: u64,
}

impl Entry {
    fn head(version: u32, early: bool, packed: bool, blocks: u64) -> u64 {
        24 + if early { 1 } else { 4 } + if version == 1 { 8 } else { 0 } + 20 + if version >= 3 { 5 + if packed { 4 + 16 * blocks } else { 0 } } else { 0 }
    }
    fn read(r: &mut Reader, version: u32, early: bool) -> Result<Self, String> {
        let at = r.u64()?;
        r.skip(8)?;
        let full = r.u64()?;
        let method = if early { r.u8()? as u32 } else { r.u32()? };
        if version == 1 {
            r.skip(8)?;
        }
        r.skip(20)?;
        let (mut blocks, mut block, mut encrypted) = (vec![], 0, false);
        if version >= 3 {
            if method != 0 {
                for _ in 0..r.count(16)? {
                    blocks.push((r.u64()?, r.u64()?));
                }
            }
            encrypted = r.u8()? & 1 != 0;
            block = r.u32()? as u64;
        }
        // From version 5 on, blocks are counted from the entry and not from the start of the archive.
        if version < 5 {
            for (from, to) in &mut blocks {
                (*from, *to) = (from.checked_sub(at).ok_or("damaged")?, to.checked_sub(at).ok_or("damaged")?);
            }
        }
        let head = Self::head(version, early, method != 0, blocks.len() as u64);
        Ok(Self { at, full, method, blocks, block, encrypted, head })
    }
    /// The short way of writing one, from version 10 on.
    fn short(r: &mut Reader, version: u32) -> Result<Self, String> {
        let bits = r.u32()?;
        let method = bits >> 23 & 0x3f;
        let encrypted = bits >> 22 & 1 != 0;
        let count = (bits >> 6 & 0xffff) as u64;
        let block = match bits & 0x3f {
            0x3f => r.u32()? as u64,
            n => (n as u64) << 11,
        };
        let mut number = |bit: u32| if bits >> bit & 1 != 0 { r.u32().map(|n| n as u64) } else { r.u64() };
        let at = number(31)?;
        let full = number(30)?;
        let small = if method == 0 { full } else { number(29)? };
        let head = Self::head(version, false, method != 0, count);
        let mut blocks = vec![];
        if count == 1 && !encrypted {
            blocks.push((head, head.saturating_add(small)));
        } else {
            let mut from = head;
            for _ in 0..count {
                let n = r.u32()? as u64;
                blocks.push((from, from + n));
                from += if encrypted { round16(n) } else { n };
            }
        }
        Ok(Self { at, full, method, blocks, block, encrypted, head })
    }
}

impl Pak {
    fn open(path: &Path, key: Option<&Key>) -> Result<(Self, Vec<(String, Entry)>), String> {
        let source = Source::open(path)?;
        let name = source.name.clone();
        let damaged = || format!("{name} isn't a .pak archive that Railshot knows");
        // The end of the file says where the list is. It got longer over the years.
        let (size, mut r_data) = [221u64, 222, 189, 61, 45, 44]
            .into_iter()
            .filter(|n| *n <= source.size)
            .find_map(|n| {
                let data = source.read(source.size - n, n).ok()?;
                let skip = match n {
                    44 => 0,
                    45 => 1,
                    _ => 17,
                };
                let mut r = Reader { data: &data, at: skip };
                let (magic, version) = (r.u32().ok()?, r.u32().ok()?);
                let fits = match n {
                    44 => (1..=3).contains(&version),
                    45 => (4..=6).contains(&version),
                    61 => version == 7,
                    189 => version == 8,
                    222 => version == 9,
                    _ => version == 8 || version >= 10,
                };
                (magic == 0x5A6F12E1 && fits).then_some((n, data))
            })
            .ok_or_else(damaged)?;
        let mut r = Reader::new(&r_data);
        if size > 45 {
            r.skip(16)?;
        }
        let encrypted = size > 44 && r.u8()? != 0;
        r.skip(4)?;
        let version = r.u32()?;
        if version > 12 {
            return Err(format!("{name} has version {version}, which is newer than Railshot knows"));
        }
        let (index, length) = (r.u64()?, r.u64()?);
        r.skip(20)?;
        if version == 9 && r.u8()? != 0 {
            return Err(format!("{name} has a frozen list, which Railshot can't read. Package the project again without it"));
        }
        let mut methods = vec![String::new()];
        if version < 8 {
            methods.extend(["zlib", "gzip", "", "oodle"].map(String::from));
        }
        while r.left() >= 32 {
            let text = r.take(32)?;
            methods.push(String::from_utf8_lossy(text).trim_end_matches('\0').to_string());
        }
        let early = size == 189;
        r_data.clear();

        let open = |at: u64, n: u64| -> Result<Vec<u8>, String> {
            let mut data = source.read(at, n)?;
            if encrypted {
                decrypt(key.ok_or(NEEDS_KEY)?, &mut data);
            }
            Ok(data)
        };
        let list = open(index, length)?;
        let mut r = Reader::new(&list);
        let wrong = |e: String| if encrypted { format!("the key doesn't fit {name}") } else { format!("{name} is damaged: {e}") };
        let mount = r.string().map_err(wrong)?;
        let mut files = vec![];
        if version < 10 {
            for _ in 0..r.count(45).map_err(wrong)? {
                files.push((join(&mount, &r.string()?), Entry::read(&mut r, version, early)?));
            }
        } else {
            r.skip(4 + 8)?;
            if r.flag().map_err(wrong)? {
                r.skip(36)?;
            }
            if !r.flag()? {
                return Err(format!("{name} has no names of files in it"));
            }
            let (at, n) = (r.u64()?, r.u64()?);
            r.skip(20)?;
            let n_short = r.count(1)?;
            let short = r.take(n_short)?;
            let mut long = vec![];
            for _ in 0..r.count(45)? {
                long.push(Entry::read(&mut r, version, early)?);
            }
            let folders = open(at, n)?;
            let mut r = Reader::new(&folders);
            for _ in 0..r.count(8)? {
                let folder = r.string()?;
                for _ in 0..r.count(8)? {
                    let file = r.string()?;
                    let place = r.i32()?;
                    let entry = match place {
                        i32::MIN => continue,
                        0.. => Entry::short(&mut Reader { data: short, at: place as usize }, version)?,
                        _ => long.get((-(place + 1)) as usize).cloned().ok_or_else(damaged)?,
                    };
                    files.push((join(&mount, &format!("{}{file}", folder.trim_start_matches('/'))), entry));
                }
            }
        }
        Ok((Self { source, version, early, methods, encrypted }, files))
    }

    fn read(&self, e: &Entry, key: Option<&Key>) -> Result<Vec<u8>, String> {
        // Old archives don't say how long the copy in front is, apart from in the copy itself.
        let head = if self.version < 10 { Entry::head(self.version, self.early, e.method != 0, e.blocks.len() as u64) } else { e.head };
        let open = |from: u64, n: u64| -> Result<Vec<u8>, String> {
            let mut data = self.source.read(e.at.saturating_add(from), if e.encrypted { round16(n) } else { n })?;
            if e.encrypted {
                decrypt(key.ok_or(NEEDS_KEY)?, &mut data);
                data.truncate(n as usize);
            }
            Ok(data)
        };
        if e.method == 0 {
            return open(head, e.full);
        }
        let method = self.methods.get(e.method as usize).ok_or("damaged")?;
        let mut out = vec![];
        for (from, to) in &e.blocks {
            let left = e.full.saturating_sub(out.len() as u64);
            let full = if e.blocks.len() == 1 { left } else { left.min(e.block) };
            out.extend(unpack(method, &open(*from, to.checked_sub(*from).ok_or("damaged")?)?, full as usize)?);
        }
        Ok(out)
    }
}

fn join(mount: &str, file: &str) -> String {
    let all = format!("{mount}{file}").replace('\\', "/");
    let mut all = all.as_str();
    while let Some(rest) = all.strip_prefix("../").or(all.strip_prefix('/')) {
        all = rest;
    }
    all.to_string()
}

// .utoc and .ucas

pub type Chunk = (u64, u16, Part);

struct Store {
    sources: Vec<Source>,
    places: Vec<(u64, u64)>,
    /// Where each block is, how long it is packed, how long unpacked, and how it is packed.
    blocks: Vec<(u64, u32, u32, u8)>,
    block: u64,
    partition: u64,
    methods: Vec<String>,
    encrypted: bool,
    /// Its list was locked, and the key has opened it.
    proved: bool,
}

/// The chunks of a store, in order, and the files they belong to by the number of the chunk.
type Listed = (Store, Vec<Chunk>, Vec<(String, u32)>);

impl Store {
    fn open(path: &Path, key: Option<&Key>) -> Result<Listed, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let data = std::fs::read(path).map_err(|e| format!("{name} can't be opened: {e}"))?;
        let mut r = Reader::new(&data);
        if r.take(16)? != b"-==--==--==--==-" {
            return Err(format!("{name} isn't a list of files that Railshot knows"));
        }
        let version = r.u8()?;
        r.skip(3)?;
        let header = r.u32()? as usize;
        let count = r.u32()? as usize;
        let n_blocks = r.u32()? as usize;
        r.skip(4)?;
        let (n_methods, method_length) = (r.u32()? as usize, r.u32()? as usize);
        let block = r.u32()? as u64;
        let index_size = r.u32()? as usize;
        let partitions = r.u32()?.max(1);
        r.skip(8 + 16)?;
        let flags = r.u8()?;
        r.skip(3)?;
        let seeds = r.u32()? as usize;
        let partition = match r.u64()? {
            0 => u64::MAX,
            n => n,
        };
        let without = r.u32()? as usize;
        if version > 9 || block == 0 {
            return Err(format!("{name} has version {version}, which is newer than Railshot knows"));
        }
        let encrypted = flags & 2 != 0;
        r.seek(header)?;
        let mut room = |n: usize, each: usize| -> Result<Reader, String> { Ok(Reader::new(r.take(n.checked_mul(each).ok_or("damaged")?)?)) };
        let mut ids = room(count, 12)?;
        let mut places = room(count, 10)?;
        if version >= 4 {
            room(seeds, 4)?;
        }
        if version >= 5 {
            room(without, 4)?;
        }
        let mut blocks = room(n_blocks, 12)?;
        let mut methods = room(n_methods, method_length)?;
        if flags & 4 != 0 {
            let n = room(1, 4)?.u32()? as usize;
            room(2, n)?;
            room(n_blocks, 20)?;
        }
        let mut index = room(index_size, 1)?.data.to_vec();

        let big = |b: &[u8]| b.iter().fold(0u64, |n, b| n << 8 | *b as u64);
        let little = |b: &[u8]| b.iter().rev().fold(0u64, |n, b| n << 8 | *b as u64);
        let mut chunks = vec![];
        let mut at = vec![];
        for _ in 0..count {
            let (id, n) = (ids.u64()?, ids.u16()?);
            ids.skip(1)?;
            chunks.push((id, n, Part::new(ids.u8()?, version >= 5)));
            at.push((big(places.take(5)?), big(places.take(5)?)));
        }
        let mut all = vec![];
        for _ in 0..n_blocks {
            let b = blocks.take(12)?;
            all.push((little(&b[..5]), little(&b[5..8]) as u32, little(&b[8..11]) as u32, b[11]));
        }
        let mut names = vec![String::new()];
        for _ in 0..n_methods {
            names.push(String::from_utf8_lossy(methods.take(method_length)?).trim_end_matches('\0').to_string());
        }
        let mut sources = vec![];
        for i in 0..partitions {
            let file = if i == 0 { path.with_extension("ucas") } else { path.with_file_name(format!("{}_s{i}.ucas", path.file_stem().unwrap_or_default().to_string_lossy())) };
            sources.push(Source::open(&file)?);
        }
        let mut files = vec![];
        let proved = encrypted && !index.is_empty();
        if !index.is_empty() {
            if encrypted {
                decrypt(key.ok_or(NEEDS_KEY)?, &mut index);
            }
            files = names_of(&index).map_err(|e| if encrypted { format!("the key doesn't fit {name}") } else { format!("{name} is damaged: {e}") })?;
        }
        Ok((Self { sources, places: at, blocks: all, block, partition, methods: names, encrypted, proved }, chunks, files))
    }

    fn read(&self, chunk: usize, key: Option<&Key>) -> Result<Vec<u8>, String> {
        let (at, n) = *self.places.get(chunk).ok_or("damaged")?;
        let mut out = vec![];
        if n == 0 {
            return Ok(out);
        }
        let first = at / self.block;
        for i in first..=(at + n - 1) / self.block {
            let (from, small, full, method) = *self.blocks.get(i as usize).ok_or("damaged")?;
            let source = self.sources.get((from / self.partition) as usize).ok_or("a .ucas file of this game is missing")?;
            let mut data = source.read(from % self.partition, if self.encrypted { round16(small as u64) } else { small as u64 })?;
            if self.encrypted {
                decrypt(key.ok_or(NEEDS_KEY)?, &mut data);
                data.truncate(small as usize);
            }
            if method != 0 {
                data = unpack(self.methods.get(method as usize).ok_or("damaged")?, &data, full as usize)?;
            }
            out.extend(data);
        }
        let skip = (at - first * self.block) as usize;
        let end = skip + n as usize;
        if end > out.len() {
            return Err("damaged".into());
        }
        out.truncate(end);
        out.drain(..skip);
        Ok(out)
    }
}

/// The tree of folders in a `.utoc`, as whole paths with the number of their chunk.
fn names_of(index: &[u8]) -> Result<Vec<(String, u32)>, String> {
    const NONE: u32 = u32::MAX;
    let mut r = Reader::new(index);
    let mount = r.string()?;
    let mut folders = vec![];
    for _ in 0..r.count(16)? {
        folders.push([r.u32()?, r.u32()?, r.u32()?, r.u32()?]);
    }
    let mut files = vec![];
    for _ in 0..r.count(12)? {
        files.push([r.u32()?, r.u32()?, r.u32()?]);
    }
    let mut names = vec![];
    for _ in 0..r.count(4)? {
        names.push(r.string()?);
    }
    let name = |i: u32| names.get(i as usize).map(String::as_str).ok_or("damaged");
    let mut out = vec![];
    let mut todo = vec![(0u32, String::new())];
    let mut steps = 0;
    while let Some((i, path)) = todo.pop() {
        let Some([own, child, next, mut file]) = folders.get(i as usize).copied() else { continue };
        steps += 1;
        if steps > folders.len() {
            return Err("its folders go in a circle".into());
        }
        if next != NONE {
            todo.push((next, path.clone()));
        }
        let path = if own == NONE { path } else { format!("{path}{}/", name(own)?) };
        if child != NONE {
            todo.push((child, path.clone()));
        }
        while file != NONE {
            let [own, next, chunk] = *files.get(file as usize).ok_or("damaged")?;
            out.push((join(&mount, &format!("{path}{}", name(own)?)), chunk));
            if out.len() > files.len() {
                return Err("its files go in a circle".into());
            }
            file = next;
        }
    }
    Ok(out)
}

// All of it together

enum Place {
    Alone(PathBuf),
    Pak(usize, Entry),
    Store(usize, usize),
}

/// A packaged game, with every file of it by its path, such as `MyGame/Content/Maps/Town.umap`.
pub struct Game {
    pub folder: PathBuf,
    /// The name of the project, which is the folder its content is in.
    pub name: String,
    /// By path in small letters, since Unreal doesn't tell big and small apart.
    files: BTreeMap<String, (String, Place)>,
    chunks: HashMap<Chunk, (usize, usize)>,
    /// Which file a package with a number is.
    packages: HashMap<u64, String>,
    numbers: HashMap<String, u64>,
    paks: Vec<Pak>,
    stores: Vec<Store>,
    key: Option<Key>,
    /// Archives that couldn't be opened, and why.
    pub troubles: Vec<String>,
}

impl Game {
    /// Opens the game that a program, or a folder, belongs to.
    pub fn open(from: &Path, key_text: Option<&str>) -> Result<Self, String> {
        let (folder, name) = place_of(from)?;
        let key = key_text.filter(|k| !k.trim().is_empty()).map(key).transpose()?;
        let mut game = Self { folder: folder.clone(), name, files: BTreeMap::new(), chunks: HashMap::new(), packages: HashMap::new(), numbers: HashMap::new(), paks: vec![], stores: vec![], key, troubles: vec![] };
        let mut found = vec![];
        walk(&folder, 0, &mut found);
        let ending = |p: &Path, e: &str| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
        let mut archives: Vec<&PathBuf> = found.iter().filter(|p| ending(p, "pak") || ending(p, "utoc")).collect();
        // Later ones replace files of earlier ones. Patches end with _P and come last.
        archives.sort_by_key(|p| {
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            (stem.ends_with("_p"), stem.len(), stem)
        });
        for path in &found {
            if ["pak", "utoc", "ucas", "sig", "pdb", "exe", "dll"].iter().any(|e| ending(path, e)) {
                continue;
            }
            let short = path.strip_prefix(&folder).unwrap_or(path).to_string_lossy().replace('\\', "/");
            game.put(short, Place::Alone(path.clone()));
        }
        for path in archives {
            let done = if ending(path, "pak") { game.add_pak(path) } else { game.add_store(path) };
            if let Err(e) = done {
                game.troubles.push(e);
            }
        }
        if let Some(why) = game.locked(&found) {
            return Err(why.into());
        }
        if !game.files.keys().any(|f| f.ends_with(".uasset") || f.ends_with(".umap")) {
            return Err(game.troubles.first().cloned().unwrap_or("there are no files of an Unreal game here".into()));
        }
        Ok(game)
    }

    /// Whether the game is encrypted in Unreal's own way, and the key that was given opens it. Small things such as settings may be locked.
    fn locked(&self, found: &[PathBuf]) -> Option<&'static str> {
        let fits = "the key doesn't fit";
        let entry = self.files.iter().find_map(|(name, (_, p))| match p {
            Place::Pak(n, e) if e.encrypted && (name.ends_with(".uasset") || name.ends_with(".umap")) => Some((*n, e)),
            _ => None,
        });
        let opened = self.paks.iter().any(|p| p.encrypted) || self.stores.iter().any(|s| s.proved);
        if !opened && !self.stores.iter().any(|s| s.encrypted) && entry.is_none() && !self.troubles.iter().any(|t| t == NEEDS_KEY || t.starts_with(fits)) {
            return None;
        }
        let guarded = found.iter().any(|p| {
            let p = p.strip_prefix(&self.folder).unwrap_or(p).to_string_lossy().to_lowercase();
            p.contains("easyanticheat") || p.contains("battleye")
        });
        if guarded {
            return Some(PROTECTED);
        }
        let Some(key) = &self.key else { return Some(NEEDS_KEY) };
        // The list of a .pak can be open while its files are locked, so one of them is tried.
        let wrong = match entry.map(|(n, e)| self.paks[n].read(e, Some(key))) {
            Some(Ok(d)) => !d.starts_with(&0x9E2A_83C1u32.to_le_bytes()),
            Some(Err(e)) => !e.contains("Oodle"),
            None => !opened,
        };
        wrong.then_some(WRONG_KEY)
    }

    fn put(&mut self, path: String, place: Place) {
        self.files.insert(path.to_lowercase(), (path, place));
    }
    fn add_pak(&mut self, path: &Path) -> Result<(), String> {
        let (pak, files) = Pak::open(path, self.key.as_ref())?;
        for (name, entry) in files {
            self.put(name, Place::Pak(self.paks.len(), entry));
        }
        self.paks.push(pak);
        Ok(())
    }
    fn add_store(&mut self, path: &Path) -> Result<(), String> {
        let (store, chunks, files) = Store::open(path, self.key.as_ref())?;
        let n = self.stores.len();
        for (name, chunk) in files {
            let Some(id) = chunks.get(chunk as usize) else { continue };
            if id.2 == Part::Package {
                self.packages.insert(id.0, name.to_lowercase());
                self.numbers.insert(name.to_lowercase(), id.0);
            }
            self.put(name, Place::Store(n, chunk as usize));
        }
        self.chunks.extend(chunks.into_iter().enumerate().map(|(i, c)| (c, (n, i))));
        self.stores.push(store);
        Ok(())
    }

    /// The path of every file.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.values().map(|f| f.0.as_str())
    }
    pub fn has(&self, path: &str) -> bool {
        self.files.contains_key(&path.to_lowercase())
    }
    /// Is this package written in the way of `.ucas` archives? They leave out what the game can work out itself.
    pub fn in_store(&self, path: &str) -> bool {
        matches!(self.files.get(&path.to_lowercase()), Some((_, Place::Store(..))))
    }
    pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        match self.files.get(&path.to_lowercase()).ok_or_else(|| format!("{path} isn't in this game"))? {
            (_, Place::Alone(file)) => std::fs::read(file).map_err(|e| format!("{path} can't be read: {e}")),
            (_, Place::Pak(pak, entry)) => self.paks[*pak].read(entry, self.key.as_ref()).map_err(|e| format!("{path}: {e}")),
            (_, Place::Store(store, chunk)) => self.stores[*store].read(*chunk, self.key.as_ref()).map_err(|e| format!("{path}: {e}")),
        }
    }
    pub fn chunk(&self, id: Chunk) -> Option<Result<Vec<u8>, String>> {
        self.chunks.get(&id).map(|(store, chunk)| self.stores[*store].read(*chunk, self.key.as_ref()))
    }
    /// The list of packages that each store has.
    pub fn headers(&self) -> impl Iterator<Item = Result<Vec<u8>, String>> {
        self.chunks.iter().filter(|(c, _)| c.2 == Part::Header).map(|(_, (store, chunk))| self.stores[*store].read(*chunk, self.key.as_ref()))
    }
    /// The number of the package in a file, for packages in `.ucas` archives.
    pub fn number(&self, path: &str) -> Option<u64> {
        self.numbers.get(&path.to_lowercase()).copied()
    }
    pub fn package(&self, number: u64) -> Option<&str> {
        self.packages.get(&number).map(|p| self.files.get(p).map_or(p.as_str(), |f| f.0.as_str()))
    }
    /// The file of a package by the name other packages use for it, such as `/Game/Maps/Town`.
    pub fn file_of(&self, package: &str) -> Option<&str> {
        let mut parts = package.trim_start_matches('/').splitn(2, '/');
        let (root, rest) = (parts.next()?, parts.next()?.to_lowercase());
        let find = |folder: &str| ["uasset", "umap"].iter().find_map(|e| self.files.get(&format!("{folder}/{rest}.{e}")).map(|f| f.0.as_str()));
        match root.to_lowercase().as_str() {
            "game" => find(&format!("{}/content", self.name.to_lowercase())),
            "engine" => find("engine/content"),
            // Plugins lie in folders of their own anywhere below Plugins.
            root => {
                let ends = ["uasset", "umap"].map(|e| format!("/{root}/content/{rest}.{e}"));
                self.files.iter().find(|(k, _)| k.contains("plugins/") && ends.iter().any(|e| k.ends_with(e.as_str()))).map(|(_, f)| f.0.as_str())
            }
        }
    }
}

/// The folder that holds `Engine` and the project, and the name of the project.
fn place_of(from: &Path) -> Result<(PathBuf, String), String> {
    let mut at = if from.is_dir() { Some(from) } else { from.parent() };
    for _ in 0..6 {
        let Some(folder) = at else { break };
        let mut projects: Vec<String> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|d| d.path().join("Content").is_dir())
            .map(|d| d.file_name().to_string_lossy().to_string())
            .filter(|n| !n.eq_ignore_ascii_case("Engine"))
            .collect();
        projects.sort();
        if let Some(name) = projects.into_iter().next() {
            return Ok((folder.to_path_buf(), name));
        }
        at = folder.parent();
    }
    Err("no packaged Unreal game was found here. Choose the .exe in the folder that Unreal made when packaging, with the game's own folder beside it".into())
}

/// The program that really is the game. What lies beside the folders is often only a small one that starts it.
pub fn program_of(from: &Path) -> Result<PathBuf, String> {
    let given = from.is_file().then(|| from.to_path_buf());
    let inside = place_of(from).ok().and_then(|(folder, name)| {
        let all = std::fs::read_dir(folder.join(name).join("Binaries").join("Win64")).ok()?;
        let all = all.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")));
        all.max_by_key(|f| std::fs::metadata(f).map_or(0, |m| m.len()))
    });
    let size = |f: &PathBuf| std::fs::metadata(f).map_or(0, |m| m.len());
    given.into_iter().chain(inside).max_by_key(size).ok_or_else(|| "the game's .exe wasn't found. Choose it directly".into())
}

/// The archives around a game and their sizes, whether they can be read or not.
pub fn archives(from: &Path) -> Vec<(String, u64)> {
    let Ok((folder, _)) = place_of(from) else { return vec![] };
    let mut all = vec![];
    walk(&folder, 0, &mut all);
    let mut out: Vec<_> = all.iter().filter(|p| p.extension().is_some_and(|e| ["pak", "utoc", "ucas"].iter().any(|k| e.eq_ignore_ascii_case(k)))).map(|p| (p.file_name().unwrap_or_default().to_string_lossy().to_string(), std::fs::metadata(p).map_or(0, |m| m.len()))).collect();
    out.sort();
    out
}

fn walk(folder: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(folder) else { return };
    for file in all.flatten() {
        match file.file_type() {
            Ok(t) if t.is_dir() && deep < 40 => walk(&file.path(), deep + 1, out),
            Ok(t) if t.is_file() => out.push(file.path()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncrypt;

    fn lock(key: &Key, data: &[u8]) -> Vec<u8> {
        let mut out = data.to_vec();
        out.resize(round16(data.len() as u64) as usize, 0);
        for b in out.chunks_exact_mut(16) {
            key.encrypt_block(aes::Block::from_mut_slice(b));
        }
        out
    }

    /// A small game of our own, whose list and whose file can each be locked with a key that is made up here.
    fn game(folder: &Path, key: &Key, list: bool, file: bool) {
        let text = |s: &str| [&(s.len() as i32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat();
        let body = [&0x9E2A_83C1u32.to_le_bytes()[..], b"what stands in the file"].concat();
        let entry = [&0u64.to_le_bytes()[..], &(body.len() as u64).to_le_bytes(), &(body.len() as u64).to_le_bytes(), &[0; 4 + 20], &[file as u8], &[0; 4]].concat();
        let mut all = entry.clone();
        all.extend(if file { lock(key, &body) } else { body });
        let index = [text("../../../Mine/Content/"), 1i32.to_le_bytes().to_vec(), text("Crate.uasset"), entry].concat();
        let index = if list { lock(key, &index) } else { index };
        let at = all.len() as u64;
        all.extend(&index);
        all.extend([&[0; 16][..], &[list as u8], &0x5A6F_12E1u32.to_le_bytes(), &7u32.to_le_bytes(), &at.to_le_bytes(), &(index.len() as u64).to_le_bytes(), &[0; 20]].concat());
        std::fs::create_dir_all(folder.join("Mine/Content/Paks")).unwrap();
        std::fs::write(folder.join("Mine/Content/Paks/Mine-Windows.pak"), all).unwrap();
    }

    #[test]
    fn a_locked_game_opens_only_with_its_own_key() {
        let folder = std::env::temp_dir().join(format!("railshot-locked-{}", std::process::id()));
        let (right, wrong) = (format!("0x{}", "1f".repeat(32)), format!("0x{}", "2e".repeat(32)));
        let open = |k: Option<&str>| Game::open(&folder, k).map(|g| g.read("Mine/Content/Crate.uasset").unwrap()).map_err(|e| e.to_string());
        for (list, file) in [(true, true), (true, false), (false, true)] {
            game(&folder, &key(&right).unwrap(), list, file);
            assert_eq!(open(None).unwrap_err(), NEEDS_KEY);
            assert_eq!(open(Some(" ")).unwrap_err(), NEEDS_KEY);
            assert_eq!(open(Some(&wrong)).unwrap_err(), WRONG_KEY);
            assert_eq!(open(Some("a password")).unwrap_err(), BAD_KEY);
            assert!(open(Some(&right)).unwrap().ends_with(b"in the file"));
        }
        game(&folder, &key(&right).unwrap(), false, false);
        assert!(open(None).is_ok() && open(Some(&wrong)).is_ok());
        // What has an anti-cheat beside it is never asked for a key.
        game(&folder, &key(&right).unwrap(), true, true);
        std::fs::create_dir_all(folder.join("EasyAntiCheat")).unwrap();
        std::fs::write(folder.join("EasyAntiCheat/Settings.json"), "{}").unwrap();
        assert_eq!(open(None).unwrap_err(), PROTECTED);
        assert_eq!(open(Some(&right)).unwrap_err(), PROTECTED);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

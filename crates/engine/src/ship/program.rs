//! Turns a copy of this program into a game's own: its icon and name as Windows shows them, and the game's files behind it.
//!
//! Everything is done on the bytes of the file, so it needs no tools of Microsoft's and works the same everywhere.

use std::collections::BTreeMap;
use std::ops::Range;

const ICON: u32 = 3;
const ICONS: u32 = 14;
const ABOUT: u32 = 16;
/// Where resources are listed in the head of a program.
const RESOURCES: usize = 2;
const SIGNATURE: usize = 4;
/// English. Windows takes whatever there is for other languages.
const LANGUAGE: u32 = 0x409;

/// What Windows shows about a program.
pub struct About {
    pub name: String,
    pub file: String,
    pub maker: String,
    pub version: String,
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn u64_at(b: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?)).ok()
}
fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// The head of a Windows program, and where its parts are in it.
struct Head {
    /// Where the optional header starts.
    more: usize,
    count: usize,
    sections: usize,
    folders: usize,
}

impl Head {
    fn read(b: &[u8]) -> Option<Self> {
        if b.get(..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(b, 0x3c)?;
        if b.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let more = pe + 24;
        // Only 64-bit programs, as all of ours are.
        (u16_at(b, more)? == 0x20b).then_some(())?;
        Some(Self {
            more,
            count: u16_at(b, pe + 6)?,
            sections: more + u16_at(b, pe + 20)?,
            folders: more + 112,
        })
    }
    fn section(&self, i: usize) -> usize {
        self.sections + i * 40
    }
    /// Where the bytes of an address in memory are in the file.
    fn place(&self, b: &[u8], address: usize) -> Option<usize> {
        (0..self.count).map(|i| self.section(i)).find_map(|s| {
            let (start, size, raw) = (u32_at(b, s + 12)?, u32_at(b, s + 16)?, u32_at(b, s + 20)?);
            (start..start + size)
                .contains(&address)
                .then(|| address - start + raw)
        })
    }
}

/// How long a program is by itself. Whatever follows was put there later: the files of a game, or a signature.
/// `start` has to hold the head of the file, and for Linux the whole size is needed.
pub fn length(start: &[u8]) -> Option<usize> {
    if let Some(h) = Head::read(start) {
        return (0..h.count)
            .map(|i| h.section(i))
            .map(|s| Some(u32_at(start, s + 16)? + u32_at(start, s + 20)?))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .max();
    }
    // Only to try games out while working on the engine on Linux.
    if start.get(..5)? == b"\x7fELF\x02" {
        return Some(u64_at(start, 40)? + u16_at(start, 58)? * u16_at(start, 60)?);
    }
    None
}

type Tree = BTreeMap<u32, BTreeMap<u32, BTreeMap<u32, Vec<u8>>>>;

/// What the program has already, other than names in letters, which ours doesn't use.
fn resources(b: &[u8], h: &Head) -> Option<Tree> {
    let mut all = Tree::new();
    let address = u32_at(b, h.folders + RESOURCES * 8)?;
    if address == 0 {
        return Some(all);
    }
    let base = h.place(b, address)?;
    let list = |at: usize| -> Option<Vec<(u32, usize)>> {
        let (named, plain) = (u16_at(b, base + at + 12)?, u16_at(b, base + at + 14)?);
        (named..named + plain)
            .map(|i| {
                Some((
                    u32_at(b, base + at + 16 + i * 8)? as u32,
                    u32_at(b, base + at + 20 + i * 8)? & 0x7fff_ffff,
                ))
            })
            .collect()
    };
    for (kind, at) in list(0)? {
        for (id, at) in list(at)? {
            for (language, at) in list(at)? {
                let from = h.place(b, u32_at(b, base + at)?)?;
                let bytes = b.get(from..from + u32_at(b, base + at + 4)?)?.to_vec();
                all.entry(kind)
                    .or_default()
                    .entry(id)
                    .or_default()
                    .insert(language, bytes);
            }
        }
    }
    Some(all)
}

/// All resources as they stand in the file, for this place in memory.
fn write_resources(all: &Tree, address: u32) -> Vec<u8> {
    let folder = |n: usize| 16 + n * 8;
    let kinds = folder(all.len());
    let ids: usize = all.values().map(|k| folder(k.len())).sum();
    let languages: usize = all
        .values()
        .flat_map(|k| k.values())
        .map(|i| folder(i.len()))
        .sum();
    let count: usize = all.values().flat_map(|k| k.values()).map(|i| i.len()).sum();
    let (mut id_at, mut language_at, mut entry_at) = (kinds, kinds + ids, kinds + ids + languages);
    let mut data_at = (entry_at + count * 16).next_multiple_of(8);
    let mut out = vec![0; data_at];
    let head = |out: &mut Vec<u8>, at: usize, n: usize| {
        out[at + 14..at + 16].copy_from_slice(&(n as u16).to_le_bytes())
    };
    head(&mut out, 0, all.len());
    for (k, (kind, ids)) in all.iter().enumerate() {
        put(&mut out, 16 + k * 8, *kind);
        put(&mut out, 20 + k * 8, id_at as u32 | 0x8000_0000);
        head(&mut out, id_at, ids.len());
        for (i, (id, languages)) in ids.iter().enumerate() {
            put(&mut out, id_at + 16 + i * 8, *id);
            put(
                &mut out,
                id_at + 20 + i * 8,
                language_at as u32 | 0x8000_0000,
            );
            head(&mut out, language_at, languages.len());
            for (l, (language, bytes)) in languages.iter().enumerate() {
                put(&mut out, language_at + 16 + l * 8, *language);
                put(&mut out, language_at + 20 + l * 8, entry_at as u32);
                put(&mut out, entry_at, address + data_at as u32);
                put(&mut out, entry_at + 4, bytes.len() as u32);
                out.extend(bytes);
                data_at = out.len().next_multiple_of(8);
                out.resize(data_at, 0);
                entry_at += 16;
            }
            language_at += folder(languages.len());
        }
        id_at += folder(ids.len());
    }
    out
}

/// A part of the description of a version: its length, a name, a value and more parts inside.
fn block(name: &str, text: bool, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    b.resize(b.len().next_multiple_of(4), 0);
    b.extend(value);
    for i in inside {
        b.resize(b.len().next_multiple_of(4), 0);
        b.extend(i);
    }
    let length = if text { value.len() / 2 } else { value.len() };
    for (at, v) in [(0, b.len()), (2, length), (4, text as usize)] {
        b[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
    }
    b
}

/// What Windows shows under Properties, and in its list of running programs.
fn describe(a: &About) -> Vec<u8> {
    let mut n = a
        .version
        .split('.')
        .map(|p| p.parse::<u16>().unwrap_or(0))
        .chain([0; 4]);
    let n: [u32; 4] = std::array::from_fn(|_| n.next().unwrap_or(0) as u32);
    let (high, low) = (n[0] << 16 | n[1], n[2] << 16 | n[3]);
    let fixed: Vec<u8> = [
        0xfeef_04bd,
        0x1_0000,
        high,
        low,
        high,
        low,
        0x3f,
        0,
        0x4_0004,
        1,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let texts = [
        ("CompanyName", &a.maker),
        ("FileDescription", &a.name),
        ("FileVersion", &a.version),
        ("InternalName", &a.name),
        ("OriginalFilename", &a.file),
        ("ProductName", &a.name),
        ("ProductVersion", &a.version),
    ];
    let texts: Vec<Vec<u8>> = texts
        .into_iter()
        .filter(|t| !t.1.is_empty())
        .map(|(k, v)| {
            block(
                k,
                true,
                &v.encode_utf16()
                    .chain([0])
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<u8>>(),
                &[],
            )
        })
        .collect();
    let table = block("040904B0", true, &[], &texts);
    let language: Vec<u8> = [0x409u16, 0x4b0]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    block(
        "VS_VERSION_INFO",
        false,
        &fixed,
        &[
            block("StringFileInfo", true, &[], &[table]),
            block(
                "VarFileInfo",
                true,
                &[],
                &[block("Translation", false, &language, &[])],
            ),
        ],
    )
}

/// A copy of `program` with this icon, in several sizes, and these words. It opens without a console behind it.
/// A program that isn't for Windows stays as it is.
pub fn dress(program: &[u8], icon: &image::RgbaImage, about: &About) -> Result<Vec<u8>, String> {
    let length = length(program)
        .filter(|l| *l <= program.len())
        .ok_or("this program can't be read")?;
    let mut b = program[..length].to_vec();
    let Some(h) = Head::read(&b) else {
        return Ok(b);
    };
    let broken = || "this program has no room for an icon".to_string();
    let mut all = resources(&b, &h).ok_or_else(broken)?;
    for kind in [ICON, ICONS, ABOUT] {
        all.remove(&kind);
    }
    let mut list: Vec<u8> = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    for (i, side) in SIZES.into_iter().enumerate() {
        let picture = small(icon, side)?;
        list.extend([side as u8, side as u8, 0, 0, 1, 0, 32, 0]);
        list.extend((picture.len() as u32).to_le_bytes());
        list.extend((i as u16 + 1).to_le_bytes());
        all.entry(ICON)
            .or_default()
            .insert(i as u32 + 1, [(LANGUAGE, picture)].into());
    }
    // The engine asks for the icon of its window by the number 1.
    all.entry(ICONS)
        .or_default()
        .insert(1, [(LANGUAGE, list)].into());
    all.entry(ABOUT)
        .or_default()
        .insert(1, [(LANGUAGE, describe(about))].into());

    // They go into a new section at the end. The old one stays where it is, and nobody looks at it any more.
    let (wide, fine) = (
        u32_at(&b, h.more + 32).ok_or_else(broken)?,
        u32_at(&b, h.more + 36).ok_or_else(broken)?,
    );
    let (new, end) = (
        h.section(h.count),
        u32_at(&b, h.more + 60).ok_or_else(broken)?,
    );
    if new + 40 > end || b[new..new + 40].iter().any(|v| *v != 0) || wide == 0 || fine == 0 {
        return Err(broken());
    }
    let last = (0..h.count)
        .map(|i| h.section(i))
        .filter_map(|s| Some(u32_at(&b, s + 12)? + u32_at(&b, s + 8)?.max(u32_at(&b, s + 16)?)))
        .max()
        .ok_or_else(broken)?;
    let address = last.next_multiple_of(wide);
    let data = write_resources(&all, address as u32);
    b.resize(b.len().next_multiple_of(fine), 0);
    let raw = b.len();
    b[new..new + 8].copy_from_slice(b".game\0\0\0");
    for (at, v) in [
        (8, data.len()),
        (12, address),
        (16, data.len().next_multiple_of(fine)),
        (20, raw),
        (36, 0x4000_0040),
    ] {
        put(&mut b, new + at, v as u32);
    }
    let pe = h.more - 24;
    b[pe + 6..pe + 8].copy_from_slice(&(h.count as u16 + 1).to_le_bytes());
    put(
        &mut b,
        h.more + 56,
        (address + data.len()).next_multiple_of(wide) as u32,
    );
    put(&mut b, h.folders + RESOURCES * 8, address as u32);
    put(&mut b, h.folders + RESOURCES * 8 + 4, data.len() as u32);
    // A signature would be for the program as it was, and so would the sum of its bytes, which Windows only asks drivers for.
    b[h.folders + SIGNATURE * 8..h.folders + SIGNATURE * 8 + 8].fill(0);
    put(&mut b, h.more + 64, 0);
    // A program with windows, not one for the command line.
    b[h.more + 68..h.more + 70].copy_from_slice(&2u16.to_le_bytes());
    b.extend(&data);
    b.resize(b.len().next_multiple_of(fine), 0);
    Ok(b)
}

/// Every size that Windows shows somewhere, so that none is blurred.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// One size of an icon, as it stands in a program.
fn small(icon: &image::RgbaImage, side: u32) -> Result<Vec<u8>, String> {
    let i = image::imageops::resize(icon, side, side, image::imageops::FilterType::Lanczos3);
    if side >= 128 {
        let mut png = std::io::Cursor::new(vec![]);
        i.write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        return Ok(png.into_inner());
    }
    let mut b: Vec<u8> = [40, side, side * 2, 32 << 16 | 1, 0, 0, 0, 0, 0, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    for row in i.rows().rev() {
        b.extend(row.flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    // What old programs cut out, from the lowest row to the highest.
    let wide = side.div_ceil(32) as usize * 4;
    for row in i.rows().rev() {
        let mut bits = vec![0u8; wide];
        for (x, _) in row.enumerate().filter(|(_, p)| p[3] < 128) {
            bits[x / 8] |= 0x80 >> (x % 8);
        }
        b.extend(bits);
    }
    Ok(b)
}

/// Where the files of a game are behind a program that is `all` bytes long, if this is a game at all.
/// After the mark come their length and their sum, eight bytes each.
pub fn pack(program: usize, all: usize, head: &[u8], mark: &[u8]) -> Option<Range<usize>> {
    let from = program + mark.len() + 16;
    (head.starts_with(mark)).then_some(())?;
    let to = from.checked_add(u64_at(head, mark.len())?)?;
    (to <= all).then_some(from..to)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest thing that Windows would call a program with one section, and a manifest in it.
    fn tiny() -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[..2].copy_from_slice(b"MZ");
        put(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x86] = 1;
        b[0x94] = 240;
        let more = 0x98;
        b[more..more + 2].copy_from_slice(&0x20bu16.to_le_bytes());
        for (at, v) in [
            (32, 0x1000),
            (36, 0x200),
            (56, 0x2000),
            (60, 0x400),
            (68, 3),
            (108, 16),
        ] {
            put(&mut b, more + at, v);
        }
        let old: Tree = [
            (
                24,
                [(1, [(LANGUAGE, b"<manifest/>".to_vec())].into())].into(),
            ),
            (ICON, [(7, [(LANGUAGE, vec![1, 2])].into())].into()),
        ]
        .into();
        let data = write_resources(&old, 0x1000);
        put(&mut b, more + 112 + 16, 0x1000);
        put(&mut b, more + 112 + 20, data.len() as u32);
        let s = more + 240;
        b[s..s + 5].copy_from_slice(b".rsrc");
        for (at, v) in [(8, data.len()), (12, 0x1000), (16, 0x200), (20, 0x400)] {
            put(&mut b, s + at, v as u32);
        }
        b.extend(data);
        b.resize(0x600, 0);
        b
    }

    #[test]
    fn a_program_gets_its_own_icon_and_name() {
        let mut from = tiny();
        from.extend(b"something behind it");
        let icon = image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 80, 20, 255]));
        let about = About {
            name: "Röd måne".into(),
            file: "Moon.exe".into(),
            maker: "Someone".into(),
            version: "1.2.3".into(),
        };
        let b = dress(&from, &icon, &about).unwrap();
        assert_eq!(length(&b), Some(b.len()), "nothing is left behind it");
        let h = Head::read(&b).unwrap();
        assert_eq!((h.count, u16_at(&b, h.more + 68)), (2, Some(2)));
        let all = resources(&b, &h).unwrap();
        assert_eq!(all[&24][&1][&LANGUAGE], b"<manifest/>", "what it had stays");
        assert_eq!(all[&ICON].len(), SIZES.len());
        assert_eq!(all[&ICONS][&1][&LANGUAGE].len(), 6 + 14 * SIZES.len());
        let words: Vec<u8> = "Röd måne"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(
            all[&ABOUT][&1][&LANGUAGE]
                .windows(words.len())
                .any(|w| w == words)
        );
        // The largest is a PNG, the small ones have as many bytes as their pixels need.
        assert_eq!(&all[&ICON][&9][&LANGUAGE][..4], b"\x89PNG");
        assert_eq!(all[&ICON][&1][&LANGUAGE].len(), 40 + 16 * 16 * 4 + 16 * 4);
        // A game can be made from a game.
        let again = dress(&b, &icon, &about).unwrap();
        assert_eq!(
            resources(&again, &Head::read(&again).unwrap())
                .unwrap()
                .len(),
            4
        );
    }

    #[test]
    fn nonsense_is_refused() {
        let icon = image::RgbaImage::new(8, 8);
        let about = About {
            name: String::new(),
            file: String::new(),
            maker: String::new(),
            version: String::new(),
        };
        assert!(dress(b"MZ", &icon, &about).is_err());
        assert!(dress(&tiny()[..0x300], &icon, &about).is_err());
        assert!(pack(0, 100, b"MARK\xff\xff\xff\xff\xff\xff\xff\xff", b"MARK").is_none());
        assert_eq!(
            pack(10, 100, b"MARK\x05\0\0\0\0\0\0\0", b"MARK"),
            Some(30..35)
        );
    }
}

//! The pictures of the Collection, read from icons/<weapon>.icons as each one is first shown.
use crate::assets::materials::Texture;
use crate::assets::reader::{FileReader, Result};
use crate::render::gpu;
use crate::ui::game::art::HudImage;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use wgpu::{Device, Queue};

const VERSION: &[u8; 4] = b"TRI1";
const WALLPAPERS: &str = "Wallpapers";
/// The formats in the files: BC1, BC3 and open.
const PACKED: i32 = 1;
const PACKED_ALPHA: i32 = 3;
const OPEN: i32 = 87;

/// Blue, green, red and alpha.
type Pixel = [u8; 4];

/// One block of 4 x 4.
fn open_block(b: &[u8], format: i32) -> [Pixel; 16] {
    let alpha = format == PACKED_ALPHA;
    let c = if alpha { &b[8..] } else { b };
    let two = |k: usize| i32::from(c[k]) | i32::from(c[k + 1]) << 8;
    let (c0, c1) = (two(0), two(2));
    let wide = |v: i32| {
        [
            (v & 31) * 255 / 31,
            (v >> 5 & 63) * 255 / 63,
            (v >> 11) * 255 / 31,
            255,
        ]
    };
    let mut p = [wide(c0), wide(c1), [0; 4], [0; 4]];
    let four = c0 > c1 || alpha;
    for k in 0..3 {
        let (a, b) = (p[0][k], p[1][k]);
        (p[2][k], p[3][k]) = if four {
            ((2 * a + b) / 3, (a + 2 * b) / 3)
        } else {
            (i32::midpoint(a, b), 0)
        };
    }
    p[2][3] = 255;
    p[3][3] = if four { 255 } else { 0 };
    let places = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
    let mut out = [[0; 4]; 16];
    for (i, o) in out.iter_mut().enumerate() {
        *o = p[(places >> (2 * i) & 3) as usize].map(|v| v as u8);
    }
    if !alpha {
        return out;
    }
    let (a0, a1) = (i32::from(b[0]), i32::from(b[1]));
    let mut a = [a0, a1, 0, 0, 0, 0, 0, 0];
    for k in 1..7 {
        a[k as usize + 1] = match (a0 > a1, k) {
            (true, _) => ((7 - k) * a0 + k * a1) / 7,
            (_, 1..5) => ((5 - k) * a0 + k * a1) / 5,
            (_, 5) => 0,
            _ => 255,
        };
    }
    let bits = (0..6).fold(0u64, |v, k| v | u64::from(b[2 + k]) << (8 * k));
    for (i, o) in out.iter_mut().enumerate() {
        o[3] = a[(bits >> (3 * i) & 7) as usize] as u8;
    }
    out
}

/// The game keeps these pictures in a single size: the smaller ones are made here, or the thin lines would flicker in the small tiles.
fn add_smaller(t: &mut Texture) {
    while (t.w >> t.mips.len()).max(t.h >> t.mips.len()) > 8 {
        let n = t.mips.len();
        let size = |n: usize| ((t.w >> n).max(1) as usize, (t.h >> n).max(1) as usize);
        let ((bw, bh), (w, h)) = (size(n - 1), size(n));
        let big = &t.mips[n - 1];
        let mut half = vec![0; w * h * 4];
        for (i, p) in half.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % w, i / w);
            let mut sum = [0i32; 4];
            for k in 0..4 {
                let from = (2 * y + k / 2).min(bh - 1) * bw + (2 * x + k % 2).min(bw - 1);
                let q = &big[from * 4..from * 4 + 4];
                // what is not seen has no color to give
                for c in 0..3 {
                    sum[c] += i32::from(q[c]) * i32::from(q[3]);
                }
                sum[3] += i32::from(q[3]);
            }
            for c in 0..3 {
                p[c] = sum[c].checked_div(sum[3]).unwrap_or(0) as u8;
            }
            p[3] = (sum[3] / 4) as u8;
        }
        t.mips.push(half);
    }
}

struct Entry {
    format: i32,
    w: i32,
    h: i32,
    from: u64,
    bytes: i32,
    read: bool,
    image: Option<HudImage>,
}

#[derive(Default)]
struct Shelf {
    /// Of the pictures.
    start: u64,
    entries: HashMap<String, Entry>,
}

fn list_of(file: &Path) -> Result<Shelf> {
    let mut b = Vec::new();
    let f = File::open(file).map_err(|_| "no file")?;
    // the list is much smaller than this
    f.take(1 << 20).read_to_end(&mut b).map_err(|_| "no file")?;
    let mut l = FileReader::new(&b);
    if l.bytes(4)? != VERSION {
        return Err("bad file".into());
    }
    let mut entries = HashMap::new();
    for _ in 0..l.int()? {
        let name = l.text()?;
        let e = Entry {
            format: l.int()?,
            w: l.int()?,
            h: l.int()?,
            from: u64::from(l.int()? as u32) | u64::from(l.int()? as u32) << 32,
            bytes: l.int()?,
            read: false,
            image: None,
        };
        entries.insert(name, e);
    }
    let start = (b.len() - l.left()) as u64;
    Ok(Shelf { start, entries })
}

fn picture_of(
    device: &Device,
    queue: &Queue,
    file: &Path,
    start: u64,
    e: &Entry,
) -> Option<HudImage> {
    let good = |v: i32| (1..=8192).contains(&v);
    if !good(e.w) || !good(e.h) || !(1..=1 << 26).contains(&e.bytes) {
        return None;
    }
    let mut raw = vec![0; e.bytes as usize];
    let mut f = File::open(file).ok()?;
    f.seek(SeekFrom::Start(start.checked_add(e.from)?)).ok()?;
    f.read_exact(&mut raw).ok()?;
    let (w, h) = (e.w as usize, e.h as usize);
    let (across, down) = (w.div_ceil(4), h.div_ceil(4));
    let block = if e.format == PACKED { 8 } else { 16 };
    let least = if e.format == OPEN {
        w * h * 4
    } else {
        across * down * block
    };
    if raw.len() < least {
        return None;
    }
    let mut format = e.format;
    if format == PACKED || format == PACKED_ALPHA {
        let mut open = vec![0; w * h * 4];
        for (n, b) in raw.chunks_exact(block).take(across * down).enumerate() {
            for (k, p) in open_block(b, format).iter().enumerate() {
                let (x, y) = (n % across * 4 + k % 4, n / across * 4 + k / 4);
                if x < w && y < h {
                    let at = (y * w + x) * 4;
                    open[at..at + 4].copy_from_slice(p);
                }
            }
        }
        raw = open;
        format = OPEN;
    }
    let mut t = Texture {
        format,
        srgb: false,
        w: e.w as u32,
        h: e.h as u32,
        mips: vec![raw],
    };
    if format == OPEN {
        t.mips[0].truncate(w * h * 4);
        add_smaller(&mut t);
    }
    Some(HudImage {
        view: gpu::picture(device, queue, &t)?,
        linear: false,
        w: e.w as f32,
        h: e.h as f32,
    })
}

pub struct SkinPictures {
    device: Device,
    queue: Queue,
    folder: PathBuf,
    weapons: HashMap<String, Shelf>,
    /// The wallpapers in memory, the oldest first.
    behind: Vec<String>,
}

impl SkinPictures {
    pub fn new(device: &Device, queue: &Queue, folder: PathBuf) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            folder,
            weapons: HashMap::new(),
            behind: Vec::new(),
        }
    }

    /// `color`: the path of the color of the skin, empty for the common look. None while there is no picture.
    pub fn of(&mut self, weapon: &str, color: &str) -> Option<HudImage> {
        let file = self.folder.join(format!("{weapon}.icons"));
        // Ours are still being drawn the first time.
        if !self.weapons.contains_key(weapon) && file.is_file() {
            let list = list_of(&file).unwrap_or_default();
            self.weapons.insert(weapon.into(), list);
        }
        let shelf = self.weapons.get_mut(weapon)?;
        let start = shelf.start;
        let e = shelf.entries.get_mut(color)?;
        if !std::mem::replace(&mut e.read, true) {
            e.image = picture_of(&self.device, &self.queue, &file, start, e);
        }
        e.image.clone()
    }

    /// Of a variant.
    pub fn square(&mut self, weapon: &str, color: &str) -> Option<HudImage> {
        self.of(weapon, &format!("#{color}"))
    }

    /// What is behind a skin while it is looked at. They are large: only the last few are kept, so it is asked for in every frame.
    pub fn wallpaper(&mut self, color: &str) -> Option<HudImage> {
        let image = self.of(WALLPAPERS, color)?;
        if self.behind.last().is_none_or(|b| b != color) {
            self.behind.retain(|b| b != color);
            self.behind.push(color.into());
            if self.behind.len() > 4 {
                let oldest = self.behind.remove(0);
                let shelf = self.weapons.get_mut(WALLPAPERS);
                if let Some(e) = shelf.and_then(|s| s.entries.get_mut(&oldest)) {
                    (e.read, e.image) = (false, None);
                }
            }
        }
        Some(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_opens_to_its_colors() {
        // red and blue, with the points going through the four of them
        let b = [0x00, 0xF8, 0x1F, 0x00, 0b1110_0100, 0, 0, 0];
        let p = open_block(&b, PACKED);
        assert_eq!(p[0], [0, 0, 255, 255]);
        assert_eq!(p[1], [255, 0, 0, 255]);
        assert_eq!(p[2], [85, 0, 170, 255]);
        assert_eq!(p[3], [170, 0, 85, 255]);
    }
}

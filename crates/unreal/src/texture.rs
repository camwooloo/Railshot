//! Pictures, in the form that graphics cards keep them in, and as plain colours.

use std::sync::Arc;

use crate::bytes::Reader;
use crate::package::Package;
use crate::project::{Large, Project};

/// One size of a picture. Each is half as large as the one before.
#[derive(Clone, Debug)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub data: Large,
}

#[derive(Clone, Debug)]
pub struct Texture {
    /// How its colours are packed, such as `PF_DXT5` or `PF_BC7`.
    pub format: String,
    pub sizes: Vec<Size>,
    /// What it is for, as its settings say: `TC_Default`, `TC_Normalmap`, `TC_Masks` and so on.
    pub kind: String,
    /// Is it meant to be seen, rather than holding numbers?
    pub srgb: bool,
    pub cube: bool,
}

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha of each dot, from the upper left.
    pub dots: Vec<u8>,
}

/// More than any picture of a game needs.
const LARGEST: u32 = 16384;

impl Project {
    /// What a picture is for, without reading the picture.
    pub fn texture_kind(&mut self, p: &Arc<Package>, at: usize) -> Result<(String, bool), String> {
        let (s, _) = self.read(p, at)?;
        Ok((s.text("CompressionSettings").unwrap_or("TC_Default").into(), s.yes("SRGB").unwrap_or(true)))
    }

    pub fn texture(&mut self, p: &Arc<Package>, at: usize) -> Result<Texture, String> {
        let (s, start) = self.read(p, at)?;
        let v = self.version;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        let r = &mut r;
        if r.u8()? & 1 == 0 {
            return Err("the picture still has its data for the editor".into());
        }
        r.skip(1 + 2)?;
        if !r.flag()? || v.five(3) && !r.flag()? {
            return Err("the picture isn't in the game's files".into());
        }
        if crate::package::name(&p.names, r)? == "None" {
            return Err("the picture is empty".into());
        }
        r.skip(if v.four(20) { 8 } else { 4 })?;
        if v.five(2) {
            if r.u8()? != 0 {
                return Err("the picture lies outside of the game's files".into());
            }
            r.skip(15)?;
        } else if v.five(0) {
            r.skip(16)?;
        }
        r.skip(8)?;
        let packed = r.u32()?;
        let format = r.string()?;
        if packed >> 30 & 1 != 0 {
            r.skip(8)?;
        }
        if packed >> 29 & 1 != 0 {
            // A second copy for the processor.
            r.skip(12 + 1 + 1)?;
            let n = r.i64()?;
            r.skip(usize::try_from(n).map_err(|_| "the picture is damaged")?)?;
        }
        r.skip(4)?;
        let mut sizes = vec![];
        for _ in 0..r.count(12)? {
            if !v.five(0) {
                r.skip(4)?;
            }
            let data = Self::large(p, r)?;
            let (width, height) = (r.u32()?, r.u32()?);
            let depth = if v.four(20) { r.u32()? } else { 1 };
            if width > LARGEST || height > LARGEST || depth > LARGEST {
                return Err("the picture has a wrong size".into());
            }
            sizes.push(Size { width, height, depth, data });
        }
        if v.four(23) && r.flag()? {
            return Err("it is a virtual texture, which Railshot can't read yet. Turn off \"Virtual Texture Streaming\" for it in Unreal and package the game again".into());
        }
        if sizes.is_empty() {
            return Err("the picture is empty".into());
        }
        Ok(Texture {
            format,
            sizes,
            kind: s.text("CompressionSettings").unwrap_or("TC_Default").into(),
            srgb: s.yes("SRGB").unwrap_or(true),
            cube: packed >> 31 != 0,
        })
    }

    /// The picture as plain colours, in the largest size that isn't wider or higher than `most`.
    pub fn picture(&self, p: &Package, t: &Texture, most: u32) -> Result<Picture, String> {
        let mut why = "the picture isn't in the game's files".to_string();
        let fitting = t.sizes.iter().filter(|s| s.data.size > 0);
        let small = |s: &&Size| s.width.max(s.height) <= most;
        // When none is small enough, the smallest there is.
        let list: Vec<_> = if fitting.clone().any(|s| small(&s)) { fitting.filter(small).collect() } else { fitting.rev().collect() };
        for size in list {
            match self.load(p, &size.data).and_then(|d| plain(&t.format, size.width, size.height, &d)) {
                Ok(dots) => return Ok(Picture { width: size.width, height: size.height, dots }),
                Err(e) => why = e,
            }
        }
        Err(why)
    }
}

/// Bytes of a block, and the function that unpacks it.
type Block = (usize, fn(&[u8], &mut [u8], usize));

/// Turns packed colours into plain ones. Only the first picture of several.
pub fn plain(format: &str, width: u32, height: u32, data: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h) = (width as usize, height as usize);
    let n = w * h;
    let need = |bytes: usize| data.get(..bytes).ok_or("the picture is damaged");
    let light = |v: f32| -> u8 {
        let v = v.clamp(0.0, 1.0);
        ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8
    };
    let half = |b: &[u8]| crate::mesh::half(u16::from_le_bytes([b[0], b[1]]));
    let block: Block = match format {
        "PF_DXT1" => (8, bcdec_rs::bc1),
        "PF_DXT3" => (16, bcdec_rs::bc2),
        "PF_DXT5" => (16, bcdec_rs::bc3),
        "PF_BC7" => (16, bcdec_rs::bc7),
        "PF_BC4" => (8, |from, to, pitch| {
            let mut one = [0; 16];
            bcdec_rs::bc4(from, &mut one, 4, false);
            for (i, v) in one.into_iter().enumerate() {
                let at = i / 4 * pitch + i % 4 * 4;
                to[at..at + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }),
        "PF_BC5" => (16, |from, to, pitch| {
            let mut two = [0; 32];
            bcdec_rs::bc5(from, &mut two, 8, false);
            for (i, v) in two.chunks_exact(2).enumerate() {
                let at = i / 4 * pitch + i % 4 * 4;
                to[at..at + 4].copy_from_slice(&[v[0], v[1], blue(v[0], v[1]), 255]);
            }
        }),
        "PF_BC6H" => (16, |from, to, pitch| {
            let mut three = [0f32; 48];
            bcdec_rs::bc6h_float(from, &mut three, 12, false);
            for (i, v) in three.chunks_exact(3).enumerate() {
                let at = i / 4 * pitch + i % 4 * 4;
                for k in 0..3 {
                    to[at + k] = (v[k].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
                }
                to[at + 3] = 255;
            }
        }),
        "PF_B8G8R8A8" => return Ok(need(n * 4)?.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect()),
        "PF_R8G8B8A8" => return Ok(need(n * 4)?.to_vec()),
        "PF_G8" | "PF_L8" | "PF_A8" | "PF_R8" => return Ok(need(n)?.iter().flat_map(|v| [*v, *v, *v, 255]).collect()),
        "PF_R8G8" => return Ok(need(n * 2)?.chunks_exact(2).flat_map(|v| [v[0], v[1], blue(v[0], v[1]), 255]).collect()),
        "PF_G16" => return Ok(need(n * 2)?.chunks_exact(2).flat_map(|v| [v[1], v[1], v[1], 255]).collect()),
        "PF_R16F" => return Ok(need(n * 2)?.chunks_exact(2).flat_map(|v| [light(half(v)); 3].into_iter().chain([255])).collect()),
        "PF_FloatRGBA" => return Ok(need(n * 8)?.chunks_exact(8).flat_map(|v| [light(half(v)), light(half(&v[2..])), light(half(&v[4..])), (half(&v[6..]).clamp(0.0, 1.0) * 255.0) as u8]).collect()),
        other => return Err(format!("pictures of the kind {} can't be read yet", other.trim_start_matches("PF_"))),
    };
    let (bytes, unpack) = block;
    let (across, down) = (w.div_ceil(4), h.div_ceil(4));
    let data = need(across * down * bytes)?;
    let pitch = across * 16;
    let mut wide = vec![0; pitch * down * 4];
    for (i, b) in data.chunks_exact(bytes).enumerate() {
        unpack(b, &mut wide[i / across * pitch * 4 + i % across * 16..], pitch);
    }
    if across * 4 == w && down * 4 == h {
        return Ok(wide);
    }
    Ok(wide.chunks_exact(pitch).take(h).flat_map(|row| row[..w * 4].iter().copied()).collect())
}

/// The third number of a direction, when a picture of bumps only keeps two.
fn blue(x: u8, y: u8) -> u8 {
    let [x, y] = [x, y].map(|v| v as f32 / 127.5 - 1.0);
    (((1.0 - x * x - y * y).max(0.0).sqrt() * 0.5 + 0.5) * 255.0 + 0.5) as u8
}

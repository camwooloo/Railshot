//! Textures and materials, as they are in the files of the extractor.
use crate::assets::reader::{FileReader, Result};

/// The formats have the numbers of BC1 to BC7 and, for the others, those of DXGI; 110 is a cube of half floats, six faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texture {
    pub format: i32,
    pub srgb: bool,
    pub w: u32,
    pub h: u32,
    pub mips: Vec<Vec<u8>>,
}

impl Texture {
    /// Of one image of the chain.
    pub fn size(&self, mip: usize) -> (u32, u32) {
        ((self.w >> mip).max(1), (self.h >> mip).max(1))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub mode: i32,
    /// Places in the list of textures; -1: none.
    pub color: i32,
    pub normal: i32,
    pub mra: i32,
    pub tint: [f32; 3],
    pub color2: i32,
    pub normal2: i32,
    pub mra2: i32,
    pub options: i32,
    pub tint2: [f32; 3],
    pub ao: [f32; 3],
    pub power: f32,
    pub glow: f32,
    /// Map only, in the order of tools/extractor, Materials, of the original.
    pub x: [f32; 20],
}

/// Of a material outside of a map.
pub const USUAL_X: [f32; 20] = [
    1.0, 10.0, 1.0, 1.0, 1.0, 1.0, 0.6, 0.17, 1.0, 0.1, 0.75, 1.0, 1.0, 0.1, 0.75, 0.0, 1.0, 1.0,
    1.0, 0.0,
];

pub fn read_materials(l: &mut FileReader) -> Result<(Vec<Texture>, Vec<Material>)> {
    let mut textures = Vec::new();
    for _ in 0..l.count(20)? {
        let (format, srgb, w, h) = (l.int()?, l.flag()?, l.int()?, l.int()?);
        if w <= 0 || h <= 0 {
            return Err("invalid texture".into());
        }
        let mut t = Texture {
            format,
            srgb,
            w: w as u32,
            h: h as u32,
            mips: Vec::new(),
        };
        let point = match format {
            61 => 1,
            87 => 4,
            10 => 8,
            110 => 48,
            _ => 0,
        };
        for k in 0..l.count(4)? {
            let data = l.list::<u8>()?;
            if k > 31 {
                return Err("invalid texture".into());
            }
            let (w, h) = t.size(k);
            let (w, h) = (w as usize, h as usize);
            let least = if point != 0 {
                w * h * point
            } else {
                w.div_ceil(4) * h.div_ceil(4) * if matches!(format, 1 | 4) { 8 } else { 16 }
            };
            if data.len() < least {
                return Err("invalid texture".into());
            }
            t.mips.push(data);
        }
        textures.push(t);
    }
    let mut materials = Vec::new();
    for _ in 0..l.count(80)? {
        let m = Material {
            name: l.text()?,
            mode: l.int()?,
            color: l.int()?,
            normal: l.int()?,
            mra: l.int()?,
            tint: l.one()?,
            color2: l.int()?,
            normal2: l.int()?,
            mra2: l.int()?,
            options: l.int()?,
            tint2: l.one()?,
            ao: l.one()?,
            power: l.float()?,
            glow: l.float()?,
            x: USUAL_X,
        };
        for t in [m.color, m.normal, m.mra, m.color2, m.normal2, m.mra2] {
            if t < -1 || t >= textures.len() as i32 {
                return Err("invalid material".into());
            }
        }
        materials.push(m);
    }
    Ok((textures, materials))
}

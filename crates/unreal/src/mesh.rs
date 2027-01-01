//! Models: those that stand still, and those with bones.

use std::sync::Arc;

use crate::bytes::Reader;
use crate::package::{Package, name};
use crate::project::{Place, Project};
use crate::value::Value;

/// Triangles of one material.
#[derive(Clone, Debug)]
pub struct Section {
    pub material: usize,
    pub first: usize,
    pub triangles: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    /// Below zero for the first one.
    pub parent: i32,
    pub turn: [f64; 4],
    pub at: [f64; 3],
    pub scale: [f64; 3],
}

/// The shape of a model in centimetres, as Unreal has it: X ahead, Y to the right, Z up.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// The fourth number is below zero where the picture is mirrored.
    pub tangents: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    /// Empty without colours.
    pub colors: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    pub sections: Vec<Section>,
    pub materials: Vec<Option<Place>>,
    pub bones: Vec<Bone>,
    /// Bones and how strongly they pull, for each corner. The strongest first.
    pub weights: Vec<Vec<(u16, f32)>>,
}

fn strip(r: &mut Reader) -> Result<(u8, u8), String> {
    Ok((r.u8()?, r.u8()?))
}

/// A list whose entries have a fixed size, with that size in front.
fn block<'a>(r: &mut Reader<'a>) -> Result<(usize, usize, &'a [u8]), String> {
    let size = r.count(0)?;
    let n = r.count(size)?;
    Ok((size, n, r.take(size * n)?))
}
fn floats<const N: usize>(b: &[u8]) -> [f32; N] {
    std::array::from_fn(|i| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()))
}

/// Sixteen bits to a number.
pub(crate) fn half(v: u16) -> f32 {
    let (sign, power, rest) = (if v >> 15 != 0 { -1.0 } else { 1.0 }, (v >> 10 & 31) as i32, (v & 1023) as f32);
    sign * match power {
        0 => rest * 2f32.powi(-24),
        31 => 65504.0,
        _ => (1.0 + rest / 1024.0) * 2f32.powi(power - 15),
    }
}

impl Mesh {
    fn read_positions(&mut self, r: &mut Reader) -> Result<(), String> {
        r.skip(8)?;
        let (size, _, data) = block(r)?;
        if size != 12 {
            return Err(format!("corners of {size} bytes aren't known"));
        }
        self.positions = data.chunks_exact(12).map(floats).collect();
        Ok(())
    }

    fn read_corners(&mut self, r: &mut Reader) -> Result<(), String> {
        let (all, _) = strip(r)?;
        let (sets, n) = (r.count(0)?, r.count(0)?);
        let (fine_uv, fine_normal) = (r.flag()?, r.flag()?);
        if all & 2 != 0 {
            return Ok(());
        }
        let (size, count, data) = block(r)?;
        if count != n || size != if fine_normal { 16 } else { 8 } {
            return Err("the directions of the surface aren't as expected".into());
        }
        let way = |b: &[u8]| -> [f32; 4] {
            std::array::from_fn(|i| if fine_normal { i16::from_le_bytes([b[i * 2], b[i * 2 + 1]]) as f32 / 32767.0 } else { b[i] as i8 as f32 / 127.0 })
        };
        for b in data.chunks_exact(size) {
            let (x, z) = (way(&b[..size / 2]), way(&b[size / 2..]));
            self.tangents.push([x[0], x[1], x[2], z[3]]);
            self.normals.push([z[0], z[1], z[2]]);
        }
        let (size, count, data) = block(r)?;
        if size != if fine_uv { 8 } else { 4 } || (sets > 0 && count < n * sets) {
            return Err("the places on the pictures aren't as expected".into());
        }
        if sets > 0 {
            self.uvs = data.chunks_exact(size * sets).take(n).map(|b| {
                if fine_uv { floats(b) } else { [0, 2].map(|i| half(u16::from_le_bytes([b[i], b[i + 1]]))) }
            }).collect();
        }
        Ok(())
    }

    fn read_colors(&mut self, r: &mut Reader) -> Result<(), String> {
        let (all, _) = strip(r)?;
        let (_, n) = (r.i32()?, r.count(0)?);
        if all & 2 == 0 && n > 0 {
            let (size, _, data) = block(r)?;
            if size != 4 {
                return Err("the colours of the corners aren't as expected".into());
            }
            self.colors = data.chunks_exact(4).map(|c| [c[2], c[1], c[0], c[3]]).collect();
        }
        Ok(())
    }

    fn read_static(&mut self, r: &mut Reader, expand: bool) -> Result<(), String> {
        strip(r)?;
        self.read_positions(r)?;
        self.read_corners(r)?;
        self.read_colors(r)?;
        let wide = r.flag()?;
        let (_, _, data) = block(r)?;
        if expand {
            r.skip(4)?;
        }
        self.indices = numbers(data, wide);
        Ok(())
    }

    fn check(&self) -> Result<(), String> {
        let n = self.positions.len();
        if n == 0 || self.indices.is_empty() {
            return Err("its shape isn't in the game's files".into());
        }
        if self.indices.iter().any(|i| *i as usize >= n) || self.normals.len() != n {
            return Err("its shape is damaged".into());
        }
        if self.sections.iter().any(|s| s.triangles.checked_mul(3).and_then(|t| t.checked_add(s.first)).is_none_or(|e| e > self.indices.len())) {
            return Err("its materials are damaged".into());
        }
        Ok(())
    }
}

fn numbers(data: &[u8], wide: bool) -> Vec<u32> {
    if wide {
        data.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect()
    } else {
        data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32).collect()
    }
}

impl Project {
    fn object_place(&mut self, p: &Arc<Package>, index: i32) -> Option<Place> {
        self.locate(p, index).map(|f| Self::place(&f))
    }

    /// A model without bones, in its most detailed version that the game has. Of models with Nanite that is the simpler one beside it.
    pub fn static_mesh(&mut self, p: &Arc<Package>, at: usize) -> Result<Mesh, String> {
        let (settings, start) = self.read(p, at)?;
        let v = self.version;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        let r = &mut r;
        let mut mesh = Mesh::default();
        for m in settings.list("StaticMaterials") {
            let index = if let Value::Struct(s) = m { s.object("MaterialInterface").unwrap_or(0) } else { 0 };
            mesh.materials.push(self.object_place(p, index));
        }
        let (all, _) = strip(r)?;
        if !r.flag()? {
            return Err("the model isn't from a packaged game".into());
        }
        r.skip(4 + 4)?;
        if all & 1 == 0 {
            return Err("the model still has its data for the editor".into());
        }
        r.skip(16)?;
        let n = r.count(4)?;
        r.skip(n * 4)?;
        let levels = r.count(0)?;
        let mut why = "its shape isn't in the game's files".to_string();
        for _ in 0..levels.min(16) {
            let (all, class) = strip(r)?;
            mesh.sections.clear();
            for _ in 0..r.count(20)? {
                let material = r.i32()?.max(0) as usize;
                let (first, triangles) = (r.count(0)?, r.count(0)?);
                r.skip(8 + 4 + 4)?;
                r.skip(4 * (v.four(25) as usize + v.four(26) as usize + v.five(1) as usize))?;
                mesh.sections.push(Section { material, first, triangles });
            }
            if v.five(6) {
                r.skip(56)?;
            }
            r.skip(4)?;
            if !v.four(23) {
                if all & 2 == 0 && class & 2 == 0 {
                    mesh.read_static(r, false)?;
                    break;
                }
                continue;
            }
            let (gone, inline) = (r.flag()?, r.flag()?);
            if all & 2 != 0 || gone {
                continue;
            }
            if v.five(5) {
                r.skip(4)?;
            }
            if inline {
                mesh.read_static(r, v.four(25))?;
                break;
            }
            let data = self.bulk(p, r).unwrap_or_else(|e| {
                why = e;
                vec![]
            });
            if !data.is_empty() {
                mesh.read_static(&mut Reader::new(&data), v.four(25))?;
                break;
            }
            // What lies apart is described here once more.
            r.skip(8 + 72 + if v.five(0) { 0 } else { 8 } + if v.five(6) { 24 } else { 0 } + 12)?;
        }
        if mesh.positions.is_empty() {
            return Err(why);
        }
        mesh.check()?;
        Ok(mesh)
    }

    /// A model with bones, such as a character.
    pub fn skeletal_mesh(&mut self, p: &Arc<Package>, at: usize) -> Result<Mesh, String> {
        let (settings, start) = self.read(p, at)?;
        let v = self.version;
        let exact = p.files.1 >= 1004;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        let r = &mut r;
        let mut mesh = Mesh::default();
        let colored = settings.yes("bHasVertexColors").unwrap_or(false);
        let (all, _) = strip(r)?;
        r.skip(if exact { 56 } else { 28 })?;
        for _ in 0..r.count(20)? {
            let material = r.i32()?;
            name(&p.names, r)?;
            if r.flag()? {
                name(&p.names, r)?;
            }
            r.skip(24)?;
            if v.five(6) {
                r.skip(4)?;
            }
            mesh.materials.push(self.object_place(p, material));
        }
        mesh.bones = bones(p, r, exact)?;
        if all & 1 == 0 {
            return Err("the model still has its data for the editor".into());
        }
        if !r.flag()? {
            return Err("the model isn't from a packaged game".into());
        }
        if !v.four(24) {
            return Err("models with bones can be read from Unreal 4.24 on".into());
        }
        let levels = r.count(0)?;
        let mut why = "its shape isn't in the game's files".to_string();
        for _ in 0..levels.min(16) {
            let (all, _) = strip(r)?;
            let (gone, inline) = (r.flag()?, r.flag()?);
            let n = r.count(2)?;
            r.skip(n * 2)?;
            if all & 2 != 0 || gone {
                continue;
            }
            mesh.sections.clear();
            let mut maps = vec![];
            for _ in 0..r.count(40)? {
                let (_, class) = strip(r)?;
                let material = r.i16()?.max(0) as usize;
                let (first, triangles) = (r.count(0)?, r.count(0)?);
                r.skip(4 + v.four(26) as usize + 4 + if v.five(0) { 4 } else { 0 })?;
                let from = r.u32()? as usize;
                let cloths = if v.five(0) { r.count(4)? } else { 1 };
                for _ in 0..cloths {
                    let n = r.count(64)?;
                    r.skip(n * 64)?;
                }
                let n = r.count(2)?;
                let map: Vec<u16> = r.take(n * 2)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
                let corners = r.count(0)?;
                r.skip(4 + 2 + 20)?;
                if class & 1 == 0 {
                    for each in [4, 8] {
                        let n = r.count(each)?;
                        r.skip(n * each)?;
                    }
                }
                let off = r.flag()?;
                maps.push((from, corners, map));
                mesh.sections.push(Section { material, first, triangles: if off { 0 } else { triangles } });
            }
            let n = r.count(2)?;
            r.skip(n * 2 + 4)?;
            let data;
            let mut apart;
            let r = if inline && !v.five(8) {
                &mut *r
            } else {
                data = self.bulk(p, r).unwrap_or_else(|e| {
                    why = e;
                    vec![]
                });
                if data.is_empty() {
                    // Simpler versions follow, but where they start depends on what is missing here.
                    break;
                }
                apart = Reader::new(&data);
                &mut apart
            };
            strip(r)?;
            let size = r.u8()?;
            let (_, _, data) = block(r)?;
            mesh.indices = numbers(data, size == 4);
            mesh.read_positions(r)?;
            mesh.read_corners(r)?;
            mesh.weights = weights(r, v.four(25), v.five(2))?;
            if mesh.weights.len() != mesh.positions.len() {
                return Err("its bones are damaged".into());
            }
            for (from, n, map) in maps {
                for w in mesh.weights.iter_mut().skip(from).take(n).flatten() {
                    w.0 = *map.get(w.0 as usize).ok_or("its bones are damaged")?;
                }
            }
            if mesh.weights.iter().flatten().any(|w| w.0 as usize >= mesh.bones.len()) {
                return Err("its bones are damaged".into());
            }
            if colored {
                mesh.read_colors(r)?;
            }
            break;
        }
        if mesh.positions.is_empty() {
            return Err(why);
        }
        mesh.check()?;
        Ok(mesh)
    }
}

/// The bones of a model or of a skeleton.
pub(crate) fn bones(p: &Package, r: &mut Reader, exact: bool) -> Result<Vec<Bone>, String> {
    let mut all = vec![];
    for _ in 0..r.count(12)? {
        all.push(Bone { name: name(&p.names, r)?, parent: r.i32()?, turn: [0.0, 0.0, 0.0, 1.0], at: [0.0; 3], scale: [1.0; 3] });
    }
    let n = r.count(40)?;
    for i in 0..n {
        let mut ten = [0.0; 10];
        for v in &mut ten {
            *v = if exact { r.f64()? } else { r.f32()? as f64 };
        }
        if let Some(b) = all.get_mut(i) {
            b.turn.copy_from_slice(&ten[..4]);
            b.at.copy_from_slice(&ten[4..7]);
            b.scale.copy_from_slice(&ten[7..]);
        }
    }
    if n != all.len() || all.iter().enumerate().any(|(i, b)| b.parent >= i as i32) {
        return Err("its bones are damaged".into());
    }
    let n = r.count(12)?;
    r.skip(n * 12)?;
    Ok(all)
}

fn weights(r: &mut Reader, wide_bones: bool, wide_weights: bool) -> Result<Vec<Vec<(u16, f32)>>, String> {
    let (all, _) = strip(r)?;
    let varies = r.flag()?;
    let (most, _, corners) = (r.count(0)?, r.u32()?, r.count(0)?);
    let wide_bones = wide_bones && r.flag()?;
    let wide_weights = wide_weights && r.flag()?;
    let data = if all & 2 == 0 { block(r)?.2 } else { &[] };
    let (all, _) = strip(r)?;
    r.skip(4)?;
    let places = if all & 2 == 0 { block(r)?.2 } else { &[] };
    if data.is_empty() || corners > data.len() {
        return Err("its bones aren't in the game's files".into());
    }
    let (a, b) = (1 + wide_bones as usize, 1 + wide_weights as usize);
    let usual = if most > 4 { most.max(8) } else { 4 };
    let mut out = Vec::with_capacity(corners);
    for i in 0..corners {
        let (at, n) = if varies {
            let v = places.get(i * 4..i * 4 + 4).ok_or("its bones are damaged")?;
            let v = u32::from_le_bytes(v.try_into().unwrap());
            ((v >> 8) as usize, (v & 255) as usize)
        } else {
            (i * usual * (a + b), usual)
        };
        let part = data.get(at..at + n * (a + b)).ok_or("its bones are damaged")?;
        let number = |from: usize, wide: bool, k: usize| if wide { u16::from_le_bytes([part[from + k * 2], part[from + k * 2 + 1]]) } else { part[from + k] as u16 };
        let mut own: Vec<(u16, f32)> = (0..n).map(|k| (number(0, wide_bones, k), number(n * a, wide_weights, k) as f32)).filter(|w| w.1 > 0.0).collect();
        let sum: f32 = own.iter().map(|w| w.1).sum();
        own.iter_mut().for_each(|w| w.1 /= sum);
        own.sort_by(|a, b| b.1.total_cmp(&a.1));
        if own.is_empty() {
            own.push((0, 1.0));
        }
        out.push(own);
    }
    Ok(out)
}

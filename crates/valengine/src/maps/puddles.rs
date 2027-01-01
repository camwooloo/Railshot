//! Where there is a puddle over the ground of a map, only for the sound of the steps.
use crate::assets::materials::Texture;
use crate::maps::file::MapFile;
use crate::math::*;
use crate::physics::collision::{Blocks, World};
use crate::skeleton::transform_point;

/// As the game numbers its surfaces.
const WATER: u8 = 4;
/// Opacity from which there is water, and not its faded border.
const SEEN: f32 = 0.5;
/// Side of the pieces a puddle is cut into.
const FINEST: f32 = 10.0;

/// The opacity of a texture, from 0 to 1; one that has none, or whose format is not read here, is all opaque.
#[derive(Default)]
struct Opacity<'a> {
    data: Option<&'a [u8]>,
    w: usize,
    h: usize,
    blocks: bool,
}

impl<'a> Opacity<'a> {
    fn new(t: Option<&'a Texture>) -> Self {
        let Some(t) = t.filter(|t| t.format == 3 || t.format == 87) else {
            return Self::default();
        };
        // a small image is enough
        let mut k = 0;
        while k + 1 < t.mips.len() && t.w.max(t.h) >> k > 256 {
            k += 1;
        }
        let (w, h) = t.size(k);
        let (w, h) = (w as usize, h as usize);
        let blocks = t.format == 3;
        let needed = if blocks {
            w.div_ceil(4) * h.div_ceil(4) * 16
        } else {
            w * h * 4
        };
        Self {
            data: t.mips.get(k).filter(|m| m.len() >= needed).map(|m| &m[..]),
            w,
            h,
            blocks,
        }
    }

    fn at(&self, u: f32, v: f32) -> f32 {
        let Some(data) = self.data else { return 1.0 };
        let x = (((u - u.floor()) * self.w as f32) as usize).min(self.w - 1);
        let y = (((v - v.floor()) * self.h as f32) as usize).min(self.h - 1);
        if !self.blocks {
            return f32::from(data[(y * self.w + x) * 4 + 3]) / 255.0;
        }
        // DXT5: two values and 16 numbers of 3 bits, which pick one of the 8 values between them
        let b = &data[(y / 4 * self.w.div_ceil(4) + x / 4) * 16..];
        let bits = (0..6).fold(0u64, |bits, i| bits | u64::from(b[2 + i]) << (8 * i));
        let pick = (bits >> (3 * (y % 4 * 4 + x % 4)) & 7) as i32;
        let (a, c) = (i32::from(b[0]), i32::from(b[1]));
        match pick {
            0 => a as f32 / 255.0,
            1 => c as f32 / 255.0,
            _ if a > c => ((8 - pick) * a + (pick - 1) * c) as f32 / (7 * 255) as f32,
            6 => 0.0,
            7 => 1.0,
            _ => ((6 - pick) * a + (pick - 1) * c) as f32 / (5 * 255) as f32,
        }
    }
}

#[derive(Clone, Copy)]
struct Corner {
    p: Vec3,
    u: f32,
    v: f32,
}

fn between(a: Corner, b: Corner, t: f32) -> Corner {
    Corner {
        p: a.p + (b.p - a.p) * t,
        u: a.u + (b.u - a.u) * t,
        v: a.v + (b.v - a.v) * t,
    }
}

/// Cuts the triangle into small ones and keeps those where the water is seen.
fn add_seen(r: &mut World, c: [Corner; 3], opacity: &Opacity, strength: f32) {
    let longest = (0..3)
        .map(|i| {
            let d = c[(i + 1) % 3].p - c[i].p;
            dot(d, d).sqrt()
        })
        .fold(0.0, f32::max);
    let n = ((longest / FINEST).ceil() as i32).clamp(1, 200);
    // row i goes from side 0-1 to side 0-2 and has i + 1 corners
    let corner = |i: i32, k: i32| {
        let t = i as f32 / n as f32;
        let across = if i != 0 { k as f32 / i as f32 } else { 0.0 };
        between(between(c[0], c[1], t), between(c[0], c[2], t), across)
    };
    let mut add = |a: Corner, b: Corner, d: Corner| {
        let (u, v) = ((a.u + b.u + d.u) / 3.0, (a.v + b.v + d.v) / 3.0);
        if opacity.at(u, v) * strength >= SEEN {
            r.add_triangle(a.p, b.p, d.p, Blocks::Everything, i32::from(WATER), -1);
        }
    };
    for i in 0..n {
        for k in 0..=i {
            add(corner(i, k), corner(i + 1, k), corner(i + 1, k + 1));
            if k < i {
                add(corner(i, k), corner(i + 1, k + 1), corner(i, k + 1));
            }
        }
    }
}

/// Only the pieces of water the game puts over the ground, and only where their image shows water: each is a rectangle, clear outside
/// the drawing. The rest of the ground sounds like what the files say it is, even where water is painted on it.
pub fn find_puddles(map: &MapFile) -> World {
    let mut r = World::default();
    for p in &map.pieces {
        let mesh = &map.meshes[p.mesh];
        for s in &mesh.sections {
            let k = s.material as usize;
            if s.material < 0 || p.surfaces.get(k) != Some(&WATER) {
                continue;
            }
            let Some(m) = p
                .materials
                .get(k)
                .map(|m| &map.materials[*m as usize])
                .filter(|m| m.mode == 3)
            else {
                continue;
            };
            let opacity = Opacity::new(usize::try_from(m.color).ok().map(|c| &map.textures[c]));
            let all = &mesh.indices[s.start as usize..][..s.total as usize];
            for t in all.as_chunks::<3>().0 {
                let corners = t.map(|i| {
                    let v = &mesh.vertices[i as usize];
                    Corner {
                        p: transform_point(v.p, &p.m),
                        u: v.uv[0],
                        v: v.uv[1],
                    }
                });
                add_seen(&mut r, corners, &opacity, m.x[0]);
            }
        }
    }
    r.prepare();
    r
}

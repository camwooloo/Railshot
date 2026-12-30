//! Simpler versions of detailed shapes, for when they are far away.
//! They only leave corners out, so they need no more than another list of triangles, and figures can use them in any pose.

use crate::assets::WORN;
use crate::mesh::Mesh;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::HashMap;
use std::ops::Range;

/// The full shape and the simpler ones.
pub const LEVELS: usize = 4;
/// How far each version may be off, as a part of the size.
const OFF: [f32; LEVELS - 1] = [0.002, 0.008, 0.035];
/// Shapes with fewer triangles than this are quick to draw as they are.
const WORTH: usize = 200;

/// Whether paint wears off here. Parts with pictures use the same bit for something else.
fn worn(part: u32) -> bool {
    part >> 30 == 2 && part & WORN != 0
}
fn color(part: u32) -> u32 {
    if worn(part) { part & !WORN } else { part }
}

/// The simpler versions of one mesh.
#[derive(Clone, Default)]
pub struct Simpler {
    /// How far each may be off, in the measure of the mesh. It never gets smaller.
    off: Vec<f32>,
    /// The triangles of each, for every stretch of the mesh.
    lists: Vec<Vec<Vec<u32>>>,
}

/// Where to find the versions of one mesh.
#[derive(Clone)]
pub struct Levels {
    off: [f32; LEVELS - 1],
    /// Triangles of every version, for every stretch of the mesh.
    parts: Vec<[Range<u32>; LEVELS]>,
}

impl Levels {
    /// Add the simpler versions of `mesh` to the list of all triangles. `parts` are its stretches in that list, and it starts at `start`.
    pub fn new(mesh: &Mesh, start: u32, parts: &[Range<u32>], all: &mut Vec<u32>) -> Self {
        let simpler = mesh.simpler.get_or_init(|| Simpler::of(mesh, &parts.iter().map(|p| p.start - start..p.end - start).collect::<Vec<_>>()));
        let mut off = [f32::INFINITY; LEVELS - 1];
        let mut out: Vec<[Range<u32>; LEVELS]> = parts.iter().map(|p| std::array::from_fn(|_| p.clone())).collect();
        for (n, (lists, error)) in simpler.lists.iter().zip(&simpler.off).enumerate() {
            if lists.len() != parts.len() {
                break;
            }
            off[n] = *error;
            for (part, list) in out.iter_mut().zip(lists) {
                let from = all.len() as u32;
                all.extend(list);
                part[n + 1] = from..all.len() as u32;
            }
        }
        Self { off, parts: out }
    }
    pub fn part(&self, part: usize, level: usize) -> Range<u32> {
        self.parts[part][level].clone()
    }
    pub fn off(&self) -> [f32; LEVELS - 1] {
        self.off
    }
}

/// The simplest version that isn't off by more than `allowed`.
pub fn pick(off: &[f32; LEVELS - 1], allowed: f32) -> usize {
    off.iter().take_while(|o| **o <= allowed).count()
}

/// Work out the simpler versions and the solid places of many meshes at once.
pub fn prepare(meshes: &[(&Mesh, Vec<Range<u32>>)]) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(1, meshes.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| while let Some((mesh, parts)) = meshes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                mesh.simpler.get_or_init(|| Simpler::of(mesh, parts));
                mesh.solid.get_or_init(|| crate::solid::blocks(mesh));
            });
        }
    });
}

impl Simpler {
    fn of(mesh: &Mesh, parts: &[Range<u32>]) -> Self {
        let mut out = Self::default();
        let count: usize = parts.iter().map(|p| p.len() / 3).sum();
        let bytes: &[u8] = bytemuck::cast_slice(&mesh.vertices);
        let Some(points) = VertexDataAdapter::new(bytes, size_of::<crate::mesh::Vertex>(), 0).ok().filter(|_| count >= WORTH) else { return out };
        // Corners in one place that differ in colour, or in where they are on a picture, have to stay apart.
        let mut first: HashMap<[u32; 3], usize> = HashMap::with_capacity(mesh.vertices.len());
        let mut keep = vec![SimplifyVertex::None; mesh.vertices.len()];
        for (i, v) in mesh.vertices.iter().enumerate() {
            let j = *first.entry(v.pos.map(|p| (p + 0.0).to_bits())).or_insert(i);
            let w = &mesh.vertices[j];
            if color(v.part) != color(w.part) || !mesh.groups.is_empty() && v.uv != w.uv {
                keep[i] = SimplifyVertex::Protect;
                keep[j] = SimplifyVertex::Protect;
            }
        }
        let normals: Vec<f32> = mesh.vertices.iter().flat_map(|v| v.normal).collect();
        let size = mesh.vertices.iter().fold(0.0f32, |a, v| v.pos.iter().fold(a, |a, p| a.max(p.abs())));
        // How much the way a surface faces counts.
        let weight = [0.02; 3];
        let options = SimplifyOptions::Sparse | SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive | SimplifyOptions::Prune;
        let mut before = count;
        for limit in OFF {
            let mut off = out.off.last().copied().unwrap_or(0.0);
            let lists: Vec<Vec<u32>> = parts.iter().map(|p| {
                let whole = &mesh.indices[p.start as usize..p.end as usize];
                let mut error = 0.0;
                let list = meshopt::simplify_with_attributes_and_locks(whole, &points, &normals, &weight, 12, &keep, 0, size * limit, options, Some(&mut error));
                off = off.max(error);
                let mut list = meshopt::optimize_vertex_cache(&list, mesh.vertices.len());
                // The first corner decides whether paint is worn off, and that has to stay on the edges.
                for t in list.chunks_exact_mut(3) {
                    let turn = t.iter().position(|i| !worn(mesh.vertices[*i as usize].part)).unwrap_or(0);
                    t.rotate_left(turn);
                }
                list
            }).collect();
            let now = lists.iter().map(|l| l.len() / 3).sum();
            // Not worth another list.
            if now * 4 > before * 3 {
                continue;
            }
            before = now;
            out.off.push(off);
            out.lists.push(lists);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Shape;

    #[test]
    fn simpler_versions_stay_close() {
        let ball = Mesh::of(Shape::Sphere);
        let whole = 0..ball.indices.len() as u32;
        // As if another mesh came before it.
        let mut all = vec![7; 10];
        all.extend(&ball.indices);
        let parts = [10..10 + whole.end];
        let levels = Levels::new(&ball, 10, &parts, &mut all);
        assert_eq!(levels.part(0, 0), parts[0]);
        let mut last = whole.len();
        let mut steps = 0;
        for (n, off) in levels.off().into_iter().enumerate().filter(|(_, o)| o.is_finite()) {
            let list = &all[levels.part(0, n + 1).start as usize..levels.part(0, n + 1).end as usize];
            assert!(list.len() < last && list.len() % 3 == 0 && !list.is_empty());
            last = list.len();
            steps += 1;
            // The middle of every triangle is no further inside than it says.
            for t in list.chunks(3) {
                let middle = t.iter().map(|i| glam::Vec3::from(ball.vertices[*i as usize].pos)).sum::<glam::Vec3>() / 3.0;
                assert!((middle.length() - 0.5).abs() < off * 2.5 + 0.002, "{} {off}", middle.length());
            }
        }
        assert!(steps >= 2, "{:?}", levels.off());
        assert_eq!(pick(&levels.off(), 0.0), 0);
        assert_eq!(pick(&levels.off(), 1e9), steps);
    }

    #[test]
    fn colours_stay_apart() {
        // A fine sheet, one half in another colour.
        let mut m = Mesh::default();
        for y in 0..=20u32 { for x in 0..=20u32 {
            for side in 0..2 {
                m.vertices.push(crate::mesh::Vertex { pos: [x as f32 / 20.0, 0.0, y as f32 / 20.0], normal: [0.0, 1.0, 0.0], tangent: [1.0, 0.0, 0.0], uv: [0.0; 2], part: 1 + side });
            }
        }}
        for y in 0..20 { for x in 0..20 {
            let side = (x >= 10) as u32;
            let at = |x: u32, y: u32| (y * 21 + x) * 2 + side;
            m.indices.extend([at(x, y), at(x, y + 1), at(x + 1, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)]);
        }}
        let mut all = m.indices.clone();
        let levels = Levels::new(&m, 0, std::slice::from_ref(&(0..all.len() as u32)), &mut all);
        assert!(levels.off()[0].is_finite());
        for n in 1..LEVELS {
            for t in all[levels.part(0, n).start as usize..levels.part(0, n).end as usize].chunks(3) {
                let v = t.iter().map(|i| &m.vertices[*i as usize]).collect::<Vec<_>>();
                let right = v[0].part == 2;
                assert!(v.iter().all(|v| (v.part == 2) == right && if right { v.pos[0] >= 0.5 } else { v.pos[0] <= 0.5 }));
            }
        }
    }
}

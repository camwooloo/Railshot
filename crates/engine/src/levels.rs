//! Simpler versions of detailed shapes, for when they are far away.
//! They only leave corners out, so they need no more than another list of triangles, and figures can use them in any pose.
//! Very detailed shapes are cut into pieces first, so that only what is in view has to be drawn, each piece as simple as it can be.

use crate::assets::WORN;
use crate::mesh::Mesh;
use glam::Vec3;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::HashMap;
use std::ops::Range;

/// The full shape and the simpler ones.
pub const LEVELS: usize = 4;
/// How far each version may be off, as a part of the size.
const OFF: [f32; LEVELS - 1] = [0.002, 0.008, 0.035];
/// Shapes with fewer triangles than this are quick to draw as they are.
const WORTH: usize = 200;
/// Shapes with more triangles than this are cut into pieces. For smaller ones it isn't worth it: seams can't be simplified.
const LARGE: usize = 60_000;
/// No piece has more triangles than this.
const PIECE: usize = 12_000;

/// Whether paint wears off here. Parts with pictures use the same bit for something else.
fn worn(part: u32) -> bool {
    part >> 30 == 2 && part & WORN != 0
}
fn color(part: u32) -> u32 {
    if worn(part) { part & !WORN } else { part }
}

/// The pieces of one mesh. Usually there is only one.
#[derive(Clone, Default)]
pub struct Simpler(Vec<Cut>);

#[derive(Clone, Default)]
struct Cut {
    /// Middle, and how far it reaches from there. None for all of a mesh.
    place: Option<(Vec3, Vec3)>,
    /// The full triangles of a piece, for every stretch of the mesh.
    whole: Vec<Vec<u32>>,
    /// How far each may be off, in the measure of the mesh. It never gets smaller.
    off: Vec<f32>,
    /// The triangles of each, for every stretch of the mesh.
    lists: Vec<Vec<Vec<u32>>>,
}

/// Where to find the versions of one mesh.
#[derive(Clone)]
pub struct Levels(pub Vec<Piece>);

#[derive(Clone)]
pub struct Piece {
    pub place: Option<(Vec3, Vec3)>,
    pub off: [f32; LEVELS - 1],
    /// Triangles of every version, for every stretch of the mesh.
    pub parts: Vec<[Range<u32>; LEVELS]>,
}

impl Levels {
    /// Add the simpler versions of `mesh` to the list of all triangles, and sort its own by piece.
    /// `parts` are its stretches in that list, and it starts at `start`. Figures stay `whole`, because their pieces move.
    pub fn new(
        mesh: &Mesh,
        start: u32,
        parts: &[Range<u32>],
        whole: bool,
        all: &mut Vec<u32>,
    ) -> Self {
        let simpler = mesh.simpler.get_or_init(|| {
            Simpler::of(
                mesh,
                &parts
                    .iter()
                    .map(|p| p.start - start..p.end - start)
                    .collect::<Vec<_>>(),
                whole,
            )
        });
        let mut next: Vec<u32> = parts.iter().map(|p| p.start).collect();
        Self(
            simpler
                .0
                .iter()
                .map(|cut| {
                    let mut out: Vec<[Range<u32>; LEVELS]> = parts
                        .iter()
                        .map(|p| std::array::from_fn(|_| p.clone()))
                        .collect();
                    for ((part, list), next) in out.iter_mut().zip(&cut.whole).zip(&mut next) {
                        let to = *next + list.len() as u32;
                        all[*next as usize..to as usize].copy_from_slice(list);
                        part.fill(*next..to);
                        *next = to;
                    }
                    let mut off = [f32::INFINITY; LEVELS - 1];
                    for (n, (lists, error)) in cut.lists.iter().zip(&cut.off).enumerate() {
                        off[n] = *error;
                        for (part, list) in out.iter_mut().zip(lists) {
                            let from = all.len() as u32;
                            all.extend(list);
                            part[n + 1] = from..all.len() as u32;
                        }
                    }
                    Piece {
                        place: cut.place,
                        off,
                        parts: out,
                    }
                })
                .collect(),
        )
    }
}

/// The simplest version that isn't off by more than `allowed`.
pub fn pick(off: &[f32; LEVELS - 1], allowed: f32) -> usize {
    off.iter().take_while(|o| **o <= allowed).count()
}

/// Work out the simpler versions and the solid places of many meshes at once.
pub fn prepare(meshes: &[(&Mesh, Vec<Range<u32>>, bool)]) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get() / 2)
        .clamp(1, meshes.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some((mesh, parts, whole)) =
                    meshes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    mesh.simpler
                        .get_or_init(|| Simpler::of(mesh, parts, *whole));
                    mesh.solid.get_or_init(|| crate::solid::blocks(mesh));
                }
            });
        }
    });
}

impl Simpler {
    fn of(mesh: &Mesh, parts: &[Range<u32>], whole: bool) -> Self {
        let count: usize = parts.iter().map(|p| p.len() / 3).sum();
        let bytes: &[u8] = bytemuck::cast_slice(&mesh.vertices);
        let Some(points) = VertexDataAdapter::new(bytes, size_of::<crate::mesh::Vertex>(), 0)
            .ok()
            .filter(|_| count >= WORTH)
        else {
            return Self(vec![Cut::default()]);
        };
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
        let size = mesh
            .vertices
            .iter()
            .fold(0.0f32, |a, v| v.pos.iter().fold(a, |a, p| a.max(p.abs())));
        // How much the way a surface faces counts.
        let weight = [0.02; 3];
        let options = SimplifyOptions::Sparse
            | SimplifyOptions::ErrorAbsolute
            | SimplifyOptions::Permissive
            | SimplifyOptions::Prune;
        let simplify = |full: Vec<&[u32]>, size: f32, options: SimplifyOptions| {
            let mut out = Cut::default();
            let mut before = full.iter().map(|l| l.len() / 3).sum::<usize>();
            for limit in OFF {
                let mut off = out.off.last().copied().unwrap_or(0.0);
                let lists: Vec<Vec<u32>> = full
                    .iter()
                    .map(|full| {
                        let mut error = 0.0;
                        let list = meshopt::simplify_with_attributes_and_locks(
                            full,
                            &points,
                            &normals,
                            &weight,
                            12,
                            &keep,
                            0,
                            size * limit,
                            options,
                            Some(&mut error),
                        );
                        off = off.max(error);
                        let mut list = meshopt::optimize_vertex_cache(&list, mesh.vertices.len());
                        // The first corner decides whether paint is worn off, and that has to stay on the edges.
                        for t in list.chunks_exact_mut(3) {
                            let turn = t
                                .iter()
                                .position(|i| !worn(mesh.vertices[*i as usize].part))
                                .unwrap_or(0);
                            t.rotate_left(turn);
                        }
                        list
                    })
                    .collect();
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
        };
        if whole || count <= LARGE {
            return Self(vec![simplify(
                parts
                    .iter()
                    .map(|p| &mesh.indices[p.start as usize..p.end as usize])
                    .collect(),
                size,
                options,
            )]);
        }
        // Every triangle, with the stretch it belongs to and its middle.
        let at = |i: u32| Vec3::from(mesh.vertices[i as usize].pos);
        let mut all: Vec<(usize, [u32; 3], Vec3)> = parts
            .iter()
            .enumerate()
            .flat_map(|(n, p)| {
                mesh.indices[p.start as usize..p.end as usize]
                    .chunks_exact(3)
                    .map(move |t| {
                        (
                            n,
                            [t[0], t[1], t[2]],
                            (at(t[0]) + at(t[1]) + at(t[2])) / 3.0,
                        )
                    })
            })
            .collect();
        let mut cuts = vec![];
        divide(&mut all, &mut |piece| {
            let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
            let mut full = vec![vec![]; parts.len()];
            for (n, t, _) in piece {
                full[*n].extend(t);
                for i in t {
                    (low, high) = (low.min(at(*i)), high.max(at(*i)));
                }
            }
            // The rims stay as they are, so that neighbours fit together however simple they are.
            let mut cut = simplify(
                full.iter().map(|f| &f[..]).collect(),
                (high - low).max_element(),
                options | SimplifyOptions::LockBorder,
            );
            (cut.place, cut.whole) = (Some(((low + high) * 0.5, (high - low) * 0.5)), full);
            cuts.push(cut);
        });
        Self(cuts)
    }
}

/// Fewer triangles for a surface made on a net, off by no more than `off`. Where paints meet or edges are sharp, both sides stay together.
pub fn thin(faces: &[([Vec3; 3], [Vec3; 3], u32)], off: f32) -> Vec<([Vec3; 3], [Vec3; 3], u32)> {
    let mut found: HashMap<[i32; 7], u32> = HashMap::new();
    let (mut spots, mut list): (Vec<(Vec3, Vec3, u32)>, Vec<u32>) = (vec![], vec![]);
    for (p, n, paint) in faces {
        for (p, n) in p.iter().zip(n) {
            let (a, b) = (
                (*p * 2000.0).round().as_ivec3(),
                (*n * 60.0).round().as_ivec3(),
            );
            list.push(
                *found
                    .entry([a.x, a.y, a.z, b.x, b.y, b.z, *paint as i32])
                    .or_insert_with(|| {
                        // Places that are the same have to be the same to the last bit.
                        spots.push((a.as_vec3() / 2000.0, *n, *paint));
                        spots.len() as u32 - 1
                    }),
            );
        }
    }
    let points: Vec<[f32; 3]> = spots.iter().map(|s| s.0.to_array()).collect();
    let normals: Vec<f32> = spots.iter().flat_map(|s| s.1.to_array()).collect();
    let Ok(points) = VertexDataAdapter::new(bytemuck::cast_slice(&points), 12, 0) else {
        return faces.to_vec();
    };
    let keep = vec![false; spots.len()];
    let list = meshopt::simplify_with_attributes_and_locks(
        &list,
        &points,
        &normals,
        &[off * 0.6; 3],
        12,
        &keep,
        0,
        off,
        SimplifyOptions::ErrorAbsolute,
        None,
    );
    list.chunks_exact(3)
        .map(|t| {
            let t = [0, 1, 2].map(|k| spots[t[k] as usize]);
            (t.map(|t| t.0), t.map(|t| t.1), t[0].2)
        })
        .collect()
}

/// Halve a list of triangles across its longest side until the pieces are small enough.
fn divide(all: &mut [(usize, [u32; 3], Vec3)], done: &mut impl FnMut(&[(usize, [u32; 3], Vec3)])) {
    if all.len() <= PIECE {
        return done(all);
    }
    let (low, high) = all
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(l, h), t| (l.min(t.2), h.max(t.2)));
    let axis = (high - low).max_position();
    let half = all.len() / 2;
    all.select_nth_unstable_by(half, |a, b| a.2[axis].total_cmp(&b.2[axis]));
    let (a, b) = all.split_at_mut(half);
    divide(a, done);
    divide(b, done);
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
        let levels = Levels::new(&ball, 10, &parts, false, &mut all).0.remove(0);
        assert_eq!(levels.parts[0][0], parts[0]);
        let mut last = whole.len();
        let mut steps = 0;
        for (n, off) in levels
            .off
            .into_iter()
            .enumerate()
            .filter(|(_, o)| o.is_finite())
        {
            let list =
                &all[levels.parts[0][n + 1].start as usize..levels.parts[0][n + 1].end as usize];
            assert!(list.len() < last && list.len() % 3 == 0 && !list.is_empty());
            last = list.len();
            steps += 1;
            // The middle of every triangle is no further inside than it says.
            for t in list.chunks(3) {
                let middle = t
                    .iter()
                    .map(|i| glam::Vec3::from(ball.vertices[*i as usize].pos))
                    .sum::<glam::Vec3>()
                    / 3.0;
                assert!(
                    (middle.length() - 0.5).abs() < off * 2.5 + 0.002,
                    "{} {off}",
                    middle.length()
                );
            }
        }
        assert!(steps >= 2, "{:?}", levels.off);
        assert_eq!(pick(&levels.off, 0.0), 0);
        assert_eq!(pick(&levels.off, 1e9), steps);
    }

    /// What the pieces for shooters cost: `cargo test -p railshot triangles_of_shooters -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn triangles_of_shooters() {
        let names = crate::kit::all()
            .filter(|b| b.theme == "tactical")
            .map(|b| b.name.to_string());
        for name in names.chain(
            crate::arms::ALL
                .iter()
                .map(|a| format!("arms/{}/1", a.name)),
        ) {
            let m = if name.starts_with("arms") {
                crate::arms::make(&name, std::path::Path::new("none"))
            } else {
                crate::kit::make(&crate::kit::model_name(&name, 1))
            }
            .unwrap();
            let whole = 0..m.mesh.indices.len() as u32;
            let s = Simpler::of(&m.mesh, std::slice::from_ref(&whole), false);
            let list: Vec<String> =
                s.0.iter()
                    .flat_map(|c| {
                        c.lists
                            .iter()
                            .zip(&c.off)
                            .map(|(l, o)| format!("{} ({:.1} cm)", l[0].len() / 3, o * 100.0))
                    })
                    .collect();
            println!(
                "{name:28} {:6} triangles, simpler: {}",
                whole.end / 3,
                list.join(", ")
            );
        }
    }

    #[test]
    fn colours_stay_apart() {
        // A fine sheet, one half in another colour.
        let mut m = Mesh::default();
        for y in 0..=20u32 {
            for x in 0..=20u32 {
                for side in 0..2 {
                    m.vertices.push(crate::mesh::Vertex {
                        pos: [x as f32 / 20.0, 0.0, y as f32 / 20.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0],
                        uv: [0.0; 2],
                        part: 1 + side,
                    });
                }
            }
        }
        for y in 0..20 {
            for x in 0..20 {
                let side = (x >= 10) as u32;
                let at = |x: u32, y: u32| (y * 21 + x) * 2 + side;
                m.indices.extend([
                    at(x, y),
                    at(x, y + 1),
                    at(x + 1, y),
                    at(x + 1, y),
                    at(x, y + 1),
                    at(x + 1, y + 1),
                ]);
            }
        }
        let mut all = m.indices.clone();
        let levels = Levels::new(
            &m,
            0,
            std::slice::from_ref(&(0..all.len() as u32)),
            false,
            &mut all,
        )
        .0
        .remove(0);
        assert!(levels.off[0].is_finite());
        for n in 1..LEVELS {
            for t in
                all[levels.parts[0][n].start as usize..levels.parts[0][n].end as usize].chunks(3)
            {
                let v = t
                    .iter()
                    .map(|i| &m.vertices[*i as usize])
                    .collect::<Vec<_>>();
                let right = v[0].part == 2;
                assert!(v.iter().all(|v| (v.part == 2) == right
                    && if right {
                        v.pos[0] >= 0.5
                    } else {
                        v.pos[0] <= 0.5
                    }));
            }
        }
    }

    #[test]
    fn large_shapes_are_cut_without_losing_anything() {
        // Hills of two colours, one stretch each.
        let mut m = Mesh::default();
        let n = 180u32;
        for y in 0..=n {
            for x in 0..=n {
                let (x, y) = (x as f32 / n as f32 - 0.5, y as f32 / n as f32 - 0.5);
                m.vertices.push(crate::mesh::Vertex {
                    pos: [x, (x * 9.0).sin() * (y * 7.0).cos() * 0.1, y],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0],
                    uv: [x, y],
                    part: 0,
                });
            }
        }
        for y in 0..n {
            for x in 0..n {
                let a = y * (n + 1) + x;
                m.indices
                    .extend([a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2]);
            }
        }
        let middle = m.indices.len() as u32 / 2;
        let parts = [0..middle, middle..m.indices.len() as u32];
        let mut all = m.indices.clone();
        let levels = Levels::new(&m, 0, &parts, false, &mut all);
        assert!(levels.0.len() >= 3);
        let sorted = |list: &[u32]| {
            let mut t: Vec<[u32; 3]> = list.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
            t.sort();
            t
        };
        for p in &parts {
            assert_eq!(
                sorted(&all[p.start as usize..p.end as usize]),
                sorted(&m.indices[p.start as usize..p.end as usize])
            );
        }
        let mut edge = 0;
        for piece in &levels.0 {
            let (at, half) = piece.place.unwrap();
            for r in piece.parts.iter().flatten() {
                for i in &all[r.start as usize..r.end as usize] {
                    assert!(
                        (Vec3::from(m.vertices[*i as usize].pos) - at)
                            .abs()
                            .cmple(half + 1e-5)
                            .all()
                    );
                }
            }
            edge += piece.off.iter().filter(|o| o.is_finite()).count();
        }
        assert!(edge > 0);
        assert_eq!(
            levels
                .0
                .iter()
                .map(|p| p.parts.iter().map(|r| r[0].len()).sum::<usize>())
                .sum::<usize>(),
            m.indices.len()
        );
        // Figures stay in one piece.
        m.simpler = Default::default();
        assert_eq!(
            Levels::new(&m, 0, &parts, true, &mut m.indices.clone())
                .0
                .len(),
            1
        );
    }
}

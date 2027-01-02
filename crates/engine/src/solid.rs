//! Boxes that fit inside a shape, where it is solid. Whatever is behind one of them can't be seen, see `hidden.rs`.
//! A box only counts when the surface around it is closed on every side, so fences, leaves and open shells give none.

use crate::mesh::Mesh;
use glam::Vec3;

/// The lowest and highest corner.
pub type Block = (Vec3, Vec3);

/// How finely the inside is looked at, and how finely each side of a box is checked for holes.
const CELLS: usize = 16;
const RAYS: usize = 48;
/// More boxes for one shape rarely hide more.
const MOST: usize = 4;

type Triangle = [Vec3; 3];

/// Up to a few boxes, the largest first.
pub fn blocks(mesh: &Mesh) -> Vec<Block> {
    let triangles: Vec<Triangle> = mesh
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices[i as usize].pos)))
        .collect();
    // Larger shapes would take long to look through, and are rarely simple walls.
    if triangles.len() < 12 || triangles.len() > 200_000 {
        return vec![];
    }
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    for p in triangles.iter().flatten() {
        (low, high) = (low.min(*p), high.max(*p));
    }
    let size = high - low;
    if size.min_element() <= 0.0 {
        return vec![];
    }
    let mut inside = inside(&triangles, low, size);
    let mut out: Vec<Block> = vec![];
    for _ in 0..MOST * 2 {
        let Some((a, b)) = largest(&inside) else {
            break;
        };
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    inside[cell(x, y, z)] = false;
                }
            }
        }
        // Between the middles of the outermost cells, and from there as far as the surface.
        let at = |c: [usize; 3]| {
            low + size * (Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) + 0.5) / CELLS as f32
        };
        let block = grow(&triangles, (at(a), at(b)), size);
        let extent = (block.1 - block.0) / size;
        let faces = [
            extent.x * extent.y,
            extent.y * extent.z,
            extent.z * extent.x,
        ];
        // Too small to hide much from any side.
        if faces.into_iter().fold(0.0, f32::max) < 0.08 || extent.min_element() <= 0.0 {
            continue;
        }
        if (0..3).all(|axis| {
            closed(&triangles, block, axis, true) && closed(&triangles, block, axis, false)
        }) {
            out.push(block);
            if out.len() == MOST {
                break;
            }
        }
    }
    let area = |b: &Block| {
        let s = b.1 - b.0;
        s.x * s.y + s.y * s.z + s.z * s.x
    };
    out.sort_by(|a, b| area(b).total_cmp(&area(a)));
    out
}

fn cell(x: usize, y: usize, z: usize) -> usize {
    (z * CELLS + y) * CELLS + x
}

/// The two other axes, in the order that keeps triangles turning the same way.
fn others(axis: usize) -> (usize, usize) {
    ((axis + 1) % 3, (axis + 2) % 3)
}

/// Where a line along `axis` meets a triangle, and 1 where it comes out of the shape, or -1 where it goes in.
fn meet(t: &Triangle, axis: usize, u: f32, v: f32) -> Option<(f32, i32)> {
    let (a, b) = others(axis);
    let p = t.map(|p| (p[a] - u, p[b] - v));
    let side = |i: usize, j: usize| p[i].0 * p[j].1 - p[i].1 * p[j].0;
    let w = [side(1, 2), side(2, 0), side(0, 1)];
    let all = w[0] + w[1] + w[2];
    let hit = w.iter().all(|w| *w >= 0.0) || w.iter().all(|w| *w <= 0.0);
    (hit && all.abs() > 1e-14).then(|| {
        (
            (0..3).map(|i| w[i] * t[i][axis]).sum::<f32>() / all,
            if all > 0.0 { 1 } else { -1 },
        )
    })
}

/// Which cells have their middle inside the shape.
fn inside(triangles: &[Triangle], low: Vec3, size: Vec3) -> Vec<bool> {
    let mut depth = vec![0i32; CELLS * CELLS * CELLS];
    // A little off the middle, because edges like to be there.
    let at = |i: usize, axis: usize| {
        low[axis] + size[axis] * (i as f32 + 0.5 + [0.0137, 0.0071, 0.0][axis]) / CELLS as f32
    };
    for t in triangles {
        let range = |axis: usize| {
            let (a, b) = t.iter().fold((f32::MAX, f32::MIN), |r, p| {
                (r.0.min(p[axis]), r.1.max(p[axis]))
            });
            let to = |p: f32| {
                ((p - low[axis]) / size[axis] * CELLS as f32).clamp(0.0, CELLS as f32 - 1.0)
                    as usize
            };
            to(a).saturating_sub(1)..=to(b)
        };
        for y in range(1) {
            for x in range(0) {
                if let Some((z, turn)) = meet(t, 2, at(x, 0), at(y, 1)) {
                    for k in 0..CELLS {
                        // Everything below a way out is inside.
                        if at(k, 2) < z {
                            depth[cell(x, y, k)] += turn;
                        }
                    }
                }
            }
        }
    }
    depth.into_iter().map(|d| d > 0).collect()
}

/// A large box of cells that are all inside. It is grown from every cell, one side at a time.
fn largest(inside: &[bool]) -> Option<([usize; 3], [usize; 3])> {
    let mut best = (0, None);
    for z in 0..CELLS {
        for y in 0..CELLS {
            for x in 0..CELLS {
                if !inside[cell(x, y, z)] || (x + y + z) % 2 == 1 {
                    continue;
                }
                let (mut a, mut b) = ([x, y, z], [x, y, z]);
                let mut open = [true; 6];
                while open.contains(&true) {
                    for side in 0..6 {
                        if !open[side] {
                            continue;
                        }
                        let (axis, up) = (side / 2, side % 2 == 1);
                        let next = if up {
                            Some(b[axis] + 1).filter(|n| *n < CELLS)
                        } else {
                            a[axis].checked_sub(1)
                        };
                        let Some(next) = next else {
                            open[side] = false;
                            continue;
                        };
                        let (mut from, mut to) = (a, b);
                        (from[axis], to[axis]) = (next, next);
                        let fits = (from[2]..=to[2]).all(|k| {
                            (from[1]..=to[1])
                                .all(|j| (from[0]..=to[0]).all(|i| inside[cell(i, j, k)]))
                        });
                        if !fits {
                            open[side] = false;
                        } else if up {
                            b[axis] = next
                        } else {
                            a[axis] = next
                        }
                    }
                }
                let s = [0, 1, 2].map(|i| b[i] + 1 - a[i]);
                let area = s[0] * s[1] + s[1] * s[2] + s[2] * s[0];
                if area > best.0 {
                    best = (area, Some((a, b)));
                }
            }
        }
    }
    best.1
}

/// The part of a triangle within a rectangle, seen along `axis`.
fn clip(t: &Triangle, axis: usize, low: Vec3, high: Vec3) -> Vec<Vec3> {
    let mut shape = t.to_vec();
    let (a, b) = others(axis);
    for (axis, limit, sign) in [
        (a, low[a], 1.0),
        (a, high[a], -1.0),
        (b, low[b], 1.0),
        (b, high[b], -1.0),
    ] {
        let from = std::mem::take(&mut shape);
        for i in 0..from.len() {
            let (p, q) = (from[i], from[(i + 1) % from.len()]);
            let (d, e) = ((p[axis] - limit) * sign, (q[axis] - limit) * sign);
            if d >= 0.0 {
                shape.push(p);
            }
            if (d > 0.0 && e < 0.0) || (d < 0.0 && e > 0.0) {
                shape.push(p.lerp(q, d / (d - e)));
            }
        }
    }
    shape
}

/// How large a flat shape looks, below zero when seen from behind.
fn area(shape: &[Vec3], a: usize, b: usize) -> f32 {
    (1..shape.len().max(2) - 1)
        .map(|i| {
            let (p, q) = (shape[i] - shape[0], shape[i + 1] - shape[0]);
            (p[a] * q[b] - p[b] * q[a]) * 0.5
        })
        .sum()
}

/// Move every side outwards until it meets the surface.
fn grow(triangles: &[Triangle], mut block: Block, size: Vec3) -> Block {
    for side in 0..6 {
        // The thinnest way first, because the ends of a wall are only flat across its thickness.
        let mut order = [0, 1, 2];
        order.sort_by(|a, b| size[*a].total_cmp(&size[*b]));
        let (axis, up) = (order[side / 2], side % 2 == 1);
        let sign = if up { 1.0 } else { -1.0 };
        let start = if up { block.1[axis] } else { block.0[axis] };
        let mut limit = f32::MAX;
        for t in triangles {
            if t.iter().all(|p| (p[axis] - start) * sign < 0.0) {
                continue;
            }
            let shape = clip(t, axis, block.0, block.1);
            // Sides that the box already lies against are seen edge on, and don't stop it.
            let (a, b) = others(axis);
            if area(&shape, a, b).abs()
                < (block.1[a] - block.0[a]) * (block.1[b] - block.0[b]) * 1e-5
            {
                continue;
            }
            for p in shape {
                let d = (p[axis] - start) * sign;
                if d >= 0.0 {
                    limit = limit.min(d);
                }
            }
        }
        if limit < f32::MAX {
            if up {
                block.1[axis] += limit
            } else {
                block.0[axis] -= limit
            }
        }
    }
    block
}

/// Whether the surface covers a whole side of the box.
fn closed(triangles: &[Triangle], (low, high): Block, axis: usize, up: bool) -> bool {
    let (a, b) = others(axis);
    let sign = if up { 1.0 } else { -1.0 };
    let edge = if up { high[axis] } else { low[axis] } - sign * (high[axis] - low[axis]) * 0.01;
    let step = (high - low) / RAYS as f32;
    let mut covered = vec![0i32; RAYS * RAYS];
    let mut seen = 0.0f64;
    for t in triangles {
        if t.iter().all(|p| (p[axis] - edge) * sign < 0.0) {
            continue;
        }
        let range = |axis: usize| {
            let (from, to) = t.iter().fold((f32::MAX, f32::MIN), |r, p| {
                (r.0.min(p[axis]), r.1.max(p[axis]))
            });
            if to < low[axis] || from > high[axis] {
                return 0..0;
            }
            let at = |p: f32| ((p - low[axis]) / step[axis]).clamp(0.0, RAYS as f32 - 1.0) as usize;
            at(from).saturating_sub(1)..at(to) + 1
        };
        let mut any = false;
        for j in range(b) {
            for i in range(a) {
                any = true;
                if let Some((at, turn)) = meet(
                    t,
                    axis,
                    low[a] + (i as f32 + 0.513) * step[a],
                    low[b] + (j as f32 + 0.507) * step[b],
                ) && (at - edge) * sign > 0.0
                {
                    covered[j * RAYS + i] += if up { turn } else { -turn };
                }
            }
        }
        if any && t.iter().all(|p| (p[axis] - edge) * sign >= 0.0) {
            seen += (area(&clip(t, axis, low, high), a, b) * sign) as f64;
        }
    }
    let whole = ((high[a] - low[a]) * (high[b] - low[b])) as f64;
    // The rays could all miss narrow slits, but the area can't.
    covered.iter().all(|c| *c > 0) && seen > whole * 0.998
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Shape;

    fn add(m: &mut Mesh, middle: Vec3, size: Vec3) {
        let cube = Mesh::of(Shape::Box);
        let base = m.vertices.len() as u32;
        m.vertices.extend(cube.vertices.iter().map(|v| {
            let mut v = *v;
            v.pos = (Vec3::from(v.pos) * size + middle).to_array();
            v
        }));
        m.indices.extend(cube.indices.iter().map(|i| i + base));
    }

    #[test]
    fn walls_are_solid_and_fences_are_not() {
        let mut wall = Mesh::default();
        add(&mut wall, Vec3::ZERO, Vec3::new(4.0, 3.0, 0.2));
        let found = blocks(&wall);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].0.abs_diff_eq(Vec3::new(-2.0, -1.5, -0.1), 0.01)
                && found[0].1.abs_diff_eq(Vec3::new(2.0, 1.5, 0.1), 0.01),
            "{found:?}"
        );

        // Bars with narrow gaps between them.
        let mut fence = Mesh::default();
        for i in 0..40 {
            add(
                &mut fence,
                Vec3::new(i as f32 * 0.1, 0.0, 0.0),
                Vec3::new(0.09, 1.0, 0.05),
            );
        }
        for (low, high) in blocks(&fence) {
            assert!(high.x - low.x < 0.095, "{low} {high}");
        }
    }

    #[test]
    fn a_doorway_stays_open() {
        let mut m = Mesh::default();
        add(&mut m, Vec3::new(-1.5, 0.0, 0.0), Vec3::new(2.0, 3.0, 0.3));
        add(&mut m, Vec3::new(1.5, 0.0, 0.0), Vec3::new(2.0, 3.0, 0.3));
        add(&mut m, Vec3::new(0.0, 1.25, 0.0), Vec3::new(1.0, 0.5, 0.3));
        let found = blocks(&m);
        assert!(found.len() >= 2);
        for (low, high) in found {
            assert!(
                low.x > 0.499 || high.x < -0.499 || low.y > 0.999,
                "{low} {high}"
            );
        }
    }
}

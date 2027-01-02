//! Finds what stands behind walls, so that it doesn't have to be drawn.
//! The largest solid boxes in view are painted into a small picture of distances, and everything else is compared with it.
//! Whenever there is doubt, things count as visible: only cells that a box covers completely are painted, at their furthest.

use crate::render::GpuInstance;
use crate::solid::Block;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4, Vec4Swizzles};

const WIDE: usize = 160;
const HIGH: usize = 90;
/// How many boxes are painted at most.
const PAINTED: usize = 48;
/// Nothing nearer than this hides anything, in metres.
const NEAR: f32 = 0.05;

/// A solid box: its middle, and from there to three of its sides.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wall {
    middle: Vec3,
    half: Mat3,
}

/// A box along the axes of the world, and the whole of the thing that it is in.
#[derive(Clone, Copy, Debug)]
struct Straight {
    block: Block,
    whole: Block,
}

#[derive(Default)]
pub struct Hidden {
    /// What the walls were made from.
    from: Vec<(Wall, Wall)>,
    walls: Vec<Wall>,
    /// One over the distance to what is painted, for every cell. 0 where nothing is.
    near: Vec<f32>,
    /// From places to the picture: across, up and forwards.
    across: Vec4,
    up: Vec4,
    ahead: Vec4,
    on: bool,
}

fn wall((low, high): Block, i: &GpuInstance) -> Wall {
    let (rot, scale) = (Quat::from_array(i.rot), Vec3::from_slice(&i.scale_glow));
    let turn = Mat3::from_quat(rot) * Mat3::from_diagonal(scale);
    Wall {
        middle: turn * ((low + high) * 0.5) + Vec3::from_slice(&i.pos),
        half: turn * Mat3::from_diagonal((high - low) * 0.5),
    }
}

impl Hidden {
    /// Take the solid boxes of everything that stands still: its place, the boxes in its shape, and how far the shape reaches.
    pub fn set<'a>(&mut self, things: impl Iterator<Item = (&'a GpuInstance, &'a [Block], Vec3)>) {
        let from: Vec<(Wall, Wall)> = things
            .flat_map(|(i, blocks, reach)| {
                blocks
                    .iter()
                    .map(move |b| (wall(*b, i), wall((-reach, reach), i)))
            })
            .collect();
        if from == self.from {
            return;
        }
        let (mut straight, mut walls) = (vec![], vec![]);
        for (w, whole) in &from {
            // Along the axes when every side points along only one.
            let along = w.half.to_cols_array_2d().iter().all(|c| {
                let most = c.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                c.iter().map(|v| v.abs()).sum::<f32>() - most < 1e-4
            });
            let block = |w: &Wall| {
                let r = w.half.x_axis.abs() + w.half.y_axis.abs() + w.half.z_axis.abs();
                (w.middle - r, w.middle + r)
            };
            if along {
                straight.push(Straight {
                    block: block(w),
                    whole: block(whole),
                })
            } else {
                walls.push(*w)
            }
        }
        join(&mut straight);
        walls.extend(straight.iter().map(|s| Wall {
            middle: (s.block.0 + s.block.1) * 0.5,
            half: Mat3::from_diagonal((s.block.1 - s.block.0) * 0.5),
        }));
        self.walls = walls;
        self.from = from;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Paint what hides the most from here. `m` leads from places to the picture.
    pub fn look(&mut self, m: &Mat4, eye: Vec3) {
        (self.across, self.up, self.ahead) = (m.row(0), m.row(1), m.row(3));
        let mut best: Vec<(f32, usize)> = self
            .walls
            .iter()
            .enumerate()
            .filter_map(|(i, w)| {
                let size = [
                    w.half.x_axis.length(),
                    w.half.y_axis.length(),
                    w.half.z_axis.length(),
                ];
                let area = (size[0] * size[1])
                    .max(size[1] * size[2])
                    .max(size[2] * size[0]);
                // From the nearest point of the box, because long walls matter where they are near.
                let d = eye - w.middle;
                let nearest = (0..3).fold(d, |r, a| {
                    let n = w.half.col(a) / size[a].max(1e-6);
                    r - n * d.dot(n).clamp(-size[a], size[a])
                });
                let reach = size[0] + size[1] + size[2];
                let score = area / (nearest.length_squared() + 1.0);
                (self.ahead.dot(w.middle.extend(1.0)) > -reach * self.ahead.xyz().length()
                    && score > 0.002)
                    .then_some((score, i))
            })
            .collect();
        self.on = !best.is_empty();
        if !self.on {
            return;
        }
        if best.len() > PAINTED {
            best.select_nth_unstable_by(PAINTED, |a, b| b.0.total_cmp(&a.0));
            best.truncate(PAINTED);
        }
        self.near.clear();
        self.near.resize(WIDE * HIGH, 0.0);
        let back = m.inverse();
        for (_, i) in best {
            self.paint(self.walls[i], &back, eye);
        }
    }

    /// Across, up and distance.
    fn see(&self, p: Vec4) -> Vec3 {
        Vec3::new(self.across.dot(p), self.up.dot(p), self.ahead.dot(p))
    }

    fn paint(&mut self, w: Wall, back: &Mat4, eye: Vec3) {
        let corners: [Vec3; 8] = std::array::from_fn(|i| {
            let s = |b: usize| if i >> b & 1 == 1 { 1.0 } else { -1.0 };
            self.see((w.middle + w.half * Vec3::new(s(0), s(1), s(2))).extend(1.0))
        });
        // The outline of everything in front of the camera, in cells.
        let flat = |p: Vec3| {
            (
                (p.x / p.z * 0.5 + 0.5) * WIDE as f32,
                (p.y / p.z * 0.5 + 0.5) * HIGH as f32,
            )
        };
        let mut points: Vec<(f32, f32)> = corners
            .iter()
            .filter(|c| c.z >= NEAR)
            .map(|c| flat(*c))
            .collect();
        if points.is_empty() {
            return;
        }
        if points.len() < 8 {
            for i in 0..8 {
                for b in 0..3 {
                    let j = i | 1 << b;
                    let (p, q) = (corners[i], corners[j]);
                    if j != i && (p.z >= NEAR) != (q.z >= NEAR) {
                        let mut at = p.lerp(q, (NEAR - p.z) / (q.z - p.z));
                        at.z = NEAR;
                        points.push(flat(at));
                    }
                }
            }
        }
        // One over the distance is even across the picture on every flat side. The box begins where the furthest of the sides facing here is.
        let at = |x: f32, y: f32| {
            let p = back * Vec4::new(x, y, 0.5, 1.0);
            let d = p.xyz() / p.w - eye;
            d / self.ahead.xyz().dot(d)
        };
        let (c, dx, dy) = (
            at(0.0, 0.0),
            at(1.0, 0.0) - at(0.0, 0.0),
            at(0.0, 1.0) - at(0.0, 0.0),
        );
        let mut sides: Vec<[f32; 3]> = vec![];
        for a in 0..3 {
            let length = w.half.col(a).length();
            if length < 1e-6 {
                return;
            }
            // Sides of a stretched and turned box still stand upright on each other.
            let out = w.half.col(a) / length;
            for n in [out, -out] {
                let far = n.dot(w.middle) + length - n.dot(eye);
                if far < 0.0 {
                    let (k, gx, gy) = (
                        n.dot(c) / far,
                        n.dot(dx) / far * 2.0 / WIDE as f32,
                        n.dot(dy) / far * 2.0 / HIGH as f32,
                    );
                    // At the middle of the first cell, and as much less as it can be anywhere in a cell.
                    sides.push([
                        k - gx * (WIDE as f32 * 0.5 - 0.5)
                            - gy * (HIGH as f32 * 0.5 - 0.5)
                            - (gx.abs() + gy.abs()) * 0.5,
                        gx,
                        gy,
                    ]);
                }
            }
        }
        if sides.is_empty() {
            // The camera is inside.
            return;
        }
        let shape = outline(points);
        let (low, high) = shape
            .iter()
            .fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.1), r.1.max(p.1)));
        for y in low.max(0.0).ceil() as usize..(high.min(HIGH as f32).floor().max(0.0) as usize) {
            // Cells have to be within the outline along both their edges.
            let ((a, b), (c, d)) = (across(&shape, y as f32), across(&shape, y as f32 + 1.0));
            // Upscaling shifts the picture by up to half a pixel.
            let from = (a.max(c) + 0.1).max(0.0).ceil() as usize;
            let to = (b.min(d) - 0.1).min(WIDE as f32).floor().max(0.0) as usize;
            for x in from..to {
                let depth = sides.iter().fold(1.0 / NEAR, |r, s| {
                    r.min(s[0] + s[1] * x as f32 + s[2] * y as f32)
                });
                let cell = &mut self.near[y * WIDE + x];
                *cell = cell.max(depth);
            }
        }
    }

    /// Whether something is completely behind what is painted.
    pub fn hides(&self, i: &GpuInstance, (middle, half): (Vec3, Vec3)) -> bool {
        if !self.on {
            return false;
        }
        let w = wall((middle - half, middle + half), i);
        let middle = self.see(w.middle.extend(1.0));
        let half = [0, 1, 2].map(|a| self.see(w.half.col(a).extend(0.0)));
        let nearest = middle.z - half[0].z.abs() - half[1].z.abs() - half[2].z.abs();
        if nearest < NEAR {
            return false;
        }
        let (mut low, mut high) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for i in 0..8 {
            let s = |b: usize| if i >> b & 1 == 1 { 1.0 } else { -1.0 };
            let p = middle + half[0] * s(0) + half[1] * s(1) + half[2] * s(2);
            let (x, y) = (p.x / p.z, p.y / p.z);
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        let to = |v: f32, n: usize, more: f32| {
            ((v * 0.5 + 0.5) * n as f32 + more).clamp(0.0, n as f32 - 1.0) as usize
        };
        let limit = 1.002 / nearest;
        (to(low.1, HIGH, -0.1)..=to(high.1, HIGH, 0.1)).all(|y| {
            self.near[y * WIDE + to(low.0, WIDE, -0.1)..=y * WIDE + to(high.0, WIDE, 0.1)]
                .iter()
                .all(|n| *n > limit)
        })
    }
}

/// Put boxes together that touch and are as wide and high, so that no gap is left where walls meet.
fn join(all: &mut Vec<Straight>) {
    // Comparing each with each takes too long for more.
    if all.len() > 1500 {
        return;
    }
    let mut i = 0;
    while i < all.len() {
        let mut j = 0;
        let mut found = false;
        while j < all.len() {
            if i != j
                && let Some(both) = joined(&all[i], &all[j])
            {
                all[i] = both;
                all.swap_remove(j);
                // The last one has taken this place.
                if i == all.len() {
                    i = j;
                }
                found = true;
            } else {
                j += 1;
            }
        }
        if !found {
            i += 1;
        }
    }
}

fn joined(a: &Straight, b: &Straight) -> Option<Straight> {
    for axis in 0..3 {
        let gap = |a: &Block, b: &Block| a.0[axis].max(b.0[axis]) - a.1[axis].min(b.1[axis]);
        if gap(&a.whole, &b.whole) > 0.003 || gap(&a.block, &b.block) > 0.08 {
            continue;
        }
        let (mut low, mut high) = (a.block.0.max(b.block.0), a.block.1.min(b.block.1));
        let fits = (0..3).filter(|o| *o != axis).all(|o| {
            let size = |x: &Block| x.1[o] - x.0[o];
            high[o] - low[o] >= size(&a.block).max(size(&b.block)) * 0.95
        });
        if fits {
            low[axis] = a.block.0[axis].min(b.block.0[axis]);
            high[axis] = a.block.1[axis].max(b.block.1[axis]);
            return Some(Straight {
                block: (low, high),
                whole: (a.whole.0.min(b.whole.0), a.whole.1.max(b.whole.1)),
            });
        }
    }
    None
}

/// The outline around points.
fn outline(mut p: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let turn = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let half = |points: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut out: Vec<(f32, f32)> = vec![];
        for q in points {
            while out.len() > 1 && turn(out[out.len() - 2], out[out.len() - 1], q) <= 0.0 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

/// Where a level line enters and leaves an outline.
fn across(shape: &[(f32, f32)], y: f32) -> (f32, f32) {
    let mut out = (f32::MAX, f32::MIN);
    for i in 0..shape.len() {
        let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
        if (a.1 <= y) != (b.1 <= y) || a.1 == y {
            let x = if a.1 == b.1 {
                a.0
            } else {
                a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1)
            };
            out = (out.0.min(x), out.1.max(x));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::View;

    fn thing(pos: Vec3, rot: Quat, scale: Vec3) -> GpuInstance {
        GpuInstance {
            pos: pos.extend(0.0).to_array(),
            rot: rot.to_array(),
            scale_glow: scale.extend(0.0).to_array(),
            ..bytemuck::Zeroable::zeroed()
        }
    }
    const HALF: Vec3 = Vec3::splat(0.5);
    const CUBE: &[Block] = &[(Vec3::splat(-0.5), HALF)];

    fn looking(eye: Vec3, rot: Quat, walls: &[GpuInstance]) -> Hidden {
        let mut h = Hidden::default();
        h.set(walls.iter().map(|w| (w, CUBE, HALF)));
        h.look(&View { eye, rot, fov: 1.2 }.matrix(1.6), eye);
        h
    }

    #[test]
    fn walls_hide_what_is_behind_them() {
        let wall = thing(
            Vec3::new(0.0, 0.0, -5.0),
            Quat::IDENTITY,
            Vec3::new(6.0, 4.0, 0.3),
        );
        let h = looking(Vec3::ZERO, Quat::IDENTITY, &[wall]);
        let at = |x: f32, z: f32| {
            h.hides(
                &thing(Vec3::new(x, 0.0, z), Quat::IDENTITY, Vec3::ONE),
                (Vec3::ZERO, HALF),
            )
        };
        assert!(at(0.0, -8.0) && at(2.0, -8.0));
        assert!(!at(0.0, -3.0), "in front");
        assert!(!at(5.0, -8.0), "sticks out");
        assert!(!at(0.0, -5.0), "goes through it");
        assert!(!h.hides(&wall, (Vec3::ZERO, HALF)), "itself");
        let picture = thing(
            Vec3::new(0.0, 0.0, -4.84),
            Quat::IDENTITY,
            Vec3::new(1.0, 1.0, 0.02),
        );
        assert!(!h.hides(&picture, (Vec3::ZERO, HALF)), "hangs on it");
    }

    #[test]
    fn walls_that_touch_leave_no_gap_and_others_do() {
        let part = |x: f32| {
            thing(
                Vec3::new(x, 0.0, -5.0),
                Quat::IDENTITY,
                Vec3::new(2.0, 4.0, 0.3),
            )
        };
        // Seen right through where the two on the right meet.
        let behind = thing(Vec3::new(1.8, 0.0, -9.0), Quat::IDENTITY, Vec3::ONE);
        assert!(
            looking(
                Vec3::ZERO,
                Quat::IDENTITY,
                &[part(-2.0), part(0.0), part(2.0)]
            )
            .hides(&behind, (Vec3::ZERO, HALF))
        );
        assert!(
            !looking(
                Vec3::ZERO,
                Quat::IDENTITY,
                &[part(-2.0), part(0.0), part(2.02)]
            )
            .hides(&behind, (Vec3::ZERO, HALF))
        );
    }

    /// Lines from the camera to a thing that is called hidden must all meet a wall.
    #[test]
    fn nothing_visible_is_ever_hidden() {
        let mut seed = 7u32;
        let mut r = |a: f32, b: f32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            a + (b - a) * (seed >> 8) as f32 / 16777216.0
        };
        let mut hidden = 0;
        for _ in 0..60 {
            let walls: Vec<GpuInstance> = (0..12)
                .map(|i| {
                    let turn = if i % 2 == 0 {
                        Quat::IDENTITY
                    } else {
                        Quat::from_euler(
                            glam::EulerRot::XYZ,
                            r(-1.0, 1.0),
                            r(-3.0, 3.0),
                            r(-1.0, 1.0),
                        )
                    };
                    thing(
                        Vec3::new(r(-9.0, 9.0), r(-3.0, 3.0), r(-9.0, 9.0)),
                        turn,
                        Vec3::new(r(0.2, 8.0), r(0.5, 6.0), r(0.1, 2.0)),
                    )
                })
                .collect();
            let eye = Vec3::new(r(-4.0, 4.0), r(-1.0, 1.0), r(-4.0, 4.0));
            let rot = Quat::from_rotation_y(r(-3.0, 3.0)) * Quat::from_rotation_x(r(-0.8, 0.8));
            let h = looking(eye, rot, &walls);
            let m = View { eye, rot, fov: 1.2 }.matrix(1.6);
            for _ in 0..60 {
                let t = thing(
                    Vec3::new(r(-12.0, 12.0), r(-3.0, 3.0), r(-12.0, 12.0)),
                    Quat::from_rotation_y(r(-3.0, 3.0)),
                    Vec3::new(r(0.1, 2.0), r(0.1, 2.0), r(0.1, 2.0)),
                );
                if !h.hides(&t, (Vec3::ZERO, HALF)) {
                    continue;
                }
                hidden += 1;
                for _ in 0..60 {
                    let w = wall(CUBE[0], &t);
                    let p = w.middle + w.half * Vec3::new(r(-1.0, 1.0), r(-1.0, 1.0), r(-1.0, 1.0));
                    let c = m * p.extend(1.0);
                    if c.w <= 0.0 || c.x.abs() > c.w || c.y.abs() > c.w {
                        continue;
                    }
                    let blocked = walls.iter().any(|w| {
                        let w = wall(CUBE[0], w);
                        let back = w.half.inverse();
                        let (from, d) = (back * (eye - w.middle), back * (p - eye));
                        let (mut a, mut b) = (0.0f32, 1.0f32);
                        for i in 0..3 {
                            let (s, e) = ((-1.0 - from[i]) / d[i], (1.0 - from[i]) / d[i]);
                            (a, b) = (a.max(s.min(e)), b.min(s.max(e)));
                        }
                        a <= b
                    });
                    assert!(blocked, "{p} can be seen from {eye}");
                }
            }
        }
        assert!(hidden > 100, "{hidden}");
    }
}

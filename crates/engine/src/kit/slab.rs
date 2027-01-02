//! Flat shapes of any outline with thickness and a softened edge, for things that are cut, cast or moulded.

use super::*;

/// Corners as x, y and how far each is rounded, counter-clockwise, as an outline.
pub fn rounded(corners: &[(f32, f32, f32)]) -> Vec<Vec2> {
    let n = corners.len();
    let at = |i: usize| vec2(corners[i % n].0, corners[i % n].1);
    let mut all: Vec<Vec2> = vec![];
    for i in 0..n {
        let (a, b, c) = (at(i + n - 1), at(i), at(i + 1));
        let (u, v) = ((a - b).normalize_or_zero(), (c - b).normalize_or_zero());
        // The rounding takes at most half of each side.
        let angle = u.dot(v).clamp(-1.0, 1.0).acos();
        let most = a.distance(b).min(c.distance(b)) * 0.49;
        let cut = (corners[i].2 / (angle * 0.5).tan().max(1e-4)).min(most);
        if cut < 1e-4 || angle > 3.1 {
            all.push(b);
            continue;
        }
        let steps = ((PI - angle) / 0.4).ceil().max(1.0) as usize;
        let (p, q) = (b + u * cut, b + v * cut);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            // A curve with the corner as its handle, which is close enough to a circle.
            let w = 1.0 + 0.3 * (1.0 - angle / PI);
            let (i, j, k) = (
                (1.0 - t) * (1.0 - t),
                2.0 * t * (1.0 - t) * (2.0 - w).max(0.5),
                t * t,
            );
            all.push((p * i + b * j + q * k) / (i + j + k));
        }
    }
    all.dedup_by(|a, b| a.distance(*b) < 1e-4);
    all
}

/// The outline of a band of this thickness along a line.
pub fn band(line: &[Vec2], thick: f32) -> Vec<Vec2> {
    let side = |i: usize| {
        let d = (line[(i + 1).min(line.len() - 1)] - line[i.max(1) - 1]).normalize_or(Vec2::X);
        vec2(d.y, -d.x) * thick * 0.5
    };
    let n = line.len();
    (0..n)
        .map(|i| line[i] + side(i))
        .chain((0..n).rev().map(|i| line[i] - side(i)))
        .collect()
}

fn area(p: &[Vec2]) -> f32 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f32>()
        * 0.5
}

/// Cut an outline into triangles, whichever way it is bent.
fn cut(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut all = vec![];
    while left.len() > 3 {
        let n = left.len();
        let ear = |i: usize| {
            let t = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let [a, b, c] = t.map(|i| p[i]);
            let inside = |q: Vec2| {
                (b - a).perp_dot(q - a) >= -1e-9
                    && (c - b).perp_dot(q - b) >= -1e-9
                    && (a - c).perp_dot(q - c) >= -1e-9
            };
            let wide = (b - a).perp_dot(c - a);
            let good = wide > 1e-9
                && left
                    .iter()
                    .all(|k| t.contains(k) || [a, b, c].contains(&p[*k]) || !inside(p[*k]));
            good.then(|| (t, wide / (a.distance_squared(c) + 1e-9)))
        };
        // The fullest one first, so that there are few splinters.
        let best = (0..n)
            .filter_map(|i| ear(i).map(|e| (i, e.0, e.1)))
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let (i, t) = best.map_or((0, None), |b| (b.0, Some(b.1)));
        all.extend(t);
        left.remove(i);
    }
    all.extend(<[usize; 3]>::try_from(left));
    all
}

impl Maker {
    /// The paint of edges: lighter, as where a brush or the light catches them.
    pub(crate) fn edge_paint(&mut self, light: f32) -> u32 {
        let old = self.part;
        let c = |s: u32| {
            ((old >> s & 255) as f32 * light + 255.0 * (light - 1.0) * 0.12).clamp(0.0, 255.0)
                as u32
        };
        self.part = old & 0xff00_0000 | c(16) << 16 | c(8) << 8 | c(0);
        old
    }

    /// An outline in X and Y, counter-clockwise and bent in any way, with thickness along Z and a softened edge of `bevel` metres.
    pub fn slab(&mut self, outline: &[Vec2], centre: Vec3, deep: f32, bevel: f32) {
        self.carved(outline, &[], centre, deep, bevel, 1);
    }
    /// The same with holes that go all the way through, and an edge that is rounded in so many steps.
    pub fn carved(
        &mut self,
        outline: &[Vec2],
        holes: &[Vec<Vec2>],
        centre: Vec3,
        deep: f32,
        bevel: f32,
        steps: usize,
    ) {
        // The outline runs counter-clockwise and the holes clockwise, so that the material is always on the left.
        let turned = |line: &[Vec2], way: f32| {
            let mut line = line.to_vec();
            if area(&line) * way < 0.0 {
                line.reverse();
            }
            line
        };
        let loops: Vec<Vec<Vec2>> = std::iter::once(turned(outline, 1.0))
            .chain(holes.iter().map(|h| turned(h, -1.0)))
            .collect();
        let b = bevel.min(deep * 0.45);
        let out: Vec<Vec<Vec2>> = loops
            .iter()
            .map(|l| {
                (0..l.len())
                    .map(|i| {
                        let d = (l[(i + 1) % l.len()] - l[i]).normalize_or_zero();
                        vec2(d.y, -d.x)
                    })
                    .collect()
            })
            .collect();
        let inset = |k: usize, i: usize, by: f32| {
            let n = loops[k].len();
            let (u, v) = (out[k][(i + n - 1) % n], out[k][i]);
            loops[k][i] - (u + v) / (1.0 + u.dot(v)).max(0.5) * by
        };
        // Each hole is joined to what is around it by a cut of no width.
        let mut line: Vec<(Vec2, Vec2)> = (0..loops[0].len())
            .map(|i| (loops[0][i], inset(0, i, b)))
            .collect();
        let mut order: Vec<usize> = (1..loops.len()).collect();
        let right = |k: usize| loops[k].iter().map(|p| p.x).fold(f32::MIN, f32::max);
        order.sort_by(|a, b| right(*b).total_cmp(&right(*a)));
        for k in order {
            let hole = &loops[k];
            let n = hole.len();
            let from = (0..n)
                .max_by(|a, b| hole[*a].x.total_cmp(&hole[*b].x))
                .unwrap_or(0);
            let crosses = |p: Vec2, q: Vec2| {
                loops.iter().any(|l| {
                    (0..l.len()).any(|i| {
                        let (a, c) = (l[i], l[(i + 1) % l.len()]);
                        let side = |o: Vec2, d: Vec2, x: Vec2| (d - o).perp_dot(x - o);
                        side(p, q, a) * side(p, q, c) < 0.0 && side(a, c, p) * side(a, c, q) < 0.0
                    })
                })
            };
            // From inside its corner, or the cut would leave the material.
            let within = |i: usize, q: Vec2| {
                let m = line.len();
                let (a, c, d) = (line[(i + m - 1) % m].0, line[i].0, line[(i + 1) % m].0);
                let (u, v, w) = (c - a, d - c, q - c);
                if u.perp_dot(v) >= 0.0 {
                    u.perp_dot(w) > 0.0 && v.perp_dot(w) > 0.0
                } else {
                    u.perp_dot(w) > 0.0 || v.perp_dot(w) > 0.0
                }
            };
            let Some(to) = (0..line.len())
                .filter(|i| within(*i, hole[from]) && !crosses(hole[from], line[*i].0))
                .min_by(|a, b| {
                    line[*a]
                        .0
                        .distance(hole[from])
                        .total_cmp(&line[*b].0.distance(hole[from]))
                })
            else {
                continue;
            };
            let mut more: Vec<(Vec2, Vec2)> = (0..=n)
                .map(|i| (from + i) % n)
                .map(|i| (hole[i], inset(k, i, b)))
                .collect();
            more.push(line[to]);
            line.splice(to + 1..to + 1, more);
        }
        let flat: Vec<Vec2> = line.iter().map(|l| l.0).collect();
        let tris = cut(&flat);
        for t in &tris {
            self.note_flat(&t.map(|i| centre + flat[i].extend(0.0)), deep, 0.5);
        }
        self.inside += 1;
        let p = |q: Vec2, z: f32| centre + q.extend(z);
        let h = deep * 0.5;
        for t in tris {
            let [i, j, k] = t.map(|i| line[i].1);
            self.tri([p(i, h), p(j, h), p(k, h)], [Vec3::Z; 3]);
            self.tri([p(k, -h), p(j, -h), p(i, -h)], [Vec3::NEG_Z; 3]);
        }
        let steps = if b > 1e-5 { steps.max(1) } else { 0 };
        for k in 0..loops.len() {
            let n = loops[k].len();
            // Gentle bends are round, others stay sharp.
            let soft = |i: usize, own: usize| {
                let (u, v) = (out[k][(i + n - 1) % n], out[k][i % n]);
                if u.dot(v) > 0.8 {
                    (u + v).normalize()
                } else {
                    out[k][own]
                }
            };
            for i in 0..n {
                let j = (i + 1) % n;
                let (ni, nj) = (soft(i, i), soft(j, i));
                self.quad(
                    [
                        p(loops[k][i], h - b),
                        p(loops[k][i], b - h),
                        p(loops[k][j], b - h),
                        p(loops[k][j], h - b),
                    ],
                    [ni, ni, nj, nj].map(|n| n.extend(0.0)),
                );
            }
            for s in 0..steps {
                let at = |s: usize| (s as f32 / steps as f32 * PI * 0.5).sin_cos();
                let ((s0, c0), (s1, c1)) = (at(s), at(s + 1));
                // Only the middle of a rounded edge is worn bright.
                let old = if self.wears {
                    self.part
                } else if steps == 1 {
                    self.edge_paint(1.3)
                } else if s == steps / 2 {
                    self.edge_paint(1.22)
                } else {
                    self.part
                };
                if self.wears {
                    self.part |= crate::assets::WORN;
                }
                for i in 0..n {
                    let j = (i + 1) % n;
                    let (ni, nj) = (soft(i, i), soft(j, i));
                    let (i0, i1, j0, j1) = (
                        inset(k, i, b * (1.0 - c0)),
                        inset(k, i, b * (1.0 - c1)),
                        inset(k, j, b * (1.0 - c0)),
                        inset(k, j, b * (1.0 - c1)),
                    );
                    let (z0, z1) = (h - b + b * s0, h - b + b * s1);
                    let (t0, t1) = if steps == 1 {
                        ((0.7, 0.7), (0.7, 0.7))
                    } else {
                        ((s0, c0), (s1, c1))
                    };
                    let tilt = |n: Vec2, t: (f32, f32), way: f32| {
                        (n * t.1).extend(t.0 * way).normalize_or_zero()
                    };
                    self.quad(
                        [p(i1, z1), p(i0, z0), p(j0, z0), p(j1, z1)],
                        [
                            tilt(ni, t1, 1.0),
                            tilt(ni, t0, 1.0),
                            tilt(nj, t0, 1.0),
                            tilt(nj, t1, 1.0),
                        ],
                    );
                    self.quad(
                        [p(i0, -z0), p(i1, -z1), p(j1, -z1), p(j0, -z0)],
                        [
                            tilt(ni, t0, -1.0),
                            tilt(ni, t1, -1.0),
                            tilt(nj, t1, -1.0),
                            tilt(nj, t0, -1.0),
                        ],
                    );
                }
                self.part = old;
            }
        }
        self.inside -= 1;
    }
    /// A skin over rows of points, each row running around the same way. Bends sharper than `crease` degrees stay sharp.
    /// Rows go on in the direction that leaves the outside on the right of them: along +X, a row runs from +Y to +Z.
    pub fn skin(&mut self, rows: &[Vec<Vec3>], crease: f32, ends: bool) {
        let (n, c) = (rows.len(), rows[0].len());
        let limit = crease.to_radians().cos();
        let face = |i: usize, s: usize| {
            let t = (s + 1) % c;
            (rows[i + 1][t] - rows[i][s])
                .cross(rows[i + 1][s] - rows[i][t])
                .normalize_or_zero()
        };
        let all: Vec<Vec<Vec3>> = (0..n - 1)
            .map(|i| (0..c).map(|s| face(i, s)).collect())
            .collect();
        // The normal of a corner, from those of the faces around it that bend only a little.
        let soft = |i: usize, s: usize, own: Vec3| {
            let mut sum = Vec3::ZERO;
            for r in [i.wrapping_sub(1), i] {
                for k in [(s + c - 1) % c, s % c] {
                    if let Some(f) = all.get(r).map(|r| r[k]).filter(|f| f.dot(own) > limit) {
                        sum += f;
                    }
                }
            }
            sum.normalize_or(own)
        };
        for i in 0..n - 1 {
            for s in 0..c {
                let (t, own) = ((s + 1) % c, all[i][s]);
                self.quad(
                    [rows[i][s], rows[i][t], rows[i + 1][t], rows[i + 1][s]],
                    [
                        soft(i, s, own),
                        soft(i, t, own),
                        soft(i + 1, t, own),
                        soft(i + 1, s, own),
                    ],
                );
            }
        }
        if ends {
            let back: Vec<Vec3> = rows[0].iter().rev().copied().collect();
            self.face(&back);
            self.face(&rows[n - 1]);
        }
    }
    /// A slab from corners that are rounded.
    pub fn shape(&mut self, corners: &[(f32, f32, f32)], centre: Vec3, deep: f32, bevel: f32) {
        self.slab(&rounded(corners), centre, deep, bevel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bent_outlines_are_filled_and_closed() {
        // A horseshoe, which bulges inwards.
        let shape = rounded(&[
            (0.0, 0.0, 0.2),
            (3.0, 0.0, 0.2),
            (3.0, 3.0, 0.1),
            (2.0, 3.0, 0.0),
            (2.0, 1.0, 0.3),
            (1.0, 1.0, 0.3),
            (1.0, 3.0, 0.0),
            (0.0, 3.0, 0.1),
        ]);
        let full: f32 = cut(&shape).iter().map(|t| area(&t.map(|i| shape[i]))).sum();
        assert!((full - area(&shape)).abs() < 1e-3 && full > 6.5, "{full}");
        let mut m = Maker::new(1, 1);
        m.paint(Material::Plain, 0x808080);
        m.slab(&shape, Vec3::ZERO, 1.0, 0.05);
        // The faces of a closed body add up to nothing, and to its volume when seen from the middle.
        let sum: Vec3 = m
            .tris
            .iter()
            .map(|t| (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]))
            .sum();
        let volume: f32 = m
            .tris
            .iter()
            .map(|t| t.pos[0].dot(t.pos[1].cross(t.pos[2])) / 6.0)
            .sum();
        assert!(
            sum.length() < 1e-3 && (volume - full).abs() < full * 0.06,
            "{sum} {volume} {full}"
        );
        // With two holes in it, rounded.
        let plate: Vec<Vec2> = vec![
            vec2(0.0, 0.0),
            vec2(4.0, 0.0),
            vec2(4.0, 2.0),
            vec2(0.0, 2.0),
        ];
        let hole = |x: f32| {
            rounded(&[
                (x, 0.5, 0.2),
                (x + 1.0, 0.5, 0.2),
                (x + 1.0, 1.5, 0.2),
                (x, 1.5, 0.2),
            ])
        };
        let full = 8.0 - area(&hole(0.5)) - area(&hole(2.5));
        let mut m = Maker::new(1, 1);
        m.paint(Material::Plain, 0x808080);
        m.carved(&plate, &[hole(0.5), hole(2.5)], Vec3::ZERO, 1.0, 0.05, 3);
        let sum: Vec3 = m
            .tris
            .iter()
            .map(|t| (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]))
            .sum();
        let volume: f32 = m
            .tris
            .iter()
            .map(|t| t.pos[0].dot(t.pos[1].cross(t.pos[2])) / 6.0)
            .sum();
        assert!(
            sum.length() < 1e-3 && (volume - full).abs() < full * 0.06,
            "{sum} {volume} {full}"
        );
    }
}

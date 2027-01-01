//! Collision of the player capsule with triangles, using a grid on the XY plane.
use crate::math::{Box3, Vec3, cross, dot, vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundContact {
    pub background: f32,
    pub n: Vec3,
    pub point: Vec3,
    pub face_z: f32,
    pub found: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub t: f32,
    pub n: Vec3,
    pub found: bool,
    /// The game's surface type (EAresSurfaceType).
    pub surface: i32,
    /// Of the map, when it can move or break. -1: none.
    pub part: i32,
}

impl Default for RayHit {
    fn default() -> Self {
        Self {
            t: 1.0,
            n: Vec3::default(),
            found: false,
            surface: 0,
            part: -1,
        }
    }
}

/// What a ray crosses of one solid, from 0 to 1. A sheet has only one side: it starts and ends at the same place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub enter: f32,
    pub exit: f32,
    /// Both normals look out of the solid.
    pub n_in: Vec3,
    pub n_out: Vec3,
    pub surface: i32,
    pub sheet: bool,
    pub part: i32,
}

/// What hides without stopping anything: smoke. Whoever is inside one, or looks into it, sees only a little way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Veil {
    pub center: Vec3,
    pub radius: f32,
}

/// Who a triangle stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Blocks {
    #[default]
    Everything,
    /// An invisible wall.
    Player,
    BulletsAndSight,
}

#[derive(Clone, Copy)]
struct Tri {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    zmin: f32,
    zmax: f32,
    xmin: f32,
    xmax: f32,
    ymin: f32,
    ymax: f32,
    who: Blocks,
    surface: u8,
    /// Plus one.
    part: u8,
    /// Triangles joined by their corners are one solid.
    body: u32,
}

#[derive(Clone, Copy, Default)]
struct Part {
    up: f32,
    gone: bool,
}

#[derive(Clone)]
pub struct World {
    pub veils: Vec<Veil>,
    tri: Vec<Tri>,
    /// The first is what never moves.
    parts: Vec<Part>,
    start: Vec<u32>,
    items: Vec<u32>,
    x0: f32,
    y0: f32,
    nx: i32,
    ny: i32,
}

impl Default for World {
    fn default() -> Self {
        Self {
            veils: Vec::new(),
            tri: Vec::new(),
            parts: vec![Part::default()],
            start: Vec::new(),
            items: Vec::new(),
            x0: 0.0,
            y0: 0.0,
            nx: 0,
            ny: 0,
        }
    }
}

const CELL: f32 = 200.0;

#[inline]
fn cell(v: f32, base: f32, n: i32) -> i32 {
    (((v - base) / CELL).floor() as i32).clamp(0, n - 1)
}

#[inline]
fn min3(a: f32, b: f32, c: f32) -> f32 {
    a.min(b).min(c)
}

#[inline]
fn max3(a: f32, b: f32, c: f32) -> f32 {
    a.max(b).max(c)
}

impl World {
    /// Corners clockwise seen from outside, as in the models of the game.
    /// `part`: which one of those that `move_part` moves; -1: it never does.
    pub fn add_triangle(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        who: Blocks,
        surface: i32,
        part: i32,
    ) {
        let n = cross(b - a, c - a);
        // discards triangles with no area or invalid
        if !matches!(
            dot(n, n).partial_cmp(&1e-4),
            Some(std::cmp::Ordering::Greater)
        ) {
            return;
        }
        self.tri.push(Tri {
            a,
            b,
            c,
            zmin: min3(a.z, b.z, c.z),
            zmax: max3(a.z, b.z, c.z),
            xmin: min3(a.x, b.x, c.x),
            xmax: max3(a.x, b.x, c.x),
            ymin: min3(a.y, b.y, c.y),
            ymax: max3(a.y, b.y, c.y),
            who,
            surface: surface as u8,
            part: (part + 1) as u8,
            body: 0,
        });
        let needed = (part + 2) as usize;
        if needed > self.parts.len() {
            self.parts.resize(needed, Part::default());
        }
    }

    pub fn add_box(&mut self, c: &Box3, who: Blocks, surface: i32) {
        let v = |i: usize| {
            vec3(
                if i & 1 != 0 { c.max.x } else { c.min.x },
                if i & 2 != 0 { c.max.y } else { c.min.y },
                if i & 4 != 0 { c.max.z } else { c.min.z },
            )
        };
        const Q: [usize; 36] = [
            0, 3, 1, 0, 2, 3, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 7, 3, 2, 6, 7, 0, 6, 2, 0, 4,
            6, 1, 3, 7, 1, 7, 5,
        ];
        for q in Q.chunks_exact(3) {
            self.add_triangle(v(q[0]), v(q[2]), v(q[1]), who, surface, -1);
        }
    }

    /// Before adding many.
    pub fn expect(&mut self, more: usize) {
        self.tri.reserve(more);
    }

    pub fn triangles(&self) -> usize {
        self.tri.len()
    }

    /// `up`: from where its triangles were added.
    pub fn move_part(&mut self, part: i32, up: f32, gone: bool) {
        if let Some(p) = self.parts.get_mut((part + 1) as usize) {
            *p = Part { up, gone };
        }
    }

    /// Call after the last add.
    pub fn prepare(&mut self) {
        if self.tri.is_empty() {
            return;
        }
        let tri = &self.tri;
        let (bodies, grid) = std::thread::scope(|s| {
            // small worlds are not worth a thread
            if tri.len() < 2000 {
                (bodies_of(tri), Grid::of(tri))
            } else {
                let bodies = s.spawn(|| bodies_of(tri));
                let grid = Grid::of(tri);
                (bodies.join().expect("joining the solids of a map"), grid)
            }
        });
        for (t, body) in self.tri.iter_mut().zip(bodies) {
            t.body = body;
        }
        Grid {
            start: self.start,
            items: self.items,
            x0: self.x0,
            y0: self.y0,
            nx: self.nx,
            ny: self.ny,
        } = grid;
    }

    /// The deepest contact of a standing capsule.
    pub fn deeper(&self, feet: Vec3, radius: f32, height: f32) -> GroundContact {
        let mut r = GroundContact::default();
        const TIE: f32 = 0.01;
        if self.start.is_empty() {
            return r;
        }
        let (ax, bx) = (
            cell(feet.x - radius, self.x0, self.nx),
            cell(feet.x + radius, self.x0, self.nx),
        );
        let (ay, by) = (
            cell(feet.y - radius, self.y0, self.ny),
            cell(feet.y + radius, self.y0, self.ny),
        );
        for y in ay..=by {
            for x in ax..=bx {
                let c = y as usize * self.nx as usize + x as usize;
                for &i in &self.items[self.start[c] as usize..self.start[c + 1] as usize] {
                    let t = &self.tri[i as usize];
                    let part = self.parts[t.part as usize];
                    if part.gone {
                        continue;
                    }
                    let p = vec3(feet.x, feet.y, feet.z - part.up); // the capsule moves instead of the part
                    if t.who == Blocks::BulletsAndSight
                        || t.zmin > p.z + height
                        || t.zmax < p.z
                        || t.xmin > p.x + radius
                        || t.xmax < p.x - radius
                        || t.ymin > p.y + radius
                        || t.ymax < p.y - radius
                    {
                        continue;
                    }
                    let z0 = p.z + radius;
                    let z1 = z0.max(p.z + height - radius);
                    let (s, q) = near_segment_triangle(p, z0, z1, t.a, t.b, t.c);
                    let mut d = s - q;
                    let d2 = dot(d, d);
                    if d2 >= radius * radius {
                        continue;
                    }
                    let dist = d2.sqrt();
                    let background = radius - dist;
                    if background < r.background - TIE {
                        continue;
                    }
                    let mut f = cross(t.b - t.a, t.c - t.a);
                    f = f * (1.0 / dot(f, f).sqrt());
                    // the edge of a floor also belongs to its side: the flattest of the two says what is touched
                    let touched = q + vec3(0.0, 0.0, part.up);
                    let apart = touched - r.point;
                    if r.found && dot(apart, apart) < TIE {
                        r.face_z = r.face_z.max(f.z.abs());
                        continue;
                    }
                    if background <= r.background {
                        continue;
                    }
                    if dist < 1e-3 {
                        d = vec3(p.x - q.x, p.y - q.y, p.z + height / 2.0 - q.z);
                        if dot(f, d) < 0.0 {
                            f = f * -1.0;
                        }
                        d = f;
                    } else {
                        d = d * (1.0 / dist);
                    }
                    r = GroundContact {
                        background,
                        n: d,
                        point: touched,
                        face_z: f.z.abs(),
                        found: true,
                    };
                }
            }
        }
        r
    }

    /// Calls `visit(triangle, t, normal)` for each triangle the ray crosses before `until`, and goes on until what it returns. The same
    /// triangle may come more than once.
    fn along(
        &self,
        from: Vec3,
        d: Vec3,
        with_invisible: bool,
        mut until: f32,
        mut visit: impl FnMut(u32, &Tri, f32, Vec3) -> f32,
    ) {
        if self.start.is_empty() {
            return;
        }
        // column by column of the axis it moves most along, and in each only the cells it crosses, with some room for the rounding
        let by_x = d.x.abs() >= d.y.abs();
        let (a0, da, b0, db) = if by_x {
            (from.x, d.x, from.y, d.y)
        } else {
            (from.y, d.y, from.x, d.x)
        };
        let (base_a, base_b) = if by_x {
            (self.x0, self.y0)
        } else {
            (self.y0, self.x0)
        };
        let (na, nb) = if by_x {
            (self.nx, self.ny)
        } else {
            (self.ny, self.nx)
        };
        let (first, last) = (cell(a0, base_a, na), cell(a0 + da, base_a, na));
        let way = if da < 0.0 { -1 } else { 1 };
        const ROOM: f32 = 1.0;
        let skipped = if with_invisible {
            Blocks::BulletsAndSight
        } else {
            Blocks::Player
        };
        let mut k = first;
        loop {
            let (mut s0, mut s1) = (0.0f32, 1.0f32);
            if da.abs() > 1e-3 {
                let lo = base_a + k as f32 * CELL - ROOM;
                let hi = lo + CELL + 2.0 * ROOM;
                let (p, q) = ((lo - a0) / da, (hi - a0) / da);
                // the cells at the edges also hold what is out of the grid
                if k != first {
                    s0 = p.min(q).clamp(0.0, 1.0);
                }
                if k != last {
                    s1 = p.max(q).clamp(0.0, 1.0);
                }
            }
            if s0 > until {
                break;
            }
            let (m0, m1) = (b0 + db * s0, b0 + db * s1);
            // what is all above or all below this stretch of the ray is most of the map
            let (z0, z1) = (from.z + d.z * s0, from.z + d.z * s1);
            let (low, high) = (z0.min(z1) - ROOM, z0.max(z1) + ROOM);
            let (lowest, highest) = (
                cell(m0.min(m1) - ROOM, base_b, nb),
                cell(m0.max(m1) + ROOM, base_b, nb),
            );
            for j in lowest..=highest {
                let c = if by_x {
                    j as usize * self.nx as usize + k as usize
                } else {
                    k as usize * self.nx as usize + j as usize
                };
                for &i in &self.items[self.start[c] as usize..self.start[c + 1] as usize] {
                    let t = &self.tri[i as usize];
                    let part = self.parts[t.part as usize];
                    if t.zmax + part.up < low
                        || t.zmin + part.up > high
                        || t.who == skipped
                        || part.gone
                    {
                        continue;
                    }
                    let (e1, e2) = (t.b - t.a, t.c - t.a);
                    let p = cross(d, e2);
                    let det = dot(e1, p);
                    if det.abs() < 1e-6 {
                        continue;
                    }
                    let v = from - t.a - vec3(0.0, 0.0, part.up);
                    let a = dot(v, p) / det;
                    if a < 0.0 || a > 1.0 {
                        continue;
                    }
                    let q = cross(v, e1);
                    let b = dot(d, q) / det;
                    if b < 0.0 || a + b > 1.0 {
                        continue;
                    }
                    let h = dot(e2, q) / det;
                    if h < 0.0 || h >= until {
                        continue;
                    }
                    let n = cross(e1, e2);
                    until = visit(i, t, h, n * (1.0 / dot(n, n).sqrt()));
                }
            }
            if k == last {
                break;
            }
            k += way;
        }
    }

    /// `t` from 0 to 1. Normal: what stops bullets and sight; `with_invisible`: what stops the player.
    pub fn raycast(&self, from: Vec3, until: Vec3, with_invisible: bool) -> RayHit {
        let mut r = RayHit::default();
        let d = until - from;
        self.along(from, d, with_invisible, 1.0, |_, t, h, n| {
            r = RayHit {
                t: h,
                n: if dot(n, d) > 0.0 { n * -1.0 } else { n },
                found: true,
                surface: t.surface as i32,
                part: t.part as i32 - 1,
            };
            h
        });
        r
    }

    /// Every solid that stops bullets, by the order of its start.
    pub fn through(&self, from: Vec3, until: Vec3) -> Vec<Stretch> {
        struct Side {
            body: u32,
            surface: i32,
            part: i32,
            t: f32,
            n: Vec3,
            enters: bool,
        }
        let mut sides: Vec<Side> = Vec::new();
        let d = until - from;
        self.along(from, d, false, 1.0, |_, t, h, n| {
            sides.push(Side {
                body: t.body,
                surface: t.surface as i32,
                part: t.part as i32 - 1,
                t: h,
                n: n * -1.0,
                enters: dot(n, d) > 0.0,
            });
            1.0
        });
        sides.sort_by(|a, b| {
            a.body
                .cmp(&b.body)
                .then(a.t.total_cmp(&b.t))
                .then(b.enters.cmp(&a.enters))
        });
        // two triangles that share an edge, and a model placed twice, count once
        let same = 0.02 / dot(d, d).sqrt().max(1.0);
        let mut r: Vec<Stretch> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        let sheet = |q: &Side| Stretch {
            enter: q.t,
            exit: q.t,
            n_in: q.n,
            n_out: q.n * -1.0,
            surface: q.surface,
            sheet: true,
            part: q.part,
        };
        for i in 0..sides.len() {
            let s = &sides[i];
            if i == 0 || sides[i - 1].body != s.body {
                r.extend(open.drain(..).map(|o| sheet(&sides[o])));
            }
            let repeated = sides[..i]
                .iter()
                .rev()
                .take_while(|k| k.body == s.body && s.t - k.t <= same)
                .any(|k| k.enters == s.enters);
            if repeated {
                continue;
            }
            if s.enters {
                open.push(i);
            } else if let Some(o) = open.pop() {
                let o = &sides[o];
                r.push(Stretch {
                    enter: o.t,
                    exit: s.t,
                    n_in: o.n,
                    n_out: s.n,
                    surface: o.surface,
                    sheet: false,
                    part: s.part,
                });
            } else {
                r.push(sheet(s));
            }
        }
        r.extend(open.drain(..).map(|o| sheet(&sides[o])));
        r.sort_by(|a, b| a.enter.total_cmp(&b.enter));
        // one side of the solid can be a model and the other side another one: the start without an end goes until the next lone end
        let mut starts: Vec<usize> = Vec::new();
        let mut used = vec![false; r.len()];
        for i in 0..r.len() {
            if !r[i].sheet {
                continue;
            }
            if dot(r[i].n_in, d) < 0.0 {
                starts.push(i);
            } else if let Some(s) = starts.pop() {
                let end = r[i];
                r[s].exit = end.enter;
                r[s].n_out = end.n_in;
                r[s].sheet = false;
                used[i] = true;
            }
        }
        let mut used = used.into_iter();
        r.retain(|_| !used.next().unwrap_or(false));
        r
    }

    pub fn sees(&self, from: Vec3, until: Vec3) -> bool {
        const INSIDE: f32 = 300.0; // the fog of FXC_Global_Nearsight goes from 250 to 350
        let d = until - from;
        let away = dot(d, d).sqrt();
        for v in &self.veils {
            let o = from - v.center;
            let r2 = v.radius * v.radius;
            let c = dot(o, o) - r2;
            if c <= 0.0 {
                if away > INSIDE {
                    return false;
                }
                continue;
            }
            if away < 1e-3 {
                continue;
            }
            let b = dot(o, d) / away;
            let h = b * b - c;
            if h > 0.0 && b < 0.0 && -b - h.sqrt() < away {
                return false;
            }
        }
        !self.raycast(from, until, false).found
    }
}

struct Grid {
    start: Vec<u32>,
    items: Vec<u32>,
    x0: f32,
    y0: f32,
    nx: i32,
    ny: i32,
}

impl Grid {
    fn of(tri: &[Tri]) -> Grid {
        let (mut x0, mut y0, mut x1, mut y1) = (1e30f32, 1e30f32, -1e30f32, -1e30f32);
        for t in tri {
            x0 = x0.min(t.xmin);
            y0 = y0.min(t.ymin);
            x1 = x1.max(t.xmax);
            y1 = y1.max(t.ymax);
        }
        let nx = (((x1 - x0) / CELL) as i32).saturating_add(1).clamp(1, 2000);
        let ny = (((y1 - y0) / CELL) as i32).saturating_add(1).clamp(1, 2000);
        let each = |f: &mut dyn FnMut(usize, u32)| {
            for (i, t) in tri.iter().enumerate() {
                let (ax, bx) = (cell(t.xmin, x0, nx), cell(t.xmax, x0, nx));
                let (ay, by) = (cell(t.ymin, y0, ny), cell(t.ymax, y0, ny));
                for y in ay..=by {
                    for x in ax..=bx {
                        f(y as usize * nx as usize + x as usize, i as u32);
                    }
                }
            }
        };
        let mut start = vec![0u32; nx as usize * ny as usize + 1];
        each(&mut |c, _| start[c + 1] += 1);
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut items = vec![0u32; *start.last().unwrap_or(&0) as usize];
        let mut pos = start.clone();
        each(&mut |c, i| {
            items[pos[c] as usize] = i;
            pos[c] += 1;
        });
        Grid {
            start,
            items,
            x0,
            y0,
            nx,
            ny,
        }
    }
}

/// Triangles with a corner in the same place belong together.
fn bodies_of(tri: &[Tri]) -> Vec<u32> {
    let mut parent: Vec<u32> = (0..tri.len() as u32).collect();
    fn root(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }
    // a table of the corners seen so far, each with one of its triangles
    const NONE: u32 = !0;
    let room = (tri.len() * 2 + 16).next_power_of_two();
    let mut seen = vec![(Vec3::default(), NONE); room];
    for (i, t) in tri.iter().enumerate() {
        for v in [t.a, t.b, t.c] {
            let p = vec3(v.x + 0.0, v.y + 0.0, v.z + 0.0); // -0 is 0
            let mut h = t.part as u64;
            for f in [p.x, p.y, p.z] {
                h = (h ^ f.to_bits() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                h ^= h >> 32;
            }
            let mut k = h as usize & (room - 1);
            while seen[k].1 != NONE && !(seen[k].0 == p && tri[seen[k].1 as usize].part == t.part) {
                k = (k + 1) & (room - 1);
            }
            if seen[k].1 == NONE {
                seen[k] = (p, i as u32);
            } else {
                let mine = root(&mut parent, i as u32);
                parent[mine as usize] = root(&mut parent, seen[k].1);
            }
        }
    }
    (0..tri.len() as u32)
        .map(|i| root(&mut parent, i))
        .collect()
}

fn near_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}

/// Point of the vertical segment closest to the triangle: alternates projections, which converge because both are convex.
fn near_segment_triangle(feet: Vec3, z0: f32, z1: f32, a: Vec3, b: Vec3, c: Vec3) -> (Vec3, Vec3) {
    // The crossing of the segment with the plane, when it exists, is the best starting point.
    let n = cross(b - a, c - a);
    let mut z = z0;
    if n.z.abs() > 1e-6 {
        z = (a.z - (n.x * (feet.x - a.x) + n.y * (feet.y - a.y)) / n.z).clamp(z0, z1);
    }
    let mut s = vec3(feet.x, feet.y, z);
    let mut t = s;
    for _ in 0..6 {
        t = near_triangle(s, a, b, c);
        let nz = t.z.clamp(z0, z1);
        if (nz - s.z).abs() < 1e-3 {
            break;
        }
        s.z = nz;
    }
    (s, t)
}

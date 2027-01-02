//! Collision of the player capsule with triangles, using a grid on the XY plane.
use crate::math::{Box3, Vec3, cross, dot, vec3};
use crate::physics::rope::Rope;
use std::collections::HashMap;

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

/// A turned box that sends whoever enters it back to the start (PlayerKillVolume). `axis` and `offset` bring a place in the world into the
/// box of the zone, which goes from -1 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallZone {
    pub axis: [Vec3; 3],
    pub offset: Vec3,
    pub min_z: f32,
}

impl FallZone {
    pub fn of(b: &Box3) -> Self {
        let mut z = Self {
            axis: [Vec3::default(); 3],
            offset: vec3(2.0, 2.0, 2.0),
            min_z: b.min.z,
        };
        let (c, h) = ((b.min + b.max) * 0.5, (b.max - b.min) * 0.5);
        if h.x <= 1e-4 || h.y <= 1e-4 || h.z <= 1e-4 {
            return z;
        }
        z.axis = [
            vec3(1.0 / h.x, 0.0, 0.0),
            vec3(0.0, 1.0 / h.y, 0.0),
            vec3(0.0, 0.0, 1.0 / h.z),
        ];
        z.offset = vec3(-c.x / h.x, -c.y / h.y, -c.z / h.z);
        z
    }

    /// The box of a zone that isn't turned.
    pub fn straight(&self) -> Box3 {
        let n = vec3(self.axis[0].x, self.axis[1].y, self.axis[2].z);
        let o = self.offset;
        Box3 {
            min: vec3((-1.0 - o.x) / n.x, (-1.0 - o.y) / n.y, (-1.0 - o.z) / n.z),
            max: vec3((1.0 - o.x) / n.x, (1.0 - o.y) / n.y, (1.0 - o.z) / n.z),
        }
    }

    pub fn touches(&self, feet: Vec3, height: f32) -> bool {
        let offset = [self.offset.x, self.offset.y, self.offset.z];
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (axis, offset) in self.axis.iter().zip(offset) {
            let (a, d) = (dot(*axis, feet) + offset, axis.z * height);
            if d.abs() < 1e-6 {
                if a <= -1.0 || a >= 1.0 {
                    return false;
                }
                continue;
            }
            let (lo, hi) = ((-1.0 - a) / d, (1.0 - a) / d);
            t0 = t0.max(lo.min(hi));
            t1 = t1.min(lo.max(hi));
            if t0 >= t1 {
                return false;
            }
        }
        true
    }
}

/// A triangle of glass, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub corners: [Vec3; 3],
    pub surface: i32,
}

/// The surface of what has none, in the world of the steps.
pub const UNTYPED: i32 = 255;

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
    /// Glass one sees through.
    clear: bool,
    /// Triangles joined by their corners are one solid.
    body: u32,
}

impl Tri {
    fn new([a, b, c]: [Vec3; 3], who: Blocks, surface: i32, part: i32) -> Self {
        Self {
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
            clear: false,
            body: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Part {
    by: Vec3,
    /// The farthest it goes.
    reach: Vec3,
    hinge: Vec3,
    gone: bool,
    turns: bool,
    cos: f32,
    sin: f32,
}

impl Default for Part {
    fn default() -> Self {
        let zero = Vec3::default();
        Self {
            by: zero,
            reach: zero,
            hinge: zero,
            gone: false,
            turns: false,
            cos: 1.0,
            sin: 0.0,
        }
    }
}

/// From the map to where the triangles of a part are, and back.
impl Part {
    #[inline]
    fn inwards(&self, d: Vec3) -> Vec3 {
        if !self.turns {
            return d;
        }
        let (c, s) = (self.cos, self.sin);
        vec3(d.x * c + d.y * s, d.y * c - d.x * s, d.z)
    }
    #[inline]
    fn outwards(&self, d: Vec3) -> Vec3 {
        if !self.turns {
            return d;
        }
        let (c, s) = (self.cos, self.sin);
        vec3(d.x * c - d.y * s, d.y * c + d.x * s, d.z)
    }
    #[inline]
    fn inside(&self, p: Vec3) -> Vec3 {
        if self.turns {
            self.inwards(p - self.by - self.hinge) + self.hinge
        } else {
            p - self.by
        }
    }
    #[inline]
    fn outside(&self, p: Vec3) -> Vec3 {
        if self.turns {
            self.outwards(p - self.hinge) + self.hinge + self.by
        } else {
            p + self.by
        }
    }
}

/// A solid that comes and goes at any time, apart from the grid.
#[derive(Clone)]
struct Loose {
    id: i32,
    around: Box3,
    tri: Vec<Tri>,
}

/// A triangle as a cell sees it: where it is, rounded outwards to whole centimeters, from the corner of the cell. Most of what is in a
/// cell is left out by this alone, without reading the triangle, which is far in the memory.
#[derive(Clone, Copy, Default)]
struct Item {
    tri: u32,
    low: i16,
    high: i16,
    x0: u8,
    x1: u8,
    y0: u8,
    y1: u8,
}

#[derive(Clone, Copy)]
struct Around {
    low: i16,
    high: i16,
    x0: u8,
    x1: u8,
    y0: u8,
    y1: u8,
}

impl Around {
    #[inline]
    fn meets(&self, i: &Item) -> bool {
        // one look at all six, which the processor does not have to guess
        (i.low <= self.high)
            & (i.high >= self.low)
            & (i.x0 <= self.x1)
            & (i.x1 >= self.x0)
            & (i.y0 <= self.y1)
            & (i.y1 >= self.y0)
    }
}

/// What is past the limits of an `Item` stays at them, on both sides of the comparison: nothing that meets is left out.
#[inline]
fn around(corner: (f32, f32), min: Vec3, max: Vec3) -> Around {
    // turning a number into a smaller one stops at its limits by itself
    Around {
        low: min.z.floor() as i16,
        high: max.z.ceil() as i16,
        x0: (min.x - corner.0).floor() as u8,
        x1: (max.x - corner.0).ceil() as u8,
        y0: (min.y - corner.1).floor() as u8,
        y1: (max.y - corner.1).ceil() as u8,
    }
}

/// The triangles of a box, as `corner` numbers them.
const SIDES: [usize; 36] = [
    0, 3, 1, 0, 2, 3, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 7, 3, 2, 6, 7, 0, 6, 2, 0, 4, 6, 1, 3,
    7, 1, 7, 5,
];

/// Of a box: x, then y, then z.
fn corner(b: &Box3, i: usize) -> Vec3 {
    vec3(
        if i & 1 != 0 { b.max.x } else { b.min.x },
        if i & 2 != 0 { b.max.y } else { b.min.y },
        if i & 4 != 0 { b.max.z } else { b.min.z },
    )
}

#[derive(Clone)]
pub struct World {
    pub veils: Vec<Veil>,
    /// Those one can climb or slide along.
    pub ropes: std::sync::Arc<Vec<Rope>>,
    tri: Vec<Tri>,
    /// The first is what never moves.
    parts: Vec<Part>,
    loose: Vec<Loose>,
    start: Vec<u32>,
    items: Vec<Item>,
    x0: f32,
    y0: f32,
    nx: i32,
    ny: i32,
}

impl World {
    /// Nothing that stays is in it.
    pub fn is_empty(&self) -> bool {
        self.tri.is_empty()
    }
}

impl Default for World {
    fn default() -> Self {
        Self {
            veils: Vec::new(),
            ropes: Default::default(),
            tri: Vec::new(),
            parts: vec![Part::default()],
            loose: Vec::new(),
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
        self.tri.push(Tri::new([a, b, c], who, surface, part));
        self.part_mut(part);
    }

    fn part_mut(&mut self, part: i32) -> &mut Part {
        let k = (part + 1) as usize;
        if k >= self.parts.len() {
            self.parts.resize(k + 1, Part::default());
        }
        &mut self.parts[k]
    }

    pub fn add_box(&mut self, b: &Box3, who: Blocks, surface: i32) {
        for q in SIDES.chunks_exact(3) {
            let [a, b, c] = [q[0], q[2], q[1]].map(|i| corner(b, i));
            self.add_triangle(a, b, c, who, surface, -1);
        }
    }

    /// The farthest a part goes, before `prepare`. Up and down needs no warning.
    pub fn part_reaches(&mut self, part: i32, way: Vec3) {
        self.part_mut(part).reach = way;
    }

    /// It turns around the vertical line there. Before `prepare`.
    pub fn part_turns(&mut self, part: i32, hinge: Vec3) {
        let p = self.part_mut(part);
        (p.hinge, p.turns) = (hinge, true);
    }

    /// A few solids that come and go at any time. `corners`: x, then y, then z.
    pub fn set_loose(&mut self, id: i32, corners: &[Vec3; 8], who: Blocks, surface: i32) {
        self.drop_loose(id);
        let mut around = Box3 {
            min: corners[0],
            max: corners[0],
        };
        for p in corners {
            let b = &mut around;
            b.min = vec3(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z));
            b.max = vec3(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z));
        }
        let one = |q: &[usize]| Tri {
            body: 0xF000_0000 + id as u32,
            ..Tri::new([q[0], q[2], q[1]].map(|i| corners[i]), who, surface, -1)
        };
        let tri = SIDES.chunks_exact(3).map(one).collect();
        self.loose.push(Loose { id, around, tri });
    }

    pub fn drop_loose(&mut self, id: i32) {
        self.loose.retain(|l| l.id != id);
    }

    /// Before adding many.
    pub fn expect(&mut self, more: usize) {
        self.tri.reserve(more);
    }

    pub fn triangles(&self) -> usize {
        self.tri.len()
    }

    /// `by`: from where its triangles were added, after turning (radians) around its hinge.
    pub fn move_part(&mut self, part: i32, by: Vec3, gone: bool, turn: f32) {
        if let Some(p) = self.parts.get_mut((part + 1) as usize) {
            (p.sin, p.cos) = turn.sin_cos();
            (p.by, p.gone) = (by, gone);
        }
    }

    /// Call after the last add.
    pub fn prepare(&mut self) {
        if self.tri.is_empty() {
            return;
        }
        let (tri, parts) = (&self.tri, &self.parts);
        let (bodies, grid) = std::thread::scope(|s| {
            // small worlds are not worth a thread
            if tri.len() < 2000 {
                (bodies_of(tri), Grid::of(tri, parts))
            } else {
                let bodies = s.spawn(|| bodies_of(tri));
                let grid = Grid::of(tri, parts);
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
        let mut touch = |t: &Tri| {
            let part = &self.parts[t.part as usize];
            if part.gone {
                return;
            }
            let p = part.inside(feet); // the capsule moves instead of the part
            if t.who == Blocks::BulletsAndSight
                || t.zmin > p.z + height
                || t.zmax < p.z
                || t.xmin > p.x + radius
                || t.xmax < p.x - radius
                || t.ymin > p.y + radius
                || t.ymax < p.y - radius
            {
                return;
            }
            let z0 = p.z + radius;
            let z1 = z0.max(p.z + height - radius);
            let (s, q) = near_segment_triangle(p, z0, z1, t.a, t.b, t.c);
            let mut d = s - q;
            let d2 = dot(d, d);
            if d2 >= radius * radius {
                return;
            }
            let dist = d2.sqrt();
            let background = radius - dist;
            if background < r.background - TIE {
                return;
            }
            let mut f = cross(t.b - t.a, t.c - t.a);
            f = f * (1.0 / dot(f, f).sqrt());
            // the edge of a floor also belongs to its side: the flattest of the two says what is touched
            let touched = part.outside(q);
            let apart = touched - r.point;
            if r.found && dot(apart, apart) < TIE {
                r.face_z = r.face_z.max(f.z.abs());
                return;
            }
            if background <= r.background {
                return;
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
                n: part.outwards(d),
                point: touched,
                face_z: f.z.abs(),
                found: true,
            };
        };
        let (low, high) = (
            feet - vec3(radius, radius, 0.0),
            feet + vec3(radius, radius, height),
        );
        for y in ay..=by {
            for x in ax..=bx {
                let near = around(self.corner_of(x, y), low, high);
                for i in self.in_cell(x, y).iter().filter(|i| near.meets(i)) {
                    touch(&self.tri[i.tri as usize]);
                }
            }
        }
        for l in &self.loose {
            let b = &l.around;
            if b.min.x <= high.x
                && b.max.x >= low.x
                && b.min.y <= high.y
                && b.max.y >= low.y
                && b.min.z <= high.z
                && b.max.z >= low.z
            {
                l.tri.iter().for_each(&mut touch);
            }
        }
        r
    }

    fn corner_of(&self, x: i32, y: i32) -> (f32, f32) {
        (self.x0 + x as f32 * CELL, self.y0 + y as f32 * CELL)
    }

    #[inline]
    fn in_cell(&self, x: i32, y: i32) -> &[Item] {
        let c = y as usize * self.nx as usize + x as usize;
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }

    /// Calls `visit(triangle, t, normal)` for each triangle the ray crosses before `until`, and goes on until what it returns. The same
    /// triangle may come more than once.
    fn along(
        &self,
        from: Vec3,
        d: Vec3,
        with_invisible: bool,
        mut until: f32,
        mut visit: impl FnMut(&Tri, f32, Vec3) -> f32,
    ) {
        if self.start.is_empty() {
            return;
        }
        let skipped = if with_invisible {
            Blocks::BulletsAndSight
        } else {
            Blocks::Player
        };
        let mut meet = |t: &Tri, part: &Part, until: &mut f32| {
            let way = part.inwards(d);
            let (e1, e2) = (t.b - t.a, t.c - t.a);
            let p = cross(way, e2);
            let det = dot(e1, p);
            if det.abs() < 1e-6 {
                return;
            }
            let v = part.inside(from) - t.a;
            let a = dot(v, p) / det;
            if !(0.0..=1.0).contains(&a) {
                return;
            }
            let q = cross(v, e1);
            let b = dot(way, q) / det;
            if b < 0.0 || a + b > 1.0 {
                return;
            }
            let h = dot(e2, q) / det;
            if h < 0.0 || h >= *until {
                return;
            }
            let n = cross(e1, e2);
            *until = visit(t, h, part.outwards(n * (1.0 / dot(n, n).sqrt())));
        };
        for l in &self.loose {
            let (b, to) = (&l.around, from + d);
            if from.x.max(to.x) < b.min.x
                || from.x.min(to.x) > b.max.x
                || from.y.max(to.y) < b.min.y
                || from.y.min(to.y) > b.max.y
                || from.z.max(to.z) < b.min.z
                || from.z.min(to.z) > b.max.z
            {
                continue;
            }
            for t in l.tri.iter().filter(|t| t.who != skipped) {
                meet(t, &self.parts[0], &mut until);
            }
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
            let (n0, n1) = (a0 + da * s0, a0 + da * s1);
            let (a1, a2) = (n0.min(n1) - ROOM, n0.max(n1) + ROOM);
            let (b1, b2) = (m0.min(m1) - ROOM, m0.max(m1) + ROOM);
            let (least, most) = if by_x {
                (vec3(a1, b1, low), vec3(a2, b2, high))
            } else {
                (vec3(b1, a1, low), vec3(b2, a2, high))
            };
            for j in lowest..=highest {
                let (x, y) = if by_x { (k, j) } else { (j, k) };
                let near = around(self.corner_of(x, y), least, most);
                for i in self.in_cell(x, y).iter().filter(|i| near.meets(i)) {
                    let t = &self.tri[i.tri as usize];
                    let part = &self.parts[t.part as usize];
                    if t.zmax + part.by.z < low
                        || t.zmin + part.by.z > high
                        || t.who == skipped
                        || part.gone
                    {
                        continue;
                    }
                    meet(t, part, &mut until);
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
        self.along(from, d, with_invisible, 1.0, |t, h, n| {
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

    /// What a line down finds first, of the surfaces that have a type. `untyped`: it only found ones that have none.
    pub fn step_under(&self, from: Vec3, until: Vec3, untyped: i32) -> RayHit {
        let (mut first, mut typed) = (RayHit::default(), 1.0f32);
        let mut surface = untyped;
        self.along(from, until - from, false, 1.0, |t, h, n| {
            if !first.found || h < first.t {
                first = RayHit {
                    t: h,
                    n,
                    found: true,
                    ..Default::default()
                };
            }
            if i32::from(t.surface) != UNTYPED && h < typed {
                (typed, surface) = (h, i32::from(t.surface));
            }
            1.0
        });
        first.surface = surface;
        first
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
        self.along(from, d, false, 1.0, |t, h, n| {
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
        self.is_open(from, until)
    }

    /// The same without the smoke: no wall between, and the glass of one window is not one. Two leave too little light.
    pub fn is_open(&self, from: Vec3, until: Vec3) -> bool {
        const ONE_WINDOW: f32 = 30.0; // cm: what is nearer than this to another is the same window
        let d = until - from;
        let (mut first, mut last, mut open) = (1.0f32, 0.0f32, true);
        let mut nearest = 1.0;
        self.along(from, d, false, 1.0, |t, h, n| {
            if t.clear {
                // only the face turned to who looks is drawn; n points into the glass
                if dot(n, d) > 0.0 {
                    (first, last) = (first.min(h), last.max(h));
                }
            } else {
                (nearest, open) = (h, false);
            }
            nearest
        });
        open && (last - first) * dot(d, d).sqrt() < ONE_WINDOW
    }

    /// Lets the sight through the triangles that are this glass; `raycast` and `through` still find them. Returns how many they are.
    ///
    /// What stops bullets at a pane is either the drawn triangles themselves or, in a simple pane, the same rectangle cut along the other
    /// diagonal: three corners of the glass, two of them of one triangle and the third in its plane.
    pub fn clear(&mut self, panes: &[Pane]) -> usize {
        const SAME: f32 = 0.1; // the two come from the files by different ways, and differ in the last digits
        let whole = |v: f32| v.floor() as i32;
        let same = |p: Vec3, q: Vec3| dot(p - q, p - q) < SAME * SAME;
        let mut corners: HashMap<[i32; 3], Vec<u32>> = HashMap::new(); // the panes around each place
        let mut of_glass = [false; 256];
        for (i, p) in panes.iter().enumerate() {
            of_glass[p.surface as u8 as usize] = true;
            for v in p.corners {
                for x in whole(v.x - SAME)..=whole(v.x + SAME) {
                    for y in whole(v.y - SAME)..=whole(v.y + SAME) {
                        for z in whole(v.z - SAME)..=whole(v.z + SAME) {
                            let l = corners.entry([x, y, z]).or_default();
                            if l.last() != Some(&(i as u32)) {
                                l.push(i as u32);
                            }
                        }
                    }
                }
            }
        }
        let at = |v: Vec3| {
            let found = corners.get(&[whole(v.x), whole(v.y), whole(v.z)]);
            found
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|&i| &panes[i as usize])
        };
        let has = |p: &Pane, v: Vec3| p.corners.iter().any(|c| same(*c, v));
        let is_pane = |t: &Tri| {
            let v = [t.a, t.b, t.c];
            let surface = i32::from(t.surface);
            // two corners in one pane: one of the first two is always there
            v[..2].iter().flat_map(|v| at(*v)).any(|p| {
                let shared = v.map(|v| has(p, v));
                if p.surface != surface {
                    return false;
                }
                match shared.iter().filter(|s| **s).count() {
                    3 => true,
                    2 => {
                        let other = v[shared.iter().position(|s| !s).unwrap_or(0)];
                        let [a, b, c] = p.corners;
                        let n = cross(b - a, c - a);
                        let off = dot(other - a, n);
                        off * off < SAME * SAME * dot(n, n)
                            && at(other).any(|o| o.surface == surface && has(o, other))
                    }
                    _ => false,
                }
            })
        };
        let mut found = 0;
        for t in &mut self.tri {
            if t.who != Blocks::Player && !t.clear && of_glass[t.surface as usize] && is_pane(t) {
                t.clear = true;
                found += 1;
            }
        }
        found
    }
}

struct Grid {
    start: Vec<u32>,
    items: Vec<Item>,
    x0: f32,
    y0: f32,
    nx: i32,
    ny: i32,
}

impl Grid {
    fn of(tri: &[Tri], parts: &[Part]) -> Grid {
        let (mut x0, mut y0, mut x1, mut y1) = (1e30f32, 1e30f32, -1e30f32, -1e30f32);
        for t in tri {
            x0 = x0.min(t.xmin);
            y0 = y0.min(t.ymin);
            x1 = x1.max(t.xmax);
            y1 = y1.max(t.ymax);
        }
        // A backdrop can be kilometers wide (Summit): the grid stays over the middle of the triangles, and its edges hold what is out of it.
        const MOST: i32 = 2000;
        let fit = |base: &mut f32, most: f32, axis: fn(Vec3) -> f32| {
            let n = (((most - *base) / CELL) as i32).saturating_add(1);
            if n <= MOST {
                return n.max(1);
            }
            let mut middles: Vec<f32> = tri.iter().step_by(16).map(|t| axis(t.a)).collect();
            let half = middles.len() / 2;
            let middle = *middles.select_nth_unstable_by(half, f32::total_cmp).1;
            let wide = MOST as f32 * CELL;
            *base = (middle - wide / 2.0).clamp(*base, most - wide);
            MOST
        };
        let nx = fit(&mut x0, x1, |v| v.x);
        let ny = fit(&mut y0, y1, |v| v.y);
        let each = |f: &mut dyn FnMut(i32, i32, u32)| {
            for (i, t) in tri.iter().enumerate() {
                let part = &parts[t.part as usize];
                let w = part.reach; // what moves is in every cell of its way
                let mut xs = [t.xmin + w.x.min(0.0), t.xmax + w.x.max(0.0)];
                let mut ys = [t.ymin + w.y.min(0.0), t.ymax + w.y.max(0.0)];
                if part.turns {
                    let h = part.hinge;
                    let away = |p: Vec3| (p.x - h.x).hypot(p.y - h.y);
                    let far = max3(away(t.a), away(t.b), away(t.c));
                    xs = [h.x - far, h.x + far];
                    ys = [h.y - far, h.y + far];
                }
                let [ax, bx] = xs.map(|x| cell(x, x0, nx));
                let [ay, by] = ys.map(|y| cell(y, y0, ny));
                for y in ay..=by {
                    for x in ax..=bx {
                        f(x, y, i as u32);
                    }
                }
            }
        };
        let place = |x: i32, y: i32| y as usize * nx as usize + x as usize;
        let mut start = vec![0u32; nx as usize * ny as usize + 1];
        each(&mut |x, y, _| start[place(x, y) + 1] += 1);
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut items = vec![Item::default(); *start.last().unwrap_or(&0) as usize];
        let mut pos = start.clone();
        each(&mut |x, y, i| {
            let t = &tri[i as usize];
            let to = &mut items[pos[place(x, y)] as usize];
            pos[place(x, y)] += 1;
            *to = Item {
                tri: i,
                low: i16::MIN,
                high: i16::MAX,
                x0: 0,
                x1: 255,
                y0: 0,
                y1: 255,
            };
            if t.part > 0 {
                return; // it moves
            }
            let corner = (x0 + x as f32 * CELL, y0 + y as f32 * CELL);
            let (min, max) = (vec3(t.xmin, t.ymin, t.zmin), vec3(t.xmax, t.ymax, t.zmax));
            let a = around(corner, min, max);
            (to.low, to.high) = (a.low, a.high);
            (to.x0, to.x1, to.y0, to.y1) = (a.x0, a.x1, a.y0, a.y1);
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
    let room = (tri.len() * 4 + 16).next_power_of_two();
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

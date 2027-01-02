//! Gloved hands and sleeves. A hand is modelled as one soft body: bones with thickness that melt into each other, turned into a
//! mesh. Its guards are cut out of the same body a little further out, so that they lie on it like moulded pieces.

use crate::kit::Maker;
use crate::kit::brush::cloud;
use crate::scene::Material::{self, Bricks, Cobblestone, Polymer};
use glam::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub struct Colors {
    pub glove: u32,
    pub guard: u32,
    pub accent: u32,
    pub dark: u32,
    pub cloth: u32,
}

/// Made for walls, but a hundred times smaller small stones are the grain of leather, and rows of bricks a weave.
const LEATHER: Material = Cobblestone;
const CLOTH: Material = Bricks;
pub fn fine(model: &mut crate::assets::Model) {
    let code = |m: Material| crate::assets::part_code(m, None) >> 24 & 15;
    for v in &mut model.mesh.vertices {
        let m = v.part >> 24 & 15;
        let k = if m == code(LEATHER) {
            120.0
        } else if m == code(CLOTH) {
            95.0
        } else {
            7.0
        };
        v.uv = v.uv.map(|x| x * k);
    }
}

/// Things that are sewn onto a surface. `far` is the distance from it.
struct Needle<'a> {
    far: &'a dyn Fn(Vec3) -> f32,
}
impl Needle<'_> {
    /// The place on the surface nearest to this one, and the way out.
    fn down(&self, mut p: Vec3) -> (Vec3, Vec3) {
        let mut n = Vec3::Y;
        for _ in 0..4 {
            let e = 0.06;
            let g = |d: Vec3| (self.far)(p + d * e) - (self.far)(p - d * e);
            n = vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(n);
            p -= n * (self.far)(p).clamp(-0.6, 0.6);
        }
        (p, n)
    }
    fn walk(&self, path: &[Vec3], step: f32) -> Vec<(Vec3, Vec3)> {
        let long: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        let n = (long / step).ceil().max(2.0) as usize;
        (0..=n)
            .map(|i| self.down(crate::kit::brush::through(path, i as f32 / n as f32)))
            .collect()
    }
    /// A raised cord, `high` above the surface.
    fn cord(&self, m: &mut Maker, path: &[Vec3], wide: f32, high: f32) {
        let all = self.walk(path, 0.5);
        let n = all.len();
        let rows: Vec<[(Vec3, Vec3); 4]> = (0..n)
            .map(|i| {
                let (p, up) = all[i];
                let way = (all[(i + 1).min(n - 1)].0 - all[i.max(1) - 1].0).normalize_or(Vec3::X);
                let side = way.cross(up).normalize_or(Vec3::Z);
                let k = if i == 0 || i == n - 1 { 0.3 } else { 1.0 };
                [
                    (-1.0, -0.04, -1.2),
                    (-0.4, high * k, -0.45),
                    (0.4, high * k, 0.45),
                    (1.0, -0.04, 1.2),
                ]
                .map(|(s, h, t)| {
                    (
                        p + side * s * wide * 0.5 * k + up * h,
                        (up + side * t).normalize(),
                    )
                })
            })
            .collect();
        for w in rows.windows(2) {
            for k in 0..3 {
                let q = [w[0][k], w[0][k + 1], w[1][k + 1], w[1][k]];
                let own = (q[1].0 - q[0].0).cross(q[2].0 - q[0].0);
                let q = if own.dot(q[0].1 + q[1].1) < 0.0 {
                    [q[3], q[2], q[1], q[0]]
                } else {
                    q
                };
                m.tri([q[0].0, q[1].0, q[2].0], [q[0].1, q[1].1, q[2].1]);
                m.tri([q[0].0, q[2].0, q[3].0], [q[0].1, q[2].1, q[3].1]);
            }
        }
    }
    /// Short threads one after another.
    fn stitches(&self, m: &mut Maker, path: &[Vec3], long: f32) {
        let all = self.walk(path, long * 0.5);
        for w in all.chunks(3).filter(|w| w.len() == 3) {
            let (a, b, up) = (w[0].0, w[2].0.lerp(w[1].0, 0.35), w[1].1);
            let side = (b - a).cross(up).normalize_or(Vec3::Z) * 0.045;
            let top = (a + b) * 0.5 + up * 0.075;
            let feet = [
                a + side * 0.6,
                b + side * 0.6,
                b - side * 0.6,
                a - side * 0.6,
            ]
            .map(|p| p + up * 0.005);
            let (l, r) = (top + side, top - side);
            for t in [
                [feet[0], feet[1], l],
                [feet[2], feet[3], r],
                [feet[1], feet[2], l],
                [feet[2], r, l],
                [feet[3], feet[0], l],
                [feet[3], l, r],
            ] {
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(up);
                let (t, n) = if n.dot(up) < 0.0 {
                    ([t[2], t[1], t[0]], -n)
                } else {
                    (t, n)
                };
                m.tri(t, [n.lerp(up, 0.4).normalize(); 3]);
            }
        }
    }
    /// A flat round head.
    fn rivet(&self, m: &mut Maker, at: Vec3, r: f32) {
        let (p, up) = self.down(at);
        m.turned(p, Quat::from_rotation_arc(Vec3::Y, up), |m| {
            m.lathe(
                &[
                    (r * 1.15, -0.05),
                    (r * 1.1, 0.06),
                    (r * 0.7, 0.13),
                    (r * 0.3, 0.14),
                    (0.0, 0.10),
                ],
                10,
            )
        });
    }
}

/// A bone from a to b with its thickness at both ends.
struct Bone {
    a: Vec3,
    b: Vec3,
    ra: f32,
    rb: f32,
}
impl Bone {
    fn far(&self, p: Vec3) -> f32 {
        let d = self.b - self.a;
        let t = ((p - self.a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        p.distance(self.a + d * t) - (self.ra + (self.rb - self.ra) * t)
    }
}
/// The smaller of both, melted together over this distance.
fn melt(a: f32, b: f32, soft: f32) -> f32 {
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - h * h * soft * 0.25
}

/// The surface where `f` is zero, between two corners.
fn net(m: &mut Maker, low: Vec3, high: Vec3, cell: f32, f: &dyn Fn(Vec3) -> f32) {
    let n = ((high - low) / cell).ceil().as_ivec3() + 1;
    let at = |i: IVec3| low + i.as_vec3() * cell;
    let id = |i: IVec3| ((i.z * n.y + i.y) * n.x + i.x) as usize;
    // Far from the surface nothing has to be looked at closely.
    const BIG: i32 = 4;
    let mut v = vec![f32::MAX; (n.x * n.y * n.z) as usize];
    let reach = BIG as f32 * cell * 1.8;
    for z in (0..n.z).step_by(BIG as usize) {
        for y in (0..n.y).step_by(BIG as usize) {
            for x in (0..n.x).step_by(BIG as usize) {
                let first = vec3(x as f32, y as f32, z as f32);
                let d = f(low + (first + BIG as f32 * 0.5) * cell);
                for k in z..(z + BIG).min(n.z) {
                    for j in y..(y + BIG).min(n.y) {
                        for i in x..(x + BIG).min(n.x) {
                            let p = IVec3::new(i, j, k);
                            v[id(p)] = if d.abs() > reach { d } else { f(at(p)) };
                        }
                    }
                }
            }
        }
    }
    let mut spot = vec![u32::MAX; v.len()];
    let mut points: Vec<(Vec3, Vec3)> = vec![];
    let corner = |c: i32| IVec3::new(c & 1, c >> 1 & 1, c >> 2);
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let i = IVec3::new(x, y, z);
                let d: [f32; 8] = std::array::from_fn(|c| v[id(i + corner(c as i32))]);
                if d.iter().all(|d| *d < 0.0) || d.iter().all(|d| *d >= 0.0) {
                    continue;
                }
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for a in 0..8usize {
                    for bit in [1, 2, 4] {
                        let b = a | bit;
                        if b != a && (d[a] < 0.0) != (d[b] < 0.0) {
                            let t = d[a] / (d[a] - d[b]);
                            sum += corner(a as i32)
                                .as_vec3()
                                .lerp(corner(b as i32).as_vec3(), t);
                            count += 1.0;
                        }
                    }
                }
                let mut p = at(i) + sum / count * cell;
                let e = cell * 0.35;
                let slope = |p: Vec3| {
                    vec3(
                        f(p + Vec3::X * e) - f(p - Vec3::X * e),
                        f(p + Vec3::Y * e) - f(p - Vec3::Y * e),
                        f(p + Vec3::Z * e) - f(p - Vec3::Z * e),
                    ) / (2.0 * e)
                };
                let g = slope(p);
                // Onto the surface itself.
                p -= (g * f(p) / g.length_squared().max(0.2)).clamp_length_max(cell * 0.5);
                spot[id(i)] = points.len() as u32;
                points.push((p, slope(p).normalize_or(Vec3::Y)));
            }
        }
    }
    let mut faces = vec![];
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let i = IVec3::new(x, y, z);
                for axis in 0..3 {
                    let (u, w) = (
                        [IVec3::Y, IVec3::Z, IVec3::X][axis],
                        [IVec3::Z, IVec3::X, IVec3::Y][axis],
                    );
                    let next = i + [IVec3::X, IVec3::Y, IVec3::Z][axis];
                    let (a, b) = (v[id(i)] < 0.0, v[id(next)] < 0.0);
                    if a == b {
                        continue;
                    }
                    let mut q = [i - u - w, i - w, i, i - u].map(|k| spot[id(k)]);
                    if q.contains(&u32::MAX) {
                        continue;
                    }
                    if b {
                        q.reverse();
                    }
                    let q = q.map(|k| points[k as usize]);
                    for t in [[0, 1, 2], [0, 2, 3]] {
                        let t = t.map(|k| q[k]);
                        let own = (t[1].0 - t[0].0).cross(t[2].0 - t[0].0);
                        if own.length_squared() > 1e-10 {
                            let own = own.normalize();
                            faces.push((
                                t.map(|t| t.0),
                                t.map(|t| if t.1.dot(own) > 0.55 { t.1 } else { own }),
                                0,
                            ));
                        }
                    }
                }
            }
        }
    }
    for (p, n, _) in crate::levels::thin(&faces, 0.02) {
        m.tri(p, n);
    }
}

/// How far a point is from a rounded shape with these corners, negative inside.
fn outline(p: Vec2, corners: &[Vec2], round: f32) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        let e = b - a;
        d = d.min(p.distance(a + e * ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0)));
        if (a.y > p.y) != (b.y > p.y) && p.x < e.x * (p.y - a.y) / e.y + a.x {
            inside = !inside;
        }
    }
    if inside { -d - round } else { d - round }
}

/// A hand whose palm lies on something `w` * 2 thick, in its own space: x along the fingers, y from the small finger to the index
/// finger, and z to the back of the hand, times `side`.
pub fn hand(
    m: &mut Maker,
    side: f32,
    w: f32,
    fingers: &[Vec<Vec3>; 4],
    thumb: &[Vec3],
    wrist: Vec3,
    to: Vec3,
    c: &Colors,
) {
    let z = |v: f32| side * v;
    let knuckle = |i: usize| fingers[i][0];
    let mut palm: Vec<Bone> = (0..4)
        .map(|i| {
            let k = knuckle(i);
            Bone {
                a: vec3(-4.3, k.y * 0.62 - 0.3, z(w * 0.55 + 1.0)),
                b: k,
                ra: 1.25,
                rb: 1.02,
            }
        })
        .collect();
    // The ball of the thumb, the heel of the hand, and the wrist.
    palm.push(Bone {
        a: wrist + vec3(0.9, 0.6, 0.0),
        b: thumb[0] + vec3(0.4, -0.3, 0.0),
        ra: 1.5,
        rb: 1.3,
    });
    palm.push(Bone {
        a: wrist + vec3(0.7, -0.5, 0.0),
        b: vec3(-2.6, -2.6, z(w * 0.5 + 0.5)),
        ra: 1.5,
        rb: 1.15,
    });
    palm.push(Bone {
        a: wrist + to * 5.0,
        b: wrist - to * 0.3,
        ra: 2.1,
        rb: 1.95,
    });
    let chain = |path: &[Vec3], r: f32| -> Vec<Bone> {
        (0..path.len() - 1)
            .map(|i| {
                let t = |i: usize| r * (1.0 - 0.2 * i as f32 / (path.len() - 1) as f32);
                Bone {
                    a: path[i],
                    b: path[i + 1],
                    ra: t(i),
                    rb: t(i + 1),
                }
            })
            .collect()
    };
    let digits: Vec<(Vec<Bone>, f32)> = fingers
        .iter()
        .enumerate()
        .map(|(i, p)| (chain(p, [0.93, 0.96, 0.92, 0.82][i]), 0.14))
        .chain([(chain(thumb, 1.06), 0.7)])
        .collect();
    let body = |p: Vec3| {
        let base = palm
            .iter()
            .map(|b| b.far(p))
            .reduce(|a, b| melt(a, b, 0.9))
            .unwrap_or(9.0);
        let mut all = f32::MAX;
        for (bones, _) in &digits {
            let d = bones
                .iter()
                .map(|b| b.far(p))
                .reduce(|a, b| melt(a, b, 0.3))
                .unwrap_or(9.0);
            // Cloth gathers a little at the joints.
            all = melt(all, d, 0.12);
        }
        melt(all, base, 0.55)
    };
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for b in palm.iter().chain(digits.iter().flat_map(|d| &d.0)) {
        for (p, r) in [(b.a, b.ra), (b.b, b.rb)] {
            (low, high) = (low.min(p - r - 0.4), high.max(p + r + 0.4));
        }
    }
    m.paint(LEATHER, c.glove);
    net(m, low, high, 0.27, &body);

    // Guards: the back of the hand with a cut in it, one over each knuckle, and one on the first bone of each finger.
    let back = z(w + 1.2);
    let plate = [
        vec2(-4.5, -1.7),
        vec2(-1.7, -3.1),
        vec2(-1.15, -0.5),
        vec2(-1.35, 2.5),
        vec2(-4.2, 1.5),
        vec2(-5.1, 0.0),
    ];
    let cut = [
        vec2(-4.3, -0.35),
        vec2(-2.3, -0.75),
        vec2(-2.0, -0.35),
        vec2(-4.2, 0.1),
    ];
    let over = |p: Vec3, high: f32| {
        (body(p) - high)
            .max(-(body(p) + 0.1))
            .max((back - p.z) * side - 0.55)
    };
    let wide = vec3(-5.6, -3.7, back - 3.2);
    let far = vec3(-0.6, 3.2, back + 3.2);
    m.paint(Polymer, c.guard);
    net(m, wide, far, 0.2, &|p| {
        let d = outline(p.truncate(), &plate, 0.15);
        // Lower towards its edge, for a slanted rim.
        over(p, 0.42 - ((d + 0.5).max(0.0) * 0.55))
            .max(d)
            .max(-outline(p.truncate(), &cut, 0.1))
    });
    m.paint(Polymer, c.accent);
    net(m, wide, far, 0.16, &|p| {
        over(p, 0.2).max(outline(p.truncate(), &cut, 0.1))
    });
    for (i, path) in fingers.iter().enumerate() {
        let r = [0.93, 0.96, 0.92, 0.82][i];
        let (a, b) = (path[0], path[1]);
        let way = (b - a).normalize();
        let out = (Vec3::Z * side - way * way.z * side).normalize();
        for (from, long, wide, high, paint) in [
            (a - way * 0.15 + out * 0.6, 0.45, 0.72, 0.34, c.dark),
            (a + (b - a) * 0.62 + out * 0.5, 0.42, 0.62, 0.22, c.guard),
        ] {
            let pad = Bone {
                a: from - way * long,
                b: from + way * long,
                ra: wide * r,
                rb: wide * r * 0.86,
            };
            m.paint(Polymer, paint);
            let (l, h) = (pad.a.min(pad.b) - 1.2, pad.a.max(pad.b) + 1.2);
            net(m, l, h, 0.17, &|p| {
                (body(p) - high).max(-(body(p) + 0.08)).max(pad.far(p))
            });
        }
    }

    let needle = Needle { far: &body };
    for (i, path) in fingers
        .iter()
        .map(|f| f.as_slice())
        .chain([thumb])
        .enumerate()
    {
        let r = [0.93, 0.96, 0.92, 0.82, 1.0][i];
        let bend = (path[1] - path[0])
            .cross(path[2] - path[1])
            .normalize_or(Vec3::Y);
        // A seam along both sides of each finger, and folds over its joints.
        for s in [-1.0, 1.0] {
            let line: Vec<Vec3> = path.iter().map(|p| *p + bend * s * r).collect();
            m.paint(LEATHER, c.dark);
            needle.cord(m, &line, 0.17, 0.07);
        }
        for k in 1..path.len() - 1 {
            let (way, next) = (
                (path[k] - path[k - 1]).normalize(),
                (path[k + 1] - path[k]).normalize(),
            );
            let out = (way - next).normalize_or(Vec3::Z * side);
            for d in [-0.36, 0.0, 0.36] {
                let mid = path[k] + (way + next).normalize_or(way) * d;
                let arc: Vec<Vec3> = (-3..=3)
                    .map(|a| {
                        let a = a as f32 * 0.34;
                        mid + (out * a.cos() + bend * a.sin()) * r
                    })
                    .collect();
                m.paint(LEATHER, c.glove);
                needle.cord(m, &arc, 0.2, 0.065);
            }
        }
    }
    // Two rows of thread around the guard on the back of the hand, and a strap with its buckle.
    m.paint(Polymer, c.accent);
    let grown = |by: f32| -> Vec<Vec3> {
        let middle = vec2(-2.9, -0.5);
        plate
            .iter()
            .chain([&plate[0]])
            .map(|p| {
                let d = *p - middle;
                (middle + d * (1.0 + by / d.length())).extend(back)
            })
            .collect()
    };
    for w in grown(0.42).windows(2) {
        needle.stitches(m, w, 0.42);
    }
    let (o, q) = (
        to.any_orthonormal_vector(),
        to.cross(to.any_orthonormal_vector()),
    );
    let band = |d: f32| -> Vec<Vec3> {
        (0..=20)
            .map(|k| {
                let a = k as f32 / 20.0 * TAU;
                wrist - to * d + (o * a.cos() + q * a.sin()) * 2.0
            })
            .collect()
    };
    m.paint(LEATHER, c.dark);
    needle.cord(m, &band(0.25), 0.9, 0.16);
    m.paint(Polymer, c.accent);
    needle.stitches(m, &band(0.02), 0.4);
    needle.stitches(m, &band(0.5), 0.4);
    for (x, y) in [(-4.3, 1.0), (-1.75, 1.7), (-2.0, -2.3), (-4.1, -1.35)] {
        let on = Needle {
            far: &|p| body(p) - 0.36,
        };
        m.paint(Polymer, c.dark);
        on.rivet(m, vec3(x, y, back), 0.17);
    }
}

/// From the wrist to the elbow: the cuff of the glove, a fitted sleeve, and a long pointed guard along the outside of the arm.
pub fn sleeve(m: &mut Maker, wrist: Vec3, to: Vec3, above: Vec3, c: &Colors) {
    let outer = (above - to * above.dot(to)).normalize_or(to.any_orthonormal_vector());
    let side = to.cross(outer);
    // An arm is wider than it is thick.
    let p = |t: f32, a: f32, r: f32| {
        wrist + to * t + (outer * a.cos() * 0.9 + side * a.sin() * 1.04) * r
    };
    let ring = |t: f32, r: &dyn Fn(f32) -> f32| -> Vec<Vec3> {
        (0..32)
            .map(|k| {
                let a = k as f32 / 32.0 * TAU;
                p(t, a, r(a))
            })
            .collect()
    };
    let mut round = |paint, color: u32, profile: &[(f32, f32)], crease: f32| {
        m.paint(paint, color);
        m.skin(
            &profile
                .iter()
                .map(|(t, r)| ring(*t, &|_| *r))
                .collect::<Vec<_>>(),
            crease,
            false,
        );
    };
    // The cuff stands out in two steps, each with a slanted rim.
    round(
        CLOTH,
        c.dark,
        &[(0.4, 1.9), (1.2, 2.25), (2.6, 2.42), (4.4, 2.7)],
        60.0,
    );
    round(
        Polymer,
        c.dark,
        &[
            (1.2, 2.1),
            (1.3, 2.5),
            (1.5, 2.62),
            (2.7, 2.72),
            (2.9, 2.6),
            (3.0, 2.3),
        ],
        30.0,
    );
    round(
        Polymer,
        c.guard,
        &[
            (3.9, 2.4),
            (4.0, 2.86),
            (4.3, 3.02),
            (8.4, 3.62),
            (8.9, 3.5),
            (9.0, 3.0),
        ],
        30.0,
    );
    round(
        Polymer,
        c.accent,
        &[
            (7.0, 3.3),
            (7.02, 3.53),
            (7.1, 3.56),
            (7.5, 3.62),
            (7.58, 3.6),
            (7.6, 3.3),
        ],
        30.0,
    );
    let size = |t: f32| {
        3.15 + 1.25 * ((t - 8.0) / 26.0).clamp(0.0, 1.0).powf(0.8) + 0.02 * (t - 34.0).max(0.0)
    };
    m.paint(CLOTH, c.cloth);
    let n = 76;
    let rows: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let t = 7.8 + i as f32 / n as f32 * 46.0;
            ring(t, &|a| {
                // Cloth gathers behind the cuff. Further up a few long folds wind around the arm.
                let (x, y) = (a.cos(), a.sin());
                let bunch = (-(t - 8.0) / 5.0).exp();
                let waves = ((t * 1.9 + cloud(vec2(x * 1.2 + 4.0, y * 1.2 + 9.0), 5) * 7.0).sin()
                    * 0.5
                    + 0.5)
                    * 0.34
                    * bunch;
                let turn = cloud(vec2(t * 0.055 + x * 0.35, y * 0.9 + 3.0), 11) - 0.5;
                let ridge = (1.0 - ((turn * 3.0 + a / PI).sin() * 2.6).abs()).max(0.0);
                size(t) + waves + ridge * ridge * 0.26 * (1.0 - bunch)
            })
        })
        .collect();
    m.skin(&rows, 80.0, true);
    // Two long seams with a thread on both sides, a pocket for cards, and a drawn cord behind the cuff.
    let along = |a: f32, t0: f32, t1: f32| -> Vec<Vec3> {
        (0..=24)
            .map(|k| {
                let t = t0 + (t1 - t0) * k as f32 / 24.0;
                p(t, a, size(t) + 0.1)
            })
            .collect()
    };
    let cloth = |q: Vec3| {
        let d = q - wrist;
        let t = d.dot(to);
        let (x, y) = (d.dot(outer) / 0.9, d.dot(side) / 1.04);
        (x * x + y * y).sqrt() - size(t) - 0.17
    };
    let needle = Needle { far: &cloth };
    for a in [1.75, -1.75] {
        m.paint(CLOTH, c.dark);
        needle.cord(m, &along(a, 9.4, 50.0), 0.42, 0.14);
        m.paint(Polymer, c.accent);
        needle.stitches(m, &along(a + 0.1, 9.6, 34.0), 0.55);
        needle.stitches(m, &along(a - 0.1, 9.6, 34.0), 0.55);
    }
    // The cuff: ribs all around, and rivets on its ring.
    let cuff = |r: f32| {
        move |q: Vec3| {
            let d = q - wrist;
            let t = d.dot(to);
            let (x, y) = (d.dot(outer) / 0.9, d.dot(side) / 1.04);
            (x * x + y * y).sqrt() - r - (t - 4.3).max(0.0) * 0.146
        }
    };
    let ring_of = |t: f32, r: f32| -> Vec<Vec3> {
        (0..=24).map(|k| p(t, k as f32 / 24.0 * TAU, r)).collect()
    };
    let hard = cuff(3.02);
    let on = Needle { far: &hard };
    m.paint(Polymer, c.dark);
    for t in [4.9, 6.6, 8.1] {
        on.cord(m, &ring_of(t, 3.1), 0.12, 0.02);
    }
    for k in 0..10 {
        on.rivet(m, p(5.75, (k as f32 + 0.5) / 10.0 * TAU, 3.3), 0.19);
    }
    // Plates along the arm, as wide as the numbers say, in angles, with a ridge in the middle and a slanted rim.
    let plate =
        |m: &mut Maker, turn: f32, t0: f32, t1: f32, widths: &[f32], low: f32, high: f32| {
            const N: usize = 34;
            let rows: Vec<Vec<Vec3>> = (0..=N)
                .map(|i| {
                    let k = i as f32 / N as f32;
                    let t = t0 + (t1 - t0) * k;
                    let wide = crate::kit::brush::through(widths, k).max(0.004);
                    let full = (wide * 4.0 / 0.7).min(1.0);
                    let r = size(t) + low;
                    let mut row: Vec<Vec3> = [
                        (-1.0, 0.0),
                        (-0.8, 0.62),
                        (-0.42, 0.8),
                        (0.0, 1.0),
                        (0.42, 0.8),
                        (0.8, 0.62),
                        (1.0, 0.0),
                    ]
                    .iter()
                    .map(|(u, h)| p(t, turn + u * wide, r + high * h * full))
                    .collect();
                    row.extend([p(t, turn + wide, r - 0.5), p(t, turn - wide, r - 0.5)]);
                    row
                })
                .collect();
            m.skin(&rows, 20.0, true);
        };
    m.paint(Polymer, c.guard);
    plate(
        m,
        0.0,
        9.6,
        33.0,
        &[0.35, 0.82, 0.86, 0.74, 0.5, 0.0],
        0.18,
        0.62,
    );
    // On it: a groove near its rim, rivets, and short ribs towards the elbow.
    let shield = |q: Vec3| {
        let d = q - wrist;
        let t = d.dot(to);
        let (x, y) = (d.dot(outer) / 0.9, d.dot(side) / 1.04);
        let u = (y.atan2(x) / 0.8).abs().min(1.0);
        (x * x + y * y).sqrt() - size(t) - 0.18 - 0.62 * (1.0 - 0.45 * u)
    };
    let on = Needle { far: &shield };
    let edge = |k: f32, s: f32| {
        let t = 9.6 + 23.4 * k;
        p(
            t,
            s * 0.68 * crate::kit::brush::through(&[0.35, 0.82, 0.86, 0.74, 0.5, 0.0], k),
            size(t) + 0.7,
        )
    };
    for s in [-1.0, 1.0] {
        m.paint(Polymer, c.accent);
        on.cord(
            m,
            &(2..=18)
                .map(|k| edge(k as f32 / 20.0, s))
                .collect::<Vec<_>>(),
            0.1,
            0.035,
        );
        m.paint(Polymer, c.dark);
        for k in [0.1, 0.32, 0.54] {
            on.rivet(m, edge(k, s * 0.72), 0.17);
        }
        for k in 0..5 {
            let t = 23.6 + k as f32 * 1.1;
            on.cord(
                m,
                &[
                    p(t, s * 0.07, size(t) + 0.8),
                    p(t + 0.7, s * (0.34 - 0.04 * k as f32), size(t) + 0.7),
                ],
                0.22,
                0.03,
            );
        }
    }
    m.paint(Polymer, c.guard);
    m.paint(Polymer, c.dark);
    plate(m, 0.0, 11.4, 22.0, &[0.0, 0.3, 0.34, 0.2, 0.0], 0.62, 0.34);
    m.paint(Polymer, c.accent);
    plate(m, 0.0, 13.0, 20.0, &[0.0, 0.1, 0.1, 0.0], 0.92, 0.2);
    // A rim of thread around it, and arrows along its ridge.
    let crest = |q: Vec3| {
        let d = q - wrist;
        let t = d.dot(to);
        let (x, y) = (d.dot(outer) / 0.9, d.dot(side) / 1.04);
        let u = (y.atan2(x) / 0.1).abs().min(1.0);
        (x * x + y * y).sqrt() - size(t) - 0.93 - 0.19 * (1.0 - 0.38 * u)
    };
    let on = Needle { far: &crest };
    m.paint(Polymer, c.dark);
    for k in 0..5 {
        let t = 14.4 + k as f32 * 0.95;
        on.cord(
            m,
            &[
                p(t, -0.075, size(t) + 1.1),
                p(t + 0.45, 0.0, size(t) + 1.15),
                p(t, 0.075, size(t) + 1.1),
            ],
            0.2,
            0.03,
        );
    }
    let inlay = |q: Vec3| {
        let d = q - wrist;
        let t = d.dot(to);
        let (x, y) = (d.dot(outer) / 0.9, d.dot(side) / 1.04);
        let u = (y.atan2(x) / 0.32).abs().min(1.0);
        (x * x + y * y).sqrt() - size(t) - 0.62 - 0.34 * (1.0 - 0.38 * u)
    };
    let on = Needle { far: &inlay };
    m.paint(Polymer, c.accent);
    for s in [-1.0, 1.0] {
        let line: Vec<Vec3> = (1..=15)
            .map(|k| {
                let k = k as f32 / 16.0;
                let t = 11.4 + 10.6 * k;
                p(
                    t,
                    s * 0.72 * crate::kit::brush::through(&[0.0, 0.3, 0.34, 0.2, 0.0], k),
                    size(t) + 0.8,
                )
            })
            .collect();
        on.stitches(m, &line, 0.5);
    }
    m.paint(Polymer, c.dark);
    for (t, wide) in [(12.0, 1.1), (23.5, 1.3)] {
        m.skin(
            &[
                (0.0, -0.3),
                (0.1, 0.34),
                (0.3, 0.42),
                (wide - 0.3, 0.42),
                (wide - 0.1, 0.34),
                (wide, -0.3),
            ]
            .iter()
            .map(|(d, g)| ring(t + d, &|_| size(t) + g))
            .collect::<Vec<_>>(),
            30.0,
            false,
        );
        let strap = move |q: Vec3| {
            let d = q - wrist;
            let (x, y) = (d.dot(outer) / 0.9, d.dot(side) / 1.04);
            (x * x + y * y).sqrt() - size(t) - 0.42
        };
        let on = Needle { far: &strap };
        m.paint(Polymer, c.accent);
        on.stitches(m, &ring_of(t + 0.28, size(t) + 0.4), 0.5);
        on.stitches(m, &ring_of(t + wide - 0.28, size(t) + 0.4), 0.5);
        // A buckle on the outside of the arm.
        for s in [1.05, -1.05] {
            m.paint(Polymer, c.guard);
            let corner = |d: f32, a: f32| p(t + d, s + a, size(t) + 0.5);
            on.cord(m, &[corner(-0.15, -0.16), corner(-0.15, 0.16)], 0.2, 0.2);
            on.cord(
                m,
                &[corner(wide + 0.15, -0.16), corner(wide + 0.15, 0.16)],
                0.2,
                0.2,
            );
            on.cord(
                m,
                &[corner(-0.15, 0.16), corner(wide + 0.15, 0.16)],
                0.2,
                0.2,
            );
            on.cord(
                m,
                &[corner(-0.15, -0.16), corner(wide + 0.15, -0.16)],
                0.2,
                0.2,
            );
        }
    }
}

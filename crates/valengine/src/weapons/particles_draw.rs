//! Drawing of the particles: sprites, trails, beams and models.
use crate::math::*;
use crate::render::ball_paint::{Ball, BallPaint};
use crate::render::gpu;
use crate::render::model::Painter;
use crate::render::renderer::{Camera, Renderer};
use crate::skeleton::*;
use crate::weapons::effects::{FxEmitter, FxModel};
use crate::weapons::particles::{
    Alive, Emitting, Particle, Particles, direction, place_of, rotate, spun, unit,
};
use bytemuck::{Pod, Zeroable};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use wgpu::{BufferUsages, IndexFormat};

const ONES: Vec3 = vec3(1.0, 1.0, 1.0);

/// Transparent parts of the owner that share one piece and one priority. They go in the same queue as the effects: first the lowest
/// priority and, when equal, what is farther from the camera, as in Unreal.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub priority: i32,
    pub distance: f32,
    pub bends: bool,
}

/// What the owner of the effects draws in the middle of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// After the opaque effects and before the others; only when there are effects.
    Between,
    /// The layer with this number.
    Layer(usize),
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Sheet {
    pos: [f32; 4],
    before: [f32; 4],
    size: [f32; 4],
    color: [f32; 4],
    din: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Mesh {
    line: [[f32; 4]; 3],
    color: [f32; 4],
    vel: [f32; 4],
    sub: [i32; 4],
    blend: [f32; 4],
    din: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Ribbon {
    pos: [f32; 4],
    before: [f32; 4],
    size: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    din: [f32; 4],
}

fn with(a: Vec3, w: f32) -> [f32; 4] {
    [a.x, a.y, a.z, w]
}

fn moved(t: Vec3) -> Matrix {
    Bone {
        r: Quat::default(),
        t,
        s: ONES,
    }
    .matrix()
}

fn stretched(s: Vec3) -> Matrix {
    Bone {
        r: Quat::default(),
        t: Vec3::default(),
        s,
    }
    .matrix()
}

/// How much the effect makes everything larger.
fn scale_of(m: &Matrix) -> f32 {
    (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt()
}

/// Smallest rotation that takes the X axis to a direction.
fn lay_down(d: Vec3) -> Matrix {
    let w = 1.0 + d.x;
    spun(if w < 1e-4 {
        quat(0.0, 0.0, 1.0, 0.0)
    } else {
        let c = cross(vec3(1.0, 0.0, 0.0), d);
        quat(c.x, c.y, c.z, w).normal()
    })
}

const ACROSS: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn of_axes(x: Vec3, y: Vec3, z: Vec3) -> Matrix {
    [
        x.x, x.y, x.z, 0.0, y.x, y.y, y.z, 0.0, z.x, z.y, z.z, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn axis(k: i32) -> Vec3 {
    let one = |q| if k == q { 1.0 } else { 0.0 };
    vec3(one(0), one(1), one(2))
}

/// Models that turn to the camera: X towards it, locked to an axis or lying along the velocity, with the side the effect asks for facing
/// front.
fn face(e: &FxEmitter, cam: &Camera, pos: Vec3, vel: Vec3, m: &Matrix, spin: f32) -> Matrix {
    let (cy, sy) = (cam.yaw.cos(), cam.yaw.sin());
    let (cp, sp) = (cam.tilt.cos(), cam.tilt.sin());
    let (forward, high) = (vec3(cy * cp, sy * cp, sp), vec3(-cy * sp, -sy * sp, cp));
    let d = if e.faces_direction {
        forward * -1.0
    } else {
        unit(cam.eye - pos)
    };
    let k = e.faces;
    if matches!(k, 0 | 20 | 21) {
        let r = lay_down(d);
        if k == 21 || k == 0 && e.spins_on_axis {
            return times(&spun(rotate(spin / DEGREES, 0.0, 0.0)), &r);
        }
        return r;
    }
    let (x, side, s, wanted);
    if (1..=4).contains(&k) {
        x = d;
        s = if matches!(k, 2 | 4) { -1.0 } else { 1.0 };
        side = k >= 3;
        wanted = high;
    } else {
        let t = (e.axis_lock - 1).max(0);
        let anchored = unit(direction(axis(t % 3), m)) * if t > 2 { -1.0 } else { 1.0 };
        wanted = d;
        if k == 22 {
            let z = if e.axis_lock != 0 { anchored } else { up(1.0) };
            let y = unit(cross(z, d));
            return of_axes(cross(y, z), y, z);
        }
        x = if k < 9 {
            anchored
        } else if length(vel) < 1e-3 {
            return lay_down(d);
        } else {
            unit(vel)
        };
        let j = (k - 5) % 4;
        s = if j & 1 != 0 { -1.0 } else { 1.0 };
        side = j >= 2;
    }
    if side {
        let z = unit(cross(x, wanted * s));
        of_axes(x, cross(z, x), z)
    } else {
        let y = unit(cross(wanted * s, x));
        of_axes(x, y, cross(x, y))
    }
}

/// Connects the particles in the order they were born and, while still emitting, reaches the origin. Between two particles the path is a
/// smooth curve. The width is size X to each side (assumption).
fn weave(e: &FxEmitter, v: &Emitting, i: &Alive, cam: &Camera, r: &mut Vec<u8>) {
    let mut add = |f: &Ribbon| r.extend_from_slice(bytemuck::bytes_of(f));
    if e.beam {
        // a straight strip facing the camera; the texture starts at the back end
        let w = i.way.unwrap_or_default();
        let long = w.head - w.tail;
        if long <= 0.01 {
            return;
        }
        let ends = [w.from + w.dir * w.tail, w.from + w.dir * w.head];
        let p = &v.ps[0];
        let high = unit(cross(w.dir, cam.eye - ends[0]));
        for (k, end) in ends.into_iter().enumerate() {
            let u = k as f32
                * if e.ribbon_step > 0.0 {
                    long / e.ribbon_step
                } else {
                    1.0
                };
            for c in 0..2 {
                let side = if c == 1 { -p.size.x } else { p.size.x };
                add(&Ribbon {
                    pos: with(end + high * side, p.t),
                    before: with(end - w.dir * long, 0.0),
                    size: [p.size.x, p.size.x, p.spin, 0.0],
                    uv: [u, c as f32, u, c as f32],
                    color: p.color,
                    din: p.din,
                });
            }
        }
        return;
    }
    struct Node<'a> {
        pos: Vec3,
        size: f32,
        distant: f32,
        t: f32,
        p: &'a Particle,
    }
    let scale = scale_of(&i.m);
    let mut nodes: Vec<Node> =
        v.ps.iter()
            .map(|p| Node {
                pos: if e.local {
                    transform_point(p.pos, &i.m)
                } else {
                    p.pos
                },
                size: p.size.x * scale,
                distant: p.distant,
                t: p.t,
                p,
            })
            .collect();
    if !v.end && !i.off {
        let o = transform_point(e.origin, &i.m);
        let u = &nodes[nodes.len() - 1];
        // one just born is still at the origin, and what is between them has no direction
        let before = match &nodes[..] {
            [.., a, b] => length(b.pos - a.pos),
            _ => 0.0,
        };
        let away = length(o - u.pos);
        if away > (before * 0.05).max(0.01) {
            let u = Node {
                pos: o,
                size: u.size,
                distant: u.distant + away,
                t: 0.0,
                p: u.p,
            };
            nodes.push(u);
        }
    }
    let n = nodes.len();
    if n < 2 {
        return;
    }
    let mut side = up(1.0);
    // The direction at a node, by unit of length. The last stretch is shorter than the others: with a direction as long as theirs the
    // curve went back on itself and the strip turned over, as a blade across it.
    let along = |k: usize| {
        let (from, to) = (k.saturating_sub(1), (k + 1).min(n - 1));
        let mut long = 0.0;
        for q in from..to {
            long += length(nodes[q + 1].pos - nodes[q].pos);
        }
        if long > 0.0 {
            (nodes[to].pos - nodes[from].pos) * (1.0 / long)
        } else {
            Vec3::default()
        }
    };
    for k in 0..n - 1 {
        let (a, b) = (&nodes[k], &nodes[k + 1]);
        let long = length(b.pos - a.pos);
        let (ta, tb) = (along(k) * long, along(k + 1) * long);
        let parts = (long as i32).clamp(1, 6);
        for j in 0..parts + i32::from(k + 2 == n) {
            let s = j as f32 / parts as f32;
            let (s2, s3) = (s * s, s * s * s);
            let pos = a.pos * (2.0 * s3 - 3.0 * s2 + 1.0)
                + ta * (s3 - 2.0 * s2 + s)
                + b.pos * (3.0 * s2 - 2.0 * s3)
                + tb * (s3 - s2);
            let heading = a.pos * (6.0 * s2 - 6.0 * s)
                + ta * (3.0 * s2 - 4.0 * s + 1.0)
                + b.pos * (6.0 * s - 6.0 * s2)
                + tb * (3.0 * s2 - 2.0 * s);
            let high = match e.ribbon_axis {
                1 => vec3(i.m[8], i.m[9], i.m[10]),
                2 => up(1.0),
                _ => cross(heading, cam.eye - pos),
            };
            if length(high) > 1e-5 {
                side = unit(high);
            }
            let between = |x: f32, y: f32| x + (y - x) * s;
            let size = between(a.size, b.size);
            // once along the whole of it
            let whole = 1.0 - (k as f32 + s) / (n - 1) as f32;
            let u = if e.ribbon_step > 0.0 {
                between(a.distant, b.distant) / e.ribbon_step
            } else {
                whole
            };
            for c in 0..2 {
                let wide = if c == 1 { -size } else { size };
                add(&Ribbon {
                    pos: with(pos + side * wide, between(a.t, b.t)),
                    before: with(pos - heading, 0.0),
                    size: [size, size, a.p.spin, 0.0],
                    // the first coordinate goes once along the whole of it; the second repeats with the distance
                    uv: [whole, c as f32, u, c as f32],
                    color: std::array::from_fn(|c| between(a.p.color[c], b.p.color[c])),
                    din: std::array::from_fn(|c| between(a.p.din[c], b.p.din[c])),
                });
            }
        }
    }
}

/// The box around an effect, which says how far it is.
#[derive(Clone, Copy)]
struct Around {
    smallest: Vec3,
    largest: Vec3,
}

impl Around {
    fn add(&mut self, p: Vec3, half: Vec3) {
        let (a, b) = (p - half, p + half);
        let (s, l) = (self.smallest, self.largest);
        self.smallest = vec3(s.x.min(a.x), s.y.min(a.y), s.z.min(a.z));
        self.largest = vec3(l.x.max(b.x), l.y.max(b.y), l.z.max(b.z));
    }
}

/// The particles of an emitter, all drawn at once.
struct Batch {
    alive: usize,
    emitter: usize,
    /// Where they begin in the corners of this frame.
    from: usize,
    n: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Opaque,
    Bright(i32),
    Bends,
}

/// Where a particle is, and how it moves, in the world.
fn in_world(e: &FxEmitter, p: &Particle, m: &Matrix, eye: Vec3) -> (Vec3, Vec3) {
    let mut o = p.orb;
    if o != Vec3::default() {
        let s = p.orb_spin * 360.0;
        o = direction(o, &spun(rotate(s.x, s.y, s.z)));
    }
    let (mut pos, mut vel) = (p.pos + o, p.vel);
    if e.local {
        pos = transform_point(pos, m);
        vel = direction(vel, m);
    }
    if p.offset != 0.0 {
        pos = pos + unit(eye - pos) * p.offset;
    }
    (pos, vel)
}

fn mesh(
    e: &FxEmitter,
    p: &Particle,
    m: &Matrix,
    cam: &Camera,
    shape: &FxModel,
    around: &mut Around,
) -> Mesh {
    let (pos, vel) = in_world(e, p, m, cam.eye);
    let scale = scale_of(m);
    // the model is first turned as its type says and only then stretched: the other way round, the glow of the Sigil knife went past the
    // tip of the blade
    let mut w = times(
        &moved(e.model_pivot),
        &spun(rotate(p.rpy.x, p.rpy.y, p.rpy.z)),
    );
    w = times(&w, &stretched(p.size));
    w = times(&w, &spun(rotate(p.spin_m.x, p.spin_m.y, p.spin_m.z)));
    let heading = if e.alignment == 4 { p.pos } else { p.vel };
    if matches!(e.alignment, 2 | 4) && length(heading) > 1e-4 {
        w = times(&w, &lay_down(unit(heading)));
    }
    if e.faces >= 0 {
        let own = if e.local { m } else { &IDENTITY };
        w = times(&w, &face(e, cam, pos, vel, own, p.spin));
        for c in &mut w[..15] {
            *c *= scale;
        }
    } else if e.local {
        w = times(&w, m);
        for c in 12..15 {
            w[c] -= m[c];
        }
    } else {
        let own = Bone {
            r: p.inherited,
            t: Vec3::default(),
            s: vec3(scale, scale, scale),
        };
        w = times(&w, &own.matrix());
    }
    w[12] += pos.x;
    w[13] += pos.y;
    w[14] += pos.z;
    let reach = |c: usize| {
        w[c].abs() * shape.half.x + w[c + 4].abs() * shape.half.y + w[c + 8].abs() * shape.half.z
    };
    around.add(
        transform_point(shape.middle, &w),
        vec3(reach(0), reach(1), reach(2)),
    );
    let s = (p.sub as i32).max(0);
    Mesh {
        line: std::array::from_fn(|l| std::array::from_fn(|c| w[c * 4 + l])),
        color: p.color,
        vel: with(unit(vel), length(vel)),
        sub: [
            s % e.columns,
            s / e.columns,
            (s + 1) % e.columns,
            (s + 1) / e.columns,
        ],
        blend: [p.sub - (p.sub as i32) as f32, p.t, 0.0, 0.0],
        din: p.din,
    }
}

fn sheet(
    e: &FxEmitter,
    p: &Particle,
    m: &Matrix,
    back: &Matrix,
    cam: &Camera,
    around: &mut Around,
) -> Sheet {
    let (pos, vel) = in_world(e, p, m, cam.eye);
    let scale = scale_of(m);
    let side = p.size.x.abs().max(p.size.y.abs()) * scale;
    around.add(pos, vec3(side, side, side));
    let (mut q, mut a) = (pos, pos - vel * 0.008);
    if e.local {
        q = transform_point(q, back);
        a = transform_point(a, back);
    }
    let high = if matches!(e.alignment, 0 | 3 | 4) {
        p.size.x
    } else {
        p.size.y
    };
    let sub = if matches!(e.interpolate, 1 | 3) {
        p.sub.floor()
    } else {
        p.sub
    };
    Sheet {
        pos: with(q, p.t),
        before: with(a, 0.0),
        size: [
            p.size.x * scale * p.turns_x,
            high * scale * p.turns_y,
            p.spin,
            sub,
        ],
        color: p.color,
        din: p.din,
    }
}

/// Where the sheets of an emitter face, and how their image is split.
fn sheet_numbers(e: &FxEmitter, m: &Matrix) -> [[f32; 4]; 16] {
    let mut c = [[0.0f32; 4]; 16];
    let own = |k: i32| {
        if e.local {
            unit(direction(axis(k), m))
        } else {
            axis(k)
        }
    };
    // A sheet stretched along its path follows the path even when it is also locked to an axis: with the lock first, the forward streaks
    // of the Popmonz muzzle flash stood upright.
    let lock = if e.alignment == 2 { 0 } else { e.axis };
    if lock >= 7 {
        c[0] = with(own(lock - 7), 0.0);
        c[2][2] = 1.0;
    } else if lock != 0 {
        let s = if lock > 3 { -1.0 } else { 1.0 };
        // side checked with the Glitchpop signs: the opposite one showed "KILLER KOLA" mirrored and upside down
        let (dir, upward) = match (lock - 1) % 3 {
            0 => (own(1) * s, own(2)),
            1 => (own(0) * -s, own(2)),
            _ => (own(1) * -s, own(0)),
        };
        c[0] = with(dir * -1.0, 1.0);
        c[1] = with(upward * -1.0, 1.0);
        c[2][0] = 1.0;
    } else {
        c[2][match e.alignment {
            2 | 4 => 1,
            3 => 3,
            _ => 0,
        }] = 1.0;
    }
    let (columns, lines) = (e.columns as f32, e.lines as f32);
    c[5] = [columns, lines, 1.0 / columns, 1.0 / lines];
    c[8][0] = 1.0;
    if lock >= 8 {
        // locked by one axis only: in X the width runs along it; in Y and Z, the height
        c[8][1] = std::f32::consts::FRAC_PI_2;
    }
    c[8][3] = 60.0;
    c[10] = [e.pivot[0] - 0.5, e.pivot[1] - 0.5, 0.0, 1.0];
    c
}

impl Particles {
    /// The four corners of every sheet, and zeros for what is drawn without being seen.
    fn corners(&mut self, v: &Renderer) -> (wgpu::Buffer, wgpu::Buffer) {
        let make = || {
            let of = |name, n: &[f32]| {
                gpu::buffer(
                    &v.device,
                    name,
                    bytemuck::cast_slice(n),
                    BufferUsages::VERTEX,
                )
            };
            (
                of("sheet", &[0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0]),
                of("no particle", &[0.0; 256]),
            )
        };
        self.corners.get_or_insert_with(make).clone()
    }

    /// Draws some of what nobody has seen yet, with no size.
    pub fn warm(&mut self, v: &mut Renderer, pi: &mut Painter) {
        if self.unseen.is_empty() {
            return;
        }
        let (corner, nothing) = self.corners(v);
        let pi = &mut pi.originals;
        let from = Instant::now();
        pi.released(None, Vec3::default());
        pi.sheet(&[[0.0; 4]; 16]);
        pi.mesh(1, 1);
        while from.elapsed() < Duration::from_micros(1500) {
            let Some(u) = self.unseen.pop() else { break };
            let Some(p) = u.coat.paint(u.mat) else {
                continue;
            };
            let model = u.model.map(|k| &u.file.models[k]);
            let part = model.map(|m| (m.buffers.as_ref(), m.parts.get(u.part)));
            let part = match part {
                Some((Some(b), Some(part))) => Some((b, part)),
                Some(_) => continue,
                None => None,
            };
            pi.bind(v, p, model.is_none(), None);
            let pass = v.pass();
            if let Some(((corners, triangles), part)) = part {
                pass.set_vertex_buffer(0, corners.slice(..));
                pass.set_vertex_buffer(1, nothing.slice(..));
                pass.set_index_buffer(triangles.slice(..), IndexFormat::Uint32);
                let start = part.start as u32;
                pass.draw_indexed(start..start + part.total.min(3) as u32, 0, 0..1);
            } else if u.ribbon {
                pass.set_vertex_buffer(0, nothing.slice(..));
                pass.draw(0..4, 0..1);
            } else {
                pass.set_vertex_buffer(0, corner.slice(..));
                pass.set_vertex_buffer(1, nothing.slice(..));
                pass.draw(0..4, 0..1);
            }
        }
    }

    /// Before everything transparent, as the game does with what is painted on the scene.
    fn paint_balls(&mut self, v: &mut Renderer, cam: &Camera) {
        if !self.wants_balls {
            return;
        }
        let mut all = Vec::new();
        for i in self.living.iter().filter(|i| !i.hidden) {
            for (e, v) in i.emitters().iter().zip(&i.at) {
                if e.ball_edge <= 0.0 || e.parts.is_empty() {
                    continue;
                }
                let priority = i.coat.paint(e.parts[0]).map_or(0, |p| p.priority);
                for p in &v.ps {
                    let center = if e.local {
                        transform_point(p.pos, &i.m)
                    } else {
                        p.pos
                    };
                    let ball = Ball {
                        center,
                        radius: p.din[0],
                        edge: e.ball_edge,
                        color: p.color,
                        always: 0.0,
                    };
                    all.push((priority, ball));
                }
            }
        }
        all.sort_by_key(|b| b.0);
        for (_, ball) in all {
            if ball.radius > 0.0 && ball.color[3] > 0.0 {
                self.balls
                    .get_or_insert_with(|| BallPaint::new(v))
                    .ball(v, cam, &ball);
            }
        }
    }

    /// `model`: transparent parts of the owner, in the same queue. `own` draws them, and what goes between the opaque effects and the
    /// others.
    pub fn draw(
        &mut self,
        v: &mut Renderer,
        pi: &mut Painter,
        cam: &Camera,
        model: &[Layer],
        own: &mut dyn FnMut(Own, &mut Renderer, &mut Painter),
    ) {
        self.paint_balls(v, cam);
        let (raw, batches, boxes) = self.gather(cam);
        if batches.is_empty() {
            for k in 0..model.len() {
                own(Own::Layer(k), v, pi);
            }
            return;
        }
        let (corner, _) = self.corners(v);
        let base = v.put_corners(&raw);
        let data = v.frame_corners().clone();
        let data = |t: &Batch| data.slice(base + t.from as u64..);
        pi.originals.released(None, Vec3::default());
        let of = |t: &Batch| {
            let i = &self.living[t.alive];
            (i, &i.emitters()[t.emitter])
        };
        // Opaque first; then additive and translucent by priority (the place's plus the material's), in the order the game lists them. As
        // in Unreal, what bends the background comes last, over a copy of the screen that has the others: over an older one, the muzzle
        // flash of the Phaseguard erased half of the reticle.
        let when = |i: &Alive, mat: usize| {
            let p = i.coat.paint(mat)?;
            Some(match () {
                () if p.blend <= 1 => Turn::Opaque,
                () if p.bends => Turn::Bends,
                () => Turn::Bright(i.place().order + p.priority),
            })
        };
        let mut levels: BTreeSet<i32> = model.iter().map(|l| l.priority).collect();
        for t in &batches {
            let (i, e) = of(t);
            for &k in &e.parts {
                if let Some(Turn::Bright(level)) = when(i, k) {
                    levels.insert(level);
                }
            }
        }
        let distance_of = |t: &Batch| {
            let b = &boxes[t.alive];
            let middle = if b.smallest.x > b.largest.x {
                place_of(&self.living[t.alive].m)
            } else {
                (b.smallest + b.largest) * 0.5
            };
            length(middle - cam.eye)
        };
        let mut at = Vec3::default();
        let mut drew = false;
        let turns = levels.into_iter().map(Turn::Bright);
        let turns = [Turn::Opaque].into_iter().chain(turns).chain([Turn::Bends]);
        for (k, now) in turns.enumerate() {
            if k == 1 {
                own(Own::Between, v, pi);
                pi.originals.released(None, at);
            }
            let mut copied = false;
            // Within one priority, each part of the owner comes after the effects farther than it. The effects keep their own order.
            enum What<'a> {
                Batch(&'a Batch),
                Layer(usize),
            }
            let mut line = Vec::new();
            let mut rest: Vec<&Batch> = batches.iter().collect();
            if let Turn::Bright(level) = now {
                let mut mine: Vec<usize> = (0..model.len())
                    .filter(|l| model[*l].priority == level)
                    .collect();
                mine.sort_by(|a, b| model[*b].distance.total_cmp(&model[*a].distance));
                for l in mine {
                    rest.retain(|t| {
                        let first = distance_of(t) > model[l].distance;
                        if first {
                            line.push(What::Batch(t));
                        }
                        !first
                    });
                    line.push(What::Layer(l));
                }
            }
            line.extend(rest.into_iter().map(What::Batch));
            for what in line {
                let t = match what {
                    What::Batch(t) => t,
                    What::Layer(l) => {
                        if model[l].bends && drew {
                            let scene = v.copy_scene();
                            pi.originals.scene(Some(scene));
                        }
                        // clears the flipbook of the effect drawn before
                        pi.originals.released(None, at);
                        own(Own::Layer(l), v, pi);
                        pi.originals.released(None, at);
                        continue;
                    }
                };
                let (i, e) = of(t);
                let empty = !e.ribbon
                    && usize::try_from(e.model).is_ok_and(|k| i.file.models[k].buffers.is_none());
                if empty || !e.parts.iter().any(|k| when(i, *k) == Some(now)) {
                    continue;
                }
                let pi = &mut pi.originals;
                if now == Turn::Bends && !copied {
                    let scene = v.copy_scene();
                    pi.scene(Some(scene));
                }
                (copied, drew) = (true, true);
                let place = place_of(&i.m);
                let go_to = |pi: &mut crate::render::paint::Paints, at: &mut Vec3| {
                    if place != *at {
                        *at = place;
                        pi.released(None, place);
                    }
                };
                if e.ribbon || e.model < 0 {
                    let Some(p) = i.coat.paint(e.parts[0]) else {
                        continue;
                    };
                    if e.ribbon {
                        go_to(pi, &mut at);
                        pi.bind(v, p, true, None);
                        let pass = v.pass();
                        pass.set_vertex_buffer(0, data(t));
                        pass.draw(0..t.n, 0..1);
                        continue;
                    }
                    pi.sheet(&sheet_numbers(e, &i.m));
                    if e.local {
                        pi.released(Some(&i.m), place);
                    } else {
                        go_to(pi, &mut at);
                    }
                    pi.bind(v, p, true, None);
                    let pass = v.pass();
                    pass.set_vertex_buffer(0, corner.slice(..));
                    pass.set_vertex_buffer(1, data(t));
                    pass.draw(0..4, 0..t.n);
                    if e.local {
                        pi.released(None, at);
                    }
                    continue;
                }
                let m = &i.file.models[e.model as usize];
                let Some((corners, triangles)) = &m.buffers else {
                    continue;
                };
                go_to(pi, &mut at);
                // models that follow a mirrored owner; the ones that face the camera turn to it by themselves. The instances already carry
                // the mirror; the materials with letters look for it in the numbers of the piece
                let across = e.local && e.faces < 0 && is_mirrored(&i.m);
                if across {
                    pi.released(Some(&ACROSS), place);
                }
                pi.mesh(e.columns, e.lines);
                for (part, &mat) in m.parts.iter().zip(&e.parts) {
                    if when(i, mat) != Some(now) {
                        continue;
                    }
                    let Some(p) = i.coat.paint(mat) else {
                        continue;
                    };
                    pi.bind(v, p, false, None);
                    let pass = v.pass();
                    pass.set_vertex_buffer(0, corners.slice(..));
                    pass.set_vertex_buffer(1, data(t));
                    pass.set_index_buffer(triangles.slice(..), IndexFormat::Uint32);
                    let start = part.start as u32;
                    pass.draw_indexed(start..start + part.total as u32, 0, 0..t.n);
                }
                if across {
                    pi.released(None, at);
                }
            }
        }
    }

    /// The corners of everything that shows now, in the order it is drawn, and the box around each effect.
    fn gather(&self, cam: &Camera) -> (Vec<u8>, Vec<Batch>, Vec<Around>) {
        let far = vec3(1e9, 1e9, 1e9);
        let none = Around {
            smallest: far,
            largest: far * -1.0,
        };
        let mut boxes = vec![none; self.living.len()];
        // What an equip or reload leaves still until the state ends is a backdrop, and goes under the permanent effects: over them, the
        // energy diamond of the Blackspyre went out for some frames before coming back.
        let mut order = Vec::new();
        for (k, i) in self.living.iter().enumerate().filter(|i| !i.1.hidden) {
            if i.place().vanishes & 16384 != 0 {
                order.push((k, true));
            }
            order.push((k, false));
        }
        order.sort_by_key(|&(k, backdrop)| (self.living[k].place().order, !backdrop));
        let (mut raw, mut batches) = (Vec::new(), Vec::new());
        for (alive, backdrop) in order {
            let i = &self.living[alive];
            let around = &mut boxes[alive];
            for (emitter, (e, v)) in i.emitters().iter().zip(&i.at).enumerate() {
                if v.ps.is_empty()
                    || e.invisible
                    || e.ball_edge > 0.0
                    || i.place().vanishes & 16384 != 0 && backdrop != (v.ps[0].per_life == 0.0)
                {
                    continue;
                }
                let from = raw.len();
                let mut n = v.ps.len() as u32;
                if e.ribbon {
                    weave(e, v, i, cam, &mut raw);
                    n = ((raw.len() - from) / size_of::<Ribbon>()) as u32;
                    if n < 4 {
                        raw.truncate(from);
                        continue;
                    }
                } else {
                    let back = rigid_inverse(&i.m);
                    let shape = usize::try_from(e.model).ok().map(|k| &i.file.models[k]);
                    let mut add = |p: &Particle| match shape {
                        Some(shape) => raw.extend_from_slice(bytemuck::bytes_of(&mesh(
                            e, p, &i.m, cam, shape, around,
                        ))),
                        None => raw.extend_from_slice(bytemuck::bytes_of(&sheet(
                            e, p, &i.m, &back, cam, around,
                        ))),
                    };
                    match e.order {
                        1 => v.ps.iter().rev().for_each(add),
                        2 => {
                            let away = |p: &Particle| {
                                let pos = if e.local {
                                    transform_point(p.pos, &i.m)
                                } else {
                                    p.pos
                                };
                                length(pos - cam.eye)
                            };
                            let mut queue: Vec<_> = v.ps.iter().map(|p| (away(p), p)).collect();
                            queue.sort_by(|a, b| b.0.total_cmp(&a.0));
                            queue.into_iter().for_each(|(_, p)| add(p));
                        }
                        _ => v.ps.iter().for_each(&mut add),
                    }
                }
                batches.push(Batch {
                    alive,
                    emitter,
                    from,
                    n,
                });
            }
        }
        (raw, batches, boxes)
    }
}

//! Draws a badge at any moment of its timeline, out of pictures that are worked out once.

use super::{Badge, Cut, Layer, Move, What, bake};
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Painter, Pos2, Rect, TextureHandle, Vec2, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// Pictures take about as much as this before old ones go.
const MOST_BYTES: usize = 128 << 20;

/// Half the field that a badge is drawn in.
pub const FIELD: f32 = 100.0;

/// The pictures of one layer.
pub struct Pictures {
    rect: Rect,
    soft_rect: Rect,
    body: TextureHandle,
    mask: TextureHandle,
    soft: TextureHandle,
    outlines: Vec<Vec<Pos2>>,
    bytes: usize,
}

/// What one interface has of badges, because pictures live with its graphics card.
struct Store {
    files: HashMap<String, Option<Arc<Badge>>>,
    revision: u64,
    layers: HashMap<u64, (Arc<Pictures>, u64)>,
    /// How much all of them take.
    bytes: usize,
    waiting: HashSet<u64>,
    done: (Sender<(u64, bake::Baked)>, Receiver<(u64, bake::Baked)>),
    /// Counts up with every badge that is drawn.
    now: u64,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            files: HashMap::new(),
            revision: 0,
            layers: HashMap::new(),
            bytes: 0,
            waiting: HashSet::new(),
            done: channel(),
            now: 0,
        }
    }
}

fn store(ctx: &egui::Context) -> Arc<Mutex<Store>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<Store>>>(egui::Id::unique("badges"))
            .clone()
    })
}

static CHANGED: AtomicU64 = AtomicU64::new(1);
/// Files of badges are different now.
pub fn forget() {
    CHANGED.fetch_add(1, Ordering::Relaxed);
}

/// A badge by its name. It is read once, until `forget` says that files have changed.
pub fn find(ctx: &egui::Context, root: &Path, name: &str) -> Option<Arc<Badge>> {
    let s = store(ctx);
    let mut s = s.lock().unwrap();
    let now = CHANGED.load(Ordering::Relaxed);
    if s.revision != now || s.files.len() > 500 {
        (s.files, s.revision) = (HashMap::new(), now);
    }
    s.files
        .entry(name.into())
        .or_insert_with(|| super::load(&root.join("badges"), name).ok().map(Arc::new))
        .clone()
}

/// The same for everything that looks the same, wherever it is.
fn key(l: &Layer, fine: f32) -> u64 {
    let mut h = DefaultHasher::new();
    (
        &l.shape,
        &l.path,
        l.points,
        l.copies,
        l.mirror,
        &l.material,
        l.color.map(|c| c.0),
        l.finish,
        l.sunk,
    )
        .hash(&mut h);
    let some = |v: Option<f32>| v.map_or(u32::MAX, f32::to_bits);
    let all = [
        l.w,
        l.h,
        l.turn,
        l.round,
        l.bend,
        l.hollow,
        l.around,
        l.start,
        l.apart,
        l.depth,
        l.fold,
        l.edge,
        if l.mirror { l.x } else { 0.0 },
        fine,
    ]
    .map(f32::to_bits);
    (
        all,
        some(l.inner),
        some(l.spread),
        some(l.bright),
        some(l.solid),
    )
        .hash(&mut h);
    h.finish()
}

/// The pictures of every layer for a size of so many pixels a unit. Nothing while they are being worked out, which
/// happens on another thread unless `wait` is set.
pub fn pictures(
    ctx: &egui::Context,
    b: &Badge,
    pixels: f32,
    wait: bool,
) -> Option<Vec<Arc<Pictures>>> {
    // A few sizes are enough: the graphics card does the rest.
    let fine = [0.4, 0.64, 1.0, 1.6, 2.56, 4.0]
        .into_iter()
        .find(|f| *f >= pixels * 0.9)
        .unwrap_or(5.5);
    let s = store(ctx);
    let mut guard = s.lock().unwrap();
    let s = &mut *guard;
    s.now += 1;
    let put = |s: &mut Store, k: u64, b: bake::Baked| {
        let load = |name: &str, i| ctx.load_texture(name, i, egui::TextureOptions::LINEAR);
        let smooth = egui::TextureOptions {
            mipmap_mode: Some(egui::TextureFilter::Linear),
            ..egui::TextureOptions::LINEAR
        };
        let bytes = [&b.body, &b.mask, &b.soft]
            .iter()
            .map(|i| i.pixels().len() * 4)
            .sum();
        s.bytes += bytes;
        let p = Pictures {
            bytes,
            rect: b.rect,
            soft_rect: b.soft_rect,
            body: ctx.load_texture("badge", b.body, smooth),
            mask: load("badge mask", b.mask),
            soft: load("badge glow", b.soft),
            outlines: b.outlines,
        };
        s.layers.insert(k, (Arc::new(p), s.now));
        s.waiting.remove(&k);
    };
    while let Ok((k, b)) = s.done.1.try_recv() {
        put(s, k, b);
    }
    let mut missing = vec![];
    let mut all = Vec::with_capacity(b.layers.len());
    for l in &b.layers {
        let k = key(l, fine);
        match s.layers.get_mut(&k) {
            Some(p) => {
                p.1 = s.now;
                all.push(p.0.clone());
            }
            None if wait => {
                let baked = bake::bake(l, fine);
                put(s, k, baked);
                all.push(s.layers[&k].0.clone());
            }
            None if s.waiting.insert(k) => missing.push((k, l.clone())),
            None => {}
        }
    }
    if !missing.is_empty() {
        let to = s.done.0.clone();
        std::thread::spawn(move || {
            missing
                .into_iter()
                .all(|(k, l)| to.send((k, bake::bake(&l, fine))).is_ok())
        });
    }
    if s.bytes > MOST_BYTES {
        // Those that haven't been seen for a while, such as every size of a layer that somebody pulls larger.
        let old = s.now.saturating_sub(80);
        s.layers.retain(|_, v| v.1 > old);
        s.bytes = s.layers.values().map(|v| v.0.bytes).sum();
    }
    (all.len() == b.layers.len()).then_some(all)
}

/// Where something is, and how much of it can be seen.
#[derive(Clone, Copy)]
struct Pose {
    off: Vec2,
    turn: f32,
    size: f32,
    seen: f32,
    middle: Pos2,
}

impl Pose {
    fn at(middle: Pos2) -> Self {
        Self {
            off: Vec2::ZERO,
            turn: 0.0,
            size: 1.0,
            seen: 1.0,
            middle,
        }
    }
    fn put(&self, p: Pos2) -> Pos2 {
        let d = (p - self.middle) * self.size;
        self.middle
            + self.off
            + if self.turn == 0.0 {
                d
            } else {
                egui::emath::Rot2::from_angle(self.turn) * d
            }
    }
}

/// How the pieces of something lie apart: how far, how much they are turned, and around what.
#[derive(Clone, Copy)]
struct Apart {
    cut: Cut,
    count: u32,
    far: f32,
    turn: f32,
    middle: Pos2,
}

/// Where the moves of a target have brought it at a time. Without a time it rests.
fn pose(b: &Badge, target: &str, middle: Pos2, t: Option<f32>) -> (Pose, Option<Apart>) {
    let mut p = Pose::at(middle);
    let mut apart = None;
    let Some(t) = t else { return (p, None) };
    for (i, m) in b
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.layer == target && m.what.places())
    {
        let part = (t - m.at) / m.long().max(0.001);
        // Only the first of its kind says how things are before it starts.
        if part < 0.0
            && (m.what == What::Shatter
                || b.moves[..i]
                    .iter()
                    .any(|o| o.layer == m.layer && o.what == m.what))
            || part >= 1.0 && m.what != What::Shatter
        {
            continue;
        }
        let e = m.ease().at(part);
        let left = 1.0 - e;
        match m.what {
            What::Join => {
                p.seen *= m.before() + (1.0 - m.before()) * e.clamp(0.0, 1.0);
                apart = Some(Apart {
                    cut: m.cut,
                    count: m.count(),
                    far: m.far() * left,
                    turn: m.turn.to_radians() * left,
                    middle,
                });
            }
            What::Appear => p.seen *= m.before() + (1.0 - m.before()) * e.clamp(0.0, 1.0),
            What::Arrive => {
                p.off += vec2(m.x, m.y) * left;
                p.turn += m.turn.to_radians() * left;
                p.size *= (m.size.unwrap_or(1.0) * left + e).max(0.0);
                p.seen *= m.before() + (1.0 - m.before()) * (part * 3.0).clamp(0.0, 1.0);
            }
            _ => {
                p.seen *= 1.0 - part.clamp(0.0, 1.0);
                let cut = if m.cut == Cut::Halves {
                    Cut::Shards
                } else {
                    m.cut
                };
                apart = Some(Apart {
                    cut,
                    count: m.count(),
                    far: m.far() * e,
                    turn: 0.6 * e,
                    middle,
                });
            }
        }
    }
    (p, apart)
}

/// The side of a line that `way` points to.
fn clip(poly: &[Pos2], at: Pos2, way: Vec2) -> Vec<Pos2> {
    let side = |p: Pos2| (p - at).dot(way);
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (x, y) = (side(a), side(b));
        if x >= 0.0 {
            out.push(a);
        }
        if x * y < 0.0 {
            out.push(a.lerp(b, x / (x - y)));
        }
    }
    out
}

fn corners(r: Rect) -> Vec<Pos2> {
    vec![
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

impl Apart {
    /// The pieces of a field, each with the way it goes and a number of its own.
    fn pieces(&self, r: Rect) -> Vec<(Vec<Pos2>, Vec2, f32)> {
        let all = corners(r);
        let (left, up) = (vec2(-1.0, 0.0), vec2(0.0, -1.0));
        match self.cut {
            Cut::Halves => vec![
                (clip(&all, self.middle, left), left, -1.0),
                (clip(&all, self.middle, -left), -left, 1.0),
            ],
            Cut::Stacked => vec![
                (clip(&all, self.middle, up), up, -1.0),
                (clip(&all, self.middle, -up), -up, 1.0),
            ],
            Cut::Quarters => [
                (left, up, -1.0),
                (-left, up, 1.0),
                (-left, -up, -1.0),
                (left, -up, 1.0),
            ]
            .into_iter()
            .map(|(x, y, k)| {
                (
                    clip(&clip(&all, self.middle, x), self.middle, y),
                    (x + y) * 0.7,
                    k,
                )
            })
            .collect(),
            Cut::Shards => {
                let n = self.count.clamp(3, 24);
                let at = |i: u32| {
                    TAU * ((i % n) as f32 + 0.55 * (bake::noise(i % n + 11) - 0.5)) / n as f32
                        + if i >= n { TAU } else { 0.0 }
                };
                (0..n)
                    .map(|i| {
                        let (a, b) = (at(i), at(i + 1));
                        let piece = clip(
                            &clip(&all, self.middle, Vec2::angled(a).rot90()),
                            self.middle,
                            -Vec2::angled(b).rot90(),
                        );
                        (
                            piece,
                            Vec2::angled((a + b) * 0.5) * (0.7 + 0.6 * bake::noise(i + 40)),
                            bake::noise(i + 90) * 2.0 - 1.0,
                        )
                    })
                    .collect()
            }
        }
    }
}

/// A colour that is added to what is there.
fn added(c: Color32, much: f32) -> Color32 {
    let v = |x: u8| (x as f32 * much).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(v(c.r()), v(c.g()), v(c.b()), 0)
}

/// Draws in the units of a badge.
struct Pen<'a> {
    p: &'a Painter,
    at: Pos2,
    scale: f32,
    alpha: f32,
}

impl Pen<'_> {
    fn to(&self, p: Pos2) -> Pos2 {
        self.at + p.to_vec2() * self.scale
    }
    /// Part of a picture that lies at `r`, moved by `go`.
    fn piece(
        &self,
        t: &TextureHandle,
        r: Rect,
        poly: &[Pos2],
        go: impl Fn(Pos2) -> Pos2,
        color: impl Fn(Pos2) -> Color32,
    ) {
        if poly.len() < 3 {
            return;
        }
        let mut m = Mesh::with_texture(t.id());
        m.vertices.extend(poly.iter().map(|p| Vertex {
            pos: self.to(go(*p)),
            uv: ((*p - r.min) / r.size()).to_pos2(),
            color: color(*p),
        }));
        (2..poly.len() as u32).for_each(|i| m.add_triangle(0, i - 1, i));
        self.p.add(m);
    }
    /// A soft line of light through some places, each with its colour.
    fn light(&self, line: &[(Pos2, Color32)], wide: f32, closed: bool) {
        let n = line.len();
        if n < 2 {
            return;
        }
        let mut m = Mesh::default();
        for (i, (p, c)) in line.iter().enumerate() {
            let before = if i > 0 {
                line[i - 1].0
            } else if closed {
                line[n - 1].0
            } else {
                *p
            };
            let after = if i + 1 < n {
                line[i + 1].0
            } else if closed {
                line[0].0
            } else {
                *p
            };
            let side = (after - before).normalized().rot90() * wide;
            for (q, c) in [
                (*p - side, Color32::TRANSPARENT),
                (*p, *c),
                (*p + side, Color32::TRANSPARENT),
            ] {
                m.vertices.push(Vertex {
                    pos: self.to(q),
                    uv: WHITE_UV,
                    color: c,
                });
            }
        }
        for i in 0..if closed { n } else { n - 1 } {
            let (a, b) = (i as u32 * 3, ((i + 1) % n) as u32 * 3);
            for k in 0..2 {
                m.add_triangle(a + k, a + k + 1, b + k);
                m.add_triangle(a + k + 1, b + k + 1, b + k);
            }
        }
        self.p.add(m);
    }
    /// A small light with a soft edge.
    fn spark(&self, at: Pos2, half: f32, c: Color32) {
        let (mut m, at, half) = (Mesh::default(), self.to(at), half * self.scale);
        m.colored_vertex(at, c);
        for i in 0..8u32 {
            let way = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
            m.colored_vertex(at + way * half * 0.7, c);
            m.colored_vertex(at + way * half * 2.1, Color32::TRANSPARENT);
            let (a, b) = (1 + i * 2, 1 + (i + 1) % 8 * 2);
            m.add_triangle(0, a, b);
            m.add_triangle(a, a + 1, b);
            m.add_triangle(b, a + 1, b + 1);
        }
        self.p.add(m);
    }
}

/// The layer that stands for the whole badge: the one that covers most. Rays and wings are larger, but thin.
fn largest(b: &Badge, pics: &[Arc<Pictures>]) -> Option<usize> {
    let covers = |i: &usize| {
        pics[*i]
            .outlines
            .iter()
            .map(|c| {
                (0..c.len())
                    .map(|k| c[k].x * c[(k + 1) % c.len()].y - c[(k + 1) % c.len()].x * c[k].y)
                    .sum::<f32>()
                    .abs()
            })
            .fold(0.0, f32::max)
    };
    (0..b.layers.len())
        .filter(|i| !b.layers[*i].hidden)
        .max_by(|x, y| covers(x).total_cmp(&covers(y)))
}

/// The ways around a layer, in the field of the badge.
fn ways(l: &Layer, p: &Pictures) -> Vec<Vec<Pos2>> {
    p.outlines
        .iter()
        .take(32)
        .map(|c| c.iter().map(|q| *q + vec2(l.x, l.y)).collect())
        .collect()
}

/// A place on a closed line, from 0 to 1 of its length.
struct Way<'a> {
    line: &'a [Pos2],
    far: Vec<f32>,
}
impl<'a> Way<'a> {
    fn new(line: &'a [Pos2]) -> Self {
        let mut far = vec![0.0];
        for i in 0..line.len() {
            far.push(far[i] + line[i].distance(line[(i + 1) % line.len()]));
        }
        Self { line, far }
    }
    fn at(&self, t: f32) -> Pos2 {
        let all = self.far[self.far.len() - 1].max(1.0e-6);
        let want = t.rem_euclid(1.0) * all;
        let i = self
            .far
            .partition_point(|f| *f <= want)
            .clamp(1, self.line.len())
            - 1;
        let long = (self.far[i + 1] - self.far[i]).max(1.0e-6);
        self.line[i].lerp(
            self.line[(i + 1) % self.line.len()],
            (want - self.far[i]) / long,
        )
    }
}

/// Draw a badge with its middle at `at`. `scale` is how many points a unit has. Without a time `t` it rests as it is
/// once everything has happened.
pub fn draw(
    p: &Painter,
    b: &Badge,
    pics: &[Arc<Pictures>],
    at: Pos2,
    scale: f32,
    alpha: f32,
    t: Option<f32>,
) {
    let Some(big) = largest(b, pics) else { return };
    let mut pen = Pen {
        p,
        at,
        scale,
        alpha,
    };
    let running = |target: &str, what: What| -> Vec<(&Move, f32)> {
        let Some(t) = t else { return vec![] };
        b.moves
            .iter()
            .filter(|m| m.what == what && m.layer == target)
            .filter_map(|m| Some((m, m.part(t)?)))
            .collect()
    };
    for (m, part) in running("", What::Shake) {
        let (k, left) = (m.power() * m.far() * 0.5, (1.0 - part) * (1.0 - part));
        pen.at += vec2((part * 47.0).sin(), (part * 61.0 + 1.0).sin()) * k * left * scale;
    }
    let (whole, whole_apart) = pose(b, "", Pos2::ZERO, t);
    let shine_of = |m: &Move, l: &Layer| {
        m.color.map_or_else(
            || bake::shine(l),
            |c| Color32::from_rgb(c.0[0], c.0[1], c.0[2]),
        )
    };
    // Light behind everything first.
    let behind = |target: &str, i: usize, pen: &Pen, place: &Pose| {
        let (l, pic) = (&b.layers[i], &pics[i]);
        let off = vec2(l.x, l.y);
        let r = pic.soft_rect.translate(off);
        let mut much = if target.is_empty() {
            0.0
        } else {
            l.glow * place.seen
        };
        let mut c = bake::shine(l);
        for (m, part) in running(target, What::Glow) {
            much += m.power() * (part * TAU * 0.5).sin();
            c = shine_of(m, l);
        }
        for (m, part) in running(target, What::Flash) {
            much += m.power() * 0.8 * (1.0 - part).powi(2);
        }
        if much > 0.004 {
            // Stronger light also reaches further.
            let more = 1.0 + 0.12 * (much - 1.0).clamp(0.0, 2.0);
            let big = Pose {
                size: place.size * more,
                ..*place
            };
            pen.piece(
                &pic.soft,
                r,
                &corners(r),
                |p| whole.put(big.put(p)),
                |_| added(c, much.min(1.6) * 0.75 * whole.seen * pen.alpha),
            );
        }
        for (m, part) in running(target, What::Rings) {
            let (n, c) = (m.count(), shine_of(m, l));
            for k in 0..n {
                let late = k as f32 * 0.35 / n as f32;
                let part = (part - late) / (1.0 - 0.35);
                if !(0.0..1.0).contains(&part) {
                    continue;
                }
                let e = 1.0 - (1.0 - part).powi(3);
                let size = place.size
                    * (1.0 + e * m.far() / (r.width().min(r.height()) * 0.5 - bake::SOFT).max(4.0));
                let way = Pose { size, ..*place };
                let much = (1.0 - part).powf(1.5) * m.power() * whole.seen * pen.alpha;
                for line in ways(l, pic) {
                    let line: Vec<_> = line
                        .iter()
                        .map(|p| {
                            (
                                whole.put(way.put(*p)),
                                added(c.lerp_to_gamma(Color32::WHITE, 0.35 * (1.0 - part)), much),
                            )
                        })
                        .collect();
                    pen.light(&line, 1.5, true);
                }
            }
        }
    };
    let front = |target: &str, i: usize, pen: &Pen, place: &Pose| {
        let (l, pic) = (&b.layers[i], &pics[i]);
        for (m, part) in running(target, What::Trace) {
            let (e, c) = (m.ease().at(part), shine_of(m, l));
            for line in ways(l, pic) {
                let way = Way::new(&line);
                const N: usize = 40;
                // One time around, and the tail comes in after the head.
                let tail = 0.3;
                let head = e * (1.0 + tail);
                for (wide, color, much) in [(2.6, c, 0.9), (0.9, Color32::WHITE, 1.0)] {
                    let lit: Vec<_> = (0..=N)
                        .filter_map(|k| {
                            let s = head - tail * (1.0 - k as f32 / N as f32);
                            (0.0..=1.0).contains(&s).then(|| {
                                (
                                    whole.put(place.put(way.at(s + 0.125))),
                                    added(
                                        color,
                                        much * m.power()
                                            * (k as f32 / N as f32).powi(2)
                                            * pen.alpha,
                                    ),
                                )
                            })
                        })
                        .collect();
                    pen.light(&lit, wide, false);
                }
            }
        }
        for (m, part) in running(target, What::Sparks) {
            let (c, lines) = (shine_of(m, l), ways(l, pic));
            let n = m.count();
            for k in 0..n {
                let way = Way::new(&lines[k as usize % lines.len()]);
                let r = |j: u32| bake::noise(k * 13 + j);
                let late = 0.25 * r(1);
                let from = whole.put(place.put(way.at((k as f32 + 0.6 * r(2)) / n as f32)));
                let middle = whole.put(place.put(pos2(l.x, l.y)));
                let out = (from - middle).normalized();
                let fly = m.far() * (0.55 + 0.6 * r(3));
                let bend = out.rot90() * fly * 0.55 * (r(4) - 0.5);
                let size = (0.8 + 0.9 * r(5)) * m.size.unwrap_or(1.0);
                for j in (0..7).rev() {
                    let u = (part - late) / (1.0 - late) - j as f32 * 0.045;
                    if !(0.0..1.0).contains(&u) {
                        continue;
                    }
                    let go = if m.inwards {
                        (1.0 - u).powi(2)
                    } else {
                        1.0 - (1.0 - u).powi(3)
                    };
                    let light = if m.inwards {
                        (u * 4.0).min(1.0)
                    } else {
                        (1.0 - u).powf(0.7)
                    };
                    let old = 1.0 - j as f32 / 7.0;
                    let much = light * old * old * m.power() * pen.alpha;
                    let color = Color32::WHITE.lerp_to_gamma(c, if j == 0 { 0.4 } else { 0.85 });
                    pen.spark(
                        from + out * fly * go + bend * go * go,
                        size * (0.35 + 0.65 * old),
                        added(color, much),
                    );
                }
            }
        }
    };
    let whole_of_big = Pose::at(Pos2::ZERO);
    behind("", big, &pen, &whole_of_big);
    let flashes: Vec<_> = running("", What::Flash);
    let shines: Vec<_> = running("", What::Shine);
    for (i, l) in b.layers.iter().enumerate().filter(|(_, l)| !l.hidden) {
        let pic = &pics[i];
        let off = vec2(l.x, l.y);
        let (place, apart) = pose(b, &l.id, off.to_pos2(), t);
        let seen = place.seen * whole.seen * pen.alpha;
        behind(&l.id, i, &pen, &place);
        if seen > 0.002 {
            let r = pic.rect.translate(off);
            if l.shadow > 0.0 {
                let s = pic.soft_rect.translate(off);
                let dark = Color32::BLACK.gamma_multiply((l.shadow * seen).min(1.0));
                pen.piece(
                    &pic.soft,
                    s,
                    &corners(s),
                    |p| whole.put(place.put(p)) + vec2(0.0, 3.0),
                    |_| dark,
                );
            }
            let pieces = match apart.or(whole_apart) {
                Some(a) => a
                    .pieces(r)
                    .into_iter()
                    .map(|(p, way, k)| (p, way * a.far, a.turn * k))
                    .collect(),
                None => vec![(corners(r), Vec2::ZERO, 0.0)],
            };
            let lit: Vec<(&Move, f32)> = running(&l.id, What::Flash)
                .into_iter()
                .chain(flashes.iter().copied())
                .collect();
            let sheen: Vec<(&Move, f32, Rect)> = running(&l.id, What::Shine)
                .into_iter()
                .map(|(m, t)| (m, t, r))
                .chain(shines.iter().map(|(m, t)| {
                    (
                        *m,
                        *t,
                        pics[big]
                            .rect
                            .translate(vec2(b.layers[big].x, b.layers[big].y)),
                    )
                }))
                .collect();
            for (poly, way, turn) in &pieces {
                let center =
                    poly.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / poly.len().max(1) as f32;
                let own = Pose {
                    off: *way,
                    turn: *turn,
                    ..Pose::at(center.to_pos2())
                };
                let go = |p: Pos2| whole.put(place.put(own.put(p)));
                pen.piece(&pic.body, r, poly, go, |_| {
                    Color32::WHITE.gamma_multiply(seen)
                });
                for (m, part) in &lit {
                    let c = m.color.map_or(Color32::WHITE, |c| {
                        Color32::from_rgb(c.0[0], c.0[1], c.0[2])
                    });
                    pen.piece(&pic.mask, r, poly, go, |_| {
                        added(
                            c,
                            m.power() * (1.0 - part).powi(2) * l.solid.unwrap_or(1.0) * seen,
                        )
                    });
                }
                for (m, part, over) in &sheen {
                    // A slanted band that goes from the upper left to the lower right.
                    let d = Vec2::angled(0.42);
                    let wide = over.width().max(over.height()) * 0.17;
                    let reach = (over.width() * d.x + over.height() * d.y) * 0.5 + wide;
                    let now = over.center() + d * (reach * (m.ease().at(*part) * 2.0 - 1.0));
                    let c = m.color.map_or(Color32::WHITE, |c| {
                        Color32::from_rgb(c.0[0], c.0[1], c.0[2])
                    });
                    let light = |p: Pos2| {
                        added(
                            c,
                            0.62 * m.power()
                                * seen
                                * (1.0 - ((p - now).dot(d) / wide).abs()).max(0.0),
                        )
                    };
                    for side in [d, -d] {
                        let half = clip(&clip(poly, now, side), now + side * wide, -side);
                        pen.piece(&pic.mask, r, &half, go, light);
                    }
                }
            }
        }
        front(&l.id, i, &pen, &place);
    }
    front("", big, &pen, &whole_of_big);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::photo;

    /// The ready badges over time. Writes them as files when BADGE_PICTURES names a folder.
    #[test]
    fn ready_badges_can_be_seen() {
        let folder = std::env::var("BADGE_PICTURES").ok();
        let only = std::env::var("BADGE_ONLY").unwrap_or_default();
        // As the files are now, so that a picture after a change needs no new build.
        let now = |r: &super::super::Ready| {
            super::super::load(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/menu/badge/ready"),
                r.name,
            )
            .unwrap()
        };
        // All of them are drawn for a folder, and two otherwise.
        let all: Vec<_> = super::super::READY
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                if folder.is_some() {
                    only.is_empty() || only.split(',').any(|o| o == r.name)
                } else {
                    *i == 3 || *i == 8
                }
            })
            .map(|x| x.1)
            .collect();
        for r in &all {
            let b = now(r);
            let side = if folder.is_some() { 360 } else { 60 };
            let times: Vec<Option<f32>> = (0..7)
                .map(|i| Some(b.length() * i as f32 / 7.0 + 0.02))
                .chain([None])
                .collect();
            let i = film(&b, &times, side, 4);
            assert!(
                i.pixels()
                    .any(|p| p.0[0] > 120 || p.0[1] > 120 || p.0[2] > 120),
                "{}",
                r.name
            );
            if let Some(f) = &folder {
                i.save(Path::new(f).join(format!("{}.png", r.name)))
                    .unwrap();
                if std::env::var("BADGE_CLIP").is_ok() {
                    let times: Vec<Option<f32>> = (0..100).map(|i| Some(i as f32 / 30.0)).collect();
                    film(&b, &times, 400, 10)
                        .save(Path::new(f).join(format!("{}-clip.png", r.name)))
                        .unwrap();
                }
            }
        }
        if let Some(f) = &folder {
            let rows = all.len().div_ceil(5) as u32;
            photo::take((5 * 300, rows * 300), Some(&dark()), |ui| {
                for (i, r) in all.iter().enumerate() {
                    let b = now(r);
                    let pics = pictures(ui.ctx(), &b, 1.2, true).unwrap();
                    draw(
                        ui.painter(),
                        &b,
                        &pics,
                        pos2(
                            (i % 5) as f32 * 300.0 + 150.0,
                            (i / 5) as f32 * 300.0 + 150.0,
                        ),
                        1.2,
                        1.0,
                        None,
                    );
                }
            })
            .save(Path::new(f).join("all.png"))
            .unwrap();
        }
    }
}

/// A dark ground, as badges are usually seen.
pub fn dark() -> image::RgbaImage {
    image::RgbaImage::from_pixel(2, 2, image::Rgba([14, 15, 20, 255]))
}

/// Several moments of a badge beside each other. Without a time it rests.
pub fn film(b: &Badge, times: &[Option<f32>], side: u32, columns: u32) -> image::RgbaImage {
    let rows = (times.len() as u32).div_ceil(columns);
    let (big, scale) = (side as f32, side as f32 / 250.0);
    crate::menu::photo::take(
        (side * columns.min(times.len() as u32), side * rows),
        Some(&dark()),
        |ui| {
            let Some(pics) = pictures(ui.ctx(), b, scale, true) else {
                return;
            };
            for (i, t) in times.iter().enumerate() {
                let at = vec2((i as u32 % columns) as f32, (i as u32 / columns) as f32) * big;
                let r = Rect::from_min_size(at.to_pos2(), Vec2::splat(big));
                draw(
                    &ui.painter().with_clip_rect(r),
                    b,
                    &pics,
                    r.center(),
                    scale,
                    1.0,
                    *t,
                );
                // Many of them are frames of a clip.
                if let Some(t) = t.filter(|_| times.len() <= 16) {
                    let g = egui::FontId::proportional(big * 0.045 + 5.0);
                    ui.painter().text(
                        r.min + vec2(8.0, 6.0),
                        egui::Align2::LEFT_TOP,
                        format!("{t:.2} s"),
                        g,
                        Color32::from_gray(130),
                    );
                }
            }
        },
    )
}

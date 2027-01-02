//! What is hidden behind the walls. The big triangles of the map are painted, by the processor, on a small depth image, and what is
//! behind all of it does not need to be drawn. It is made for the camera of the frame itself: nothing appears late.
use crate::math::*;
use rayon::prelude::*;

/// A box turned any way: the center and half of each side.
#[derive(Clone, Copy, Debug, Default)]
pub struct TurnedBox {
    pub center: Vec3,
    pub half: [Vec3; 3],
}

const WIDE: usize = 256;
const HIGH: usize = 144;
const PARTS: usize = 4;
const LINES: usize = HIGH / PARTS;
const W: f32 = WIDE as f32;
const H: f32 = HIGH as f32;

/// The one of the camera.
const NEAR: f32 = 5.0;
/// Area of a triangle, in square centimeters, that is worth painting.
const SMALLEST: f32 = 1500.0;
/// The same for all of the piece.
const PIECE_SMALLEST: f32 = 40000.0;
/// Area of a triangle over the square of its distance, to paint it.
const SEEN: f32 = 0.002;
/// A wall never hides what touches it.
const ROOM: f32 = 1.003;

#[derive(Clone, Copy, Debug, Default)]
struct Corner {
    x: f32,
    y: f32,
    w: f32,
}

#[derive(Clone, Debug)]
pub struct Occlusion {
    /// Of each piece, in triangles, the largest first.
    start: Vec<usize>,
    corners: Vec<[Vec3; 3]>,
    area: Vec<f32>,
    /// Distance and number of the pieces to paint.
    near: Vec<(f32, usize)>,
    /// Nearest wall of each point: 1 near, 0 far.
    depth: Vec<f32>,
    /// The camera of the last `hide`.
    view: View,
}

impl Default for Occlusion {
    fn default() -> Self {
        Self {
            start: vec![0],
            corners: Vec::new(),
            area: Vec::new(),
            near: Vec::new(),
            depth: Vec::new(),
            view: View::default(),
        }
    }
}

// Like the instructions of the processor, and quicker than `f32::max`, which thinks about what isn't a number.
fn more(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}
fn less(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// The camera of a frame.
#[derive(Clone, Copy, Debug, Default)]
struct View {
    vp: [f32; 16],
    eye: Vec3,
    /// Of the real image.
    width: f32,
}

impl View {
    fn project(&self, p: Vec3, one: f32) -> Corner {
        let m = &self.vp;
        let row = |r: usize| m[r] * p.x + m[r + 1] * p.y + m[r + 2] * p.z + m[r + 3] * one;
        Corner {
            x: row(0),
            y: row(4),
            w: row(12),
        }
    }

    /// Only in the lines from `first` on that `depth` holds, so that each part of the image has its own thread.
    fn paint(&self, corners: &[Vec3; 3], first: usize, depth: &mut [f32]) {
        let last = first + depth.len() / WIDE;
        let a = corners.map(|c| self.project(c, 1.0));
        if a.iter().all(|a| a.w < NEAR) {
            return;
        }
        for s in [1.0, -1.0] {
            if a.iter().all(|a| a.x * s > a.w) || a.iter().all(|a| a.y * s > a.w) {
                return;
            }
        }
        let mut q = [Corner::default(); 4];
        let mut n = 0;
        for k in 0..3 {
            let (b, c) = (a[k], a[(k + 1) % 3]);
            if b.w >= NEAR {
                q[n] = b;
                n += 1;
            }
            if (b.w >= NEAR) != (c.w >= NEAR) {
                let t = (NEAR - b.w) / (c.w - b.w);
                q[n] = Corner {
                    x: b.x + (c.x - b.x) * t,
                    y: b.y + (c.y - b.y) * t,
                    w: NEAR,
                };
                n += 1;
            }
        }
        let (mut x, mut y, mut z) = ([0.0f32; 4], [0.0f32; 4], [0.0f32; 4]);
        let (mut top, mut bottom, mut nearest) = (1e9f32, -1e9f32, 0.0f32);
        for k in 0..n {
            z[k] = NEAR / q[k].w;
            x[k] = (q[k].x / q[k].w + 1.0) * 0.5 * W;
            y[k] = (1.0 - q[k].y / q[k].w) * 0.5 * H;
            top = less(top, y[k]);
            bottom = more(bottom, y[k]);
            nearest = more(nearest, z[k]);
        }
        // the depth over the image is a plane, taken from the largest triangle of the corners
        let (mut det, mut second) = (0.0f32, 1);
        for k in 1..n - 1 {
            let d = (x[k] - x[0]) * (y[k + 1] - y[0]) - (x[k + 1] - x[0]) * (y[k] - y[0]);
            if d.abs() > det.abs() {
                (det, second) = (d, k);
            }
        }
        // three points of the image
        if det.abs() < 6.0 {
            return;
        }
        let (x1, y1, z1) = (x[second] - x[0], y[second] - y[0], z[second] - z[0]);
        let (x2, y2, z2) = (
            x[second + 1] - x[0],
            y[second + 1] - y[0],
            z[second + 1] - z[0],
        );
        let (zx, zy) = ((z1 * y2 - z2 * y1) / det, (x1 * z2 - x2 * z1) / det);
        // the farthest the triangle goes inside each point
        let base = z[0] + zx * (0.5 - x[0]) + zy * (0.5 - y[0]) - (zx.abs() + zy.abs()) * 0.5;
        let row = |v: f32| (clamp(v, -1.0, H + 1.0) - 0.5).ceil() as i32;
        let (r0, r1) = (row(top).max(first as i32), row(bottom).min(last as i32));
        if r0 >= r1 {
            return;
        }
        // where each line of points starts and ends: it crosses two sides
        let mut sides = [(1e9f32, -1e9f32); LINES];
        for k in 0..n {
            let o = (k + 1) % n;
            let (up, down) = if y[k] < y[o] { (k, o) } else { (o, k) };
            let (from, until) = (row(y[up]).max(r0), row(y[down]).min(r1));
            if from >= until {
                continue;
            }
            let slope = (x[down] - x[up]) / (y[down] - y[up]);
            let zero = x[up] + (0.5 - y[up]) * slope;
            for r in from..until {
                let at = zero + slope * r as f32;
                let side = &mut sides[r as usize - first];
                *side = (less(side.0, at), more(side.1, at));
            }
        }
        let steps = [0.0, zx, zx * 2.0, zx * 3.0];
        for r in r0 as usize..r1 as usize {
            let (lo, hi) = sides[r - first];
            if hi < 0.0 || lo > W {
                continue;
            }
            let c0 = (more(lo, 0.0) + 0.5) as usize;
            let c1 = WIDE.min((less(hi, W) + 0.5) as usize);
            let line = &mut depth[(r - first) * WIDE..][..WIDE];
            let Some(line) = line.get_mut(c0..c1) else {
                continue;
            };
            let start = base + zy * r as f32;
            let mut at = steps.map(|s| start + zx * c0 as f32 + s);
            let (fours, rest) = line.as_chunks_mut::<4>();
            let done = c0 + fours.len() * 4;
            for four in fours {
                for (d, at) in four.iter_mut().zip(&mut at) {
                    *d = more(*d, less(*at, nearest));
                    *at += zx * 4.0;
                }
            }
            for (c, d) in rest.iter_mut().enumerate() {
                *d = more(*d, less(start + zx * (done + c) as f32, nearest));
            }
        }
    }

    /// `depth`: the lines from `first` on.
    fn hides(&self, b: &TurnedBox, first: usize, depth: &[f32]) -> bool {
        let last = first + depth.len() / WIDE;
        let o = self.project(b.center, 1.0);
        let [a, b, c] = b.half.map(|h| self.project(h, 0.0));
        let closest = o.w - a.w.abs() - b.w.abs() - c.w.abs();
        if closest < NEAR {
            return false;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (1e9f32, -1e9f32, 1e9f32, -1e9f32);
        for k in 0..8 {
            let side = |bit: i32| if k & bit != 0 { 1.0 } else { -1.0 };
            let (i, j, l) = (side(1), side(2), side(4));
            let w = 1.0 / (o.w + a.w * i + b.w * j + c.w * l);
            let x = (o.x + a.x * i + b.x * j + c.x * l) * w;
            let y = (o.y + a.y * i + b.y * j + c.y * l) * w;
            (x0, x1) = (less(x0, x), more(x1, x));
            (y0, y1) = (less(y0, y), more(y1, y));
        }
        if x0 > 1.0 || x1 < -1.0 || y0 > 1.0 || y1 < -1.0 {
            return true;
        }
        // smaller than half a point of the real image
        if more(x1 - x0, (y1 - y0) * H / W) * 0.5 * self.width < 0.5 {
            return true;
        }
        // one more point around: the walls are only right at the middle of each point
        let c0 = ((x0 + 1.0) * 0.5 * W - 1.0) as usize;
        let c1 = (WIDE - 1).min(((x1 + 1.0) * 0.5 * W + 1.0) as usize);
        let r0 = first.max(((1.0 - y1) * 0.5 * H - 1.0) as usize);
        let r1 = (last - 1).min(((1.0 - y0) * 0.5 * H + 1.0) as usize);
        let z = NEAR / closest * ROOM;
        (r0..=r1).all(|r| {
            let line = &depth[(r - first) * WIDE..][..WIDE];
            let (fours, rest) = line.get(c0..=c1).unwrap_or_default().as_chunks::<4>();
            fours
                .iter()
                .all(|f| !((f[0] < z) | (f[1] < z) | (f[2] < z) | (f[3] < z)))
                && rest.iter().all(|d| *d >= z)
        })
    }
}

impl Occlusion {
    /// How many triangles can be painted.
    pub fn triangles(&self) -> usize {
        self.area.len()
    }

    /// Whether a box is out of the image, or behind the walls of the last `hide`.
    pub fn hides(&self, b: &TurnedBox) -> bool {
        !self.depth.is_empty() && self.view.hides(b, 0, &self.depth)
    }

    /// The solid triangles of one piece, three corners each, turned as the ones of the map: who sees the back of one sees through it.
    /// Call it once for each piece, in order, even with nothing.
    pub fn add_piece(&mut self, corners: &[Vec3]) {
        let triangles = corners.as_chunks::<3>().0;
        let area: Vec<f32> = triangles
            .iter()
            .map(|t| {
                let n = cross(t[1] - t[0], t[2] - t[0]);
                dot(n, n).sqrt() * 0.5
            })
            .collect();
        if area.iter().fold(0.0, |a, b| a + b) >= PIECE_SMALLEST {
            let mut order: Vec<usize> = (0..area.len()).filter(|i| area[*i] >= SMALLEST).collect();
            order.sort_by(|a, b| area[*b].total_cmp(&area[*a]));
            self.corners.extend(order.iter().map(|i| triangles[*i]));
            self.area.extend(order.iter().map(|i| area[*i]));
        }
        self.start.push(self.area.len());
    }

    /// `boxes`: of each piece. `shown`: true for the pieces inside the view, and it leaves false for the hidden ones. `width`: of the
    /// real image.
    pub fn hide(
        &mut self,
        vp: &[f32; 16],
        eye: Vec3,
        width: f32,
        boxes: &[TurnedBox],
        shown: &mut [bool],
    ) {
        let mut view = View {
            vp: *vp,
            eye,
            width,
        };
        // one point of room around the image, for what only shows at its border
        for i in 0..4 {
            view.vp[i] *= 1.0 - 2.0 / W;
            view.vp[4 + i] *= 1.0 - 2.0 / H;
        }
        self.view = view;
        self.depth.clear();
        self.depth.resize(WIDE * HIGH, 0.0);
        self.near.clear();
        for (i, piece) in self.start.windows(2).enumerate() {
            if !shown[i] || piece[0] == piece[1] {
                continue;
            }
            let (d, h) = (boxes[i].center - eye, boxes[i].half);
            let size = (dot(h[0], h[0]) + dot(h[1], h[1]) + dot(h[2], h[2])).sqrt();
            let away = more(0.0, dot(d, d).sqrt() - size);
            if self.area[piece[0]] >= away * away * SEEN {
                self.near.push((away, i));
            }
        }
        // from the nearest on: what is already covered neither shows nor covers anything new
        self.near
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (near, start, area, corners) = (&self.near, &self.start, &self.area, &self.corners);
        self.depth
            .par_chunks_mut(LINES * WIDE)
            .enumerate()
            .for_each(|(part, depth)| {
                let first = part * LINES;
                for &(away, i) in near {
                    if away > 0.0 && view.hides(&boxes[i], first, depth) {
                        continue;
                    }
                    let least = away * away * SEEN;
                    for t in start[i]..start[i + 1] {
                        if area[t] < least {
                            break;
                        }
                        let [a, b, c] = corners[t];
                        let q = a - view.eye;
                        if area[t] >= dot(q, q) * SEEN && dot(cross(b - a, c - a), q) > 0.0 {
                            view.paint(&corners[t], first, depth);
                        }
                    }
                }
            });
        let (depth, part) = (&self.depth, shown.len().div_ceil(PARTS).max(1));
        shown
            .par_chunks_mut(part)
            .zip(boxes.par_chunks(part))
            .for_each(|(shown, boxes)| {
                for (shown, b) in shown.iter_mut().zip(boxes) {
                    *shown = *shown && !view.hides(b, 0, depth);
                }
            });
    }
}

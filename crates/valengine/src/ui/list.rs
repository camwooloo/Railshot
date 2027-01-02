//! A list of what is drawn flat over the image: rectangles, lines, circles, pictures and words, with soft edges. The same triangles as
//! Dear ImGui makes, which the original draws its interface with.
use super::fonts::{CORNERS, Font, Fonts, LINES};
use bytemuck::{Pod, Zeroable};
use std::f32::consts::PI;
use std::rc::Rc;
use wgpu::TextureView;

/// A color with its opacity, red in the lowest byte.
pub type Color = u32;
pub type At = [f32; 2];

pub const WHITE: Color = 0xFFFF_FFFF;

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    u32::from_le_bytes([r, g, b, a])
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Corner {
    pub at: At,
    pub uv: At,
    pub color: Color,
}

/// The numbers of what is more than a picture. `kind`: see painter.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Material {
    pub kind: f32,
    pub full: f32,
    pub time: f32,
    pub spare: f32,
    pub a: [f32; 4],
    pub b: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Draw {
    /// None: the letters.
    pub picture: Option<TextureView>,
    pub material: Material,
    /// The other pictures it reads.
    pub more: Option<[TextureView; 3]>,
    /// Left, top, right and bottom, in pixels.
    pub clip: [f32; 4],
    pub from: u32,
    pub count: u32,
}

/// Where a line goes, compared with its points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Inside,
    Center,
}

const FAR: [f32; 4] = [-8192.0, -8192.0, 8192.0, 8192.0];

pub struct List {
    pub fonts: Rc<Fonts>,
    pub(super) corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub draws: Vec<Draw>,
    clips: Vec<[f32; 4]>,
    path: Vec<At>,
    normals: Vec<(At, f32)>,
}

fn alpha(c: Color) -> u32 {
    c >> 24
}

fn faded(c: Color, by: f32) -> Color {
    c & 0x00FF_FFFF | ((alpha(c) as f32 * by) as u32) << 24
}

/// How many straight lines a circle needs.
pub(super) fn segments(radius: f32) -> i32 {
    let r = (radius + 0.999).floor().max(0.0);
    let of = |r: f32| {
        let n = (PI / (1.0 - 0.3f32.min(r) / r).acos()).ceil() as i32;
        ((n + 1) / 2 * 2).clamp(4, 512)
    };
    if r == 0.0 {
        48
    } else if r < 64.0 {
        of(r)
    } else {
        of(radius)
    }
}

/// Of the 48 points of a circle, how many are left out, and how many lines are left for each quarter.
pub(super) fn quarter(segments: i32) -> (i32, i32) {
    let step = (48 / segments).clamp(1, 12);
    let count = 12 / step;
    (12 / count, count)
}

fn whole(v: f32) -> bool {
    v as i32 as f32 == v
}

impl List {
    pub fn new(fonts: Rc<Fonts>) -> Self {
        Self {
            fonts,
            corners: Vec::new(),
            indices: Vec::new(),
            draws: Vec::new(),
            clips: Vec::new(),
            path: Vec::new(),
            normals: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.corners.is_empty()
    }

    pub fn clear(&mut self) {
        self.corners.clear();
        self.indices.clear();
        self.draws.clear();
        self.clips.clear();
    }

    pub fn clip(&self) -> [f32; 4] {
        self.clips.last().copied().unwrap_or(FAR)
    }

    /// Until `pop_clip`, only what is inside is seen. `inside_last`: and inside the one before.
    pub fn push_clip(&mut self, min: At, max: At, inside_last: bool) {
        let mut c = [min[0], min[1], max[0], max[1]];
        if inside_last {
            let l = self.clip();
            c = [
                c[0].max(l[0]),
                c[1].max(l[1]),
                c[2].min(l[2]),
                c[3].min(l[3]),
            ];
        }
        c[2] = c[2].max(c[0]);
        c[3] = c[3].max(c[1]);
        self.clips.push(c);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    /// The triangles that come now belong to this.
    fn with(
        &mut self,
        picture: Option<&TextureView>,
        m: &Material,
        more: Option<&[TextureView; 3]>,
    ) {
        let clip = self.clip();
        if let Some(d) = self.draws.last()
            && d.clip == clip
            && d.picture.as_ref() == picture
            && d.material == *m
            && m.kind == 0.0
        {
            return;
        }
        self.draws.push(Draw {
            picture: picture.cloned(),
            material: *m,
            more: more.cloned(),
            clip,
            from: self.indices.len() as u32,
            count: 0,
        });
    }

    fn plain(&mut self) {
        self.with(None, &Material::default(), None);
    }

    fn put(&mut self, at: At, uv: At, color: Color) -> u32 {
        self.corners.push(Corner { at, uv, color });
        self.corners.len() as u32 - 1
    }

    fn face(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
        if let Some(d) = self.draws.last_mut() {
            d.count += 3;
        }
    }

    fn four(&mut self, p: [At; 4], uv: [At; 4], color: [Color; 4]) {
        let n = self.corners.len() as u32;
        for k in 0..4 {
            self.put(p[k], uv[k], color[k]);
        }
        self.face(n, n + 1, n + 2);
        self.face(n, n + 2, n + 3);
    }

    /// Four corners with a color each, without soft edges.
    pub fn blend(&mut self, p: [At; 4], color: [Color; 4]) {
        if color.iter().all(|c| alpha(*c) == 0) {
            return;
        }
        self.plain();
        self.four(p, [self.fonts.white; 4], color);
    }

    /// A picture on four corners. `uv`: where it starts and ends. `more`: what the material reads besides.
    pub fn picture(
        &mut self,
        picture: &TextureView,
        p: [At; 4],
        (a, b): (At, At),
        color: Color,
        m: &Material,
        more: Option<&[TextureView; 3]>,
    ) {
        if alpha(color) == 0 {
            return;
        }
        self.with(Some(picture), m, more);
        self.four(p, [a, [b[0], a[1]], b, [a[0], b[1]]], [color; 4]);
    }

    /// A round piece of a picture: its middle first, and then the points around it, each with its place in the picture.
    pub fn fan(&mut self, picture: &TextureView, points: &[(At, At)], color: Color) {
        if alpha(color) == 0 || points.len() < 4 {
            return;
        }
        self.with(Some(picture), &Material::default(), None);
        let n = self.corners.len() as u32;
        for (at, uv) in points {
            self.put(*at, *uv, color);
        }
        let last = points.len() as u32 - 1;
        for k in 1..=last {
            self.face(n, n + k, n + k % last + 1);
        }
    }

    /// A rectangle that shows a piece of the image of the letters through a material.
    pub fn letter(&mut self, min: At, max: At, (a, b): (At, At), color: Color, m: &Material) {
        if alpha(color) == 0 {
            return;
        }
        self.with(None, m, None);
        let p = [min, [max[0], min[1]], max, [min[0], max[1]]];
        self.four(p, [a, [b[0], a[1]], b, [a[0], b[1]]], [color; 4]);
    }

    pub fn rect(&mut self, min: At, max: At, color: Color) {
        self.round_rect(min, max, color, 0.0);
    }

    /// Filled, with corners as round as that.
    pub fn round_rect(&mut self, min: At, max: At, mut color: Color, mut round: f32) {
        if alpha(color) == 0 {
            return;
        }
        let (mut w, mut h) = (max[0] - min[0], max[1] - min[1]);
        let least = w.min(h);
        if least < 1.0 {
            if least < 1.0 / 255.0 {
                return;
            }
            if w < 1.0 {
                color = faded(color, w);
                w = 1.0;
            }
            if h < 1.0 {
                color = faded(color, h);
                h = 1.0;
            }
            let (r, b) = (min[0] + w, min[1] + h);
            return self.convex(&[min, [r, min[1]], [r, b], [min[0], b]], color, true);
        }
        let rounds = round >= 0.25;
        let four = [min, [max[0], min[1]], max, [min[0], max[1]]];
        if [min[0], min[1], max[0], max[1], round]
            .into_iter()
            .all(whole)
        {
            round = round.min(w * 0.5 - 1.0).min(h * 0.5 - 1.0);
            let r = round as i32;
            if !rounds || r <= 0 {
                self.plain();
                return self.four(four, [self.fonts.white; 4], [color; 4]);
            }
            let side = (r + 1) as f32;
            if r as usize <= CORNERS && side * 2.0 < least {
                return self.with_corners(min, max, color, side, r as usize - 1);
            }
        }
        if !rounds {
            return self.convex(&four, color, true);
        }
        let round = round.min(w * 0.5 - 1.0).min(h * 0.5 - 1.0);
        let (l, t, r, b) = (
            min[0] + round,
            min[1] + round,
            max[0] - round,
            max[1] - round,
        );
        for (k, c) in [[l, t], [r, t], [r, b], [l, b]].into_iter().enumerate() {
            let from = (k as i32 * 12 + 24) % 48;
            self.arc(c, round, from, from + 12, 0);
        }
        self.fill_path(color);
    }

    /// Nine pieces, with the corners from the image of the letters.
    fn with_corners(&mut self, min: At, max: At, color: Color, r: f32, which: usize) {
        self.plain();
        let Some(&[u0, v0, u1, v1]) = self.fonts.corners.get(which) else {
            return;
        };
        let n = self.corners.len() as u32;
        let (xs, ys) = (
            [min[0], min[0] + r, max[0] - r, max[0]],
            [min[1], min[1] + r, max[1] - r, max[1]],
        );
        let (us, vs) = ([u0, u1, u1, u0], [v0, v1, v1, v0]);
        for (y, v) in ys.into_iter().zip(vs) {
            for (x, u) in xs.into_iter().zip(us) {
                self.put([x, y], [u, v], color);
            }
        }
        for j in 0..3 {
            for i in 0..3 {
                let k = n + j * 4 + i;
                self.face(k + 4, k, k + 1);
                self.face(k + 4, k + 1, k + 5);
            }
        }
    }

    fn fill_path(&mut self, color: Color) {
        let path = std::mem::take(&mut self.path);
        self.convex(&path, color, true);
        self.path = path;
        self.path.clear();
    }

    /// A filled shape without hollows, its points clockwise, with soft edges. `pointed`: corners keep their point.
    pub fn convex(&mut self, points: &[At], color: Color, pointed: bool) {
        const HALF: f32 = 0.5;
        let count = points.len();
        if count < 3 || alpha(color) == 0 {
            return;
        }
        self.plain();
        let uv = self.fonts.white;
        let clear = color & 0x00FF_FFFF;
        let mut normals = std::mem::take(&mut self.normals);
        normals.clear();
        normals.extend((0..count).map(|k| {
            let (p, q) = (points[k], points[(k + 1) % count]);
            let (n, d2) = across(p, q);
            ([-n[0], -n[1]], d2)
        }));
        let inner = self.corners.len() as u32;
        for p in points {
            self.put(*p, uv, color);
        }
        let first = self.indices.len();
        let (mut last, mut bevels) = (0, 0);
        for k in 0..count {
            let before = (k + count - 1) % count;
            let ((n0, l0), (n1, l1)) = (normals[before], normals[k]);
            let p = points[k];
            let (mut x, mut y) = miter(n0, n1);
            let far = x * x + y * y;
            let cut = !pointed && far > 16.0;
            if cut {
                let (limit, now) = (l0.max(l1), far * HALF * HALF);
                if now > limit {
                    let s = (limit / now).sqrt();
                    x *= s;
                    y *= s;
                }
            }
            x *= HALF;
            y *= HALF;
            self.corners[inner as usize + k].at = [p[0] - x, p[1] - y];
            let (own, prev) = (inner + k as u32, inner + before as u32);
            let mut outer;
            if cut && bevels < 2 {
                bevels += 1;
                outer = self.put([p[0] + n0[0] * HALF, p[1] + n0[1] * HALF], uv, clear);
                self.put([p[0] + n1[0] * HALF, p[1] + n1[1] * HALF], uv, clear);
                self.face(last, outer, own);
                self.face(last, own, prev);
                self.face(outer, outer + 1, own);
                outer += 1;
            } else {
                outer = self.put([p[0] + x, p[1] + y], uv, clear);
                self.face(last, outer, own);
                self.face(last, own, prev);
            }
            last = outer;
        }
        self.indices[first] = last;
        self.indices[first + 3] = last;
        for k in 2..count as u32 {
            self.face(inner, inner + k - 1, inner + k);
        }
        self.normals = normals;
    }

    /// Points of a circle, by their number out of 48.
    fn arc(&mut self, c: At, r: f32, from: i32, to: i32, step: i32) {
        if r < 0.25 {
            return self.path.push(c);
        }
        let mut step = if step <= 0 {
            quarter(segments(r)).0
        } else {
            step.clamp(1, 12)
        };
        let (usual, range) = (step, to - from);
        let over = range % step;
        if step > 1 && over > 0 && range > 0 {
            step -= (step - over) / 2;
        }
        let point = |k: i32| {
            let a = (k.rem_euclid(48) as f32 * 2.0 * PI) / 48.0;
            [c[0] + a.cos() * r, c[1] + a.sin() * r]
        };
        let mut k = from;
        while k <= to {
            self.path.push(point(k));
            k += step;
            step = usual;
        }
        if over > 0 && usual > 1 {
            self.path.push(point(to));
        }
    }

    fn turn(&mut self, c: At, r: At, from: f32, to: f32, count: i32) {
        for k in 0..=count {
            let a = from + (k as f32 / count as f32) * (to - from);
            self.path
                .push([c[0] + a.cos() * r[0], c[1] + a.sin() * r[1]]);
        }
    }

    fn around(&mut self, c: At, r: f32, of: f32, count: i32, step: i32) {
        // from here on, a circle has more lines than the 48 points
        const MOST: f32 = 0.3 / (1.0 - 0.997_858_9);
        if count <= 0 && of <= MOST {
            self.arc(c, r, 0, 48, step);
            self.path.pop();
        } else {
            let n = if count <= 0 { segments(of) } else { count }.clamp(3, 512);
            let end = (PI * 2.0) * (n as f32 - 1.0) / n as f32;
            self.turn(c, [r, r], 0.0, end, n - 1);
        }
    }

    /// The line of a circle, inside of its radius. `count`: of its straight lines; 0: as many as it needs.
    pub fn circle(&mut self, c: At, r: f32, color: Color, count: i32, thick: f32) {
        if alpha(color) == 0 {
            return;
        }
        let r = r.max(0.01);
        if r <= thick {
            return self.disc(c, r, color, count);
        }
        self.around(c, r, r, count, 48 / segments(r));
        if self.path.len() >= 3 {
            let u = 1.0 / self.path.len() as f32;
            let edge = r * (((4.058_712 * u * u) - 4.934_802) * u * u + 1.0);
            let path = std::mem::take(&mut self.path);
            self.stroke(&path, color, thick, true, true, Stroke::Inside, edge);
            self.path = path;
        }
        self.path.clear();
    }

    pub fn disc(&mut self, c: At, mut r: f32, mut color: Color, count: i32) {
        const LEAST: f32 = std::f32::consts::SQRT_2 * 0.5;
        if alpha(color) == 0 || r < LEAST / 255.0 {
            return;
        }
        if r < LEAST {
            color = faded(color, r / LEAST);
            r = LEAST;
        }
        self.around(c, r, r, count, 0);
        self.fill_path(color);
    }

    pub fn ellipse(&mut self, c: At, r: At, color: Color, count: i32, thick: f32) {
        if alpha(color) == 0 {
            return;
        }
        let r = r.map(|v| v.max(0.01));
        let n = if count <= 0 {
            segments(r[0].max(r[1]))
        } else {
            count
        };
        let end = PI * 2.0 * (n as f32 - 1.0) / n as f32;
        self.turn(c, r, 0.0, end, n - 1);
        let path = std::mem::take(&mut self.path);
        let most = r[0].min(r[1]);
        self.stroke(&path, color, thick, true, true, Stroke::Inside, most);
        self.path = path;
        self.path.clear();
    }

    /// A piece of a circle, as an open line.
    pub fn arc_line(
        &mut self,
        c: At,
        r: f32,
        (a, b): (f32, f32),
        n: i32,
        color: Color,
        thick: f32,
    ) {
        self.turn(c, [r, r], a, b, n);
        let path = std::mem::take(&mut self.path);
        self.stroke(&path, color, thick, false, false, Stroke::Center, f32::MAX);
        self.path = path;
        self.path.clear();
    }

    /// The line around a shape of straight lines, clockwise, inside of it.
    pub fn outline(&mut self, points: &[At], color: Color, thick: f32) {
        self.stroke(points, color, thick, true, false, Stroke::Inside, f32::MAX);
    }

    /// An open line through all the points.
    pub fn polyline(&mut self, points: &[At], color: Color, thick: f32) {
        self.stroke(points, color, thick, false, false, Stroke::Center, f32::MAX);
    }

    pub fn line(&mut self, p: At, q: At, color: Color, thick: f32) {
        self.polyline(&[p, q], color, thick);
    }

    /// Where a line that thick is in the image of the letters: both sides, and how soft its edges are.
    fn line_look(&self, thick: f32) -> (At, At, f32) {
        let k = if thick <= 4.0 {
            ((thick - 1.0) * 4.0 + 0.5) as usize + LINES + 1
        } else if thick < LINES as f32 - 1.5 {
            (thick + 0.5) as usize
        } else {
            LINES - 1
        };
        let [u0, u1, v, one] = self.fonts.lines[k];
        ([u0, v], [u1, v], thick * one)
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke(
        &mut self,
        points: &[At],
        mut color: Color,
        mut thick: f32,
        closed: bool,
        pointed: bool,
        goes: Stroke,
        most_inside: f32,
    ) {
        let count = points.len();
        if count < 2 || alpha(color) == 0 {
            return;
        }
        if thick < 1.0 {
            if thick < 1.0 / 255.0 {
                return;
            }
            color = faded(color, thick);
            thick = 1.0;
        }
        self.plain();
        let mut normals = std::mem::take(&mut self.normals);
        normals.clear();
        normals.extend((0..count).map(|k| match points.get(k + 1) {
            Some(q) => across(points[k], *q),
            None => across(points[k], points[0]),
        }));
        if !closed {
            normals[count - 1] = (normals[count - 2].0, 0.0);
        }
        let (uv0, mut uv1, soft) = self.line_look(thick);
        let out = match goes {
            Stroke::Center => (thick + soft) * 0.5,
            Stroke::Inside => soft * 0.5,
        };
        let mut inside = (thick + soft) - out;
        let on = [uv0[0] + (uv1[0] - uv0[0]) * (out / (out + inside)), uv0[1]];
        if inside > most_inside {
            inside = most_inside;
            uv1[0] = uv0[0] + (uv1[0] - uv0[0]) * ((out + inside) / (thick + soft));
        }
        let by = |p: At, n: At, d: f32| [p[0] + n[0] * d, p[1] + n[1] * d];
        let start = self.corners.len();
        let mut base = start as u32;
        let (mut n1, mut l1) = if closed {
            self.put([0.0; 2], uv0, color);
            self.put([0.0; 2], uv1, color);
            normals[count - 1]
        } else {
            let n = normals[0].0;
            self.put(by(points[0], n, -out), uv0, color);
            self.put(by(points[0], n, inside), uv1, color);
            normals[0]
        };
        let range = if closed { 0..count } else { 1..count - 1 };
        for k in range {
            let (n0, l0, p) = (n1, l1, points[k]);
            (n1, l1) = normals[k];
            let side = n0[1] * n1[0] - n0[0] * n1[1];
            let (mut x, mut y) = miter(n0, n1);
            let far = x * x + y * y;
            if pointed || far <= 16.0 {
                let next = self.put(by(p, [x, y], -out), uv0, color);
                self.put(by(p, [x, y], inside), uv1, color);
                self.face(base, base + 2, base + 3);
                self.face(base, base + 3, base + 1);
                base = next;
                continue;
            }
            // too long a point: it is cut
            let of = if side < 0.0 { inside } else { out };
            let limit = l0.max(l1).max(of * of);
            let now = far * of * of;
            if now > limit {
                let s = (limit / now).sqrt();
                x *= s;
                y *= s;
            }
            let (mut bx, mut by_) = (n0[0] + n1[0], n0[1] + n1[1]);
            let d2 = bx * bx + by_ * by_;
            if d2 > 0.0 {
                let one = 1.0 / d2.sqrt();
                bx *= one;
                by_ *= one;
            }
            let s = ((n0[0] * bx + n0[1] * by_) - 1.0) / (n0[1] * bx - n0[0] * by_);
            let (sx, sy) = (by_ * s, -bx * s);
            let (a, b) = ([bx + sx, by_ + sy], [bx - sx, by_ - sy]);
            let next = if side < 0.0 {
                self.put(by(p, a, -out), uv0, color);
                self.put(p, on, color);
                let next = self.put(by(p, b, -out), uv0, color);
                self.put(by(p, [x, y], inside), uv1, color);
                self.face(base, base + 2, base + 5);
                self.face(base, base + 5, base + 1);
                self.face(base + 3, base + 5, base + 2);
                self.face(base + 3, base + 2, base + 4);
                self.face(base + 3, base + 4, base + 5);
                next
            } else {
                self.put(by(p, a, inside), uv1, color);
                self.put(p, on, color);
                let next = self.put(by(p, [x, y], -out), uv0, color);
                self.put(by(p, b, inside), uv1, color);
                self.face(base, base + 4, base + 2);
                self.face(base, base + 2, base + 1);
                self.face(base + 3, base + 2, base + 4);
                self.face(base + 3, base + 4, base + 5);
                self.face(base + 3, base + 5, base + 2);
                next
            };
            base = next;
        }
        if closed {
            self.corners[start] = self.corners[base as usize];
            self.corners[start + 1] = self.corners[base as usize + 1];
        } else {
            let (p, n) = (points[count - 1], normals[count - 1].0);
            self.put(by(p, n, -out), uv0, color);
            self.put(by(p, n, inside), uv1, color);
            self.face(base, base + 2, base + 3);
            self.face(base, base + 3, base + 1);
        }
        self.normals = normals;
    }

    /// Everything drawn since the corner number `from` is seen only that much, and goes where `place` says.
    pub fn arrive(&mut self, from: usize, part: f32, place: impl Fn(At) -> At) {
        for c in &mut self.corners[from..] {
            c.at = place(c.at);
            c.color = c.color & 0x00FF_FFFF | ((alpha(c.color) as f32 * part + 0.5) as u32) << 24;
        }
    }

    pub fn corner_count(&self) -> usize {
        self.corners.len()
    }

    /// Words from their top left corner, on whole pixels.
    pub fn text(&mut self, font: Font, size: f32, at: At, color: Color, text: &str) {
        if alpha(color) == 0 || text.is_empty() {
            return;
        }
        let clip = self.clip();
        let (left, mut y) = (at[0].trunc(), at[1].trunc());
        if y > clip[3] {
            return;
        }
        self.plain();
        let fonts = self.fonts.clone();
        let mut x = left;
        // the rows over the clip are not seen
        let mut text = text;
        while y + size < clip[1] {
            let Some(next) = text.find('\n') else {
                return;
            };
            text = &text[next + 1..];
            y += size;
        }
        for c in text.chars() {
            match c {
                '\n' => {
                    x = left;
                    y += size;
                    if y > clip[3] {
                        break;
                    }
                    continue;
                }
                '\r' => continue,
                _ => {}
            }
            let (g, own) = fonts.glyph(font, size, c);
            let scale = size / own;
            let (x0, x1) = (x + g.min[0] * scale, x + g.max[0] * scale);
            if g.visible && x0 <= clip[2] && x1 >= clip[0] {
                let (y0, y1) = (y + g.min[1] * scale, y + g.max[1] * scale);
                let (a, b) = (g.uv_min, g.uv_max);
                let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                self.four(p, [a, [b[0], a[1]], b, [a[0], b[1]]], [color; 4]);
            }
            x += g.advance * scale;
        }
    }
}

/// The direction to the left of a line, and its squared length.
fn across(p: At, q: At) -> (At, f32) {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let d2 = dx * dx + dy * dy;
    let one = if d2 > 0.0 { 1.0 / d2.sqrt() } else { 0.0 };
    ([-dy * one, dx * one], d2)
}

/// From a corner to where the two sides meet, at a distance of 1 from both.
fn miter(a: At, b: At) -> (f32, f32) {
    let c = (a[0] * b[0] + a[1] * b[1]).max(-0.999_961_9);
    let s = (1.0 / (1.0 + c)).min(1000.0);
    ((a[0] + b[0]) * s, (a[1] + b[1]) * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_on_whole_pixels_has_two_triangles() {
        let mut l = List::new(Rc::new(Fonts::new()));
        l.rect([1.0, 2.0], [5.0, 9.0], WHITE);
        l.rect([5.0, 2.0], [7.0, 9.0], WHITE);
        assert_eq!(
            (l.corners.len(), l.indices.len(), l.draws.len()),
            (8, 12, 1)
        );
        l.push_clip([0.0, 0.0], [4.0, 4.0], true);
        l.rect([1.5, 2.0], [5.0, 9.0], WHITE);
        // with soft edges: four points more, and two triangles for each side
        assert_eq!(
            (l.corners.len(), l.indices.len(), l.draws.len()),
            (16, 42, 2)
        );
        assert!(l.indices.iter().all(|k| (*k as usize) < l.corners.len()));
    }

    #[test]
    fn a_closed_line_stays_inside() {
        let mut l = List::new(Rc::new(Fonts::new()));
        l.circle([50.0, 50.0], 20.0, WHITE, 0, 3.0);
        assert!(!l.corners.is_empty());
        for c in &l.corners {
            let d = (c.at[0] - 50.0).hypot(c.at[1] - 50.0);
            assert!((16.0..20.8).contains(&d), "{d}");
        }
    }
}

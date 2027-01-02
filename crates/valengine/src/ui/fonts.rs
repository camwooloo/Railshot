//! The letters of the interface: every letter is painted once for each size, into one image that all of them share. The same rules as
//! Dear ImGui with stb_truetype, which the original writes with, so that every word takes the same place and the same pixels.
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::GlyphMetrics;
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// Of the image, in both directions.
pub const SIDE: usize = 2048;
pub(super) const LINES: usize = 32;
const DETAILED: usize = 13;
const SAMPLES: usize = 4;
pub(super) const CORNERS: usize = 16;

/// One of the fonts that were added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Font(usize);

/// A letter as it was painted, around the place where it is written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glyph {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub advance: f32,
    pub visible: bool,
}

/// The letters of a font in one size.
struct Baked {
    size: f32,
    ascent: f32,
    common: Vec<Option<Glyph>>,
    others: HashMap<char, Glyph>,
}

/// A font and the ones that have what it lacks.
struct Family(Vec<Arc<[u8]>>);

struct Image {
    /// How much of each pixel is covered, and if it belongs to anything: between neighbors even the white is gone, and that darkens
    /// the edge of a letter that is drawn a little smaller, as in Dear ImGui.
    pixels: Vec<[u8; 2]>,
    x: usize,
    y: usize,
    tall: usize,
    /// Rows that the graphics card does not have yet.
    fresh: (usize, usize),
}

impl Image {
    /// A free place, with a pixel between neighbors. None: full.
    fn place(&mut self, w: usize, h: usize) -> Option<(usize, usize)> {
        if self.x + w + 1 > SIDE {
            self.y += self.tall + 1;
            self.x = 0;
            self.tall = 0;
        }
        if self.y + h + 1 > SIDE || w + 1 > SIDE {
            return None;
        }
        let at = (self.x, self.y);
        for row in self.pixels[at.1 * SIDE..].chunks_mut(SIDE).take(h) {
            row[at.0..][..w].fill([0, 255]);
        }
        self.x += w + 1;
        self.tall = self.tall.max(h);
        self.fresh = (self.fresh.0.min(at.1), self.fresh.1.max(at.1 + h));
        Some(at)
    }
}

pub struct Fonts {
    families: RefCell<Vec<Family>>,
    sizes: RefCell<HashMap<(usize, u32), Baked>>,
    image: RefCell<Image>,
    full: Cell<bool>,
    pub(super) white: [f32; 2],
    /// Start and end across, the row, and one over the width.
    pub(super) lines: Vec<[f32; 4]>,
    /// Filled corners of 1 to 16 pixels, and then those of lines of 1 to 3.
    pub(super) corners: Vec<[f32; 4]>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    pub fn new() -> Self {
        let mut image = Image {
            pixels: vec![[0; 2]; SIDE * SIDE],
            x: 0,
            y: 0,
            tall: 0,
            fresh: (0, 0),
        };
        let (lines, corners) = (paint_lines(&mut image), paint_corners(&mut image));
        let (x, y) = image.place(2, 2).unwrap_or_default();
        for k in 0..2 {
            image.pixels[(y + k) * SIDE + x..][..2].fill([255; 2]);
        }
        let unit = 1.0 / SIDE as f32;
        Self {
            families: RefCell::default(),
            sizes: RefCell::default(),
            image: RefCell::new(image),
            full: Cell::new(false),
            white: [(x as f32 + 0.5) * unit, (y as f32 + 0.5) * unit],
            lines,
            corners,
        }
    }

    /// `files`: whole TrueType or OpenType files; each one has what the ones before it lack.
    pub fn add(&self, files: &[Arc<[u8]>]) -> Option<Font> {
        let good = |f: &&Arc<[u8]>| FontRef::from_index(f, 0).is_ok();
        let files: Vec<_> = files.iter().filter(good).cloned().collect();
        if files.is_empty() {
            return None;
        }
        let mut all = self.families.borrow_mut();
        all.push(Family(files));
        Some(Font(all.len() - 1))
    }

    fn with<T>(&self, font: Font, size: f32, f: impl FnOnce(&mut Baked) -> T) -> T {
        let size = (size + 0.5).floor().max(1.0);
        let mut all = self.sizes.borrow_mut();
        let baked = all.entry((font.0, size as u32)).or_insert_with(|| {
            let families = self.families.borrow();
            let ascent = families[font.0].0.first().and_then(|f| {
                let f = FontRef::from_index(f, 0).ok()?;
                let h = f.hhea().ok()?;
                let up = f32::from(h.ascender().to_i16());
                let down = f32::from(h.descender().to_i16());
                Some((up * (size / (up - down))).ceil())
            });
            Baked {
                size,
                ascent: ascent.unwrap_or(size),
                common: vec![None; 128],
                others: HashMap::new(),
            }
        });
        f(baked)
    }

    /// The size the letters are painted in and how much of it is over the line they stand on.
    pub fn ascent(&self, font: Font, size: f32) -> f32 {
        self.with(font, size, |b| b.ascent)
    }

    /// A letter at the size nearest to that one; the size it was painted in comes with it.
    pub fn glyph(&self, font: Font, size: f32, c: char) -> (Glyph, f32) {
        self.with(font, size, |b| (self.find(font, b, c), b.size))
    }

    fn find(&self, font: Font, b: &mut Baked, c: char) -> Glyph {
        let known = match b.common.get(c as usize) {
            Some(g) => *g,
            None => b.others.get(&c).copied(),
        };
        if let Some(g) = known {
            return g;
        }
        let families = self.families.borrow();
        let mut image = self.image.borrow_mut();
        let files = &families[font.0].0;
        let mut g = None;
        // what no font has is a question mark
        for c in [c, '\u{FFFD}', '?', ' '] {
            g = files.iter().find_map(|f| paint(&mut image, f, b, c));
            if g.is_some() {
                break;
            }
        }
        let g = match g {
            Some(Some(g)) => g,
            Some(None) => {
                self.full.set(true);
                return Glyph::default();
            }
            None => Glyph::default(),
        };
        match b.common.get_mut(c as usize) {
            Some(to) => *to = Some(g),
            None => {
                b.others.insert(c, g);
            }
        }
        g
    }

    /// What the text takes, as tall as its lines.
    pub fn measure(&self, font: Font, size: f32, text: &str) -> [f32; 2] {
        self.with(font, size, |b| {
            let scale = size / b.size;
            let (mut wide, mut x, mut tall) = (0f32, 0f32, 0f32);
            for c in text.chars() {
                match c {
                    '\n' => {
                        wide = wide.max(x);
                        tall += size;
                        x = 0.0;
                    }
                    '\r' => {}
                    _ => x += self.find(font, b, c).advance * scale,
                }
            }
            if x > 0.0 || tall == 0.0 {
                tall += size;
            }
            [wide.max(x), tall]
        })
    }

    /// The text in lines that are not wider than that.
    pub fn wrap(&self, font: Font, size: f32, text: &str, wide: f32) -> String {
        #[derive(Clone, Copy, PartialEq)]
        enum Kind {
            Other,
            Blank,
            Point,
        }
        let kind = |c: char| match c {
            ' ' | '\t' | '\u{3000}' => Kind::Blank,
            '.' | ',' | ';' | '!' | '?' | '"' | '\u{3001}' | '\u{3002}' => Kind::Point,
            _ => Kind::Other,
        };
        let mut out = String::with_capacity(text.len() + 8);
        for (n, line) in text.split('\n').enumerate() {
            if n > 0 {
                out.push('\n');
            }
            let mut rest = line;
            while !rest.is_empty() {
                let end = self.with(font, size, |b| {
                    let wide = wide / (size / b.size);
                    let (mut all, mut blank, mut span) = (0f32, 0f32, 0f32);
                    let (mut before, mut cut) = (Kind::Other, 0);
                    for (at, c) in rest.char_indices() {
                        if c == '\r' {
                            continue;
                        }
                        let w = self.find(font, b, c).advance;
                        let now = kind(c);
                        if now == Kind::Blank {
                            if before != Kind::Blank {
                                cut = at;
                                all += span;
                                span = 0.0;
                            }
                            blank += w;
                        } else {
                            if before == Kind::Point && now != Kind::Point && !c.is_ascii_digit() {
                                cut = at;
                                all += span + blank;
                                (span, blank) = (0.0, 0.0);
                            }
                            span += w;
                        }
                        if span + blank + all > wide {
                            if span + blank > wide {
                                // a word that does not fit is cut, but something has to go in the line
                                return if at == 0 { c.len_utf8() } else { at };
                            }
                            return cut;
                        }
                        before = now;
                    }
                    rest.len()
                });
                out.push_str(&rest[..end]);
                rest = rest[end..].trim_start_matches([' ', '\t', '\u{3000}']);
                if !rest.is_empty() {
                    out.push('\n');
                }
            }
        }
        out
    }

    /// Before a frame: if the image got full, everything is painted again as it is needed. True: it was.
    pub fn begin(&self) -> bool {
        if !self.full.replace(false) {
            return false;
        }
        self.sizes.borrow_mut().clear();
        *self.image.borrow_mut() = Self::new().image.into_inner();
        true
    }

    /// Gives the rows that changed since the last time: the first one and all their pixels.
    pub fn fresh(&self, take: impl FnOnce(usize, &[[u8; 2]])) {
        let mut i = self.image.borrow_mut();
        let (a, b) = i.fresh;
        if b > a {
            take(a, &i.pixels[a * SIDE..b * SIDE]);
        }
        i.fresh = (SIDE, 0);
    }
}

/// None: the font does not have it. Some(None): no room left.
fn paint(image: &mut Image, file: &[u8], b: &Baked, c: char) -> Option<Option<Glyph>> {
    let font = FontRef::from_index(file, 0).ok()?;
    let id = font.charmap().map(c).filter(|id| id.to_u32() != 0)?;
    let hhea = font.hhea().ok()?;
    let high = f32::from(hhea.ascender().to_i16()) - f32::from(hhea.descender().to_i16());
    let scale = 1.0 / high * b.size;
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let mut g = Glyph {
        advance: metrics.advance_width(id).unwrap_or(0.0) * scale,
        ..Default::default()
    };
    // small letters are painted twice as wide, and so they stand between two pixels well
    let fine = if b.size > 36.0 { 1 } else { 2 };
    let across = scale * fine as f32;
    let Some([x0, y0, x1, y1]) = reach(&metrics, id, across, scale) else {
        return Some(Some(g));
    };
    let (w, h) = ((x1 - x0) as usize + fine - 1, (y1 - y0) as usize);
    let shape = outline(&font, id, across.min(scale));
    let own = cover(&shape, across, scale, (x0, y0), w + 1 - fine, h);
    let Some((x, y)) = image.place(w, h) else {
        return Some(None);
    };
    for (k, row) in own.chunks(w + 1 - fine).enumerate() {
        let to = &mut image.pixels[(y + k) * SIDE + x..][..w];
        if fine == 1 {
            to.iter_mut().zip(row).for_each(|(to, p)| to[0] = *p);
            continue;
        }
        let at = |i: usize| u32::from(row.get(i).copied().unwrap_or(0));
        for (i, p) in to.iter_mut().enumerate() {
            p[0] = ((at(i) + if i > 0 { at(i - 1) } else { 0 }) / 2) as u8;
        }
    }
    let left = if fine == 2 { -0.25 } else { 0.0 };
    let (one, top) = (1.0 / fine as f32, b.ascent.round());
    let unit = 1.0 / SIDE as f32;
    g.min = [x0 as f32 * one + left, y0 as f32 + top];
    g.max = [
        (x0 + w as i32) as f32 * one + left,
        (y0 + h as i32) as f32 + top,
    ];
    g.uv_min = [x as f32 * unit, y as f32 * unit];
    g.uv_max = [(x + w) as f32 * unit, (y + h) as f32 * unit];
    g.visible = true;
    Some(Some(g))
}

/// The pixels a letter touches.
fn reach(m: &GlyphMetrics, id: GlyphId, sx: f32, sy: f32) -> Option<[i32; 4]> {
    let b = m.bounds(id)?;
    let all = [
        (b.x_min * sx).floor() as i32,
        (-b.y_max * sy).floor() as i32,
        (b.x_max * sx).ceil() as i32,
        (-b.y_min * sy).ceil() as i32,
    ];
    (all[0] != all[2] && all[1] != all[3]).then_some(all)
}

/// Turns the curves of a letter into straight lines, as fine as it needs them.
struct Pen {
    lines: Vec<[[f32; 2]; 2]>,
    start: [f32; 2],
    at: [f32; 2],
    /// Squared, in units of the font.
    flat: f32,
}

impl Pen {
    fn to(&mut self, p: [f32; 2]) {
        self.lines.push([self.at, p]);
        self.at = p;
    }

    fn quad(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], n: i32) {
        let m = [0, 1].map(|k| (a[k] + 2.0 * b[k] + c[k]) / 4.0);
        let d = [0, 1].map(|k| (a[k] + c[k]) / 2.0 - m[k]);
        if n <= 16 && d[0] * d[0] + d[1] * d[1] > self.flat {
            let half = |p: [f32; 2], q: [f32; 2]| [0, 1].map(|k| (p[k] + q[k]) / 2.0);
            self.quad(a, half(a, b), m, n + 1);
            self.quad(m, half(b, c), c, n + 1);
        } else {
            self.to(c);
        }
    }

    fn cubic(&mut self, p: [[f32; 2]; 4], n: i32) {
        let far = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let long = far(p[0], p[1]) + far(p[1], p[2]) + far(p[2], p[3]);
        let short = far(p[0], p[3]);
        if n <= 16 && long * long - short * short > self.flat {
            let half = |p: [f32; 2], q: [f32; 2]| [0, 1].map(|k| (p[k] + q[k]) / 2.0);
            let (a, b, c) = (half(p[0], p[1]), half(p[1], p[2]), half(p[2], p[3]));
            let (d, e) = (half(a, b), half(b, c));
            let m = half(d, e);
            self.cubic([p[0], a, d, m], n + 1);
            self.cubic([m, e, c, p[3]], n + 1);
        } else {
            self.to(p[3]);
        }
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = [x, y];
        self.at = self.start;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to([x, y]);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.quad(self.at, [cx, cy], [x, y], 0);
    }
    fn curve_to(&mut self, cx: f32, cy: f32, dx: f32, dy: f32, x: f32, y: f32) {
        self.cubic([self.at, [cx, cy], [dx, dy], [x, y]], 0);
    }
    fn close(&mut self) {
        if self.at != self.start {
            self.to(self.start);
        }
    }
}

fn outline(font: &FontRef, id: GlyphId, scale: f32) -> Vec<[[f32; 2]; 2]> {
    let mut pen = Pen {
        lines: Vec::new(),
        start: [0.0; 2],
        at: [0.0; 2],
        flat: (0.35 / scale).powi(2),
    };
    if let Some(shape) = font.outline_glyphs().get(id) {
        let how = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
        let _ = shape.draw(how, &mut pen);
    }
    pen.lines
}

/// How much of each pixel a shape covers, exactly.
fn cover(
    lines: &[[[f32; 2]; 2]],
    sx: f32,
    sy: f32,
    (x0, y0): (i32, i32),
    w: usize,
    h: usize,
) -> Vec<u8> {
    // what each line adds to its pixel and to all those at its right
    let mut sums = vec![0f32; (w + 2) * h];
    for [a, b] in lines {
        let of = |p: [f32; 2]| (p[0] * sx - x0 as f32, -p[1] * sy - y0 as f32);
        let ((ax, ay), (bx, by)) = (of(*a), of(*b));
        if ay == by {
            continue;
        }
        let (way, (ax, ay), (bx, by)) = if ay < by {
            (1.0, (ax, ay), (bx, by))
        } else {
            (-1.0, (bx, by), (ax, ay))
        };
        let slope = (bx - ax) / (by - ay);
        let (from, to) = (ay.max(0.0), by.min(h as f32));
        let mut y = from as usize;
        while (y as f32) < to {
            let (t, u) = (from.max(y as f32), to.min((y + 1) as f32));
            let tall = (u - t) * way;
            let row = &mut sums[y * (w + 2)..][..w + 2];
            y += 1;
            if tall == 0.0 {
                continue;
            }
            let place = |y: f32| (ax + (y - ay) * slope).clamp(0.0, w as f32);
            let (p, q) = (place(t), place(u));
            let (l, r) = (p.min(q), p.max(q));
            let (first, last) = (l as usize, (r.ceil() as usize).max(l as usize + 1));
            if last - first == 1 {
                let inside = tall * (1.0 - ((l + r) / 2.0 - first as f32));
                row[first] += inside;
                row[first + 1] += tall - inside;
                continue;
            }
            // over several pixels: the area at the right of the line in each one
            let (each, mut before) = (tall / (r - l), 0.0);
            for (k, to) in row[first..=last.min(w + 1)].iter_mut().enumerate() {
                let (a, b) = ((first + k) as f32, (first + k + 1) as f32);
                let cut = |x: f32| (x - l).clamp(0.0, r - l);
                // how much of its height the line has left behind, on average over the pixel
                let (u, v) = (cut(a), cut(b));
                let past = (b - b.min(r).max(a)) * (r - l);
                let area = each * ((v * v - u * u) / 2.0 + past);
                *to += area - before;
                before = area;
            }
        }
    }
    let mut pixels = vec![0u8; w * h];
    for (row, to) in sums.chunks(w + 2).zip(pixels.chunks_mut(w)) {
        let mut sum = 0.0;
        for (s, p) in row.iter().zip(to) {
            sum += s;
            *p = (sum.abs() * 255.0 + 0.5).min(255.0) as u8;
        }
    }
    pixels
}

/// Lines of every width, across: what makes their edges soft.
fn paint_lines(image: &mut Image) -> Vec<[f32; 4]> {
    let (w, h) = (LINES + 2, LINES + 1 + DETAILED);
    let Some((x, y)) = image.place(w, h) else {
        return Vec::new();
    };
    let unit = 1.0 / SIDE as f32;
    let mut all = Vec::new();
    for n in 0..=LINES {
        let left = (w - n) / 2;
        image.pixels[(y + n) * SIDE + x + left..][..n].fill([255; 2]);
        let from = (x + left) as f32;
        all.push([
            (from - 0.5) * unit,
            (from + n as f32 + 0.5) * unit,
            ((y + n) as f32 + 0.5) * unit,
            if n > 0 { 1.0 / n as f32 } else { 0.0 },
        ]);
    }
    // thin lines have several widths for each pixel
    for n in 0..DETAILED {
        let row = y + LINES + 1 + n;
        let to = &mut image.pixels[row * SIDE + x..][..w];
        for k in 0..SAMPLES {
            let ramp = (k as f32 / SAMPLES as f32 * 255.0) as u8;
            to[k][0] = ramp;
            to[SAMPLES + 1 + n + SAMPLES - 1 - k][0] = ramp;
        }
        to[SAMPLES..SAMPLES + 1 + n].fill([255; 2]);
        all.push([
            (x as f32 + 0.5) * unit,
            ((x + SAMPLES * 2 + 1 + n) as f32 - 0.5) * unit,
            (row as f32 + 0.5) * unit,
            1.0 / (1.0 + n as f32 / SAMPLES as f32),
        ]);
    }
    all
}

/// The round corners, which are many short lines too.
fn paint_corners(image: &mut Image) -> Vec<[f32; 4]> {
    let unit = 1.0 / SIDE as f32;
    let mut all = Vec::new();
    for thick in 0..4usize {
        for round in 1..=CORNERS {
            let size = if thick == 0 {
                round + 1
            } else {
                round.max(thick)
            };
            let side = size + 2;
            let Some((x, y)) = image.place(side, side) else {
                continue;
            };
            let c = 1.0 + round as f32;
            let planes = corner(c, round as f32);
            for ly in 0..side {
                for lx in 0..side {
                    let (px, py) = (lx as f32 + 0.5, ly as f32 + 0.5);
                    let d = planes
                        .iter()
                        .map(|p| p[0] * px + p[1] * py + p[2])
                        .fold(f32::MIN, f32::max);
                    let outer = 1.0 - (d + 0.5);
                    let v = if thick == 0 {
                        outer
                    } else {
                        outer.min(d + thick as f32 + 0.5)
                    };
                    image.pixels[(y + ly) * SIDE + x + lx][0] = (v.clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
            let (x, y) = ((x + 1) as f32, (y + 1) as f32);
            let s = size as f32;
            all.push([x * unit, y * unit, (x + s) * unit, (y + s) * unit]);
        }
    }
    all
}

/// The lines that go around a corner with its center at (c, c), pointing outwards.
fn corner(c: f32, r: f32) -> Vec<[f32; 3]> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (_, steps) = super::list::quarter(super::list::segments(r));
    let mut points = vec![[c - r, c + 1.0]];
    points.extend((0..=steps).map(|k| {
        let a = PI + FRAC_PI_2 * k as f32 / steps as f32;
        [c + a.cos() * r, c + a.sin() * r]
    }));
    points.push([c + 1.0, c - r]);
    points
        .windows(2)
        .map(|p| {
            let d = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
            let one = 1.0 / (d[0] * d[0] + d[1] * d[1]).sqrt();
            let n = [d[1] * one, -d[0] * one];
            [n[0], n[1], -(p[0][0] * n[0] + p[0][1] * n[1])]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_covers_what_it_covers() {
        // a square from 0.5 to 2.5, and a triangle
        let of = |p: &[[f32; 2]]| -> Vec<[[f32; 2]; 2]> {
            (0..p.len()).map(|k| [p[k], p[(k + 1) % p.len()]]).collect()
        };
        let square = of(&[[0.5, 0.0], [2.5, 0.0], [2.5, -2.0], [0.5, -2.0]]);
        let got = cover(&square, 1.0, 1.0, (0, 0), 3, 2);
        assert_eq!(got, [128, 255, 128, 128, 255, 128]);
        let half = of(&[[0.0, 0.0], [4.0, 0.0], [0.0, -2.0]]);
        let got = cover(&half, 1.0, 1.0, (0, 0), 4, 2);
        assert_eq!(got, [255, 255, 191, 64, 191, 64, 0, 0]);
    }
}

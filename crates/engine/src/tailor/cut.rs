//! From outlines and seams to one net of points: every piece is filled with triangles, and edges that are sewn to each other share their points.

use super::{Garment, Made, On, Point};
use glam::{Vec2, Vec3, vec2};
use std::collections::{BTreeMap, HashMap};

/// The most points that the cloth of one garment has.
const MOST: usize = 6000;

/// One piece as it lies on the table.
pub struct Cut {
    pub name: String,
    /// It is the one on her right.
    pub right: bool,
    pub on: On,
    pub turn: f32,
    pub layer: u8,
    pub loose: bool,
    pub spread: f32,
    pub grain: f32,
    pub fabric: Option<String>,
    /// Its outline as a fine line, without the first point again at the end.
    pub line: Vec<Vec2>,
    edges: Vec<Edge>,
}
struct Edge {
    name: String,
    right: bool,
    line: Vec<Vec2>,
}
impl Cut {
    pub fn line_of(&self, edge: usize) -> &[Vec2] {
        &self.edges[edge].line
    }
    /// From where to where it reaches at this height, all parts together.
    pub fn row(&self, y: f32) -> Option<(f32, f32)> {
        let n = self.line.len();
        let at = (0..n).filter_map(|i| {
            let (a, b) = (self.line[i], self.line[(i + 1) % n]);
            ((a.y <= y) != (b.y <= y)).then(|| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y))
        });
        at.fold(None, |r: Option<(f32, f32)>, x| Some(r.map_or((x, x), |(l, h)| (l.min(x), h.max(x)))))
    }
}

/// The whole garment, sewn together but still flat.
pub struct Net {
    pub cuts: Vec<Cut>,
    /// For every corner of a piece: the piece, its place on the table, and its point of the cloth.
    pub corners: Vec<(usize, Vec2, u32)>,
    /// Corners, seen from outside.
    pub triangles: Vec<[u32; 3]>,
    /// Where each point begins, before the cloth falls.
    pub points: Vec<Vec3>,
    /// The corners along every edge, by piece and edge.
    rows: HashMap<(usize, usize), Vec<u32>>,
    /// The seams with the lengths of both sides.
    pub seams: Vec<(String, f32, f32)>,
}
impl Net {
    pub fn row(&self, cut: usize, edge: usize) -> &[u32] {
        &self.rows[&(cut, edge)]
    }
}

/// Through corners and points of a curve.
fn smooth(points: &[Vec2]) -> Vec<Vec2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    // A curve that ends on the fold goes on in its mirror image, so it gets there level. Two points alone make a corner, as in a pointed neck.
    let ends = [(points[0], points[1]), (points[n - 1], points[n - 2])].map(|(a, b)| (a.x.abs() < 1e-3 && (b.x - a.x).abs() > (b.y - a.y).abs() * 1.2).then_some(vec2(b.x - a.x, 0.0)));
    let mut all = vec![];
    for i in 0..n - 1 {
        let p = [points[i.saturating_sub(1)], points[i], points[i + 1], points[(i + 2).min(n - 1)]];
        // Evenly round also where the points are not evenly far apart.
        let d = [0, 1, 2].map(|k| p[k].distance(p[k + 1]).sqrt().max(1e-4));
        let ta = if let (0, Some(level)) = (i, ends[0]) { level } else if i == 0 { p[2] - p[1] } else { ((p[1] - p[0]) / d[0] - (p[2] - p[0]) / (d[0] + d[1]) + (p[2] - p[1]) / d[1]) * d[1] };
        let tb = if let (true, Some(level)) = (i + 2 == n, ends[1]) { -level } else if i + 2 == n { p[2] - p[1] } else { ((p[2] - p[1]) / d[1] - (p[3] - p[1]) / (d[1] + d[2]) + (p[3] - p[2]) / d[2]) * d[1] };
        for k in 0..12 {
            let t = k as f32 / 12.0;
            let (t2, t3) = (t * t, t * t * t);
            all.push(p[1] * (2.0 * t3 - 3.0 * t2 + 1.0) + ta * (t3 - 2.0 * t2 + t) + p[2] * (3.0 * t2 - 2.0 * t3) + tb * (t3 - t2));
        }
    }
    all.push(points[n - 1]);
    all
}
pub fn length(line: &[Vec2]) -> f32 {
    line.windows(2).map(|w| w[0].distance(w[1])).sum()
}
/// The place at a part of the way along a line.
pub fn along(line: &[Vec2], part: f32) -> Vec2 {
    let mut left = length(line) * part.clamp(0.0, 1.0);
    for w in line.windows(2) {
        let d = w[0].distance(w[1]);
        if left <= d && d > 0.0 {
            return w[0].lerp(w[1], left / d);
        }
        left -= d;
    }
    line[line.len() - 1]
}
fn area(line: &[Vec2]) -> f32 {
    (0..line.len()).map(|i| line[i].perp_dot(line[(i + 1) % line.len()])).sum::<f32>() * 0.5
}
fn inside(line: &[Vec2], p: Vec2) -> bool {
    let n = line.len();
    (0..n).filter(|&i| { let (a, b) = (line[i], line[(i + 1) % n]); (a.y <= p.y) != (b.y <= p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) }).count() % 2 == 1
}
fn beside(line: &[Vec2], p: Vec2) -> f32 {
    let n = line.len();
    (0..n).map(|i| {
        let (a, b) = (line[i], line[(i + 1) % n]);
        p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0))
    }).fold(f32::MAX, f32::min)
}

/// Every piece as often as it is needed, with its edges.
pub fn pieces(g: &Garment) -> Result<Vec<Cut>, String> {
    let mut all = vec![];
    for (name, p) in &g.pieces {
        let made = p.made();
        let Point::Corner(..) = p.outline[0] else { return Err(format!("pieces.{name}.outline: the first point has to name the edge that begins there, as [0, 1.2, \"neck\"]")) };
        let mut edges: Vec<Edge> = vec![];
        let at = |q: &Point| Vec2::from(q.at());
        let mut i = 0;
        while i < p.outline.len() {
            let Point::Corner(_, _, edge) = &p.outline[i] else { unreachable!() };
            let mut points = vec![at(&p.outline[i])];
            i += 1;
            while let Some(q) = p.outline.get(i) {
                points.push(at(q));
                if matches!(q, Point::Corner(..)) { break; }
                i += 1;
            }
            if i == p.outline.len() && made != Made::Fold {
                points.push(at(&p.outline[0]));
            }
            if points.len() < 2 {
                // The last point of a half only ends the edge before it.
                continue;
            }
            points.dedup_by(|a, b| a.distance(*b) < 1e-4);
            let line = smooth(&points);
            if length(&line) < 0.004 {
                return Err(format!("pieces.{name}: the edge '{edge}' is shorter than 4 millimetres"));
            }
            if edge.is_empty() || edge.contains(['.', '\'', '+', ' ']) || edges.iter().any(|e| e.name == *edge) {
                return Err(format!("pieces.{name}: every edge needs a name of its own, without spaces, dots, + and '. Look at '{edge}'"));
            }
            edges.push(Edge { name: edge.clone(), right: false, line });
        }
        if made == Made::Fold {
            let (first, last) = (edges[0].line[0], *edges[edges.len() - 1].line.last().unwrap_or(&Vec2::ZERO));
            if first.x.abs() > 1e-3 || last.x.abs() > 1e-3 || edges.iter().flat_map(|e| &e.line).any(|q| q.x < -0.002) {
                return Err(format!("pieces.{name} is cut on the fold, so its outline is the half with x above 0: it has to begin and end at x 0, and the fold between them needs no edge. For a piece without a mirror image set \"cut\": \"single\""));
            }
            let other: Vec<Edge> = edges.iter().rev().map(|e| Edge { name: e.name.clone(), right: true, line: e.line.iter().rev().map(|q| vec2(-q.x, q.y)).collect() }).collect();
            edges.extend(other);
        }
        let one = |right: bool| {
            let edges: Vec<Edge> = if right {
                edges.iter().map(|e| Edge { name: e.name.clone(), right: true, line: e.line.iter().map(|q| vec2(-q.x, q.y)).collect() }).collect()
            } else {
                edges.iter().map(|e| Edge { name: e.name.clone(), right: e.right, line: e.line.clone() }).collect()
            };
            let line: Vec<Vec2> = edges.iter().flat_map(|e| e.line[..e.line.len() - 1].iter().copied()).collect();
            Cut { name: name.clone(), right, on: p.on, turn: if right { -p.turn } else { p.turn }, layer: p.layer, loose: p.loose, spread: p.spread, grain: p.grain, fabric: p.fabric.clone(), line, edges }
        };
        all.push(one(false));
        if made == Made::Pair {
            all.push(one(true));
        }
        let line = &all[all.len() - 1].line;
        if area(line).abs() < 2e-4 {
            return Err(format!("pieces.{name} has hardly any area. Its points have to go around it in order"));
        }
        let n = line.len();
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 { continue; }
                let (a, b, c, d) = (line[i], line[(i + 1) % n], line[j], line[(j + 1) % n]);
                let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a);
                if side(a, b, c) * side(a, b, d) < -1e-12 && side(c, d, a) * side(c, d, b) < -1e-12 {
                    return Err(format!("pieces.{name}: its outline crosses itself near [{:.2}, {:.2}]. Its points have to go around it in order", a.x.abs(), a.y));
                }
            }
        }
    }
    Ok(all)
}

/// The edges that a name such as `front.side+back.side'` means.
pub fn find(cuts: &[Cut], g: &Garment, words: &str) -> Result<Vec<(usize, usize)>, String> {
    words.split('+').map(|w| {
        let w = w.trim();
        let (plain, right) = w.strip_suffix('\'').map_or((w, false), |p| (p, true));
        let (piece, edge) = plain.split_once('.').ok_or_else(|| format!("'{w}' has to be a piece and an edge, as front.side"))?;
        let found = cuts.iter().enumerate().find_map(|(c, cut)| (cut.name == piece).then(|| cut.edges.iter().position(|e| e.name == edge && e.right == right).map(|e| (c, e))).flatten());
        found.ok_or_else(|| match g.pieces.get(piece) {
            None => format!("there is no piece '{piece}'. There are: {}", g.pieces.keys().cloned().collect::<Vec<_>>().join(", ")),
            Some(p) if right && p.made() == Made::Single => format!("'{w}': {piece} is there only once, so it has no right side"),
            Some(p) => format!("{piece} has no edge '{edge}'. It has: {}", p.outline.iter().filter_map(|q| if let Point::Corner(_, _, n) = q { Some(n.clone()) } else { None }).collect::<Vec<_>>().join(", ")),
        })
    }).collect()
}
/// The same on her other side, or nothing where a piece is there only once.
fn mirrored(g: &Garment, words: &str) -> Option<String> {
    let all: Option<Vec<String>> = words.split('+').map(|w| {
        let w = w.trim();
        let piece = w.split('.').next()?;
        (g.pieces.get(piece)?.made() != Made::Single).then(|| w.strip_suffix('\'').map_or_else(|| format!("{w}'"), String::from))
    }).collect();
    Some(all?.join("+"))
}
/// The piece that a name such as `front` or `sleeve'` means.
pub fn piece(cuts: &[Cut], name: &str) -> Result<usize, String> {
    let right = name.ends_with('\'');
    cuts.iter().position(|c| c.name == name.trim_end_matches('\'') && c.right == right).ok_or_else(|| format!("there is no piece '{name}'"))
}
/// Names as they stand, and their mirror images.
pub fn both(g: &Garment, words: &[String]) -> Vec<String> {
    let mut all = words.to_vec();
    for w in words {
        if let Some(m) = mirrored(g, w) && !all.contains(&m) {
            all.push(m);
        }
    }
    all
}

/// One stretch of an edge, sewn or not: from which part to which part of it, and in how many steps.
#[derive(Clone, Copy)]
struct Stretch {
    from: f32,
    to: f32,
    steps: usize,
}

/// Cut and sew. `place` says where a place of a piece lies around the body.
pub fn sew(g: &Garment, cuts: Vec<Cut>, place: &dyn Fn(&Cut, Vec2) -> Vec3) -> Result<Net, String> {
    let size = g.fine;
    // Every seam on both sides, each once.
    let mut wanted: Vec<Vec<String>> = vec![];
    for s in &g.seams {
        let other: Option<Vec<String>> = s.iter().map(|e| mirrored(g, e)).collect();
        for s in [Some(s.clone()), other].into_iter().flatten() {
            if !wanted.iter().any(|w| w.len() == s.len() && s.iter().all(|e| w.contains(e))) {
                wanted.push(s);
            }
        }
    }
    let mut stretches: BTreeMap<(usize, usize), Vec<Stretch>> = BTreeMap::new();
    // Pairs of stretches by edge and number, and whether the second runs the other way.
    let mut pairs: Vec<[((usize, usize), usize); 2]> = vec![];
    let mut backwards: Vec<bool> = vec![];
    let mut report = vec![];
    // Which way around an edge runs, seen from outside.
    let way: Vec<f32> = cuts.iter().map(|c| {
        let middle = c.line.iter().sum::<Vec2>() / c.line.len() as f32;
        let p = c.line.iter().copied().find(|p| inside(&c.line, p.lerp(middle, 0.3))).map_or(middle, |p| p.lerp(middle, 0.3));
        let (e, o) = (0.004, place(c, p));
        let n = (place(c, p + Vec2::X * e) - o).cross(place(c, p + Vec2::Y * e) - o);
        (n.dot(outward(c, o)) * area(&c.line)).signum()
    }).collect();
    for s in &wanted {
        let title = format!("the seam {}", s.join(" with "));
        let sides = s.iter().map(|e| find(&cuts, g, e).map_err(|e| format!("{title}: {e}"))).collect::<Result<Vec<_>, _>>()?;
        for e in sides.iter().flatten() {
            if stretches.contains_key(e) {
                return Err(format!("{title}: the edge {}.{} is already sewn to something else", cuts[e.0].name, cuts[e.0].edges[e.1].name));
            }
            stretches.insert(*e, vec![]);
        }
        let edge = |e: &(usize, usize)| &cuts[e.0].edges[e.1].line;
        let long: Vec<Vec<f32>> = sides.iter().map(|s| s.iter().map(|e| length(edge(e))).collect()).collect();
        let total: Vec<f32> = long.iter().map(|l| l.iter().sum::<f32>()).collect();
        for (e, t) in s.iter().zip(&total).skip(1) { report.push((format!("{} + {e}", s[0]), total[0], *t)); }
        // Where either side goes over into its next edge, as parts of the whole.
        let starts: Vec<Vec<f32>> = (0..sides.len()).map(|k| { let mut at = 0.0; let mut v = vec![0.0]; for l in &long[k] { at += l / total[k]; v.push(at); } v }).collect();
        let mut breaks: Vec<f32> = starts.iter().flatten().copied().collect();
        breaks.sort_by(f32::total_cmp);
        breaks.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        // Seen from outside, edges that meet run against each other. So each edge has one of two directions, and the whole only one choice: where the first side begins. Further sides are layers that are sewn in between.
        let turned = |k: usize, flip: bool, n: usize| (way[sides[k][n].0] > 0.0) ^ flip ^ (k > 0);
        let at = |k: usize, flip: bool, t: f32| {
            let n = (0..sides[k].len()).rfind(|&n| t >= starts[k][n] - 1e-6).unwrap_or(0);
            let f = ((t - starts[k][n]) / (starts[k][n + 1] - starts[k][n])).clamp(0.0, 1.0);
            let f = if turned(k, flip, n) { 1.0 - f } else { f };
            place(&cuts[sides[k][n].0], along(edge(&sides[k][n]), f))
        };
        let far = [false, true].map(|flip| (0..=24).map(|i| (i as f32 + 0.5) / 25.0).map(|t| (1..sides.len()).map(|k| at(0, flip, t).distance(at(k, flip, t))).sum::<f32>()).sum::<f32>());
        let flip = far[1] < far[0];
        for w in breaks.windows(2) {
            let mut pair = vec![((0, 0), 0); sides.len()];
            let mut turn = vec![false; sides.len()];
            let steps = ((w[1] - w[0]) * total.iter().copied().fold(0.0, f32::max) / size).round().max(1.0) as usize;
            for k in 0..sides.len() {
                let middle = (w[0] + w[1]) * 0.5;
                let n = (0..sides[k].len()).rfind(|&n| middle >= starts[k][n]).unwrap_or(0);
                let part = |t: f32| ((t - starts[k][n]) / (starts[k][n + 1] - starts[k][n])).clamp(0.0, 1.0);
                let (from, to) = (part(w[0]), part(w[1]));
                let (from, to) = (if from < 2e-3 { 0.0 } else { from }, if to > 0.998 { 1.0 } else { to });
                turn[k] = turned(k, flip, n);
                let (from, to) = if turn[k] { (1.0 - to, 1.0 - from) } else { (from, to) };
                let list = stretches.get_mut(&sides[k][n]).ok_or("a seam got lost")?;
                list.push(Stretch { from, to, steps });
                pair[k] = (sides[k][n], list.len() - 1);
            }
            for k in 1..sides.len() {
                pairs.push([pair[0], pair[k]]);
                backwards.push(turn[0] != turn[k]);
            }
        }
    }

    let mut net = Net { cuts: vec![], corners: vec![], triangles: vec![], points: vec![], rows: HashMap::new(), seams: report };
    // The corners along every stretch.
    let mut lines: HashMap<((usize, usize), usize), Vec<u32>> = HashMap::new();
    for (c, cut) in cuts.iter().enumerate() {
        let first = net.corners.len();
        for (e, edge) in cut.edges.iter().enumerate() {
            let long = length(&edge.line);
            let list = stretches.get(&(c, e)).cloned().unwrap_or_else(|| vec![Stretch { from: 0.0, to: 1.0, steps: (long / size).round().max(1.0) as usize }]);
            let mut order: Vec<usize> = (0..list.len()).collect();
            order.sort_by(|a, b| list[*a].from.total_cmp(&list[*b].from));
            let begin = net.corners.len();
            for n in order {
                let s = list[n];
                let from = net.corners.len() as u32;
                for k in 0..s.steps {
                    net.corners.push((c, along(&edge.line, s.from + (s.to - s.from) * k as f32 / s.steps as f32), 0));
                }
                lines.insert(((c, e), n), (from..=from + s.steps as u32).collect());
            }
            let row: Vec<u32> = (begin as u32..=net.corners.len() as u32).collect();
            net.rows.insert((c, e), row);
        }
        // The last line ends where the first one begins.
        let end = net.corners.len() as u32;
        for v in lines.values_mut().chain(net.rows.values_mut()) {
            for k in v.iter_mut() {
                if *k == end { *k = first as u32; }
            }
        }
        let rim: Vec<Vec2> = net.corners[first..].iter().map(|v| v.1).collect();
        // Points in rows that are shifted by half a step, which makes triangles with equal sides.
        let (low, high) = rim.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        let rows = ((high.y - low.y) / (size * 0.866)) as i32 + 1;
        let middle = (low.x + high.x) * 0.5;
        for j in 0..=rows {
            let y = high.y - j as f32 * size * 0.866 - size * 0.43;
            let wide = ((high.x - low.x) * 0.5 / size) as i32 + 1;
            for i in -wide..=wide {
                let p = vec2(middle + (i as f32 + if j % 2 == 0 { 0.0 } else { 0.5 }) * size, y);
                if inside(&rim, p) && beside(&rim, p) > size * 0.55 {
                    net.corners.push((c, p, 0));
                }
            }
        }
        if net.corners.len() > MOST * 2 {
            return Err(format!("it needs more than {MOST} points. Raise 'fine', now {size}, or use less cloth"));
        }
        let all: Vec<Vec2> = net.corners[first..].iter().map(|v| v.1).collect();
        let mut made = triangles(&all);
        keep_edges(&mut made, &all, rim.len());
        made.retain(|t| inside(&rim, (all[t[0]] + all[t[1]] + all[t[2]]) / 3.0));
        if made.is_empty() {
            return Err(format!("the piece {} is too small for cloth whose points are {size} metres apart. Lower 'fine'", cut.name));
        }
        // Seen from outside, whichever way it was drawn.
        let seen = way[c] * area(&cut.line).signum();
        net.triangles.extend(made.into_iter().map(|[a, b, d]| {
            let t = if seen > 0.0 { [a, b, d] } else { [a, d, b] };
            t.map(|k| (first + k) as u32)
        }));
    }

    // Sewn corners become one point.
    let mut to: Vec<u32> = (0..net.corners.len() as u32).collect();
    fn top(to: &mut [u32], mut k: u32) -> u32 {
        while to[k as usize] != k {
            to[k as usize] = to[to[k as usize] as usize];
            k = to[k as usize];
        }
        k
    }
    for (pair, back) in pairs.iter().zip(&backwards) {
        let (a, b) = (lines[&pair[0]].clone(), lines[&pair[1]].clone());
        let n = a.len();
        for i in 0..n {
            let (x, y) = (top(&mut to, a[i]), top(&mut to, b[if *back { n - 1 - i } else { i }]));
            to[x.max(y) as usize] = x.min(y);
        }
    }
    let mut number: HashMap<u32, u32> = HashMap::new();
    let mut sum: Vec<(Vec3, f32)> = vec![];
    for k in 0..net.corners.len() {
        let t = top(&mut to, k as u32);
        let id = *number.entry(t).or_insert_with(|| { sum.push((Vec3::ZERO, 0.0)); sum.len() as u32 - 1 });
        let (c, p, _) = net.corners[k];
        sum[id as usize].0 += place(&cuts[c], p);
        sum[id as usize].1 += 1.0;
        net.corners[k].2 = id;
    }
    net.points = sum.iter().map(|(p, n)| *p / *n).collect();
    if net.points.len() > MOST {
        return Err(format!("it has {} points, and {MOST} is the limit. Raise 'fine', now {size}, or use less cloth", net.points.len()));
    }
    net.cuts = cuts;
    Ok(net)
}
/// Away from the body at a place beside it.
pub fn outward(c: &Cut, p: Vec3) -> Vec3 {
    let s = if c.right { -1.0 } else { 1.0 };
    match c.on {
        On::Torso => Vec3::new(p.x, 0.0, p.z),
        On::Arms => {
            let (o, way) = (Vec3::new(s * 0.142, 1.292, -0.012), Vec3::new(s * 0.5736, -0.8192, 0.0));
            let q = p - o;
            q - way * q.dot(way)
        }
        On::Legs if p.y < 0.80 => Vec3::new(p.x - s * 0.08, 0.0, p.z),
        On::Legs => Vec3::new(p.x, 0.0, p.z),
    }
}

/// The outline goes through its points one after the other. Where the triangles go across it instead, they are turned until they don't, or a seam would have a hole there.
fn keep_edges(all: &mut [[usize; 3]], at: &[Vec2], rim: usize) {
    let side = |a: usize, b: usize, c: usize| (at[b] - at[a]).perp_dot(at[c] - at[a]);
    let crosses = |a: usize, b: usize, c: usize, d: usize| a != c && a != d && b != c && b != d && side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0;
    for i in 0..rim {
        let (a, b) = (i, (i + 1) % rim);
        for _ in 0..200 {
            if all.iter().any(|t| t.contains(&a) && t.contains(&b)) { break; }
            let mut turned = false;
            'search: for x in 0..all.len() {
                for k in 0..3 {
                    let [p, q, r] = [0, 1, 2].map(|j| all[x][(k + j) % 3]);
                    if !crosses(a, b, p, q) { continue; }
                    let Some(y) = (0..all.len()).find(|&y| y != x && all[y].contains(&p) && all[y].contains(&q)) else { continue };
                    let Some(s) = all[y].iter().copied().find(|v| *v != p && *v != q) else { continue };
                    // Only where the four corners bulge out on all sides.
                    if side(r, p, s) > 1e-9 && side(r, s, q) > 1e-9 && !(turned && crosses(a, b, r, s)) {
                        (all[x], all[y]) = ([r, p, s], [r, s, q]);
                        turned = true;
                        if !crosses(a, b, r, s) { continue 'search; }
                    }
                }
            }
            if !turned { break; }
        }
    }
}
/// Triangles between points so that none of them lies within the circle around another triangle.
fn triangles(points: &[Vec2]) -> Vec<[usize; 3]> {
    let n = points.len();
    let (low, high) = points.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let (middle, far) = ((low + high) * 0.5, (high - low).max_element() * 20.0 + 1.0);
    let at = |k: usize| -> [f64; 2] {
        let p = if k < n {
            // Never quite in a line, where there would be two answers.
            let j = |s: usize| ((k.wrapping_mul(s) % 1013) as f32 / 1013.0 - 0.5) * 2e-5;
            points[k] + vec2(j(7919), j(6353))
        } else {
            middle + [vec2(-far, -far), vec2(far, -far), vec2(0.0, far)][k - n]
        };
        [p.x as f64, p.y as f64]
    };
    struct T { k: [usize; 3], c: [f64; 2], r: f64 }
    let make = |k: [usize; 3]| {
        let [a, b, c] = k.map(at);
        let d = 2.0 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
        let (bb, cc) = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2), (c[0] - a[0]).powi(2) + (c[1] - a[1]).powi(2));
        let u = [((c[1] - a[1]) * bb - (b[1] - a[1]) * cc) / d, ((b[0] - a[0]) * cc - (c[0] - a[0]) * bb) / d];
        T { k, c: [a[0] + u[0], a[1] + u[1]], r: u[0] * u[0] + u[1] * u[1] }
    };
    // From the left to the right, so that what lies behind is finished for good.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| at(*a)[0].total_cmp(&at(*b)[0]));
    let (mut open, mut done) = (vec![make([n, n + 1, n + 2])], vec![]);
    let mut edges: HashMap<(usize, usize), (usize, [usize; 2])> = HashMap::new();
    for p in order {
        let q = at(p);
        edges.clear();
        let mut i = 0;
        while i < open.len() {
            let t = &open[i];
            let dx = q[0] - t.c[0];
            if dx > 0.0 && dx * dx > t.r {
                done.push(open.swap_remove(i).k);
            } else if dx * dx + (q[1] - t.c[1]).powi(2) < t.r {
                let [a, b, c] = open.swap_remove(i).k;
                for [x, y] in [[a, b], [b, c], [c, a]] {
                    edges.entry((x.min(y), x.max(y))).or_insert((0, [x, y])).0 += 1;
                }
            } else {
                i += 1;
            }
        }
        let mut rim: Vec<[usize; 2]> = edges.values().filter(|e| e.0 == 1).map(|e| e.1).collect();
        rim.sort_unstable();
        open.extend(rim.into_iter().map(|[a, b]| make([a, b, p])));
    }
    let mut all: Vec<[usize; 3]> = done.into_iter().chain(open.into_iter().map(|t| t.k)).filter(|k| k.iter().all(|k| *k < n)).collect();
    // All of them turn the same way, in an order that is always the same.
    for t in &mut all {
        let [a, b, c] = t.map(|k| points[k]);
        if (b - a).perp_dot(c - a) < 0.0 { t.swap(1, 2); }
        let m = (0..3).min_by_key(|i| t[*i]).unwrap_or(0);
        t.rotate_left(m);
    }
    all.retain(|t| { let [a, b, c] = t.map(|k| points[k]); (b - a).perp_dot(c - a) > 1e-8 });
    all.sort_unstable();
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tailor::READY;
    use glam::vec3;

    /// Laid out flat is enough here.
    fn flat(g: &Garment) -> Result<Net, String> {
        sew(g, pieces(g)?, &|c, p| { let a = (p.x / 0.2 + c.turn.to_radians()); vec3(a.sin() * 0.2, p.y, a.cos() * 0.2) })
    }
    #[test]
    fn every_piece_is_filled_to_its_edges() {
        for (name, text) in READY {
            for fine in [0.024, 0.028, 0.041] {
                let mut g = Garment::read(text).unwrap();
                g.fine = fine;
                let net = flat(&g).unwrap_or_else(|e| panic!("{name}: {e}"));
                for (c, cut) in net.cuts.iter().enumerate() {
                    let filled: f32 = net.triangles.iter().filter(|t| net.corners[t[0] as usize].0 == c).map(|t| { let [a, b, c] = t.map(|k| net.corners[k as usize].1); (b - a).perp_dot(c - a).abs() * 0.5 }).sum();
                    let whole = area(&cut.line).abs();
                    assert!((filled / whole - 1.0).abs() < 0.02, "{name} {} with {fine}: {filled} of {whole}", cut.name);
                    for (e, _) in cut.edges.iter().enumerate() {
                        for w in net.rows[&(c, e)].windows(2) {
                            assert!(net.triangles.iter().any(|t| t.contains(&w[0]) && t.contains(&w[1])), "{name} {}: a hole along {}", cut.name, cut.edges[e].name);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn layers_share_a_seam_and_mistakes_are_named() {
        let text = r#"{"fabrics": {"a": {}}, "pieces": {
            "top": {"outline": [[0, 1.2, "neck"], [0.2, 1.2, "side"], [0.17, 1.05, "waist"], [0, 1.05]]},
            "skirt": {"outline": [[0, 1.05, "top"], [0.2, 1.05, "side"], [0.3, 0.6, "hem"], [0, 0.6]]},
            "over": {"layer": 1, "outline": [[0, 1.05, "top"], [0.3, 1.05, "side"], [0.4, 0.5, "hem"], [0, 0.5]]}},
            "seams": [["top.waist", "skirt.top", "over.top"]]}"#;
        let g = Garment::read(text).unwrap();
        let net = flat(&g).unwrap();
        let ids = |piece: &str, edge: &str| { let (c, e) = find(&net.cuts, &g, &format!("{piece}.{edge}")).unwrap()[0]; let mut v: Vec<u32> = net.rows[&(c, e)].iter().map(|k| net.corners[*k as usize].2).collect(); v.sort_unstable(); v };
        assert_eq!(ids("top", "waist"), ids("skirt", "top"));
        assert_eq!(ids("top", "waist"), ids("over", "top"));
        // Two for each half.
        assert_eq!(net.seams.len(), 4);
        let wrong = |from: &str, to: &str| Garment::read(&text.replace(from, to)).and_then(|g| flat(&g).map(|_| ())).unwrap_err();
        for (from, to, says) in [("skirt.top", "skirt.tip", "tip"), ("\"over.top\"", "\"cape.top\"", "cape"), ("{\"a\": {}}", "{\"a\": {\"kind\": \"paper\"}}", "paper"), (", \"skirt.top\", \"over.top\"", "", "at least two"), ("1.2, \"neck\"", "120, \"neck\"", "metres")] {
            let e = wrong(from, to);
            assert!(e.contains(says), "{e}");
        }
    }
}

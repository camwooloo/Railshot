//! Taking hold of the parts of a model that move: a round handle on each joint, and the parts themselves.

use super::stage::Stage;
use super::view::{Lens, Ray};
use super::widgets::{ORANGE, look};
use crate::assets::Model;
use crate::rig::{Hinge, Rig};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use glam::{Mat4, Quat, Vec3};
use std::collections::BTreeMap;

/// Above this many triangles only the handles can be taken hold of, as looking for the part below the mouse would take too long.
const MOST: usize = 400_000;
const HANDLE: f32 = 8.5;

#[derive(Default)]
pub struct Puller {
    /// The model that all below belongs to.
    model: String,
    /// For each bone the joint that moves it, if any does.
    joint_of: Vec<Option<usize>>,
    /// The picture that lies over the part below the mouse, what it was made for, and where it lies.
    film: Option<(Seen, egui::TextureHandle, Rect)>,
    /// The corners where they are now, and for which places of the joints that is.
    corners: (Vec<f32>, Vec<Vec3>),
    grab: Option<Grab>,
    /// The joint below the mouse.
    pub over: Option<usize>,
    last: Option<(Pos2, Vec<f32>)>,
}

/// A joint, the camera, and where all joints are.
type Seen = (usize, [[f32; 3]; 3], Vec<f32>);

struct Grab {
    joint: usize,
    /// Where it was taken hold of, as the bone sees it. None for the handle.
    at: Option<Vec3>,
    mouse: Pos2,
    /// Where it would be without limits, so that it stays with the mouse when that comes back.
    free: f32,
}

/// The joint that can be moved by hand, which for one that follows is the one it follows.
fn leader(rig: &Rig, mut i: usize) -> usize {
    for _ in 0..rig.hinges.len() {
        match rig.hinges[i].follows {
            Some(f) => i = f.hinge as usize,
            None => break,
        }
    }
    i
}

/// Where the joint turns or slides: its middle and its axis.
fn axis(h: &Hinge, bones: &[Mat4]) -> (Vec3, Vec3) {
    let m = bones[h.bone as usize];
    (m.w_axis.truncate(), m.transform_vector3(Vec3::from(h.axis)).normalize_or(Vec3::Y))
}

/// Where a point of its part gets to when the joint goes on by this much.
fn moved(h: &Hinge, (middle, axis): (Vec3, Vec3), p: Vec3, by: f32) -> Vec3 {
    if h.slides { p + axis * by } else { middle + Quat::from_axis_angle(axis, by.to_radians()) * (p - middle) }
}

/// Joints that can really move. Some are only there to hold things.
pub fn loose(h: &Hinge) -> bool {
    h.follows.is_none() && h.high.zip(h.low).is_none_or(|(a, b)| a - b > if h.slides { 5e-4 } else { 0.5 })
}

/// A name as people read it, without what every joint of these files has in common.
pub fn called(rig: &Rig, i: usize) -> String {
    let all: Vec<&str> = rig.hinges.iter().map(|h| h.name.as_str()).collect();
    let plain = |n: &str| {
        let words: Vec<&str> = n.split(['_', ' ', '-']).filter(|w| !w.is_empty()).collect();
        let fits = |w: &&&str| !["joint", "jnt", "revolutejoint", "prismaticjoint"].contains(&w.to_lowercase().as_str());
        let kept: Vec<&str> = words.iter().filter(fits).copied().collect();
        // A number that they all end with says nothing.
        let kept = if kept.len() > 1 && kept.last() == Some(&"00") { &kept[..kept.len() - 1] } else { &kept[..] };
        if kept.iter().all(|w| w.chars().all(|c| c.is_ascii_digit())) { super::widgets::spoken(&words.join(" ")) } else { super::widgets::spoken(&split(&kept.join(" "))) }
    };
    let name = plain(all[i]);
    // Two of the same name would be one too few.
    if all.iter().filter(|n| plain(n) == name).count() > 1 { all[i].to_string() } else { name }
}

/// `mainLocker` as two words.
fn split(s: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in s.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
        before = c;
    }
    out
}

impl Puller {
    fn fit(&mut self, name: &str, rig: &Rig) {
        if self.model == name && self.joint_of.len() == rig.bones.len() {
            return;
        }
        let mut joint_of = vec![None; rig.bones.len()];
        for (i, h) in rig.hinges.iter().enumerate() {
            joint_of[h.bone as usize] = Some(i);
        }
        for b in 0..rig.bones.len() {
            joint_of[b] = joint_of[b].or(rig.bones[b].parent.and_then(|p| joint_of[p as usize]));
        }
        *self = Self { model: name.into(), joint_of, ..Default::default() };
    }

    /// The joint of a corner of the mesh.
    fn joint(&self, rig: &Rig, corner: u32) -> Option<usize> {
        self.joint_of[rig.bone_of(corner as usize)]
    }

    fn place(&mut self, stage: &Stage, m: &Model, rig: &Rig) {
        if self.corners.0 == stage.bent() && self.corners.1.len() == m.mesh.vertices.len() {
            return;
        }
        let (now, rest) = (stage.bones(rig), rig.globals(&rig.rest));
        let by: Vec<Mat4> = now.iter().zip(&rest).map(|(n, r)| *n * r.inverse()).collect();
        self.corners.1.clear();
        self.corners.1.extend(m.mesh.vertices.iter().enumerate().map(|(i, v)| by[rig.bone_of(i)].transform_point3(Vec3::from(v.pos) * m.size)));
        self.corners.0 = stage.bent().to_vec();
    }

    /// The nearest joint whose part the ray meets, and where. None if something that doesn't move is in front.
    fn hit(&self, m: &Model, rig: &Rig, ray: &Ray) -> Option<(usize, Vec3)> {
        let p = &self.corners.1;
        let mut best = (f32::INFINITY, 0u32);
        for t in m.mesh.indices.chunks_exact(3) {
            let (a, b, c) = (p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]);
            let (e1, e2) = (b - a, c - a);
            let q = ray.dir.cross(e2);
            let d = e1.dot(q);
            if d.abs() < 1e-12 {
                continue;
            }
            let s = ray.from - a;
            let u = s.dot(q) / d;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let r = s.cross(e1);
            let v = ray.dir.dot(r) / d;
            let far = e2.dot(r) / d;
            if v >= 0.0 && u + v <= 1.0 && far > 0.0 && far < best.0 {
                best = (far, t[0]);
            }
        }
        (best.0 < f32::INFINITY).then(|| self.joint(rig, best.1).map(|j| (j, ray.from + ray.dir * best.0)))?
    }

    /// Show the handles and let the person pull. Returns whether the mouse is busy here, so that the camera stays.
    pub fn show(&mut self, a: &egui::Response, p: &Painter, rect: Rect, stage: &mut Stage, name: &str, m: &Model, dark: bool) -> bool {
        let Some(rig) = m.rig.as_deref().filter(|r| !r.hinges.is_empty()) else {
            self.over = None;
            return false;
        };
        if stage.bent().len() != rig.hinges.len() {
            return false;
        }
        self.fit(name, rig);
        let lens = Lens { view: stage.view(), rect };
        let bones = stage.bones(rig);
        let small = m.mesh.indices.len() / 3 <= MOST;
        let spots: Vec<(usize, Pos2)> = (0..rig.hinges.len()).filter(|i| loose(&rig.hinges[*i])).filter_map(|i| Some((i, lens.point(axis(&rig.hinges[i], &bones).0)?))).filter(|s| rect.contains(s.1)).collect();

        let mouse = a.interact_pointer_pos().or(a.hover_pos());
        // A drag is only known after a few steps of the mouse, and what counts is where it was pressed.
        let (down, pressed) = a.ctx.input(|i| (i.pointer.any_down(), i.pointer.press_origin()));
        if let Some(mouse) = mouse.filter(|_| self.grab.is_none() && (!down || a.drag_started())).map(|m| pressed.filter(|_| a.drag_started()).unwrap_or(m)) {
            let handle = spots.iter().map(|s| (s.1.distance(mouse), s.0)).filter(|s| s.0 < HANDLE + 5.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1);
            let moved = self.last.as_ref().is_none_or(|l| l.0 != mouse || l.1 != stage.bent());
            let mut part = None;
            if handle.is_none() && small && (moved || a.drag_started()) {
                self.place(stage, m, rig);
                part = self.hit(m, rig, &lens.ray(mouse)).map(|(j, at)| (leader(rig, j), at)).filter(|h| loose(&rig.hinges[h.0]));
            }
            if handle.is_some() || moved || a.drag_started() {
                self.over = handle.or(part.map(|h| h.0));
                self.last = Some((mouse, stage.bent().to_vec()));
            }
            if let Some(joint) = self.over.filter(|_| a.drag_started_by(egui::PointerButton::Primary)) {
                let h = &rig.hinges[joint];
                let at = part.filter(|_| handle.is_none()).map(|p| bones[h.bone as usize].inverse().transform_point3(p.1));
                self.grab = Some(Grab { joint, at, mouse, free: stage.bent()[joint] });
                stage.turning = false;
            }
        } else if mouse.is_none() {
            (self.over, self.last) = (None, None);
        }
        if let Some(g) = &mut self.grab {
            if !a.dragged_by(egui::PointerButton::Primary) {
                self.grab = None;
            } else if let Some(mouse) = mouse {
                let h = &rig.hinges[g.joint];
                let to = pulled(h, axis(h, &bones), g, mouse, &lens, bones[h.bone as usize], stage.bent()[g.joint]);
                (g.free, g.mouse) = (to, mouse);
                stage.joints.insert(h.name.clone(), h.within(to));
                self.over = Some(g.joint);
            }
        }
        let held = self.grab.is_some();
        if self.over.is_some() {
            a.ctx.set_cursor_icon(if held { egui::CursorIcon::Grabbing } else { egui::CursorIcon::PointingHand });
        }

        // What moves gets a bright outline.
        if let Some(j) = self.over.filter(|_| small) {
            self.place(stage, m, rig);
            self.film(p, &lens, m, rig, j);
        }
        let far = m.size.max_element();
        if let Some(j) = self.over {
            path(p, &lens, &rig.hinges[j], axis(&rig.hinges[j], &bones), stage.bent()[j], far);
        }
        for (i, at) in &spots {
            let on = self.over == Some(*i);
            // Buttons that sit close together get smaller ones.
            let next = spots.iter().filter(|s| s.0 != *i).map(|s| s.1.distance(*at)).fold(f32::INFINITY, f32::min);
            let size = if on { HANDLE + 2.5 } else { (next * 0.45).clamp(4.5, HANDLE) };
            p.circle_filled(*at + vec2(0.0, 1.5), size + 2.5, Color32::from_black_alpha(50));
            p.circle_filled(*at, size + 1.5, Color32::WHITE);
            p.circle_filled(*at, size - 1.5, if on { look::mix(ORANGE, Color32::WHITE, 0.25) } else { ORANGE });
            p.circle_filled(*at, 2.0, Color32::WHITE);
        }
        if let Some((j, at)) = self.over.and_then(|j| spots.iter().find(|s| s.0 == j)).copied() {
            let words = format!("{} · {}", called(rig, j), rig.hinges[j].shown(stage.bent()[j]));
            let g = look::galley(p, &words, 15.0, 600.0, Color32::WHITE, f32::INFINITY);
            let size = g.size() + vec2(26.0, 14.0);
            let min = pos2((at.x + 20.0).min(rect.right() - size.x - 8.0), (at.y - size.y - 14.0).max(rect.top() + 8.0));
            let r = Rect::from_min_size(min, size);
            p.rect_filled(r, look::round(size.y * 0.5), if dark { Color32::from_gray(20) } else { Color32::from_gray(28) });
            p.galley(r.min + vec2(13.0, 7.0), g, Color32::WHITE);
        }
        held || self.over.is_some()
    }

    /// A soft film over everything that moves with the joint, with a bright line around it.
    fn film(&mut self, p: &Painter, lens: &Lens, m: &Model, rig: &Rig, j: usize) {
        // Three points of the screen share two dots, which is fine enough for a line that wide.
        const FINE: f32 = 0.66;
        let v = &lens.view;
        let key = (j, [v.eye.to_array(), v.rot.xyz().to_array(), [lens.rect.width(), lens.rect.height(), lens.rect.left()]], self.corners.0.clone());
        if self.film.as_ref().is_none_or(|f| f.0 != key) {
            let (w, h) = ((lens.rect.width() * FINE) as usize + 1, (lens.rect.height() * FINE) as usize + 1);
            let spots: Vec<Option<Pos2>> = self.corners.1.iter().enumerate().map(|(i, c)| {
                let mine = self.joint(rig, i as u32).is_some_and(|k| self.belongs(rig, k, j));
                lens.point(*c).filter(|_| mine).map(|s| ((s - lens.rect.min) * FINE).to_pos2())
            }).collect();
            let mut mask = vec![false; w * h];
            let mut near = Rect::NOTHING;
            for t in m.mesh.indices.chunks_exact(3) {
                if let [Some(a), Some(b), Some(c)] = [t[0], t[1], t[2]].map(|i| spots[i as usize]) {
                    fill(&mut mask, w, h, [a, b, c]);
                    near = near.union(Rect::from_points(&[a, b, c]));
                }
            }
            let near = near.expand(3.0).intersect(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32)));
            if near.width() < 1.0 || near.height() < 1.0 {
                return;
            }
            let (x0, y0, x1, y1) = (near.left() as usize, near.top() as usize, (near.right().ceil() as usize).min(w), (near.bottom().ceil() as usize).min(h));
            let at = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask[y as usize * w + x as usize];
            let line = ORANGE;
            let inside = Color32::from_rgba_unmultiplied(line.r(), line.g(), line.b(), 46);
            let mut image = vec![Color32::TRANSPARENT; (x1 - x0) * (y1 - y0)];
            for y in y0..y1 {
                for x in x0..x1 {
                    let (i, k) = (x as isize, y as isize);
                    let on = at(i, k);
                    let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| at(i + d.0, k + d.1) != on);
                    image[(y - y0) * (x1 - x0) + x - x0] = if edge { line } else if on { inside } else { continue };
                }
            }
            let place = Rect::from_min_max(lens.rect.min + vec2(x0 as f32, y0 as f32) / FINE, lens.rect.min + vec2(x1 as f32, y1 as f32) / FINE);
            let t = p.ctx().load_texture("moving part", egui::ColorImage::new([x1 - x0, y1 - y0], image), egui::TextureOptions::LINEAR);
            self.film = Some((key, t, place));
        }
        if let Some((_, t, place)) = &self.film {
            p.image(t.id(), *place, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    /// Whether this joint sits on the other one, or is it.
    fn belongs(&self, rig: &Rig, mut k: usize, j: usize) -> bool {
        loop {
            if k == j || leader(rig, k) == j {
                return true;
            }
            match rig.bones[rig.hinges[k].bone as usize].parent.and_then(|p| self.joint_of[p as usize]) {
                Some(up) => k = up,
                None => return false,
            }
        }
    }

    pub fn holds(&self) -> bool {
        self.grab.is_some()
    }
}

/// Where the joint goes when the mouse has come here.
fn pulled(h: &Hinge, axis: (Vec3, Vec3), g: &Grab, mouse: Pos2, lens: &Lens, bone: Mat4, now: f32) -> f32 {
    let step = if h.slides { 0.01 } else { 2.0 };
    let middle = lens.point(axis.0);
    let to_eye = (lens.view.eye - axis.0).normalize_or(Vec3::Z);
    // How far the picture of a point moves for each unit of the joint.
    let speed = |p: Vec3| -> Option<Vec2> { Some((lens.point(moved(h, axis, p, step))? - lens.point(moved(h, axis, p, -step))?) / (2.0 * step)) };
    if let Some(at) = g.at {
        // The very point that was taken hold of stays below the mouse, as well as that goes.
        let p = bone.transform_point3(at);
        let mut by = 0.0;
        for _ in 0..8 {
            let Some((a, s)) = lens.point(moved(h, axis, p, by)).zip(speed(moved(h, axis, p, by))) else { break };
            // Right at the axis, or straight towards the eye, hardly anything moves, so it must not jump.
            let least = if h.slides { 40.0 } else { 0.35 };
            by += ((mouse - a).dot(s) / (s.length_sq() + least * least)).clamp(-20.0 * step, 20.0 * step);
        }
        return now + by;
    }
    let d = mouse - g.mouse;
    if h.slides {
        let s = speed(axis.0).unwrap_or_default();
        return g.free + d.dot(s) / s.length_sq().max(900.0);
    }
    let facing = axis.1.dot(to_eye);
    if let Some(c) = middle.filter(|_| facing.abs() > 0.5) {
        // Seen from above it turns like a knob.
        let (a, b) = (g.mouse - c, mouse - c);
        if a.length() > 6.0 && b.length() > 6.0 {
            let turn = (b.angle() - a.angle() + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            return g.free - turn.to_degrees() * facing.signum();
        }
        return g.free;
    }
    // From the side it rolls like a wheel: what is in front goes with the mouse.
    let front = (to_eye - axis.1 * facing).normalize_or(Vec3::Z) * lens.view.eye.distance(axis.0) * 0.12;
    let s = speed(axis.0 + front).unwrap_or_default();
    g.free + d.dot(s) / s.length_sq().max(0.04)
}

/// Every dot that a triangle covers, and at least the ones its corners are in.
fn fill(mask: &mut [bool], w: usize, h: usize, [a, b, c]: [Pos2; 3]) {
    let low = a.y.min(b.y).min(c.y).max(0.0);
    let high = a.y.max(b.y).max(c.y).min(h as f32 - 1.0);
    if low > high {
        return;
    }
    for y in low as usize..=high as usize {
        // Where the edges are between the top and the bottom of this row.
        let (top, bottom) = (y as f32, y as f32 + 1.0);
        let (mut x0, mut x1) = (f32::INFINITY, f32::NEG_INFINITY);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let (p, q) = if p.y <= q.y { (p, q) } else { (q, p) };
            if q.y < top || p.y > bottom {
                continue;
            }
            for y in [p.y.max(top), q.y.min(bottom)] {
                let x = if q.y - p.y > 1e-6 { p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y) } else { p.x };
                (x0, x1) = (x0.min(x), x1.max(x));
            }
            if q.y - p.y <= 1e-6 {
                (x0, x1) = (x0.min(q.x), x1.max(q.x));
            }
        }
        if x1 >= 0.0 && x0 < w as f32 {
            mask[y * w + x0.max(0.0) as usize..=y * w + (x1 as usize).min(w - 1)].fill(true);
        }
    }
}

/// The way that a joint can go, and how far it has gone.
fn path(p: &Painter, lens: &Lens, h: &Hinge, (middle, axis): (Vec3, Vec3), now: f32, size: f32) {
    let faint = Stroke::new(3.0, Color32::from_white_alpha(120));
    let strong = Stroke::new(4.0, ORANGE);
    if h.slides {
        let at = |v: f32| middle + axis * (v - now);
        if let Some(l) = h.low.zip(h.high).and_then(|(a, b)| lens.line(at(a), at(b))) {
            p.line_segment(l, faint);
        }
        if let Some(l) = lens.line(at(h.rest), at(now)) {
            p.line_segment(l, strong);
        }
        return;
    }
    // An arc that looks the same size for a button and for a crane.
    let radius = lens.view.eye.distance(middle) * 0.065;
    let radius = radius.min(size * 0.35);
    let side = axis.any_orthonormal_vector() * radius;
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        let n = ((to - from).abs() / 6.0).ceil().clamp(2.0, 60.0);
        (0..=n as usize).filter_map(|i| lens.point(middle + Quat::from_axis_angle(axis, (from + (to - from) * i as f32 / n).to_radians()) * side)).collect()
    };
    let (low, high) = (h.low.unwrap_or(-180.0).max(now - 360.0), h.high.unwrap_or(180.0).min(now + 360.0));
    p.add(Shape::line(arc(low.max(high - 360.0), high), faint));
    let from = if (now - h.rest).abs() > 360.0 { now - 360.0 * (now - h.rest).signum() } else { h.rest };
    let gone = arc(from, now);
    if let (Some(c), Some(a), Some(b)) = (lens.point(middle), gone.first(), gone.last()) {
        p.line_segment([c, *a], Stroke::new(1.5, Color32::from_white_alpha(150)));
        p.line_segment([c, *b], Stroke::new(2.0, ORANGE));
    }
    p.add(Shape::line(gone, strong));
}

/// A list of all joints with a slider each. Returns whether one was moved.
pub fn sliders(ui: &mut egui::Ui, c: &super::widgets::Palette, rig: &Rig, joints: &mut BTreeMap<String, f32>) -> bool {
    use super::widgets as w;
    let mut any = false;
    for (i, h) in rig.hinges.iter().enumerate().filter(|h| loose(h.1)) {
        let now = joints.iter().find(|j| j.0.eq_ignore_ascii_case(&h.name)).map_or(h.rest, |j| *j.1);
        // Buttons only move by millimetres.
        let fine = h.tiny();
        let times = if fine { 1000.0 } else if h.slides { 100.0 } else { 1.0 };
        let mut v = h.within(now) * times;
        // What turns without an end is shown for one turn each way.
        let (low, high) = (h.low.unwrap_or(if h.slides { -1.0 } else { -180.0 }) * times, h.high.unwrap_or(if h.slides { 1.0 } else { 180.0 }) * times);
        if w::slider(ui, c, &called(rig, i), "", &mut v, (low, high), if fine { " mm" } else if h.slides { " cm" } else { "°" }, Some(h.rest * times)) {
            joints.retain(|k, _| !k.eq_ignore_ascii_case(&h.name));
            if (v - h.rest * times).abs() > 1e-4 {
                joints.insert(h.name.clone(), h.within(v / times));
            }
            any = true;
        }
    }
    any
}

/// Every joint goes back and forth in its own time, to show what a model can do.
pub fn show_off(rig: &Rig, time: f32) -> BTreeMap<String, f32> {
    rig.hinges.iter().filter(|h| loose(h)).enumerate().map(|(i, h)| {
        let (low, high) = (h.low.unwrap_or(h.rest - if h.slides { 0.2 } else { 60.0 }), h.high.unwrap_or(h.rest + if h.slides { 0.2 } else { 60.0 }));
        // Each begins and ends where it was made, and never goes further than a part of a turn.
        let (low, high) = if h.slides { (low, high) } else { (low.max(h.rest - 75.0), high.min(h.rest + 75.0)) };
        let s = (time * (0.7 + 0.13 * (i % 5) as f32)).sin();
        (h.name.clone(), h.rest + if s > 0.0 { (high - h.rest) * s } else { (h.rest - low) * s })
    }).collect()
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::View;

    fn hinge(slides: bool, axis: Vec3) -> Hinge {
        Hinge { bone: 0, name: "a".into(), slides, axis: axis.to_array(), rest: 0.0, low: Some(-90.0), high: Some(90.0), follows: None }
    }

    #[test]
    fn a_part_follows_the_mouse() {
        let lens = Lens { view: View { eye: Vec3::new(0.0, 0.0, 5.0), rot: Quat::IDENTITY, fov: 0.6 }, rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)) };
        for (slides, along, p, by) in [(false, Vec3::Z, Vec3::X, 30.0), (false, Vec3::Y, Vec3::new(0.3, 0.0, 0.8), 25.0), (true, Vec3::X, Vec3::Y * 0.2, 0.3)] {
            let h = hinge(slides, along);
            let line = axis(&h, &[Mat4::IDENTITY]);
            let goal = lens.point(moved(&h, line, p, by)).unwrap();
            let g = Grab { joint: 0, at: Some(p), mouse: lens.point(p).unwrap(), free: 0.0 };
            let mut now = 0.0;
            // A few frames, as the mouse stays there.
            for _ in 0..8 {
                let turn = if slides { Mat4::from_translation(along * now) } else { Mat4::from_axis_angle(along, now.to_radians()) };
                let line = axis(&h, &[turn]);
                now = pulled(&h, line, &g, goal, &lens, turn, now);
            }
            assert!((now - by).abs() < by * 0.05, "{along} {now} instead of {by}");
        }
        // The handle of a joint that is seen from above turns like a knob, and the other way round from below.
        for side in [1.0, -1.0] {
            let h = hinge(false, Vec3::Z * side);
            let c = lens.point(Vec3::ZERO).unwrap();
            let g = Grab { joint: 0, at: None, mouse: c + vec2(40.0, 0.0), free: 0.0 };
            let to = pulled(&h, axis(&h, &[Mat4::IDENTITY]), &g, c + vec2(0.0, -40.0), &lens, Mat4::IDENTITY, 0.0);
            assert!((to - 90.0 * side).abs() < 0.1, "{to}");
        }
    }

    #[test]
    fn joints_have_names_for_people() {
        let mut h: Vec<Hinge> = vec![];
        for n in ["joint_mainLocker_01_joint_00", "joint_wheel_02_joint_00", "joint4", "Joint_5"] {
            h.push(Hinge { name: n.into(), ..hinge(false, Vec3::X) });
        }
        let rig = Rig::new(crate::rig::Raw { bones: vec![crate::rig::Bone { name: "a".into(), parent: None }], rest: vec![Default::default()], hinges: h, ..Default::default() }, Mat4::IDENTITY, vec![]);
        assert_eq!((0..4).map(|i| called(&rig, i)).collect::<Vec<_>>(), ["Main locker 01", "Wheel 02", "Joint4", "Joint 5"]);
    }
}

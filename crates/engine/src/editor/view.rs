//! Looking at the scene and taking hold of things in it: places on screen, picking, and the handles to move, turn and size.

use super::widgets::{AXES, BLUE, HOT, LEAF, ORANGE, RED};
use crate::doc::Doc;
use crate::render::{NEAR, View};
use crate::scene::{Object, Shape};
use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use glam::{EulerRot, Quat, Vec3, Vec4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Pick,
    Move,
    Turn,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    Axis(usize),
    /// Moves along the two axes other than this one.
    Plane(usize),
    Ring(usize),
    Side(usize),
    /// The whole size at once.
    All,
}

pub struct Ray {
    pub from: Vec3,
    pub dir: Vec3,
}

/// Turns places in the room into places on screen and back.
pub struct Lens {
    pub view: View,
    pub rect: Rect,
}

impl Lens {
    fn clip(&self, p: Vec3) -> Vec4 {
        self.view.matrix(self.rect.aspect_ratio()) * p.extend(1.0)
    }
    fn to_screen(&self, c: Vec4) -> Pos2 {
        let n = c / c.w;
        self.rect.min
            + vec2(
                (n.x * 0.5 + 0.5) * self.rect.width(),
                (0.5 - n.y * 0.5) * self.rect.height(),
            )
    }
    pub fn point(&self, p: Vec3) -> Option<Pos2> {
        let c = self.clip(p);
        (c.w > NEAR).then(|| self.to_screen(c))
    }
    /// A line, cut off where it passes behind the eye.
    pub fn line(&self, a: Vec3, b: Vec3) -> Option<[Pos2; 2]> {
        let (mut a, mut b) = (self.clip(a), self.clip(b));
        if a.w < NEAR && b.w < NEAR {
            return None;
        }
        if a.w < NEAR {
            a = a.lerp(b, (NEAR - a.w) / (b.w - a.w));
        } else if b.w < NEAR {
            b = b.lerp(a, (NEAR - b.w) / (a.w - b.w));
        }
        Some([self.to_screen(a), self.to_screen(b)])
    }
    pub fn ray(&self, p: Pos2) -> Ray {
        let x = (p.x - self.rect.min.x) / self.rect.width() * 2.0 - 1.0;
        let y = 1.0 - (p.y - self.rect.min.y) / self.rect.height() * 2.0;
        let t = (self.view.fov * 0.5).tan();
        let dir =
            self.view.rot * Vec3::new(x * t * self.rect.aspect_ratio(), y * t, -1.0).normalize();
        Ray {
            from: self.view.eye,
            dir,
        }
    }
}

/// How far along the ray it enters the object's box.
pub fn hit_box(o: &Object, ray: &Ray) -> Option<f32> {
    let back = o.quat().inverse();
    let (from, dir) = (back * (ray.from - o.pos()), back * ray.dir);
    let h = o.scale() * 0.5;
    let (a, b) = ((-h - from) / dir, (h - from) / dir);
    let (enter, leave) = (a.min(b).max_element(), a.max(b).min_element());
    // Starting inside a box doesn't count, or a large one would swallow every click.
    (enter <= leave && enter > 0.0).then_some(enter)
}

pub fn pick(doc: &Doc, ray: &Ray) -> Option<u32> {
    let nearest = |locked: bool| {
        doc.scene
            .objects
            .iter()
            .filter(|o| o.shape != Shape::None && o.visible && o.locked == locked)
            .filter_map(|o| Some((hit_box(o, ray)?, o.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    // Locked walls can't be picked, but they do hide what is behind them.
    let wall = nearest(true).map_or(f32::INFINITY, |w| w.0);
    nearest(false).filter(|n| n.0 < wall + 0.3).map(|n| n.1)
}

/// Where something dropped here would stand: on what lies there, or on the ground.
pub fn ground(doc: &Doc, ray: &Ray) -> Vec3 {
    let thing = doc
        .scene
        .objects
        .iter()
        .filter(|o| o.shape != Shape::None && o.visible)
        .filter_map(|o| hit_box(o, ray))
        .min_by(f32::total_cmp);
    let floor = (ray.dir.y < -0.01)
        .then(|| -ray.from.y / ray.dir.y)
        .filter(|t| *t > 0.0);
    let land = doc
        .scene
        .land
        .as_ref()
        .and_then(|l| l.ray(ray.from, ray.dir, 3000.0));
    // Below the edge of the land there is nothing to stand on.
    let t = match (thing, land.or(floor.filter(|_| doc.scene.land.is_none()))) {
        (Some(a), Some(b)) => a.min(b),
        (a, b) => a.or(b).unwrap_or(6.0),
    };
    ray.from + ray.dir * t.min(if land.is_some() { 3000.0 } else { 60.0 })
}

/// What the handles turn with: the world, or the object.
pub fn frame(o: &Object, tool: Tool, own: bool) -> Quat {
    if own || tool == Tool::Size {
        o.quat()
    } else {
        Quat::IDENTITY
    }
}

/// The point on the handle's line or plane that the ray points at.
pub fn slide(handle: Handle, at: Vec3, turn: Quat, ray: &Ray) -> Option<Vec3> {
    let flat = |normal: Vec3| {
        let slope = ray.dir.dot(normal);
        let t = (at - ray.from).dot(normal) / slope;
        (slope.abs() > 0.02 && t > 0.0 && t < 500.0).then(|| ray.from + ray.dir * t)
    };
    match handle {
        Handle::Axis(i) | Handle::Side(i) => {
            let axis = turn * Vec3::AXES[i];
            let across = axis.dot(ray.dir);
            let down = 1.0 - across * across;
            if down < 1e-4 {
                return None;
            }
            let w = at - ray.from;
            let t = (across * ray.dir.dot(w) - axis.dot(w)) / down;
            Some(at + axis * t.clamp(-500.0, 500.0))
        }
        Handle::Plane(i) | Handle::Ring(i) => flat(turn * Vec3::AXES[i]),
        Handle::All => flat(-ray.dir),
    }
}

/// The angle around a ring's axis, or nothing if the ring is seen from its side.
pub fn angle(i: usize, at: Vec3, turn: Quat, p: Vec3) -> f32 {
    let (a, b) = (
        turn * Vec3::AXES[(i + 1) % 3],
        turn * Vec3::AXES[(i + 2) % 3],
    );
    let d = p - at;
    d.dot(b).atan2(d.dot(a))
}

/// Degrees for an object, without the noise of calculating them.
pub fn degrees(q: Quat) -> [f32; 3] {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    [x, y, z].map(|a| {
        let d = (a.to_degrees() * 100.0).round() / 100.0;
        if d == 0.0 || d == -180.0 { d.abs() } else { d }
    })
}

pub struct Shown {
    pub handle: Handle,
    points: Vec<Pos2>,
    /// For rings: the half that faces away is only hinted at.
    near: Vec<bool>,
}

pub fn handles(lens: &Lens, at: Vec3, turn: Quat, tool: Tool) -> Vec<Shown> {
    let mut all = vec![];
    // Always the same size on screen.
    let size = (at - lens.view.eye).length() * (lens.view.fov * 0.5).tan() * 0.22;
    let Some(middle) = lens.point(at) else {
        return all;
    };
    let axis = |i: usize| turn * Vec3::AXES[i % 3];
    let one = |handle, points| Shown {
        handle,
        points,
        near: vec![],
    };
    match tool {
        Tool::Pick => {}
        Tool::Move => {
            for i in 0..3 {
                let (a, b) = (axis(i + 1), axis(i + 2));
                let corners = [(0.26, 0.26), (0.5, 0.26), (0.5, 0.5), (0.26, 0.5)]
                    .map(|(x, y)| lens.point(at + (a * x + b * y) * size));
                if let Some(points) = corners.into_iter().collect() {
                    all.push(one(Handle::Plane(i), points));
                }
            }
            all.extend((0..3).filter_map(|i| {
                Some(one(
                    Handle::Axis(i),
                    lens.line(at, at + axis(i) * size)?.to_vec(),
                ))
            }));
        }
        Tool::Turn => {
            let eye = (lens.view.eye - at).normalize_or(Vec3::Z);
            for i in 0..3 {
                let (a, b) = (axis(i + 1), axis(i + 2));
                let around: Vec<Vec3> = (0..=72)
                    .map(|n| (n as f32 * std::f32::consts::TAU / 72.0).sin_cos())
                    .map(|(s, c)| a * c + b * s)
                    .collect();
                let points: Option<Vec<Pos2>> =
                    around.iter().map(|d| lens.point(at + *d * size)).collect();
                if let Some(points) = points {
                    all.push(Shown {
                        handle: Handle::Ring(i),
                        points,
                        near: around.iter().map(|d| d.dot(eye) > -0.02).collect(),
                    });
                }
            }
        }
        Tool::Size => {
            all.push(one(Handle::All, vec![middle]));
            all.extend((0..3).filter_map(|i| {
                Some(one(
                    Handle::Side(i),
                    lens.line(at, at + axis(i) * size)?.to_vec(),
                ))
            }));
        }
    }
    all
}

fn beside(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

impl Shown {
    pub fn is_near(&self, p: Pos2) -> bool {
        match self.handle {
            Handle::Axis(_) | Handle::Side(_) => {
                self.points[0].distance(self.points[1]) > 6.0
                    && beside(p, self.points[0], self.points[1]) < 9.0
            }
            Handle::Ring(_) => self
                .points
                .windows(2)
                .zip(&self.near)
                .any(|(l, near)| *near && beside(p, l[0], l[1]) < 8.0),
            Handle::All => p.distance(self.points[0]) < 13.0,
            Handle::Plane(_) => {
                let side = |i: usize| {
                    let (a, b) = (self.points[i], self.points[(i + 1) % 4]);
                    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
                };
                let s = [side(0), side(1), side(2), side(3)];
                s.iter().all(|v| *v > 0.0) || s.iter().all(|v| *v < 0.0)
            }
        }
    }
    pub fn draw(&self, paint: &Painter, hot: bool, faded: bool) {
        let shade = Color32::from_black_alpha(70);
        let tone = |i: usize| {
            if hot {
                HOT
            } else {
                AXES[i].gamma_multiply(if faded { 0.25 } else { 1.0 })
            }
        };
        match self.handle {
            Handle::Axis(i) | Handle::Side(i) => {
                let c = tone(i);
                let (a, b) = (self.points[0], self.points[1]);
                paint.line_segment([a, b], Stroke::new(6.0, shade));
                paint.line_segment([a, b], Stroke::new(if hot { 4.5 } else { 3.0 }, c));
                let d = (b - a).normalized();
                let n = vec2(-d.y, d.x);
                if matches!(self.handle, Handle::Side(_)) {
                    paint.circle(b, 7.0, c, Stroke::new(2.0, Color32::WHITE));
                } else {
                    paint.add(egui::Shape::convex_polygon(
                        vec![b + d * 16.0, b + n * 7.0, b - n * 7.0],
                        c,
                        Stroke::NONE,
                    ));
                }
            }
            Handle::Plane(i) => {
                let c = tone(i);
                paint.add(egui::Shape::convex_polygon(
                    self.points.clone(),
                    c.gamma_multiply(if hot { 0.7 } else { 0.35 }),
                    Stroke::new(1.5, c),
                ));
            }
            Handle::Ring(i) => {
                let c = tone(i);
                for (l, near) in self.points.windows(2).zip(&self.near) {
                    if *near {
                        paint.line_segment(
                            [l[0], l[1]],
                            Stroke::new(if hot { 7.0 } else { 5.5 }, shade),
                        );
                    }
                }
                for (l, near) in self.points.windows(2).zip(&self.near) {
                    paint.line_segment(
                        [l[0], l[1]],
                        Stroke::new(
                            if hot {
                                4.5
                            } else if *near {
                                3.0
                            } else {
                                1.0
                            },
                            if *near { c } else { c.gamma_multiply(0.35) },
                        ),
                    );
                }
            }
            Handle::All => {
                paint.circle(
                    self.points[0],
                    9.0,
                    if hot { HOT } else { Color32::WHITE },
                    Stroke::new(3.0, ORANGE),
                );
            }
        }
    }
}

/// A frame around an object: clear corners and thin edges.
pub fn outline(paint: &Painter, lens: &Lens, o: &Object, main: bool) {
    let corner = |i: usize| {
        let s = Vec3::new(
            (i & 1) as f32 - 0.5,
            (i >> 1 & 1) as f32 - 0.5,
            (i >> 2 & 1) as f32 - 0.5,
        );
        o.pos() + o.quat() * (s * o.scale())
    };
    let color = if main {
        ORANGE
    } else {
        HOT.gamma_multiply(0.7)
    };
    for i in 0..8 {
        for bit in [1, 2, 4] {
            let (a, b) = (corner(i), corner(i | bit));
            if i & bit != 0 {
                continue;
            }
            if let Some(l) = lens.line(a, b) {
                paint.line_segment(l, Stroke::new(1.0, color.gamma_multiply(0.55)));
            }
            for (from, to) in [(a, b), (b, a)] {
                if let Some(l) = lens.line(from, from + (to - from) * 0.2) {
                    paint.line_segment(l, Stroke::new(2.5, color));
                }
            }
        }
    }
}

/// The small axes in a corner of the view. Gives back the direction to look from when one is pressed.
pub fn compass(ui: &egui::Ui, c: &super::widgets::Palette, at: Pos2, view: &View) -> Option<Vec3> {
    let p = ui.painter();
    let radius = 40.0;
    let over = ui.rect_contains_pointer(Rect::from_center_size(at, Vec2::splat(radius * 2.0)));
    p.circle_filled(
        at,
        radius,
        c.panel.gamma_multiply(if over { 0.95 } else { 0.7 }),
    );
    let back = view.rot.inverse();
    let mut ends: Vec<(Vec3, Vec3, usize, bool)> = (0..3)
        .flat_map(|i| [(i, true), (i, false)])
        .map(|(i, plus)| {
            let way = if plus { Vec3::AXES[i] } else { -Vec3::AXES[i] };
            (back * way, way, i, plus)
        })
        .collect();
    ends.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    let mut chosen = None;
    for (seen, way, i, plus) in ends {
        let e = at + vec2(seen.x, -seen.y) * (radius - 12.0);
        let color = [RED, LEAF, BLUE][i].gamma_multiply(if seen.z < -0.2 { 0.55 } else { 1.0 });
        let a = super::widgets::tap(
            ui,
            &format!(
                "Look along {}{}",
                if plus { "" } else { "-" },
                ["X", "Y", "Z"][i]
            ),
            Rect::from_center_size(e, Vec2::splat(18.0)),
        );
        let grow = super::widgets::look::lit(ui, &a) * 2.0;
        if plus {
            p.line_segment([at, e], Stroke::new(2.5, color));
            p.circle_filled(e, 8.0 + grow, color);
            super::widgets::look::text(
                p,
                pos2(e.x, e.y),
                egui::Align2::CENTER_CENTER,
                ["X", "Y", "Z"][i],
                10.5,
                700.0,
                Color32::WHITE,
            );
        } else {
            p.circle(e, 5.0 + grow, c.panel, Stroke::new(2.0, color));
        }
        if a.clicked() {
            chosen = Some(way);
        }
    }
    chosen
}

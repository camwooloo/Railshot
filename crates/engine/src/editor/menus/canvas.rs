//! The screen itself: choosing, moving and sizing its parts with the mouse.

use super::super::widgets::{self as w, icon, look};
use super::super::{Editor, Facts};
use super::{plain_key, shift};
use crate::doc::Doc;
use crate::menu::{Element, Flow, Screen, Stretch, layout, run};
use egui::{
    Color32, CursorIcon, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

/// What the mouse is doing on the screen.
pub enum Pull {
    /// The parts as they were, and all of them together in units.
    Move {
        start: Vec<Element>,
        all: Rect,
        from: Pos2,
    },
    Size {
        start: Box<Element>,
        rect: Rect,
        side: (i8, i8),
        from: Pos2,
    },
    /// Around what should be chosen.
    Around(Pos2),
    /// To another place in a row or column.
    Sort(String),
    Pan,
}

const SHAPES: [(&str, (f32, f32)); 5] = [
    ("16:9", (1920.0, 1080.0)),
    ("21:9", (2560.0, 1080.0)),
    ("16:10", (1920.0, 1200.0)),
    ("4:3", (1920.0, 1440.0)),
    ("32:9", (3840.0, 1080.0)),
];
/// How close something has to be to a line to hold on to it, in points.
const REACH: f32 = 6.0;
const SIDES: [(i8, i8); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

impl Editor {
    pub(super) fn canvas(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, facts: &Facts) {
        let c = self.colours;
        let a = ui.interact(r, ui.scope_id().with("canvas"), Sense::click_and_drag());
        let clip = ui.painter().with_clip_rect(r.expand(10.0));
        let room = Rect::from_min_max(r.min + vec2(0.0, 54.0), r.max);
        let window = vec2(self.menus.window.0, self.menus.window.1);
        let fit = (room.width() / window.x).min(room.height() / window.y);
        // The scene is drawn for the whole screen, and only the part on view is enlarged.
        self.view = Rect::from_center_size(room.center(), window * fit);
        self.zoom(ui, &a, room, window * fit);
        let area = Rect::from_center_size(
            room.center() + self.menus.pan,
            window * fit * self.menus.zoom,
        );
        self.menus.area = area;
        look::shadow(&clip, &c, area, 4.0, 12, 40, 0.3);
        self.scene_in(&clip, area, facts);

        let theme = doc.scene.menus.theme.clone();
        let time = self.time;
        if let Some(m) = &mut self.menus.trying {
            m.theme = theme;
            let hand = hand(ui, &a);
            m.draw(
                &clip.with_clip_rect(area.intersect(r.expand(10.0))),
                area,
                time,
                &hand,
            );
            let heard: Vec<String> = m
                .messages
                .drain(..)
                .map(|(n, _)| n)
                .chain(m.wishes.drain(..).map(|w| format!("{w:?}")))
                .chain(m.errors.drain(..))
                .collect();
            m.sounds.clear();
            let over = !m.is_open(&doc.menu_desk.name) && !m.restless();
            ui.ctx().request_repaint();
            if !heard.is_empty() {
                let words = format!("In a game: {}", heard.join(", "));
                self.say(ui.ctx(), &words);
                self.menus.problem = None;
            }
            if over {
                self.menus.trying = None;
            }
            self.canvas_tools(ui, r, doc);
            return;
        }
        let s = doc.menu_desk.sheet.clone();
        // What is being worked on shows, whatever its condition says.
        let mut force: Vec<String> = if self.menus.all {
            s.elements.iter().map(|e| e.id.clone()).collect()
        } else {
            vec![]
        };
        for id in &self.menus.chosen {
            force.extend(
                s.elements
                    .iter()
                    .filter(|e| e.id == *id || s.lies_in(id, &e.id))
                    .map(|e| e.id.clone()),
            );
        }
        let (keys, settings) = &self.menus.examples;
        self.menus.placed = run::still(
            &clip.with_clip_rect(area.intersect(r.expand(10.0))),
            area,
            &s,
            &theme,
            &doc.root,
            keys,
            settings,
            &force,
            time,
        );
        if s.elements.iter().any(|e| e.moves != Default::default()) {
            ui.ctx().request_repaint_after_secs(0.03);
        }
        self.marks(ui, &clip, &a, &s);
        self.touch(ui, &a, doc, &s);
        self.canvas_tools(ui, r, doc);
    }

    fn zoom(&mut self, ui: &Ui, a: &egui::Response, room: Rect, whole: Vec2) {
        let m = &mut self.menus;
        if a.hovered() && m.trying.is_none() {
            let (wheel, pinch, at) = ui.input(|i| {
                (
                    i.smooth_scroll_delta().y,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            let k = if pinch != 1.0 {
                pinch
            } else {
                (wheel * 0.004).exp()
            };
            if k != 1.0 {
                let old = m.zoom;
                m.zoom = (m.zoom * k).clamp(0.5, 8.0);
                let at = at.unwrap_or(room.center()) - room.center();
                m.pan = at - (at - m.pan) * (m.zoom / old);
            }
        }
        // It never gets lost outside.
        let free = (whole * m.zoom + room.size()) * 0.5 - Vec2::splat(60.0);
        m.pan = m.pan.clamp(-free.max(Vec2::ZERO), free.max(Vec2::ZERO));
    }

    fn rect_of(&self, id: &str) -> Option<Rect> {
        self.menus
            .placed
            .iter()
            .find(|q| plain_key(&q.key) == id)
            .map(|q| q.rect)
    }
    /// The part in front at this point.
    fn under(&self, s: &Screen, at: Pos2) -> Option<String> {
        let area = self.menus.area;
        let hit = |q: &&layout::Placed| {
            !s.elements[q.e].locked
                && run::on_screen(area, q.rect).expand(2.0).contains(at)
                && run::on_screen(area, q.clip).contains(at)
        };
        self.menus
            .placed
            .iter()
            .rev()
            .find(hit)
            .map(|q| s.elements[q.e].id.clone())
    }
    /// The corner or edge of the chosen part that can be pulled here.
    fn handle(&self, s: &Screen, at: Pos2) -> Option<(i8, i8)> {
        let [id] = &self.menus.chosen[..] else {
            return None;
        };
        let e = s.get(id).filter(|e| !e.locked)?;
        let r = run::on_screen(self.menus.area, self.rect_of(id)?);
        sides(e, r)
            .into_iter()
            .find(|(_, p)| (*p - at).abs().max_elem() < 8.0)
            .map(|x| x.0)
    }

    /// Lines around what is chosen and under the mouse.
    fn marks(&self, ui: &Ui, p: &egui::Painter, a: &egui::Response, s: &Screen) {
        let area = self.menus.area;
        let orange = look::ORANGE;
        if self.menus.pull.is_none()
            && let Some(id) = a
                .hover_pos()
                .and_then(|at| self.under(s, at))
                .filter(|id| !self.menus.chosen.contains(id))
            && let Some(r) = self.rect_of(&id)
        {
            p.rect_stroke(
                run::on_screen(area, r).expand(1.0),
                3.0,
                Stroke::new(1.5, orange.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        for id in &self.menus.chosen {
            // Every copy of a list, the first one clearly.
            for (i, q) in self
                .menus
                .placed
                .iter()
                .filter(|q| plain_key(&q.key) == id)
                .enumerate()
            {
                let r = run::on_screen(area, q.rect);
                p.rect_stroke(
                    r,
                    2.0,
                    Stroke::new(
                        if i == 0 { 2.0 } else { 1.0 },
                        if i == 0 {
                            orange
                        } else {
                            orange.gamma_multiply(0.45)
                        },
                    ),
                    StrokeKind::Outside,
                );
                if i > 0 {
                    continue;
                }
                let e = &s.elements[q.e];
                // What it lies in, and how it holds on to that.
                let around = self
                    .rect_of(&e.parent)
                    .map_or(area, |r| run::on_screen(area, r));
                if s.get(&e.parent).is_none_or(|p| p.flow == Flow::Free)
                    && self.menus.chosen.len() == 1
                {
                    let (sx, sy) = e.at.sides();
                    let point = |r: Rect| {
                        pos2(
                            [r.left(), r.center().x, r.right()][(sx + 1) as usize],
                            [r.top(), r.center().y, r.bottom()][(sy + 1) as usize],
                        )
                    };
                    look::dashes(
                        p,
                        point(around),
                        point(r),
                        Stroke::new(1.2, orange.gamma_multiply(0.8)),
                    );
                    p.circle(point(around), 4.0, orange, Stroke::new(1.5, Color32::WHITE));
                } else if !e.parent.is_empty() {
                    p.rect_stroke(
                        around,
                        2.0,
                        Stroke::new(1.0, orange.gamma_multiply(0.35)),
                        StrokeKind::Inside,
                    );
                }
                if self.menus.chosen.len() == 1 && !e.locked {
                    for (_, at) in sides(e, r) {
                        let h = Rect::from_center_size(at, Vec2::splat(9.0));
                        p.rect_filled(h, 3.0, Color32::WHITE);
                        p.rect_stroke(h, 3.0, Stroke::new(1.5, orange), StrokeKind::Inside);
                    }
                    let words = format!("{} × {}", q.rect.width().round(), q.rect.height().round());
                    let g = look::galley(p, &words, 12.0, 600.0, Color32::BLACK, f32::INFINITY);
                    let t = Rect::from_center_size(
                        pos2(r.center().x, r.bottom() + 17.0),
                        g.size() + vec2(14.0, 6.0),
                    );
                    p.rect_filled(t, look::round(8.0), orange);
                    p.galley(t.center() - g.size() * 0.5, g, Color32::BLACK);
                }
            }
        }
        let scale = layout::field(area.size()).1;
        for (upright, v) in &self.menus.guides {
            let line = Stroke::new(1.3, Color32::from_rgb(0xff, 0x2d, 0x7a));
            if *upright {
                p.vline(area.left() + v * scale, area.y_range(), line);
            } else {
                p.hline(area.x_range(), area.top() + v * scale, line);
            }
        }
        if let (Some(Pull::Around(from)), Some(at)) =
            (&self.menus.pull, ui.input(|i| i.pointer.interact_pos()))
        {
            let r = Rect::from_two_pos(*from, at);
            p.rect_filled(r, 2.0, orange.gamma_multiply(0.12));
            p.rect_stroke(r, 2.0, Stroke::new(1.0, orange), StrokeKind::Inside);
        }
    }

    fn touch(&mut self, ui: &Ui, a: &egui::Response, doc: &mut Doc, s: &Screen) {
        let (origin, at, mods, space) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.modifiers,
                i.key_down(egui::Key::Space),
            )
        });
        let more = mods.command || mods.shift;
        let scale = layout::field(self.menus.area.size()).1;
        if let Some(at) = a.hover_pos().filter(|_| self.menus.pull.is_none()) {
            let hand = match self.handle(s, at) {
                Some((x, y)) if x == y => CursorIcon::ResizeNwSe,
                Some((0, _)) => CursorIcon::ResizeVertical,
                Some((_, 0)) => CursorIcon::ResizeHorizontal,
                Some(_) => CursorIcon::ResizeNeSw,
                None if space => CursorIcon::Grab,
                None if self
                    .under(s, at)
                    .is_some_and(|id| self.menus.chosen.contains(&id)) =>
                {
                    CursorIcon::Move
                }
                None => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(hand);
        }
        if a.clicked()
            && let Some(at) = a.interact_pointer_pos()
        {
            match self.under(s, at) {
                Some(id) => self.pick(id, more),
                None if !more => self.menus.chosen.clear(),
                None => {}
            }
        }
        if a.double_clicked() {
            self.menus.write = true;
        }
        if a.drag_started()
            && let Some(from) = origin
        {
            self.menus.pull = Some(if space || !a.dragged_by(PointerButton::Primary) {
                Pull::Pan
            } else {
                self.grab(s, from, more)
            });
        }
        let Some(pull) = self.menus.pull.take() else {
            return;
        };
        self.menus.guides.clear();
        let free = mods.alt || !self.menus.magnet;
        if let Some(at) = at {
            match &pull {
                Pull::Pan => self.menus.pan += ui.input(|i| i.pointer.delta()),
                Pull::Around(from) => {
                    let r = Rect::from_two_pos(*from, at);
                    let inside = |q: &&layout::Placed| {
                        let e = &s.elements[q.e];
                        !e.locked
                            && r.intersects(run::on_screen(self.menus.area, q.rect))
                            && e.parent.is_empty()
                            && !run::on_screen(self.menus.area, q.rect).contains(*from)
                    };
                    self.menus.chosen = self
                        .menus
                        .placed
                        .iter()
                        .filter(inside)
                        .map(|q| s.elements[q.e].id.clone())
                        .collect();
                }
                Pull::Sort(id) => self.sort(doc, s, id, at),
                Pull::Move { start, all, from } => {
                    let mut by = (at - *from) / scale;
                    if mods.shift {
                        by = if by.x.abs() > by.y.abs() {
                            vec2(by.x, 0.0)
                        } else {
                            vec2(0.0, by.y)
                        };
                    }
                    let ids: Vec<&str> = start.iter().map(|e| e.id.as_str()).collect();
                    let (x, y) = if free {
                        (vec![], vec![])
                    } else {
                        self.lines(s, &ids)
                    };
                    let r = all.translate(by);
                    for (upright, lines, edges) in [
                        (true, x, [r.left(), r.center().x, r.right()]),
                        (false, y, [r.top(), r.center().y, r.bottom()]),
                    ] {
                        match hold(&lines, &edges, REACH / scale) {
                            Some((d, line)) => {
                                *if upright { &mut by.x } else { &mut by.y } += d;
                                self.menus.guides.push((upright, line));
                            }
                            None => {
                                let v = if upright { &mut by.x } else { &mut by.y };
                                *v = v.round();
                            }
                        }
                    }
                    self.change(doc, |s| {
                        for old in start {
                            if let Some(i) = s.at(&old.id) {
                                (s.elements[i].x, s.elements[i].y) = (old.x, old.y);
                                shift(&mut s.elements[i], by);
                            }
                        }
                    });
                }
                Pull::Size {
                    start,
                    rect,
                    side,
                    from,
                } => {
                    let by = (at - *from) / scale;
                    let (x, y) = if free {
                        (vec![], vec![])
                    } else {
                        self.lines(s, &[&start.id])
                    };
                    let mut r = *rect;
                    for (upright, lines) in [(true, x), (false, y)] {
                        let (s, d) = if upright {
                            (side.0, by.x)
                        } else {
                            (side.1, by.y)
                        };
                        if s == 0 {
                            continue;
                        }
                        let edge = match (s, upright) {
                            (-1, true) => &mut r.min.x,
                            (-1, false) => &mut r.min.y,
                            (_, true) => &mut r.max.x,
                            (_, false) => &mut r.max.y,
                        };
                        *edge = (*edge + d).round();
                        if let Some((d, line)) = hold(&lines, &[*edge], REACH / scale) {
                            *edge += d;
                            self.menus.guides.push((upright, line));
                        }
                    }
                    // Shift keeps its shape.
                    if mods.shift && side.0 != 0 && side.1 != 0 && rect.height() > 0.0 {
                        let high = r.width() * rect.height() / rect.width().max(1.0);
                        if side.1 < 0 {
                            r.min.y = r.max.y - high
                        } else {
                            r.max.y = r.min.y + high
                        }
                    }
                    r = Rect::from_min_max(
                        r.min.min(r.max - Vec2::splat(4.0)),
                        r.max.max(r.min + Vec2::splat(4.0)),
                    );
                    let new = sized(start, *rect, r, *side);
                    self.change(doc, |s| {
                        if let Some(i) = s.at(&start.id) {
                            s.elements[i] = new;
                        }
                    });
                }
            }
        }
        if ui.input(|i| i.pointer.any_down()) {
            self.menus.pull = Some(pull);
        } else {
            self.menus.guides.clear();
            doc.menu_desk.commit();
        }
    }

    /// What pulling from here does.
    fn grab(&mut self, s: &Screen, from: Pos2, more: bool) -> Pull {
        if let (Some(side), Some(id)) = (self.handle(s, from), self.menus.chosen.first().cloned())
            && let (Some(e), Some(rect)) = (s.get(&id), self.rect_of(&id))
        {
            return Pull::Size {
                start: Box::new(e.clone()),
                rect,
                side,
                from,
            };
        }
        // Inside of what is chosen, that is what moves.
        let area = self.menus.area;
        let on = self.menus.chosen.iter().any(|id| {
            self.rect_of(id)
                .is_some_and(|r| run::on_screen(area, r).contains(from))
        });
        if !on {
            match self.under(s, from) {
                Some(id) => self.pick(id, more),
                None => return Pull::Around(from),
            }
        }
        // What moves with something around it isn't moved twice.
        let chosen = &self.menus.chosen;
        let start: Vec<Element> = s
            .elements
            .iter()
            .filter(|e| {
                chosen.contains(&e.id) && !e.locked && !chosen.iter().any(|c| s.lies_in(&e.id, c))
            })
            .cloned()
            .collect();
        if let [one] = &start[..]
            && s.get(&one.parent).is_some_and(|p| p.flow != Flow::Free)
        {
            return Pull::Sort(one.id.clone());
        }
        let all = start
            .iter()
            .filter_map(|e| self.rect_of(&e.id))
            .reduce(|a, b| a.union(b));
        match all {
            Some(all) => Pull::Move { start, all, from },
            None => Pull::Around(from),
        }
    }

    /// In a row or column, something pulled over another one takes its place.
    fn sort(&mut self, doc: &mut Doc, s: &Screen, id: &str, at: Pos2) {
        let (area, Some(me)) = (self.menus.area, s.get(id)) else {
            return;
        };
        let other = self.menus.placed.iter().find(|q| {
            let e = &s.elements[q.e];
            e.parent == me.parent
                && e.id != id
                && !q.key.contains('#')
                && run::on_screen(area, q.rect).contains(at)
        });
        let Some(to) = other.map(|q| s.elements[q.e].id.clone()) else {
            return;
        };
        // Only when it would be under the mouse then, or the two would change places all the time.
        let (Some(a), Some(b)) = (
            self.rect_of(id).map(|r| run::on_screen(area, r)),
            self.rect_of(&to).map(|r| run::on_screen(area, r)),
        ) else {
            return;
        };
        let past = |from: f32, to: f32, size: f32, at: f32| {
            if to > from {
                at > to - size
            } else {
                at < to + size
            }
        };
        let row = (a.center().y - b.center().y).abs() < (a.center().x - b.center().x).abs();
        if !(if row {
            past(a.left(), b.right(), a.width(), at.x)
        } else {
            past(a.top(), b.bottom(), a.height(), at.y)
        }) {
            return;
        }
        self.change(doc, |s| {
            if let (Some(i), Some(j)) = (s.at(id), s.at(&to)) {
                let e = s.elements.remove(i);
                s.elements.insert(j, e);
            }
        });
    }

    /// Edges and middles that moving things hold on to, except their own: upright ones, then level ones.
    fn lines(&self, s: &Screen, moving: &[&str]) -> (Vec<f32>, Vec<f32>) {
        let size = layout::field(self.menus.area.size()).0;
        let (mut x, mut y) = (
            vec![0.0, 40.0, size.x * 0.5, size.x - 40.0, size.x],
            vec![0.0, 40.0, size.y * 0.5, size.y - 40.0, size.y],
        );
        for q in &self.menus.placed {
            let e = &s.elements[q.e];
            if moving.iter().any(|m| e.id == *m || s.lies_in(&e.id, m)) {
                continue;
            }
            x.extend([q.rect.left(), q.rect.center().x, q.rect.right()]);
            y.extend([q.rect.top(), q.rect.center().y, q.rect.bottom()]);
        }
        (x, y)
    }

    /// The bar above the screen.
    fn canvas_tools(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let bar = Rect::from_min_size(r.min, vec2(r.width(), 44.0));
        w::float(ui, &c, bar, 22.0);
        let y = bar.center().y;
        let place = Rect::from_min_max(
            pos2(bar.left() + 10.0, y - 15.0),
            pos2(bar.right() - 10.0, y + 15.0),
        );
        let many = self.menus.chosen.len();
        ui.scope_builder(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let now = SHAPES.iter().find(|s| s.1 == self.menus.window).map_or("", |s| s.0);
            let a = w::pick(ui, &c, now, None).on_hover_text("The shape of the window to try it in");
            w::menu(&c, &a, 170.0, |ui| {
                for (name, size) in SHAPES {
                    if w::entry(ui, &c, name, "", name == now) {
                        self.menus.window = size;
                    }
                }
            });
            let words = format!("{:.0}%", self.menus.zoom * 100.0);
            if w::small(ui, &c, &words, "Turn the wheel to come closer, pull with the right button to move. Click to see it all again (F)").clicked() {
                (self.menus.zoom, self.menus.pan) = (1.0, Vec2::ZERO);
            }
            for (name, keys, path, on) in [("Hold on to edges and middles", "G", icon::MAGNET, self.menus.magnet), ("Show hidden parts too", "", icon::EYE, self.menus.all)] {
                let (q, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                if w::tool(ui, &c, q.center(), name, keys, path, on) {
                    if keys.is_empty() { self.menus.all ^= true } else { self.menus.magnet ^= true }
                }
            }
            if many > 0 && self.menus.trying.is_none() && ui.available_width() > 300.0 {
                for (i, (name, path)) in ALIGN.iter().enumerate() {
                    let (q, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    if w::tool(ui, &c, q.center(), name, "", path, false) {
                        self.align(doc, i);
                    }
                }
            }
            if many > 1 {
                w::aside(ui, &c, &format!("{many} chosen"));
            }
        });
    }

    /// Put what is chosen at a side or in the middle: of each other, or of what a single one lies in.
    fn align(&mut self, doc: &mut Doc, how: usize) {
        let s = doc.menu_desk.sheet.clone();
        let all: Vec<(String, Rect)> = self
            .menus
            .chosen
            .iter()
            .filter(|id| {
                s.get(id)
                    .is_some_and(|e| s.get(&e.parent).is_none_or(|p| p.flow == Flow::Free))
            })
            .filter_map(|id| Some((id.clone(), self.rect_of(id)?)))
            .collect();
        let Some(whole) = (match &all[..] {
            [(id, _)] => s.get(id).map(|e| {
                self.rect_of(&e.parent).unwrap_or(Rect::from_min_size(
                    Pos2::ZERO,
                    layout::field(self.menus.area.size()).0,
                ))
            }),
            _ => all.iter().map(|a| a.1).reduce(|a, b| a.union(b)),
        }) else {
            return;
        };
        let mut moves: Vec<(String, Vec2)> = vec![];
        if how < 6 {
            for (id, r) in &all {
                let by = match how {
                    0 => vec2(whole.left() - r.left(), 0.0),
                    1 => vec2(whole.center().x - r.center().x, 0.0),
                    2 => vec2(whole.right() - r.right(), 0.0),
                    3 => vec2(0.0, whole.top() - r.top()),
                    4 => vec2(0.0, whole.center().y - r.center().y),
                    _ => vec2(0.0, whole.bottom() - r.bottom()),
                };
                moves.push((id.clone(), by));
            }
        } else if all.len() > 2 {
            // The same space between all of them.
            let side = how == 6;
            let (from, size) = (
                |r: &Rect| if side { r.left() } else { r.top() },
                |r: &Rect| if side { r.width() } else { r.height() },
            );
            let mut all = all;
            all.sort_by(|a, b| from(&a.1).total_cmp(&from(&b.1)));
            let gap = (size(&whole) - all.iter().map(|a| size(&a.1)).sum::<f32>())
                / (all.len() - 1) as f32;
            let mut at = from(&whole);
            for (id, r) in all {
                let d = at - from(&r);
                moves.push((id, if side { vec2(d, 0.0) } else { vec2(0.0, d) }));
                at += size(&r) + gap;
            }
        }
        self.change(doc, |s| {
            for (id, by) in moves {
                if let Some(i) = s.at(&id) {
                    shift(&mut s.elements[i], by);
                }
            }
        });
        doc.menu_desk.commit();
    }
}

const ALIGN: [(&str, &str); 8] = [
    ("Left sides", "M4 4v16M8 8h12M8 16h7"),
    (
        "Middles side by side",
        "M12 4v4M12 10v4M12 18v2M5 9h14M8 16h8",
    ),
    ("Right sides", "M20 4v16M4 8h12M9 16h7"),
    ("Top sides", "M4 4h16M8 8v12M16 8v7"),
    (
        "Middles one above the other",
        "M4 12h4M10 12h4M18 12h2M9 5v14M16 8v8",
    ),
    ("Bottom sides", "M4 20h16M8 4v12M16 9v7"),
    (
        "Same space between, side by side",
        "M4 4v16M20 4v16M10 8h4v8h-4z",
    ),
    (
        "Same space between, one above the other",
        "M4 4h16M4 20h16M8 10h8v4H8z",
    ),
];

/// The points that a part can be pulled at, in points of the window.
fn sides(e: &Element, r: Rect) -> Vec<((i8, i8), Pos2)> {
    let wide = matches!(e.stretch, Stretch::Width | Stretch::Both);
    let high = matches!(e.stretch, Stretch::Height | Stretch::Both);
    let small = r.width().min(r.height()) < 26.0;
    SIDES
        .iter()
        .filter(|(x, y)| {
            !(wide && *x != 0
                || high && *y != 0
                || small && *x != 0 && *y != 0 && r.width().max(r.height()) < 26.0)
        })
        .map(|(x, y)| {
            (
                (*x, *y),
                r.center() + vec2(*x as f32 * r.width(), *y as f32 * r.height()) * 0.5,
            )
        })
        .collect()
}

/// The closest of these lines to one of the edges: how far it is, and where the line is.
fn hold(lines: &[f32], edges: &[f32], reach: f32) -> Option<(f32, f32)> {
    let all = lines
        .iter()
        .flat_map(|l| edges.iter().map(move |e| (l - e, *l)));
    all.filter(|(d, _)| d.abs() <= reach)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// The part with its new size, so that the side that wasn't pulled stays where it is.
fn sized(e: &Element, old: Rect, new: Rect, side: (i8, i8)) -> Element {
    let mut e = e.clone();
    let (sx, sy) = e.at.sides();
    let off = |s: i8, low: f32, high: f32| match s {
        -1 => low,
        0 => (low + high) * 0.5,
        _ => -high,
    };
    if side.0 != 0 {
        e.w = new.width().round();
        e.x += off(sx, new.left() - old.left(), new.right() - old.right());
    }
    if side.1 != 0 {
        e.h = new.height().round();
        e.y += off(sy, new.top() - old.top(), new.bottom() - old.bottom());
    }
    e
}

/// What the mouse and keys do in a screen that is tried out.
fn hand(ui: &Ui, a: &egui::Response) -> run::Hand {
    let over = a.contains_pointer() || a.is_pointer_button_down_on();
    ui.input(|i| {
        let mut h = run::Hand {
            at: i.pointer.interact_pos().filter(|_| over),
            moved: i.pointer.delta() != Vec2::ZERO,
            down: over && i.pointer.primary_down(),
            pressed: over && i.pointer.primary_pressed(),
            released: i.pointer.primary_released(),
            wheel: if over { i.smooth_scroll_delta().y } else { 0.0 },
            ..Default::default()
        };
        for e in &i.events {
            match e {
                egui::Event::Text(t) => h.text += t,
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } => h.erase += 1,
                egui::Event::Key {
                    key: egui::Key::Enter | egui::Key::Escape,
                    pressed: true,
                    ..
                } => h.done = true,
                _ => {}
            }
        }
        h
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Anchor;

    #[test]
    fn the_other_side_stays_where_it_is() {
        let room = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
        for (at, _) in Anchor::ALL {
            let e = Element {
                at: *at,
                x: 30.0,
                y: 20.0,
                w: 200.0,
                h: 100.0,
                ..Default::default()
            };
            let old = layout::held(&e, vec2(e.w, e.h), room);
            for side in SIDES {
                let mut new = old;
                if side.0 < 0 {
                    new.min.x -= 40.0
                } else if side.0 > 0 {
                    new.max.x += 40.0
                }
                if side.1 < 0 {
                    new.min.y -= 20.0
                } else if side.1 > 0 {
                    new.max.y += 20.0
                }
                let n = sized(&e, old, new, side);
                assert_eq!(
                    layout::held(&n, vec2(n.w, n.h), room),
                    new,
                    "{at:?} {side:?}"
                );
            }
            let mut moved = e.clone();
            shift(&mut moved, vec2(7.0, -5.0));
            assert_eq!(
                layout::held(&moved, vec2(200.0, 100.0), room),
                old.translate(vec2(7.0, -5.0)),
                "{at:?}"
            );
        }
        assert_eq!(hold(&[10.0, 50.0], &[47.0, 12.0], 5.0), Some((-2.0, 10.0)));
        assert_eq!(hold(&[10.0], &[47.0], 5.0), None);
    }
}

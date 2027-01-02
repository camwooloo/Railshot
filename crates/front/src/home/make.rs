//! The page behind the plus: dials for everything about a game, and the sentence that they make.

use super::frame::{Frame, Shown, Spot};
use super::*;
use crate::themes::{Choice, Dial, Face, SHOWN};

/// What one dial shows right now.
struct Now {
    label: &'static str,
    name: &'static str,
    face: Face,
    at: usize,
    count: usize,
}

/// Half the width of a dial.
const SIZE: f32 = 84.0;

impl Home {
    /// The dials after the first one, which says what to make.
    pub(super) fn dials(&self) -> &'static [Dial] {
        JOBS[self.job].dials
    }

    fn point(&self, d: &Dial) -> usize {
        self.points.get(d.name).copied().unwrap_or(0).min(d.all.len() - 1)
    }

    fn chosen(&self, d: &Dial) -> &'static Choice {
        &d.all[self.point(d)]
    }

    fn look_at_dial(&self, i: usize) -> Now {
        if i == 0 {
            return Now { label: "Make", name: JOBS[self.job].name, face: Face::Icon(JOBS[self.job].icon), at: self.job, count: JOBS.len() };
        }
        let d = &self.dials()[i - 1];
        let k = self.chosen(d);
        Now { label: d.name, name: k.name, face: k.face, at: self.point(d), count: d.all.len() }
    }

    /// Point somewhere else with a dial. 0 is the one that says what to make.
    pub(super) fn set_dial(&mut self, i: usize, to: usize) {
        if i == 0 {
            self.job = to % JOBS.len();
        } else if let Some(d) = self.dials().get(i - 1) {
            self.points.insert(d.name, to % d.all.len());
        }
        (self.own, self.shows) = (None, None);
    }

    pub(super) fn turn(&mut self, i: usize, by: isize) {
        let n = self.look_at_dial(i);
        *self.turned.entry(n.label).or_insert(n.at as f32) += by as f32;
        self.set_dial(i, (n.at as isize + by).rem_euclid(n.count as isize) as usize);
        self.changed.0 = i;
    }

    /// The picture that fits the dials.
    pub(super) fn scenery(&self) -> &'static str {
        let all = SHOWN.iter().filter_map(|s| self.dials().iter().find(|d| d.name == *s));
        let pictures = all.filter_map(|d| if let Face::Picture(p) = self.chosen(d).face { Some(p) } else { None });
        pictures.into_iter().next().unwrap_or("gaslight-lanes")
    }

    fn pieces(&self) -> Vec<(Option<usize>, &'static str)> {
        let chosen: Vec<usize> = self.dials().iter().map(|d| self.point(d)).collect();
        themes::sentence(&JOBS[self.job], &chosen)
    }

    pub(super) fn sentence(&self) -> String {
        self.own.clone().unwrap_or_else(|| self.pieces().iter().map(|p| p.1).collect())
    }

    /// The sentence, which can be changed by hand too, and what to do with it.
    pub(super) fn sentence_card(&mut self, ui: &mut Ui, r: Rect, time: f64, wish: &mut Option<Do>) {
        let c = self.colours;
        let mut words = self.sentence();
        let size = if words.len() > 190 { 18.0 } else { 20.0 };
        // What comes from a dial has a line below it, and shines for a moment after that dial was turned.
        let marked: Vec<(usize, bool)> = if self.own.is_some() { vec![] } else { self.pieces().iter().map(|p| (p.1.len(), p.0.is_some())).collect() };
        let fresh = (1.0 - (time - self.changed.1) as f32 / 1.1).clamp(0.0, 1.0);
        let lit = self.changed.0.checked_sub(1).and_then(|d| self.pieces().iter().position(|p| p.0 == Some(d)));
        if fresh > 0.0 && lit.is_some() {
            ui.ctx().request_repaint();
        }
        let mut lay = move |ui: &Ui, t: &dyn egui::TextBuffer, wrap: f32| {
            let text = t.as_str();
            let mut job = look::job("", size, 500.0, c.ink, wrap);
            let plain = job.sections.pop().map(|s| s.format).unwrap_or_default();
            if marked.iter().map(|m| m.0).sum::<usize>() != text.len() {
                job.append(text, 0.0, plain);
                return ui.painter().layout_job(job);
            }
            let mut from = 0;
            for (i, (long, dial)) in marked.iter().enumerate() {
                let mut f = plain.clone();
                if *dial {
                    f.underline = Stroke::new(2.0, ORANGE.gamma_multiply(0.5));
                    if lit == Some(i) {
                        f.background = ORANGE.gamma_multiply(0.3 * fresh);
                    }
                }
                job.append(&text[from..from + long], 0.0, f);
                from += long;
            }
            ui.painter().layout_job(job)
        };
        let inner = r.width() - 52.0;
        let field = Rect::from_min_size(r.min + vec2(26.0, 22.0), vec2(inner, 104.0));
        let edited = ui
            .scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                egui::ScrollArea::vertical().id_salt("sentence").auto_shrink(false).show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(&mut words).id(Id::unique("sentence")).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(inner).desired_rows(3).layouter(&mut lay);
                    let a = ui.add(edit);
                    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "What to ask"));
                    a.changed()
                })
            })
            .inner
            .inner;
        if edited {
            self.own = Some(words.clone());
        }

        let y = r.bottom() - 72.0;
        let copied = time - self.copied < 3.0;
        let (a, q) = look::pill(ui, &c, pos2(r.left() + 24.0, y), false, 50.0, Kind::Main, Some(if copied { icon::CHECK } else { icon::COPY }), if copied { "Copied, paste it" } else { "Copy for your AI" });
        if a.clicked() {
            ui.ctx().copy_text(words);
            self.copied = time;
            ui.ctx().request_repaint_after(Duration::from_secs_f64(3.05));
        }
        let mut x = q.right() + 10.0;
        if self.own.is_some() {
            if look::pill(ui, &c, pos2(x, y), false, 50.0, Kind::Plain, Some(icon::UNDO), "Back to the dials").0.clicked() {
                (self.own, self.shows) = (None, None);
            }
        } else if let Some(g) = self.base() {
            let (a, q) = look::pill(ui, &c, pos2(x, y), false, 50.0, Kind::Plain, Some(icon::GAMES), &format!("Start from {}", g.name));
            if a.on_hover_text("Opens this starter game, to change it by hand or with your AI").clicked() {
                *wish = Some(game(g.id, false));
            }
            x = q.right() + 10.0;
            if look::pill(ui, &c, pos2(x, y), false, 50.0, Kind::Plain, None, "Empty scene").0.clicked() {
                *wish = Some(game("blank", false));
            }
        }
        if look::round_button(ui, &c, "Surprise me", pos2(r.right() - 49.0, y + 25.0), 50.0, icon::DICE, Some(c.fill)).on_hover_text("Surprise me").clicked() {
            let mut n = (time * 1000.0) as u64 | 1;
            for i in 1..=self.dials().len() {
                // Any numbers will do, as long as they differ.
                n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let d = self.look_at_dial(i);
                self.turn(i, (n >> 33) as isize % d.count as isize);
            }
            self.changed.0 = 0;
        }
    }

    /// The starter game that comes closest to what the dials say.
    fn base(&self) -> Option<&'static themes::Game> {
        let d = self.dials().first().filter(|_| self.job == 0)?;
        GAMES.iter().find(|g| g.id == self.chosen(d).game)
    }

    pub(super) fn all_dials(&mut self, ui: &mut Ui, all: Rect, m: &Frame, wish: &mut Option<Do>) {
        let count = self.dials().len() + 1;
        let middle = (all.left() + RAIL + all.right()) * 0.5;
        for i in 0..count {
            // The first dial may just have been turned to something with fewer of them.
            if i > self.dials().len() {
                break;
            }
            let (seen, way) = m.come(Spot::Make, 0.045 * i as f32);
            if seen > 0.0 {
                let at = pos2(middle + (i as f32 - (count - 1) as f32 * 0.5) * 247.0, all.bottom() - 194.0 + way * 190.0);
                self.layer(ui, all, seen, |h, ui| h.dial(ui, i, at, 1.0 - 0.4 * way, wish));
            }
        }
    }

    fn dial(&mut self, ui: &mut Ui, i: usize, at: Pos2, scale: f32, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let before = self.look_at_dial(i);
        let (label, count) = (before.label, before.count);
        let size = SIZE * scale;
        let r = Rect::from_center_size(at, Vec2::splat(size * 2.0));
        look::shadow(&p, &c, r, size, 12, 34, 0.16);
        p.circle_filled(at, size, c.panel);
        let a = ui.interact(r, ui.scope_id().with(("dial", label)), Sense::click_and_drag());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{label}: {}", before.name)));
        let time = ui.input(|i| i.time);
        let mut by = 0;
        if a.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            // The wheel turns it too.
            let wheel: f32 = ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
            if wheel != 0.0 {
                by = -wheel.signum() as isize;
            }
        }
        // A press on a dot goes there, one in the middle shows all there is, and it can be turned with the mouse held down.
        if let Some(m) = a.interact_pointer_pos()
            && (a.dragged() || a.clicked())
        {
            let far = (m - at).length() / scale;
            if far > 60.0 || (a.dragged() && far > 18.0) {
                let angle = ((m - at).angle() / std::f32::consts::TAU + 0.25).rem_euclid(1.0) * count as f32;
                let to = angle.round() as usize % count;
                by = (to as isize - before.at as isize).rem_euclid(count as isize);
                if by > count as isize / 2 {
                    by -= count as isize;
                }
            } else if a.clicked() {
                *wish = Some(Do::Pop(Pop::Pick(i)));
            }
        }
        if a.has_focus() {
            let (on, back) = ui.input(|i| (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown)));
            if on != back {
                by = if on { 1 } else { -1 };
            }
            look::focus(&p, &a, r, size);
        }
        let y = at.y + 114.0;
        for (name, path, side, step) in [("Back", icon::LEFT, -87.0, -1), ("Next", icon::RIGHT, 87.0, 1)] {
            if look::round_button(ui, &c, &format!("{label}: {name}"), pos2(at.x + side, y), 40.0, path, Some(c.panel)).clicked() {
                by = step;
            }
        }
        if by != 0 {
            self.turn(i, by);
            self.changed.1 = time;
        }

        let now = self.look_at_dial(i);
        for d in 0..count {
            let dir = Vec2::angled((d as f32 / count as f32 - 0.25) * std::f32::consts::TAU);
            p.circle_filled(at + dir * 72.0 * scale, if count > 16 { 2.6 } else { 3.2 } * scale, if d == now.at { ORANGE } else { c.dots });
        }
        let inside = Rect::from_center_size(at, Vec2::splat(118.0 * scale));
        self.face(ui, now.face, inside, inside.width() * 0.5, 42.0 * scale);
        // Whatever else has moved the dial, the pointer takes the short way there.
        let turned = self.turned.entry(label).or_insert(now.at as f32);
        let off = (now.at as f32 - *turned).rem_euclid(count as f32);
        *turned += if off > count as f32 * 0.5 { off - count as f32 } else { off };
        let turn = spring(ui.ctx(), ui.scope_id().with(("turn", label)), *turned) / count as f32;
        let dir = Vec2::angled((turn - 0.25) * std::f32::consts::TAU);
        for (width, color) in [(11.0, c.tile), (7.5, ORANGE)] {
            let ends = [at + dir * 51.0 * scale, at + dir * 35.0 * scale];
            p.line_segment(ends, Stroke::new(width * scale, color));
            for e in ends {
                p.circle_filled(e, width * 0.5 * scale, color);
            }
        }
        look::text(&p, pos2(at.x, y - 11.0), Align2::CENTER_CENTER, label, 14.0, 400.0, c.muted);
        // Long names get a little smaller instead of running into the buttons.
        let g = look::galley(&p, now.name, 17.0, 500.0, c.ink, f32::INFINITY);
        let size = (17.0 * 128.0 / g.size().x).min(17.0);
        look::text(&p, pos2(at.x, y + 9.0), Align2::CENTER_CENTER, now.name, size, 500.0, c.ink);
    }

    /// What a choice looks like, in any shape.
    fn face(&self, ui: &Ui, f: Face, r: Rect, corner: f32, size: f32) {
        let p = ui.painter();
        p.rect_filled(r, look::round(corner), self.colours.tile);
        match f {
            Face::Icon(d) => look::icon(p, d, r.center(), size, 1.5, HOT),
            Face::Picture(id) => {
                if let Some(t) = look::small_picture(ui.ctx(), id) {
                    look::picture(p, t, r, corner, Color32::WHITE);
                }
            }
            Face::Cast(i) => look::cast(p, i, r, corner, Color32::WHITE),
        }
    }

    /// Everything that a dial can point at, in a grid. How high that is stands in `grid_height`.
    pub(super) fn grid(&mut self, ui: &mut Ui, r: Rect, i: usize) {
        let c = self.colours;
        let now = self.look_at_dial(i);
        let all: Vec<(&str, Face)> = if i == 0 { JOBS.iter().map(|j| (j.name, Face::Icon(j.icon))).collect() } else { self.dials()[i - 1].all.iter().map(|k| (k.name, k.face)).collect() };
        let width = (r.width() - 12.0 * (ACROSS - 1) as f32) / ACROSS as f32;
        for (n, (name, face)) in all.into_iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2((n % ACROSS) as f32 * (width + 12.0), (n / ACROSS) as f32 * HIGH), vec2(width, HIGH - 32.0));
            let a = look::tap(ui, name, Rect::from_min_max(q.min, q.max + vec2(0.0, 24.0)));
            self.face(ui, face, q, 18.0, 30.0);
            let (p, lit) = (ui.painter(), look::lit(ui, &a));
            if n == now.at || lit > 0.0 {
                p.rect_stroke(q.expand(2.0), look::round(20.0), Stroke::new(3.0, ORANGE.gamma_multiply(if n == now.at { 1.0 } else { lit * 0.6 })), egui::StrokeKind::Outside);
            }
            look::text(p, pos2(q.center().x, q.bottom() + 14.0), Align2::CENTER_CENTER, name, 14.0, 500.0, c.ink);
            look::focus(p, &a, q, 18.0);
            if a.clicked() {
                let by = (n as isize - now.at as isize).rem_euclid(now.count as isize);
                self.turn(i, if by > now.count as isize / 2 { by - now.count as isize } else { by });
                self.changed.1 = ui.input(|i| i.time);
                self.pop = None;
            }
        }
    }

    pub(super) fn grid_height(&self, i: usize) -> f32 {
        self.look_at_dial(i).count.div_ceil(ACROSS) as f32 * HIGH - 6.0
    }
    pub(super) fn dial_name(&self, i: usize) -> &'static str {
        self.look_at_dial(i).label
    }

    /// Turn the dials to a game of this kind with this theme.
    pub(super) fn take_idea(&mut self, kind: usize, theme: usize) {
        self.set_dial(0, 0);
        for (name, to) in [("Kind of game", kind), ("Theme", theme)] {
            if let Some(i) = self.dials().iter().position(|d| d.name == name) {
                self.set_dial(i + 1, to);
            }
        }
        self.pictures[1].0 = Shown::Nothing;
    }
}

/// How many stand beside each other in the grid, and how high a row is.
const ACROSS: usize = 6;
const HIGH: f32 = 106.0;

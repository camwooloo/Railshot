//! Badges in the designer: layers on the left, the badge itself in the middle, its timeline below, and all settings on
//! the right. AI tools work on the same badge, so what they change shows at once.

use super::super::widgets::{self as w, Kind as Button, Palette, icon, look};
use super::super::{Action, Editor, Facts};
use super::{BADGE, Go};
use crate::doc::Doc;
use crate::menu::badge::{
    self, Badge, Cut, Ease, Finish, Layer, Move, Style, What, bake, play, shape,
};
use crate::scene::Rgb;
use egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, Painter, Pos2, Rect, Sense, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};
use std::sync::{Arc, OnceLock};

/// How high a row of the timeline is, and how wide the names beside it are.
const ROW: f32 = 25.0;
const SIDE: f32 = 128.0;

pub struct Room {
    pub on: bool,
    pub chosen: Option<String>,
    /// The chosen thing on the timeline.
    pub step: Option<usize>,
    time: f32,
    playing: bool,
    /// It stands as it is once everything has happened.
    rest: bool,
    again: bool,
    pale: bool,
    magnet: bool,
    /// The list of all badges takes the place of the layers.
    all: bool,
    pull: Option<Pull>,
    line: Option<Line>,
    down: f32,
    /// Whose row the timeline went to last.
    followed: Option<String>,
    name: Option<String>,
    shelf: Vec<(String, bool, Arc<Badge>)>,
    read: f64,
    seen: bool,
    area: Rect,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            on: false,
            chosen: None,
            step: None,
            time: 0.0,
            playing: false,
            rest: true,
            again: false,
            pale: false,
            magnet: true,
            all: false,
            pull: None,
            line: None,
            down: 0.0,
            followed: None,
            name: None,
            shelf: vec![],
            read: -9.0,
            seen: false,
            area: Rect::NOTHING,
        }
    }
}

impl Room {
    pub fn forget(&mut self) {
        self.read = -9.0;
    }
    /// As somebody would leave it, for tests and pictures.
    #[cfg(test)]
    pub fn show(&mut self, chosen: &str, step: Option<usize>, all: bool) {
        (self.chosen, self.step, self.all) = (
            Some(chosen.to_string()).filter(|c| !c.is_empty()),
            step,
            all,
        );
        if step.is_some() {
            (self.time, self.rest, self.playing) = (0.42, false, false);
        }
        self.seen = true;
    }
    #[cfg(test)]
    pub fn middle(&self) -> Pos2 {
        self.area.center()
    }
}

/// What the mouse does with the chosen layer, and how that was before.
#[derive(Clone)]
struct Pull {
    how: How,
    from: Pos2,
    old: Layer,
}
#[derive(Clone, Copy, PartialEq)]
enum How {
    Move,
    Size,
    Turn,
}
/// What it does on the timeline.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    Time,
    Start(f32),
    End,
}

/// The outlines of all shapes for small pictures, worked out once.
fn small(name: &str) -> &'static [Vec<Pos2>] {
    static ALL: OnceLock<Vec<(&str, Vec<Vec<Pos2>>)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        shape::NAMES
            .iter()
            .map(|(n, _)| {
                (
                    *n,
                    shape::outlines(&Layer {
                        shape: n.to_string(),
                        w: 20.0,
                        h: 20.0,
                        ..Default::default()
                    }),
                )
            })
            .collect()
    });
    all.iter().find(|a| a.0 == name).map_or(&[], |a| &a.1)
}

fn sketch(p: &Painter, name: &str, at: Pos2, size: f32, c: Color32) {
    if let Some(i) = name
        .strip_prefix("icon:")
        .and_then(crate::menu::paint::icon)
    {
        return look::icon(p, i.2, at, size, 1.6, c);
    }
    let all = small(name);
    if all.is_empty() {
        return look::icon(
            p,
            "M4 18c4-14 8 4 16-12M3 18h3v3H3zM18 4h3v3h-3z",
            at,
            size,
            1.6,
            c,
        );
    }
    for o in all {
        p.add(egui::Shape::closed_line(
            o.iter().map(|q| at + q.to_vec2() * size / 22.0).collect(),
            Stroke::new(1.5, c),
        ));
    }
}

fn step_color(w: What) -> Color32 {
    match w {
        What::Join => w::BLUE,
        What::Appear | What::Arrive => w::LEAF,
        What::Shatter | What::Shake => w::RED,
        What::Flash | What::Glow | What::Shine => Color32::from_rgb(0xe0, 0x9a, 0x1f),
        What::Trace | What::Rings => Color32::from_rgb(0x8d, 0x6b, 0xf0),
        What::Sparks => look::HOT,
        What::Sound => Color32::from_rgb(0x1f, 0xa7, 0xa0),
    }
}

fn what_icon(what: What) -> &'static str {
    match what {
        What::Join => "M3 5h7v14H3zM14 5h7v14h-7z",
        What::Appear => icon::EYE,
        What::Arrive => "M12 3v13M7 11l5 5 5-5M5 21h14",
        What::Flash => icon::SUN,
        What::Glow => icon::LAMP,
        What::Rings => "M12 9a3 3 0 1 0 .01 0M12 4a8 8 0 1 0 .01 0",
        What::Sparks => icon::SPARK,
        What::Trace => "M4 12a8 8 0 0 1 8-8M12 4h.01M20 12a8 8 0 0 1-4 7",
        What::Shine => "M5 19L19 5M9 20L20 9M4 14L14 4",
        What::Shake => "M4 8l3 8 3-8 3 8 3-8 3 8",
        What::Sound => icon::MUSIC,
        What::Shatter => "M12 3l-2 6 4 3-3 9M4 6l3 3M20 7l-3 2M4 18l3-2M20 17l-3-2",
    }
}

/// What a click on a badge means.
fn hit(b: &Badge, at: Pos2) -> Option<String> {
    let inside = |c: &[Pos2], p: Pos2| {
        (0..c.len()).fold(false, |on, i| {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            on ^ ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)
        })
    };
    b.layers
        .iter()
        .rev()
        .filter(|l| !l.hidden)
        .find(|l| {
            let p = at - vec2(l.x, l.y);
            shape::outlines(l).iter().any(|c| inside(c, p))
        })
        .map(|l| l.id.clone())
}

fn bounds(l: &Layer) -> Rect {
    Rect::from_points(&shape::outlines(l).concat()).translate(vec2(l.x, l.y))
}

impl Editor {
    pub(super) fn open_badge(&mut self, doc: &mut Doc, go: Go) -> Result<(), String> {
        match go {
            Go::Badge(name) => doc.badge_desk.open(&name)?,
            Go::NewBadge(from) => {
                let taken = badge::names(&doc.badge_desk.folder);
                let like = from.clone().unwrap_or("badge".into());
                let name = (1..)
                    .map(|n| {
                        if n == 1 {
                            like.clone()
                        } else {
                            format!("{like}-{n}")
                        }
                    })
                    .find(|n| !taken.contains(n))
                    .unwrap_or_default();
                let b = match from {
                    Some(f) => badge::load(&doc.badge_desk.folder, &f)?,
                    None => {
                        let layer = |id: &str, w: f32, h: f32, material: &str| Layer {
                            id: id.into(),
                            w,
                            h,
                            round: 6.0,
                            material: material.into(),
                            shadow: 0.5,
                            ..Default::default()
                        };
                        let layers = vec![
                            Layer {
                                finish: Finish::Glass,
                                ..layer("plate", 150.0, 164.0, "smoke")
                            },
                            Layer {
                                fold: 0.6,
                                depth: 10.0,
                                ..layer("frame", 122.0, 136.0, "gold")
                            },
                            Layer {
                                sunk: true,
                                depth: 5.0,
                                ..layer("field", 92.0, 104.0, "steel")
                            },
                        ];
                        let mut b = Badge {
                            layers,
                            ..Default::default()
                        };
                        b.animate(Style::Assemble);
                        b
                    }
                };
                doc.badge_desk.begin(&name, b);
            }
            _ => {}
        }
        self.menus.badges = Room {
            on: true,
            again: self.menus.badges.again,
            pale: self.menus.badges.pale,
            all: self.menus.badges.all,
            ..Default::default()
        };
        self.menus.problem = None;
        Ok(())
    }

    /// The two halves of this page. Gives back where the head goes on.
    pub(super) fn screens_or_badges(&mut self, ui: &mut Ui, head: Rect) -> f32 {
        let (c, y) = (self.colours, head.center().y);
        let mut x = head.left();
        let whole = Rect::from_min_size(pos2(x, y - 20.0), vec2(176.0, 40.0));
        ui.painter().rect_filled(whole, look::round(20.0), c.panel);
        for (on, words) in [(false, "Screens"), (true, "Badges")] {
            let q = Rect::from_min_size(pos2(x + 4.0, y - 16.0), vec2(83.0, 32.0));
            let a = look::tap(ui, words, q);
            let now = self.menus.badges.on == on;
            let p = ui.painter();
            p.rect_filled(
                q,
                look::round(16.0),
                if now {
                    c.main
                } else {
                    c.ink.gamma_multiply(0.06 * look::lit(ui, &a))
                },
            );
            look::text(
                p,
                q.center(),
                Align2::CENTER_CENTER,
                words,
                14.5,
                550.0,
                if now { c.on_main } else { c.ink },
            );
            look::focus(p, &a, q, 16.0);
            if a.clicked() {
                (self.menus.badges.on, self.menus.trying, self.menus.problem) = (on, None, None);
            }
            x = q.right() + 1.0;
        }
        whole.right() + 18.0
    }

    /// Change the open badge. What isn't allowed stays as it was, and the reason is shown.
    fn change_badge(&mut self, doc: &mut Doc, f: impl FnOnce(&mut Badge)) {
        self.menus.problem = doc.badge_desk.edit(f).err();
    }

    fn save_badge(&mut self, doc: &mut Doc) -> Action {
        self.forget_menus();
        Action::Note(doc.badge_desk.save().map_or_else(
            |e| format!("It could not be saved: {e}"),
            |f| format!("Saved {f}"),
        ))
    }

    pub(super) fn badge_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        _: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        if !doc.badge_desk.is_open()
            && let Err(e) = self.open_badge(doc, Go::Badge("rank-gold".into()))
        {
            actions.push(Action::Note(e));
            let _ = self.open_badge(doc, Go::NewBadge(None));
        }
        let b = doc.badge_desk.sheet.clone();
        let r = &mut self.menus.badges;
        if r.chosen.as_ref().is_some_and(|id| b.get(id).is_none()) {
            r.chosen = None;
        }
        r.step = r.step.filter(|i| *i < b.moves.len());
        if r.playing {
            r.time += ui.input(|i| i.stable_dt).min(0.1);
            if r.time > b.length() + 0.7 {
                (r.time, r.playing, r.rest) = (0.0, r.again, !r.again);
            }
            ui.ctx().request_repaint();
        }

        let p = ui.painter().clone();
        look::shadow(&p, &c, body, 30.0, 20, 60, 0.14);
        p.rect_filled(
            body,
            look::round(30.0),
            if c.dark {
                Color32::from_rgb(0x1a, 0x1a, 0x1d)
            } else {
                Color32::from_rgb(0xd9, 0xda, 0xde)
            },
        );
        let left = Rect::from_min_max(
            body.min + Vec2::splat(14.0),
            pos2(body.left() + 262.0, body.bottom() - 14.0),
        );
        let right = Rect::from_min_max(
            pos2(body.right() - 338.0, body.top() + 14.0),
            body.max - Vec2::splat(14.0),
        );
        let strip = Rect::from_min_max(
            pos2(
                left.right() + 14.0,
                body.bottom() - (body.height() * 0.34).clamp(150.0, 280.0),
            ),
            pos2(right.left() - 14.0, body.bottom() - 14.0),
        );
        let middle = Rect::from_min_max(
            pos2(left.right() + 14.0, body.top() + 14.0),
            pos2(right.left() - 14.0, strip.top() - 14.0),
        );
        self.badge_canvas(ui, middle, doc);
        w::float(ui, &c, left, 24.0);
        self.badge_side(ui, left, doc);
        w::float(ui, &c, strip, 24.0);
        self.badge_time(ui, strip, doc);
        w::float(ui, &c, right, 24.0);
        self.badge_props(ui, right, doc);
        self.badge_head(ui, head, doc, actions);
        // Everything until the mouse is let go is one step back.
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            doc.badge_desk.commit();
        }
    }

    fn badge_head(&mut self, ui: &mut Ui, head: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let (c, y) = (self.colours, head.center().y);
        let r = Rect::from_min_max(
            pos2(head.right() - 134.0, y - 23.0),
            pos2(head.right(), y + 23.0),
        );
        ui.painter().rect_filled(r, look::round(23.0), c.panel);
        let at = |i: f32| pos2(r.left() + 25.0 + i * 42.0, y);
        let (back, on) = doc.badge_desk.can();
        if w::tool_if(ui, &c, at(0.0), "Undo", "Ctrl Z", icon::UNDO, back) {
            doc.badge_desk.undo();
        }
        if w::tool_if(ui, &c, at(1.0), "Redo", "Ctrl Y", icon::REDO, on) {
            doc.badge_desk.redo();
        }
        let unsaved = doc.badge_desk.unsaved();
        if w::tool_if(ui, &c, at(2.0), "Save", "Ctrl S", icon::SAVE, unsaved) {
            actions.push(self.save_badge(doc));
        }
        if unsaved {
            ui.painter()
                .circle_filled(at(2.0) + vec2(11.0, -11.0), 4.0, look::ORANGE);
        }
        let x = self.screens_or_badges(ui, head);
        if let Some(mut name) = self.menus.badges.name.take() {
            let f = w::field(
                ui,
                &c,
                Rect::from_min_size(pos2(x, y - 19.0), vec2(240.0, 38.0)),
                &mut name,
                "Name of the badge",
                None,
            );
            let (ok, z) = look::pill(
                ui,
                &c,
                pos2(x + 250.0, y - 19.0),
                false,
                38.0,
                Button::Main,
                None,
                "Save under this name",
            );
            let (no, _) = look::pill(
                ui,
                &c,
                pos2(z.right() + 8.0, y - 19.0),
                false,
                38.0,
                Button::Plain,
                None,
                "Cancel",
            );
            if ok.clicked() || f.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let name = name.trim().to_lowercase().replace(' ', "-");
                let taken = name != doc.badge_desk.name
                    && badge::own(&doc.badge_desk.folder).contains(&name);
                let done = if taken {
                    Err(format!("there is a badge '{name}' already"))
                } else {
                    doc.badge_desk.save_as(&name)
                };
                actions.push(Action::Note(done.map_or_else(
                    |e| format!("It could not be saved: {e}"),
                    |f| format!("Saved {f}"),
                )));
                self.forget_menus();
            } else if !no.clicked() && !ui.input(|i| i.key_pressed(Key::Escape)) {
                self.menus.badges.name = Some(name);
            }
            return;
        }
        let d = &doc.badge_desk;
        let g = look::galley(
            ui.painter(),
            &w::spoken(&d.name),
            21.0,
            600.0,
            c.ink,
            f32::INFINITY,
        );
        let room = Rect::from_min_size(pos2(x - 6.0, y - 20.0), vec2(g.size().x + 38.0, 40.0));
        let a = look::tap(ui, "Save the badge under another name", room);
        let p = ui.painter();
        p.rect_filled(
            room,
            look::round(14.0),
            c.ink.gamma_multiply(0.06 * look::lit(ui, &a)),
        );
        let end = pos2(x + g.size().x + 14.0, y);
        p.galley(pos2(x, y - g.size().y * 0.5), g, c.ink);
        look::icon(p, icon::COPY, end, 14.0, 2.0, c.muted);
        look::focus(p, &a, room, 14.0);
        let about = if d.is_ready_made() {
            "Comes with Railshot. Saving makes your own copy"
        } else {
            "Your badge"
        };
        let from = room.right() + 8.0;
        look::short(
            p,
            pos2(from, y),
            about,
            14.0,
            400.0,
            c.muted,
            (r.left() - 14.0 - from).max(0.0),
        );
        if a.on_hover_text("Save it under another name").clicked() {
            self.menus.badges.name = Some(d.name.clone());
        }
    }

    // On the left: what there is to add, the layers, or all badges.

    fn badge_side(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let top = Rect::from_min_size(r.min + Vec2::splat(10.0), vec2(r.width() - 20.0, 40.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(top), |ui| {
            w::choice(
                ui,
                &c,
                "",
                &mut self.menus.badges.all,
                &[(false, "Layers"), (true, "All badges")],
            )
        });
        let rest = Rect::from_min_max(
            pos2(r.left() + 10.0, top.bottom() + 8.0),
            r.max - Vec2::splat(10.0),
        );
        if self.menus.badges.all {
            return self.badge_shelf(ui, rest, doc);
        }
        let p = ui.painter().clone();
        let wide = rest.width() / 6.0;
        let count = shape::NAMES.len() + 1;
        for i in 0..count {
            let (name, words) = shape::NAMES
                .get(i)
                .copied()
                .unwrap_or(("icon:crown", "An icon"));
            let q = Rect::from_min_size(
                rest.min + vec2((i % 6) as f32 * wide, (i / 6) as f32 * 40.0),
                vec2(wide - 4.0, 36.0),
            );
            let a = look::tap(ui, &format!("Add {words}"), q);
            p.rect_filled(
                q,
                look::round(11.0),
                look::hover(&c, c.fill, look::lit(ui, &a)),
            );
            sketch(&p, name, q.center(), 19.0, c.ink);
            look::focus(&p, &a, q, 11.0);
            if a.on_hover_text(format!("{words}: click to put one in front"))
                .clicked()
            {
                self.add_layer(doc, name);
            }
        }
        let y = rest.top() + count.div_ceil(6) as f32 * 40.0 + 8.0;
        look::text(
            &p,
            pos2(r.left() + 18.0, y),
            Align2::LEFT_TOP,
            "Layers",
            17.0,
            600.0,
            c.ink,
        );
        look::text(
            &p,
            pos2(r.right() - 16.0, y + 4.0),
            Align2::RIGHT_TOP,
            "front is below",
            12.0,
            400.0,
            c.muted,
        );
        let list = Rect::from_min_max(pos2(r.left() + 10.0, y + 28.0), rest.max);
        w::column(ui, "badge layers", list, |ui| self.badge_layers(ui, doc));
    }

    fn badge_layers(&mut self, ui: &mut Ui, doc: &mut Doc) {
        let c = self.colours;
        ui.spacing_mut().item_spacing.y = 2.0;
        let b = doc.badge_desk.sheet.clone();
        if b.layers.is_empty() {
            return w::about(
                ui,
                &c,
                "Nothing is here yet. Click a shape above, or ask your AI for a whole badge.",
            );
        }
        let (mut hide, mut go) = (None, None);
        for (i, l) in b.layers.iter().enumerate() {
            let on = self.menus.badges.chosen.as_ref() == Some(&l.id);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::hover());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let eye =
                Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), Vec2::splat(24.0));
            let (up, down) = (
                eye.translate(vec2(-44.0, 0.0)),
                eye.translate(vec2(-24.0, 0.0)),
            );
            let a = look::tap(
                ui,
                &format!("Layer {}", l.id),
                Rect::from_min_max(
                    r.min,
                    pos2(if on { up.left() } else { eye.left() }, r.bottom()),
                ),
            );
            let p = ui.painter().clone();
            let (back, ink) = if on {
                (c.main, c.on_main)
            } else {
                (
                    c.fill.gamma_multiply(look::lit(ui, &a)),
                    if l.hidden { c.muted } else { c.ink },
                )
            };
            p.rect_filled(r, look::round(9.0), back);
            sketch(
                &p,
                &l.shape,
                pos2(r.left() + 15.0, r.center().y),
                15.0,
                if on { c.on_main } else { c.muted },
            );
            // What it is made of.
            p.circle_filled(pos2(r.left() + 33.0, r.center().y), 4.0, bake::shine(l));
            look::short(
                &p,
                pos2(r.left() + 43.0, r.center().y),
                &w::spoken(&l.id),
                13.5,
                if on { 600.0 } else { 450.0 },
                ink,
                up.left() - r.left() - 46.0,
            );
            if on {
                for (q, name, path, to) in [
                    (up, "Further back", "M6 15l6-6 6 6", i.wrapping_sub(1)),
                    (down, "Further in front", "M6 9l6 6 6-6", i + 1),
                ] {
                    if to < b.layers.len() {
                        let t = look::tap(ui, name, q);
                        look::icon(&p, path, q.center(), 14.0, 2.2, c.on_main);
                        if t.on_hover_text(name).clicked() {
                            go = Some((i, to));
                        }
                    }
                }
            }
            if on || l.hidden || ui.rect_contains_pointer(r) {
                let t = look::tap(ui, &format!("Hide {}", l.id), eye);
                look::icon(
                    &p,
                    if l.hidden { icon::HIDDEN } else { icon::EYE },
                    eye.center(),
                    14.0,
                    1.9,
                    if on { c.on_main } else { c.muted },
                );
                if t.on_hover_text("Show or hide").clicked() {
                    hide = Some(i);
                }
            }
            if a.clicked() {
                (self.menus.badges.chosen, self.menus.badges.step) =
                    ((!on).then(|| l.id.clone()), None);
            }
        }
        if let Some(i) = hide {
            self.change_badge(doc, |b| b.layers[i].hidden = !b.layers[i].hidden);
        }
        if let Some((i, to)) = go {
            self.change_badge(doc, |b| b.layers.swap(i, to));
        }
    }

    fn add_layer(&mut self, doc: &mut Doc, name: &str) {
        let like = self
            .menus
            .badges
            .chosen
            .as_ref()
            .and_then(|id| doc.badge_desk.sheet.get(id))
            .cloned();
        let id = doc
            .badge_desk
            .sheet
            .free_id(name.trim_start_matches("icon:"));
        let (material, points) = (
            like.map_or("gold".into(), |l| l.material),
            if name == "star" { 5 } else { 0 },
        );
        let l = Layer {
            id: id.clone(),
            shape: name.into(),
            w: 60.0,
            h: 60.0,
            material,
            points,
            shadow: 0.5,
            depth: 6.0,
            ..Default::default()
        };
        self.change_badge(doc, |b| b.layers.push(l));
        let r = &mut self.menus.badges;
        (r.chosen, r.step, r.rest, r.playing) = (Some(id), None, true, false);
    }

    /// All badges, which play while the mouse is on them.
    fn badge_shelf(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        if self.time - self.menus.badges.read > 4.0 {
            let (folder, mine) = (&doc.badge_desk.folder, badge::own(&doc.badge_desk.folder));
            self.menus.badges.shelf = badge::names(folder)
                .into_iter()
                .filter_map(|n| {
                    Some((
                        mine.contains(&n),
                        Arc::new(badge::load(folder, &n).ok()?),
                        n,
                    ))
                })
                .map(|(m, b, n)| (n, m, b))
                .collect();
            self.menus.badges.read = self.time;
        }
        let mut go = None;
        w::column(ui, "badge shelf", r, |ui| {
            let (wide, high) = ((ui.available_width() - 6.0) / 2.0, 124.0);
            let shelf = &self.menus.badges.shelf;
            let (whole, _) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    (shelf.len() + 1).div_ceil(2) as f32 * (high + 6.0),
                ),
                Sense::hover(),
            );
            for i in 0..=shelf.len() {
                let q = Rect::from_min_size(
                    whole.min + vec2((i % 2) as f32 * (wide + 6.0), (i / 2) as f32 * (high + 6.0)),
                    vec2(wide, high),
                );
                if !ui.is_rect_visible(q) {
                    continue;
                }
                let Some((name, own, b)) = i.checked_sub(1).map(|i| &shelf[i]) else {
                    let a = w::card(ui, &c, q, "New", None, icon::PLUS, false, Sense::click());
                    w::menu(&c, &a, 236.0, |ui| {
                        if w::row(
                            ui,
                            &c,
                            "Empty frame",
                            Some("M12 3l8 4.500v9L12 21l-8-4.500v-9z"),
                            "",
                            "Three layers and a timeline to start from",
                            false,
                        ) {
                            go = Some(Go::NewBadge(None));
                        }
                        if w::row(
                            ui,
                            &c,
                            "Copy of the open one",
                            Some(icon::COPY),
                            "",
                            "With another name",
                            false,
                        ) {
                            go = Some(Go::NewBadge(Some(doc.badge_desk.name.clone())));
                        }
                    });
                    continue;
                };
                let now = *name == doc.badge_desk.name;
                let b = if now { &doc.badge_desk.sheet } else { b };
                let a = w::card(ui, &c, q, &w::spoken(name), None, "", now, Sense::click());
                let inside = Rect::from_min_max(q.min, q.max - vec2(0.0, 24.0)).shrink(3.0);
                ui.painter().rect_filled(
                    inside,
                    look::round(12.0),
                    Color32::from_rgb(0x12, 0x13, 0x18),
                );
                let scale = inside.height() / 232.0;
                match play::pictures(ui.ctx(), b, scale * ui.pixels_per_point(), false) {
                    Some(pics) => {
                        let clock = ui.ctx().data_mut(|d| {
                            let t = d.get_temp_mut_or(a.id.with("since"), self.time);
                            if !a.hovered() {
                                *t = self.time;
                            }
                            (self.time - *t) as f32
                        });
                        let t = a.hovered().then(|| clock % (b.length() + 0.8));
                        if t.is_some() {
                            ui.ctx().request_repaint();
                        }
                        play::draw(
                            &ui.painter()
                                .with_clip_rect(inside.intersect(ui.clip_rect())),
                            b,
                            &pics,
                            inside.center(),
                            scale,
                            1.0,
                            t,
                        );
                    }
                    None => ui.ctx().request_repaint_after_secs(0.05),
                }
                if *own {
                    ui.painter().circle(
                        inside.right_top() + vec2(-8.0, 8.0),
                        4.0,
                        look::ORANGE,
                        Stroke::new(1.5, Color32::WHITE),
                    );
                }
                if a.clicked() && !now {
                    go = Some(Go::Badge(name.clone()));
                }
            }
        });
        if go.is_some() {
            self.menus.wish = go;
        }
    }

    // In the middle.

    fn badge_canvas(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let b = doc.badge_desk.sheet.clone();
        // The buttons below it stay free.
        let center = r.center() - vec2(0.0, 18.0);
        self.menus.badges.area = Rect::from_center_size(center, Vec2::ZERO);
        let a = ui.interact(
            r,
            ui.scope_id().with("badge canvas"),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(r);
        let ground = if self.menus.badges.pale {
            Color32::from_rgb(0xc9, 0xcc, 0xd4)
        } else {
            Color32::from_rgb(0x0d, 0x0e, 0x12)
        };
        p.rect_filled(r, look::round(24.0), ground);
        let scale = (r.width().min(r.height() - 40.0) / 228.0).max(0.05);
        let to = |q: Pos2| center + q.to_vec2() * scale;
        let from = |q: Pos2| ((q - center) / scale).to_pos2();

        // While somebody pulls something its new pictures are made at once, and the first time in the background.
        let (seen, t) = (
            self.menus.badges.seen,
            (!self.menus.badges.rest).then_some(self.menus.badges.time),
        );
        match play::pictures(ui.ctx(), &b, scale * ui.pixels_per_point(), seen) {
            Some(pics) => {
                self.menus.badges.seen = true;
                play::draw(&p, &b, &pics, center, scale, 1.0, t);
            }
            None => {
                look::text(
                    &p,
                    center,
                    Align2::CENTER_CENTER,
                    "Making its pictures",
                    15.0,
                    500.0,
                    Color32::from_gray(0x80),
                );
                ui.ctx().request_repaint_after_secs(0.03);
            }
        }

        // What is chosen has a frame to pull at.
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let now = self
            .menus
            .badges
            .chosen
            .as_ref()
            .and_then(|id| b.get(id))
            .cloned();
        let mut over = None;
        if let (Some(l), None) = (&now, t) {
            let q = bounds(l);
            let q = Rect::from_min_max(to(q.min), to(q.max)).expand(5.0);
            p.rect_stroke(
                q,
                look::round(4.0),
                Stroke::new(1.5, look::ORANGE),
                StrokeKind::Middle,
            );
            let knob = q.center_top() - vec2(0.0, 22.0);
            p.line_segment([q.center_top(), knob], Stroke::new(1.5, look::ORANGE));
            for (at, how) in [
                (q.left_top(), How::Size),
                (q.right_top(), How::Size),
                (q.left_bottom(), How::Size),
                (q.right_bottom(), How::Size),
                (knob, How::Turn),
            ] {
                p.circle(at, 5.5, Color32::WHITE, Stroke::new(2.0, look::ORANGE));
                if pointer.is_some_and(|m| m.distance(at) < 12.0) {
                    over = Some(how);
                }
            }
            if self
                .menus
                .badges
                .pull
                .as_ref()
                .is_some_and(|p| p.how == How::Move)
            {
                let line = Stroke::new(1.0, look::ORANGE.gamma_multiply(0.8));
                if l.x == 0.0 {
                    p.vline(center.x, r.y_range(), line);
                }
                if l.y == 0.0 {
                    p.hline(r.x_range(), center.y, line);
                }
            }
        }
        if let Some(h) = over.filter(|_| a.hovered()) {
            ui.ctx().set_cursor_icon(if h == How::Turn {
                CursorIcon::Grab
            } else {
                CursorIcon::ResizeNwSe
            });
        }
        let pressed = ui.input(|i| i.pointer.press_origin());
        if a.drag_started()
            && let Some(m) = pressed
        {
            // A frame that is there is pulled, even where something else lies in front.
            let on_frame = now
                .clone()
                .filter(|l| t.is_none() && (over.is_some() || bounds(l).contains(from(m))));
            let old = on_frame.or_else(|| hit(&b, from(m)).and_then(|id| b.get(&id).cloned()));
            if let Some(old) = old {
                let r = &mut self.menus.badges;
                (r.chosen, r.step, r.rest, r.playing) = (Some(old.id.clone()), None, true, false);
                r.pull = Some(Pull {
                    how: over.unwrap_or(How::Move),
                    from: from(m),
                    old,
                });
            }
        } else if a.clicked()
            && let Some(m) = a.interact_pointer_pos()
        {
            let r = &mut self.menus.badges;
            (r.chosen, r.step, r.playing) = (hit(&b, from(m)), None, false);
            r.rest |= r.chosen.is_some();
        }
        if let (Some(pull), true, Some(m)) = (self.menus.badges.pull.clone(), a.dragged(), pointer)
        {
            let (m, magnet) = (from(m), self.menus.badges.magnet);
            let free = ui.input(|i| i.modifiers.command) || !magnet;
            let snap = |v: f32| {
                if free {
                    (v * 10.0).round() / 10.0
                } else if v.abs() < 3.0 {
                    0.0
                } else {
                    v.round()
                }
            };
            let o = &pull.old;
            let mut l = o.clone();
            match pull.how {
                How::Move => {
                    (l.x, l.y) = (snap(o.x + m.x - pull.from.x), snap(o.y + m.y - pull.from.y))
                }
                How::Size => {
                    let away =
                        |p: Pos2| vec2((p.x - o.x).abs(), (p.y - o.y).abs()).max(Vec2::splat(1.0));
                    let mut k = away(m) / away(pull.from);
                    // Shift, or anything in a circle, keeps its form.
                    if ui.input(|i| i.modifiers.shift) || o.copies > 1 || o.turn != 0.0 {
                        k = Vec2::splat(k.max_elem());
                    }
                    let round = |v: f32| (v * 2.0).round() / 2.0;
                    (l.w, l.h) = (
                        round(o.w * k.x).clamp(2.0, 300.0),
                        round(o.h * k.y).clamp(2.0, 300.0),
                    );
                    (l.around, l.apart) = (round(o.around * k.x), round(o.apart * k.x));
                }
                How::Turn => {
                    let angle = |p: Pos2| (p - pos2(o.x, o.y)).angle().to_degrees();
                    let t =
                        (o.turn + angle(m) - angle(pull.from) + 540.0).rem_euclid(360.0) - 180.0;
                    l.turn = if free {
                        t.round()
                    } else {
                        (t / 5.0).round() * 5.0
                    };
                }
            }
            self.change_badge(doc, |b| {
                if let Some(x) = b.layers.iter_mut().find(|x| x.id == l.id) {
                    *x = l;
                }
            });
        } else if !ui.input(|i| i.pointer.primary_down()) {
            self.menus.badges.pull = None;
        }

        // How it is looked at.
        let y = r.bottom() - 26.0;
        let bar = Rect::from_center_size(pos2(r.center().x, y), vec2(132.0, 40.0));
        p.rect_filled(bar, look::round(20.0), c.panel);
        let at = |i: f32| pos2(bar.center().x + (i - 1.0) * 40.0, y);
        if w::tool(
            ui,
            &c,
            at(0.0),
            "As it rests at the end",
            "",
            BADGE,
            self.menus.badges.rest,
        ) {
            let r = &mut self.menus.badges;
            (r.rest, r.playing) = (true, false);
        }
        if w::tool(
            ui,
            &c,
            at(1.0),
            "On light ground",
            "",
            icon::SUN,
            self.menus.badges.pale,
        ) {
            self.menus.badges.pale = !self.menus.badges.pale;
        }
        if w::tool(
            ui,
            &c,
            at(2.0),
            "Hold on to the middle and to whole steps",
            "G",
            icon::MAGNET,
            self.menus.badges.magnet,
        ) {
            self.menus.badges.magnet = !self.menus.badges.magnet;
        }
    }

    // Below: what happens when.

    fn start_badge(&mut self) {
        let r = &mut self.menus.badges;
        if r.playing {
            r.playing = false;
        } else {
            if r.rest {
                r.time = 0.0;
            }
            (r.playing, r.rest) = (true, false);
        }
    }

    fn badge_time(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let b = doc.badge_desk.sheet.clone();
        let p = ui.painter().clone();
        let y = r.top() + 27.0;
        let playing = self.menus.badges.playing;
        let (a, q) = look::pill(
            ui,
            &c,
            pos2(r.left() + 12.0, y - 18.0),
            false,
            36.0,
            Button::Hot,
            Some(if playing { icon::PAUSE } else { icon::PLAY }),
            if playing { "Pause" } else { "Play it" },
        );
        if a.on_hover_text("Space").clicked() {
            self.start_badge();
        }
        if w::tool(
            ui,
            &c,
            pos2(q.right() + 24.0, y),
            "Again and again",
            "",
            icon::LOOP,
            self.menus.badges.again,
        ) {
            self.menus.badges.again = !self.menus.badges.again;
        }
        let words = if self.menus.badges.rest {
            format!("{} s in all", w::plain(b.length(), 2))
        } else {
            format!(
                "{:.2} s  of {} s",
                self.menus.badges.time,
                w::plain(b.length(), 2)
            )
        };
        look::text(
            &p,
            pos2(q.right() + 54.0, y),
            Align2::LEFT_CENTER,
            &words,
            14.0,
            550.0,
            c.ink,
        );
        let (a, _) = look::pill(
            ui,
            &c,
            pos2(r.right() - 12.0, y - 17.0),
            true,
            34.0,
            Button::Plain,
            Some(icon::DICE),
            "Ready timeline",
        );
        let mut style = None;
        w::menu(&c, &a, 262.0, |ui| {
            for (s, name) in Style::ALL {
                let hint = match s {
                    Style::Assemble => "Pieces close together, then the rest flies in",
                    Style::Pop => "Everything grows out of nothing, quickly",
                    Style::Grand => "Shards, a shake and many sparks, for the highest rank",
                    Style::Calm => "Fades in softly, without a flash",
                };
                if w::row(ui, &c, name, Some(icon::SPARK), "", hint, false) {
                    style = Some(*s);
                }
            }
        });
        if let Some(s) = style {
            self.change_badge(doc, |b| b.animate(s));
            let r = &mut self.menus.badges;
            (r.step, r.time, r.rest, r.playing) = (None, 0.0, false, true);
            return;
        }

        let time = Rect::from_min_max(
            pos2(r.left() + SIDE + 12.0, r.top() + 50.0),
            r.max - vec2(18.0, 10.0),
        );
        let ruler = Rect::from_min_max(time.min, pos2(time.right(), time.top() + 20.0));
        let field = Rect::from_min_max(pos2(time.left(), ruler.bottom() + 3.0), time.max);
        if field.height() < ROW || field.width() < 40.0 {
            return;
        }
        // The whole badge first, then each layer, and in every row what happens to it.
        let rows: Vec<&str> = std::iter::once("")
            .chain(b.layers.iter().map(|l| l.id.as_str()))
            .collect();
        // What lies over each other in a row goes into lines below each other.
        let mut lines: Vec<(usize, Vec<usize>)> = vec![];
        for (n, name) in rows.iter().enumerate() {
            let mut all: Vec<usize> = (0..b.moves.len())
                .filter(|i| b.moves[*i].layer == *name)
                .collect();
            all.sort_by(|x, y| b.moves[*x].at.total_cmp(&b.moves[*y].at));
            let mut free: Vec<(f32, Vec<usize>)> = vec![];
            for i in all {
                let m = &b.moves[i];
                match free.iter_mut().find(|f| f.0 <= m.at + 0.001) {
                    Some(f) => (f.0, _) = (m.end(), f.1.push(i)),
                    None => free.push((m.end(), vec![i])),
                }
            }
            if free.is_empty() {
                free.push((0.0, vec![]));
            }
            lines.extend(free.into_iter().map(|f| (n, f.1)));
        }
        let over = ui.rect_contains_pointer(r);
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        let room = &mut self.menus.badges;
        let first = lines
            .iter()
            .position(|l| room.chosen.as_deref() == Some(rows[l.0]));
        if room.followed != room.chosen {
            room.followed = room.chosen.clone();
            if let Some(i) = first
                .map(|i| i as f32 * ROW)
                .filter(|y| *y < room.down || y + ROW * 2.0 > room.down + field.height())
            {
                room.down = i - field.height() * 0.35;
            }
        }
        let d = &mut self.menus.badges.down;
        if over {
            *d -= scroll;
        }
        *d = d.clamp(0.0, (lines.len() as f32 * ROW - field.height()).max(0.0));
        let down = *d;
        let last = b.moves.iter().map(Move::end).fold(0.0, f32::max);
        let seconds = (last.max(1.5) + 0.3).min(62.0);
        let wide = time.width() / seconds;
        let x_of = |t: f32| time.left() + t * wide;
        let t_of = |x: f32| (x - time.left()) / wide;

        let step = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .find(|s| s * wide >= 46.0)
            .unwrap_or(20.0);
        let bar = ui.interact(
            ruler.expand2(vec2(6.0, 2.0)),
            ui.scope_id().with("badge ruler"),
            Sense::click_and_drag(),
        );
        for k in 0.. {
            let t = k as f32 * step;
            if t > seconds {
                break;
            }
            look::text(
                &p,
                pos2(x_of(t), ruler.center().y - 2.0),
                Align2::CENTER_CENTER,
                &w::plain(t, 2),
                12.0,
                450.0,
                c.muted,
            );
        }
        if bar.is_pointer_button_down_on()
            && let Some(m) = bar.interact_pointer_pos()
        {
            let r = &mut self.menus.badges;
            (r.time, r.rest, r.playing) = (t_of(m.x).clamp(0.0, seconds), false, false);
        }

        let bar = ui.interact(
            field,
            ui.scope_id().with("badge field"),
            Sense::click_and_drag(),
        );
        let fp = ui.painter_at(field.expand2(vec2(6.0, 0.0)));
        let sides = ui.painter_at(Rect::from_min_max(
            pos2(r.left(), field.top()),
            pos2(field.left() - 4.0, field.bottom()),
        ));
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut under: Option<(usize, bool)> = None;
        let mut add: Option<(String, What)> = None;
        let mut before = usize::MAX;
        for (n, (row, steps)) in lines.iter().enumerate() {
            let q = Rect::from_min_size(
                pos2(field.left(), field.top() + n as f32 * ROW - down),
                vec2(field.width(), ROW),
            );
            let first = std::mem::replace(&mut before, *row) != *row;
            if q.bottom() < field.top() || q.top() > field.bottom() {
                continue;
            }
            let name = rows[*row];
            let on = self.menus.badges.chosen.as_deref() == Some(name) && !name.is_empty();
            fp.rect_filled(
                q.shrink2(vec2(0.0, 1.5)),
                look::round(7.0),
                if on {
                    look::hover(&c, c.fill, 1.0)
                } else {
                    c.fill
                },
            );
            if first {
                let words = if name.is_empty() {
                    "Whole badge".to_string()
                } else {
                    w::spoken(name)
                };
                look::short(
                    &sides,
                    pos2(r.left() + 16.0, q.center().y),
                    &words,
                    13.0,
                    if on || name.is_empty() { 600.0 } else { 450.0 },
                    if on { look::ORANGE } else { c.ink },
                    SIDE - 40.0,
                );
                let button = pos2(field.left() - 17.0, q.center().y);
                if field.shrink(8.0).y_range().contains(button.y) {
                    let t = look::tap(
                        ui,
                        &format!("Add to {words}"),
                        Rect::from_center_size(button, Vec2::splat(22.0)),
                    );
                    look::icon(
                        &sides,
                        icon::PLUS,
                        button,
                        13.0,
                        2.2,
                        look::mix(c.muted, c.ink, look::lit(ui, &t)),
                    );
                    w::menu(&c, &t, 210.0, |ui| {
                        for (what, words) in What::ALL.iter().filter(|a| {
                            name.is_empty() || !matches!(a.0, What::Shake | What::Sound)
                        }) {
                            if w::row(ui, &c, words, Some(what_icon(*what)), "", "", false) {
                                add = Some((name.into(), *what));
                            }
                        }
                    });
                }
            }
            for i in steps {
                let m = &b.moves[*i];
                let on = self.menus.badges.step == Some(*i);
                let bar_at = Rect::from_min_max(
                    pos2(x_of(m.at), q.top() + 3.5),
                    pos2(x_of(m.end()).max(x_of(m.at) + 10.0), q.bottom() - 3.5),
                );
                let color = step_color(m.what);
                fp.rect_filled(bar_at, look::round(6.0), color);
                if m.again > 0.0 && !m.what.places() {
                    // It comes again later.
                    let mut t = m.at + m.again.max(m.long());
                    while t < seconds {
                        fp.rect_filled(
                            Rect::from_min_max(
                                pos2(x_of(t), bar_at.top()),
                                pos2(x_of((t + m.long()).min(seconds)), bar_at.bottom()),
                            ),
                            look::round(6.0),
                            color.gamma_multiply(0.3),
                        );
                        t += m.again.max(m.long());
                    }
                }
                if on {
                    fp.rect_stroke(
                        bar_at,
                        look::round(6.0),
                        Stroke::new(2.5, c.ink),
                        StrokeKind::Inside,
                    );
                }
                let words = What::ALL.iter().find(|w| w.0 == m.what).map_or("", |w| w.1);
                let g = look::galley(&fp, words, 12.0, 550.0, Color32::WHITE, f32::INFINITY);
                fp.with_clip_rect(bar_at.shrink2(vec2(4.0, 0.0)).intersect(fp.clip_rect()))
                    .galley(
                        pos2(bar_at.left() + 7.0, bar_at.center().y - g.size().y * 0.5),
                        g,
                        Color32::WHITE,
                    );
                if let Some(m) = pointer.filter(|m| bar.hovered() && bar_at.contains(*m)) {
                    under = Some((*i, m.x > bar_at.right() - 7.0));
                }
            }
        }
        let x = x_of(self.menus.badges.time.min(seconds));
        if !self.menus.badges.rest {
            p.vline(
                x,
                ruler.center().y + 4.0..=field.bottom(),
                Stroke::new(2.0, look::ORANGE),
            );
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(x - 6.0, ruler.top() + 7.0),
                    pos2(x + 6.0, ruler.top() + 7.0),
                    pos2(x, ruler.bottom() + 1.0),
                ],
                look::ORANGE,
                Stroke::NONE,
            ));
        }
        if let Some((_, end)) = under {
            ui.ctx().set_cursor_icon(if end {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::PointingHand
            });
        }
        if bar.hovered()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(m) = pointer
        {
            let r = &mut self.menus.badges;
            match under {
                Some((i, end)) => {
                    r.step = Some(i);
                    r.chosen = Some(b.moves[i].layer.clone()).filter(|l| !l.is_empty());
                    r.line = Some(if end {
                        Line::End
                    } else {
                        Line::Start(t_of(m.x) - b.moves[i].at)
                    });
                }
                None => r.line = Some(Line::Time),
            }
        }
        if let (true, Some(line), Some(m)) = (
            bar.is_pointer_button_down_on(),
            self.menus.badges.line,
            pointer,
        ) {
            let free = ui.input(|i| i.modifiers.command);
            let snap = |t: f32| {
                if free {
                    (t * 1000.0).round() / 1000.0
                } else {
                    (t * 50.0).round() / 50.0
                }
            };
            match (line, self.menus.badges.step) {
                (Line::Time, _) => {
                    let r = &mut self.menus.badges;
                    (r.time, r.rest, r.playing) = (t_of(m.x).clamp(0.0, seconds), false, false);
                }
                (Line::Start(taken), Some(i)) if bar.dragged() => self.change_badge(doc, |b| {
                    b.moves[i].at = snap(t_of(m.x) - taken).clamp(0.0, 60.0)
                }),
                (Line::End, Some(i)) if bar.dragged() => self.change_badge(doc, |b| {
                    b.moves[i].long = Some((snap(t_of(m.x)) - b.moves[i].at).clamp(0.04, 30.0))
                }),
                _ => {}
            }
        } else if !ui.input(|i| i.pointer.primary_down()) {
            self.menus.badges.line = None;
        }
        if let Some((layer, what)) = add {
            let at = if self.menus.badges.rest {
                0.0
            } else {
                (self.menus.badges.time * 50.0).round() / 50.0
            };
            let size = (what == What::Arrive).then_some(0.2);
            let sound = if what == What::Sound {
                "ui-confirm".to_string()
            } else {
                String::new()
            };
            self.menus.badges.chosen = Some(layer.clone()).filter(|l| !l.is_empty());
            self.change_badge(doc, |b| {
                b.moves.push(Move {
                    layer,
                    what,
                    at,
                    size,
                    sound,
                    ..Default::default()
                })
            });
            self.menus.badges.step = doc.badge_desk.sheet.moves.len().checked_sub(1);
        }
    }

    // On the right: every setting.

    fn badge_props(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let b = doc.badge_desk.sheet.clone();
        let mut top = r.top() + 12.0;
        if let Some(why) = &self.menus.problem {
            let g = look::galley(ui.painter(), why, 13.0, 500.0, w::RED, r.width() - 44.0);
            let q = Rect::from_min_size(
                pos2(r.left() + 12.0, top),
                vec2(r.width() - 24.0, g.size().y + 16.0),
            );
            ui.painter()
                .rect_filled(q, look::round(12.0), w::RED.gamma_multiply(0.12));
            ui.painter().galley(q.min + vec2(10.0, 8.0), g, w::RED);
            top = q.bottom() + 8.0;
        }
        let list = Rect::from_min_max(pos2(r.left() + 12.0, top), r.max - Vec2::splat(10.0));
        if let Some(i) = self.menus.badges.step {
            let mut m = b.moves[i].clone();
            let (mut gone, mut twice) = (false, false);
            w::column(ui, "badge step", list, |ui| {
                ui.push_id(i, |ui| (gone, twice) = step_props(ui, &c, &mut m, doc));
            });
            if gone {
                self.remove_from_badge(doc);
            } else if twice {
                self.change_badge(doc, |b| b.moves.push(Move { at: m.end(), ..m }));
                self.menus.badges.step = doc.badge_desk.sheet.moves.len().checked_sub(1);
            } else if m != b.moves[i] {
                self.change_badge(doc, |b| b.moves[i] = m);
            }
            return;
        }
        let Some(old) = self
            .menus
            .badges
            .chosen
            .as_ref()
            .and_then(|id| b.get(id))
            .cloned()
        else {
            let mut about = b.about.clone();
            let mut swap = None;
            w::column(ui, "badge whole", list, |ui| {
                w::title(ui, &c, "The whole badge");
                w::text(
                    ui,
                    &c,
                    "What it is for",
                    "For you and for AI tools",
                    &mut about,
                    "In a few words",
                    "",
                );
                let mut used: Vec<&str> = b
                    .layers
                    .iter()
                    .filter(|l| l.color.is_none())
                    .map(|l| l.material.as_str())
                    .collect();
                used.sort();
                used.dedup();
                if !used.is_empty() {
                    w::section(ui, &c, "Made of", icon::LOOK, true, |ui| {
                        w::about(
                            ui,
                            &c,
                            "Another material for everything that is made of one. The quickest way to the next rank.",
                        );
                        for u in &used {
                            let all: Vec<(String, String)> = bake::MATERIALS
                                .iter()
                                .map(|m| (m.1.to_string(), String::new()))
                                .collect();
                            let now = bake::MATERIALS
                                .iter()
                                .find(|m| m.0 == *u)
                                .map_or(*u, |m| m.1);
                            if let Some(i) = w::list(ui, &c, now, "", now, &all) {
                                swap = Some((u.to_string(), bake::MATERIALS[i].0));
                            }
                        }
                    });
                }
                w::section(ui, &c, "In a game", icon::GAMES, true, |ui| {
                    w::about(
                        ui,
                        &c,
                        "Put the part Badge on a screen and choose this one. It plays when it appears, and whenever its name or value changes.",
                    );
                    w::about(
                        ui,
                        &c,
                        &format!(
                            "From a script, on a whole screen of its own:\nmenu.show(\"rank-up\", {{badge=\"{}\", rank_title=\"Well done\"}})",
                            doc.badge_desk.name
                        ),
                    );
                });
                w::about(
                    ui,
                    &c,
                    "Click something on the badge or in the layers to change it. Hold Shift to keep the form while you pull a corner, and Ctrl to pull freely.",
                );
            });
            if about != b.about {
                self.change_badge(doc, |b| b.about = about);
            }
            if let Some((from, to)) = swap {
                self.change_badge(doc, |b| {
                    b.layers
                        .iter_mut()
                        .filter(|l| l.material == from)
                        .for_each(|l| l.material = to.into())
                });
            }
            return;
        };
        let mut l = old.clone();
        let (mut gone, mut twice) = (false, false);
        w::column(ui, "badge layer", list, |ui| {
            ui.push_id(&old.id, |ui| (gone, twice) = layer_props(ui, &c, &mut l));
        });
        if gone {
            return self.remove_from_badge(doc);
        }
        if twice {
            return self.copy_layer(doc);
        }
        if l != old {
            let fresh = l.id.clone();
            self.change_badge(doc, |b| {
                if let Some(x) = b.layers.iter_mut().find(|x| x.id == old.id) {
                    *x = l;
                }
                b.moves
                    .iter_mut()
                    .filter(|m| m.layer == old.id)
                    .for_each(|m| m.layer = fresh.clone());
            });
            if self.menus.problem.is_none() {
                self.menus.badges.chosen = Some(fresh);
            }
        }
    }

    fn copy_layer(&mut self, doc: &mut Doc) {
        let Some(mut l) = self
            .menus
            .badges
            .chosen
            .as_ref()
            .and_then(|id| doc.badge_desk.sheet.get(id))
            .cloned()
        else {
            return;
        };
        let id = doc.badge_desk.sheet.free_id(&l.id);
        let old = std::mem::replace(&mut l.id, id.clone());
        (l.x, l.y) = (l.x + 8.0, l.y + 8.0);
        self.change_badge(doc, |b| {
            // What happens to the first happens to its copy.
            let moves: Vec<Move> = b
                .moves
                .iter()
                .filter(|m| m.layer == old)
                .map(|m| Move {
                    layer: id.clone(),
                    ..m.clone()
                })
                .collect();
            let at = b
                .layers
                .iter()
                .position(|x| x.id == old)
                .map_or(b.layers.len(), |i| i + 1);
            b.layers.insert(at, l);
            b.moves.extend(moves);
        });
        self.menus.badges.chosen = Some(id);
    }

    /// The chosen thing on the timeline goes, or else the chosen layer.
    fn remove_from_badge(&mut self, doc: &mut Doc) {
        if let Some(i) = self.menus.badges.step.take() {
            self.change_badge(doc, |b| drop(b.moves.remove(i)));
        } else if let Some(id) = self.menus.badges.chosen.take() {
            self.change_badge(doc, |b| {
                b.layers.retain(|l| l.id != id);
                b.moves.retain(|m| m.layer != id);
            });
        }
        doc.badge_desk.commit();
    }

    pub(super) fn badge_keys(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            doc.badge_desk.redo();
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            doc.badge_desk.undo();
        }
        // What was chosen may be gone now.
        let b = doc.badge_desk.sheet.clone();
        let r = &mut self.menus.badges;
        r.step = r.step.filter(|i| *i < b.moves.len());
        if hit(Modifiers::COMMAND, Key::S) {
            actions.push(self.save_badge(doc));
        }
        if hit(Modifiers::COMMAND, Key::D) {
            self.copy_layer(doc);
            doc.badge_desk.commit();
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.remove_from_badge(doc);
        }
        if hit(Modifiers::NONE, Key::Space) {
            self.start_badge();
        }
        if hit(Modifiers::NONE, Key::G) {
            self.menus.badges.magnet = !self.menus.badges.magnet;
        }
        if hit(Modifiers::NONE, Key::Escape) {
            let r = &mut self.menus.badges;
            if r.step.take().is_none() {
                r.chosen = None;
            }
        }
        let Some(id) = self.menus.badges.chosen.clone() else {
            return;
        };
        for (key, x, y) in [
            (Key::ArrowLeft, -1.0, 0.0),
            (Key::ArrowRight, 1.0, 0.0),
            (Key::ArrowUp, 0.0, -1.0),
            (Key::ArrowDown, 0.0, 1.0),
        ] {
            for (m, k) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
                if hit(m, key) {
                    self.change_badge(doc, |b| {
                        if let Some(l) = b.layers.iter_mut().find(|l| l.id == id) {
                            (l.x, l.y) = (l.x + x * k, l.y + y * k);
                        }
                    });
                    doc.badge_desk.commit();
                }
            }
        }
        for (key, by) in [(Key::CloseBracket, 1), (Key::OpenBracket, -1isize)] {
            if hit(Modifiers::NONE, key) || hit(Modifiers::COMMAND, key) {
                self.change_badge(doc, |b| {
                    let Some(i) = b.layers.iter().position(|l| l.id == id) else {
                        return;
                    };
                    let to = i as isize + by;
                    if (0..b.layers.len() as isize).contains(&to) {
                        b.layers.swap(i, to as usize);
                    }
                });
                doc.badge_desk.commit();
            }
        }
    }
}

/// The name of something, a copy of it, and taking it away.
fn name_line(
    ui: &mut Ui,
    c: &Palette,
    path: Option<&str>,
    shape: &str,
    name: &mut String,
    fixed: bool,
) -> (bool, bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let tile = Rect::from_min_size(r.min, Vec2::splat(38.0));
    look::tile(ui.painter(), c, tile, path.unwrap_or(""), look::HOT);
    if path.is_none() {
        sketch(ui.painter(), shape, tile.center(), 20.0, look::HOT);
    }
    let q = Rect::from_min_max(
        pos2(tile.right() + 8.0, r.top() + 1.0),
        pos2(r.right() - 84.0, r.top() + 37.0),
    );
    if fixed {
        look::short(
            ui.painter(),
            pos2(q.left() + 4.0, r.center().y),
            name,
            17.0,
            600.0,
            c.ink,
            q.width(),
        );
    } else {
        ui.painter().rect_filled(q, look::round(12.0), c.fill);
        w::field(ui, c, q, name, "Name of this layer", None);
    }
    let twice = w::tool(
        ui,
        c,
        pos2(r.right() - 58.0, r.top() + 19.0),
        "Another one like it",
        if fixed { "" } else { "Ctrl D" },
        icon::COPY,
        false,
    );
    let gone = w::tool(
        ui,
        c,
        pos2(r.right() - 18.0, r.top() + 19.0),
        "Take it away",
        "Delete",
        icon::TRASH,
        false,
    );
    (gone, twice)
}

/// Every material as a small piece of itself.
fn materials(ui: &mut Ui, c: &Palette, l: &mut Layer) {
    let (n, gap) = (7, 5.0);
    let side = (ui.available_width() - gap * (n - 1) as f32) / n as f32;
    let all = &bake::MATERIALS;
    let (whole, _) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            all.len().div_ceil(n) as f32 * (side + gap),
        ),
        Sense::hover(),
    );
    for (i, (name, words, _)) in all.iter().enumerate() {
        let q = Rect::from_min_size(
            whole.min + vec2((i % n) as f32, (i / n) as f32) * (side + gap),
            Vec2::splat(side),
        );
        let a = look::tap(ui, &format!("Made of {words}"), q);
        if let Some(r) = bake::material(name) {
            // From light to dark, as it has them.
            let mut m = egui::Mesh::default();
            let color = |k: usize| {
                Color32::from_rgb(
                    (r[k][0] * 255.0) as u8,
                    (r[k][1] * 255.0) as u8,
                    (r[k][2] * 255.0) as u8,
                )
            };
            let inner = q.shrink(3.0);
            for (k, t) in [(3, 0.0), (2, 0.3), (1, 0.7), (0, 1.0)] {
                let y = egui::lerp(inner.y_range(), t);
                m.colored_vertex(pos2(inner.left(), y), color(k));
                m.colored_vertex(pos2(inner.right(), y), color(k));
            }
            (0..3).for_each(|k| {
                m.add_triangle(k * 2, k * 2 + 1, k * 2 + 2);
                m.add_triangle(k * 2 + 1, k * 2 + 3, k * 2 + 2);
            });
            ui.painter().add(m);
        }
        let on = l.color.is_none() && l.material == *name;
        ui.painter().rect_stroke(
            q,
            look::round(9.0),
            Stroke::new(
                3.0,
                if on {
                    look::ORANGE
                } else if a.hovered() {
                    c.muted
                } else {
                    c.panel
                },
            ),
            StrokeKind::Inside,
        );
        if a.on_hover_text(*words).clicked() {
            (l.material, l.color) = (name.to_string(), None);
        }
    }
}

fn layer_props(ui: &mut Ui, c: &Palette, l: &mut Layer) -> (bool, bool) {
    let done = name_line(ui, c, None, &l.shape, &mut l.id, false);
    w::section(ui, c, "Shape", BADGE, true, |ui| {
        let icons = shape::filled_icons();
        let all: Vec<(String, String)> = shape::NAMES
            .iter()
            .map(|n| (n.1.to_string(), String::new()))
            .chain([(
                "Own outline".to_string(),
                "Written as in SVG files".to_string(),
            )])
            .chain(
                icons
                    .iter()
                    .map(|i| (format!("Icon: {}", w::spoken(i)), String::new())),
            )
            .collect();
        let now = match l.shape.strip_prefix("icon:") {
            Some(i) => format!("Icon: {}", w::spoken(i)),
            None => shape::NAMES
                .iter()
                .find(|n| n.0 == l.shape)
                .map_or("Own outline".into(), |n| n.1.to_string()),
        };
        if let Some(i) = w::list(ui, c, "Shape", "", &now, &all) {
            let n = shape::NAMES.len();
            l.shape = if i < n {
                shape::NAMES[i].0.into()
            } else if i == n {
                "path".into()
            } else {
                format!("icon:{}", icons[i - n - 1])
            };
            if l.shape == "path" && l.path.is_empty() {
                l.path = "M -40 20 L 0 -40 L 40 20 L 0 40 Z".into();
            }
        }
        if l.shape == "path" {
            w::text(
                ui,
                c,
                "Outline",
                "The d of a path in an SVG file. The badge goes from -100 to 100",
                &mut l.path,
                "M -40 0 L 0 -50 L 40 0 Z",
                "",
            );
        } else {
            w::slider(ui, c, "Width", "", &mut l.w, (4.0, 200.0), "", None);
            w::slider(ui, c, "Height", "", &mut l.h, (4.0, 200.0), "", None);
        }
        w::slider(
            ui,
            c,
            "Turned",
            "",
            &mut l.turn,
            (-180.0, 180.0),
            "°",
            Some(0.0),
        );
        let pointed = ["star", "polygon", "sun", "gear", "clover"].contains(&l.shape.as_str());
        if pointed {
            let usual = match l.shape.as_str() {
                "star" => 5,
                "polygon" => 8,
                "gear" => 10,
                "sun" => 12,
                _ => 4,
            };
            let mut n = if l.points > 1 { l.points } else { usual } as f32;
            if w::slider(
                ui,
                c,
                "Points",
                "Corners, rays, teeth or petals",
                &mut n,
                (3.0, 32.0),
                "",
                Some(usual as f32),
            ) {
                l.points = n.round() as u32;
            }
            if l.shape != "polygon" {
                let usual = match l.shape.as_str() {
                    "star" => 0.5,
                    "gear" => 0.82,
                    "sun" => 0.6,
                    _ => 0.8,
                };
                let mut v = l.inner.unwrap_or(usual);
                if w::slider(
                    ui,
                    c,
                    "Goes in to",
                    "How far its sides go towards the middle",
                    &mut v,
                    (0.05, 1.0),
                    "",
                    Some(usual),
                ) {
                    l.inner = Some(v);
                }
            }
        }
        w::slider(
            ui,
            c,
            "Round corners",
            "For shapes with corners",
            &mut l.round,
            (0.0, 40.0),
            "",
            Some(0.0),
        );
        w::slider(
            ui,
            c,
            "Curved sides",
            "Inwards or outwards",
            &mut l.bend,
            (-0.6, 0.6),
            "",
            Some(0.0),
        );
        w::slider(
            ui,
            c,
            "Only a frame",
            "How wide the frame is. 0 is a whole shape",
            &mut l.hollow,
            (0.0, 30.0),
            "",
            Some(0.0),
        );
    });
    w::section(ui, c, "Made of", icon::LOOK, true, |ui| {
        materials(ui, c, l);
        w::maybe(
            ui,
            c,
            "Own colour",
            "In place of a material",
            &mut l.color,
            Rgb([0x40, 0xc0, 0xff]),
        );
        w::choice(ui, c, "Surface", &mut l.finish, Finish::ALL);
        w::slider(
            ui,
            c,
            "Slope at the edge",
            "As wide as half the shape, it becomes a pointed roof",
            &mut l.depth,
            (0.0, 40.0),
            "",
            Some(8.0),
        );
        w::switch(
            ui,
            c,
            "Goes down",
            "The slope leads down, as into a field",
            &mut l.sunk,
        );
        w::slider(
            ui,
            c,
            "Folded",
            "The left half darker and the right half lighter",
            &mut l.fold,
            (0.0, 1.0),
            "",
            Some(0.0),
        );
        let mut v = l.bright.unwrap_or(1.0);
        if w::slider(ui, c, "Brightness", "", &mut v, (0.2, 2.0), "", Some(1.0)) {
            l.bright = (v != 1.0).then_some(v);
        }
        w::slider(
            ui,
            c,
            "Bright edge",
            "",
            &mut l.edge,
            (0.0, 5.0),
            "",
            Some(1.2),
        );
        w::slider(
            ui,
            c,
            "Shadow",
            "",
            &mut l.shadow,
            (0.0, 1.0),
            "",
            Some(0.0),
        );
        w::slider(ui, c, "Glow", "", &mut l.glow, (0.0, 2.0), "", Some(0.0));
        let mut v = l.solid.unwrap_or(1.0);
        if w::slider(
            ui,
            c,
            "Solid",
            "Below 1 what is behind shows through",
            &mut v,
            (0.0, 1.0),
            "",
            Some(1.0),
        ) {
            l.solid = (v < 1.0).then_some(v);
        }
    });
    w::section(ui, c, "Place", icon::MOVE, false, |ui| {
        w::slider(
            ui,
            c,
            "Across",
            "",
            &mut l.x,
            (-100.0, 100.0),
            "",
            Some(0.0),
        );
        w::slider(ui, c, "Down", "", &mut l.y, (-100.0, 100.0), "", Some(0.0));
    });
    w::section(
        ui,
        c,
        "Many of them",
        icon::BLOCKS,
        l.copies > 1 || l.mirror,
        |ui| {
            w::switch(
                ui,
                c,
                "On both sides",
                "The same mirrored, for wings and leaves",
                &mut l.mirror,
            );
            let mut n = l.copies.max(1) as f32;
            if w::slider(ui, c, "How many", "", &mut n, (1.0, 32.0), "", Some(1.0)) {
                l.copies = if n < 1.5 { 0 } else { n.round() as u32 };
                if l.copies > 1 && l.around == 0.0 && l.apart == 0.0 {
                    l.around = 60.0;
                }
            }
            if l.copies > 1 || l.around > 0.0 {
                w::slider(
                    ui,
                    c,
                    "In a circle",
                    "How far from the middle. 0 puts them in a row",
                    &mut l.around,
                    (0.0, 100.0),
                    "",
                    None,
                );
                if l.around > 0.0 {
                    let mut v = l.spread.unwrap_or(360.0);
                    if w::slider(
                        ui,
                        c,
                        "Over",
                        "360 is all around",
                        &mut v,
                        (10.0, 360.0),
                        "°",
                        Some(360.0),
                    ) {
                        l.spread = (v < 360.0).then_some(v);
                    }
                    w::slider(
                        ui,
                        c,
                        "Middle at",
                        "Where the middle of the arc is. 0 is at the top",
                        &mut l.start,
                        (-180.0, 180.0),
                        "°",
                        Some(0.0),
                    );
                } else {
                    w::slider(ui, c, "Apart", "", &mut l.apart, (0.0, 80.0), "", None);
                }
            }
        },
    );
    done
}

fn step_props(ui: &mut Ui, c: &Palette, m: &mut Move, doc: &Doc) -> (bool, bool) {
    let mut words = What::ALL
        .iter()
        .find(|w| w.0 == m.what)
        .map_or("", |w| w.1)
        .to_string();
    let done = name_line(ui, c, Some(what_icon(m.what)), "", &mut words, true);
    w::about(
        ui,
        c,
        &if m.layer.is_empty() {
            "Happens to the whole badge".to_string()
        } else {
            format!("Happens to {}", w::spoken(&m.layer))
        },
    );
    let all: Vec<(String, String)> = What::ALL
        .iter()
        .map(|w| (w.1.to_string(), String::new()))
        .collect();
    if let Some(i) = w::list(ui, c, "What", "", &words, &all) {
        let what = What::ALL[i].0;
        *m = Move {
            layer: m.layer.clone(),
            what,
            at: m.at,
            again: m.again,
            sound: if what == What::Sound {
                "ui-confirm".into()
            } else {
                String::new()
            },
            ..Default::default()
        };
    }
    w::slider(ui, c, "Starts at", "", &mut m.at, (0.0, 6.0), "s", None);
    let may = |ui: &mut Ui,
               name: &str,
               hint: &str,
               v: &mut Option<f32>,
               usual: f32,
               range: (f32, f32),
               unit: &str| {
        let mut x = v.unwrap_or(usual);
        if w::slider(ui, c, name, hint, &mut x, range, unit, Some(usual)) {
            *v = Some(x);
        }
    };
    let plain = Move {
        what: m.what,
        ..Default::default()
    };
    if m.what == What::Sound {
        let mut all = crate::studio::names(&doc.sounds());
        all.extend(crate::sound::SOUNDS.iter().map(|s| s.name.to_string()));
        let list: Vec<(String, String)> =
            all.iter().map(|n| (w::spoken(n), String::new())).collect();
        if let Some(i) = w::list(
            ui,
            c,
            "Sound",
            "Make more on the page Music",
            &w::spoken(&m.sound),
            &list,
        ) {
            m.sound = all[i].clone();
        }
        return done;
    }
    may(ui, "Takes", "", &mut m.long, plain.long(), (0.05, 4.0), "s");
    if m.what.places() || matches!(m.what, What::Trace | What::Shine) {
        let now = Ease::ALL
            .iter()
            .find(|e| e.0 == m.ease())
            .map_or("", |e| e.1);
        let all: Vec<(String, String)> = Ease::ALL
            .iter()
            .map(|e| (e.1.to_string(), String::new()))
            .collect();
        if let Some(i) = w::list(ui, c, "How it goes", "", now, &all) {
            m.ease = Some(Ease::ALL[i].0);
        }
        ease_curve(ui, c, m.ease());
    }
    if matches!(m.what, What::Join | What::Shatter) {
        w::choice(ui, c, "Cut", &mut m.cut, Cut::ALL);
    }
    if matches!(
        m.what,
        What::Join | What::Shatter | What::Rings | What::Sparks | What::Shake
    ) {
        may(ui, "How far", "", &mut m.far, plain.far(), (0.0, 120.0), "");
    }
    if matches!(m.what, What::Rings | What::Sparks)
        || m.what == What::Shatter
        || m.what == What::Join && m.cut == Cut::Shards
    {
        let usual = plain.count();
        let mut n = m.count() as f32;
        if w::slider(
            ui,
            c,
            "How many",
            "",
            &mut n,
            (1.0, 40.0),
            "",
            Some(usual as f32),
        ) {
            m.count = Some(n.round().max(1.0) as u32);
        }
    }
    if m.what == What::Arrive {
        w::slider(
            ui,
            c,
            "From the side",
            "",
            &mut m.x,
            (-150.0, 150.0),
            "",
            Some(0.0),
        );
        w::slider(
            ui,
            c,
            "From below",
            "Less than 0 comes from above",
            &mut m.y,
            (-150.0, 150.0),
            "",
            Some(0.0),
        );
        may(
            ui,
            "Size at first",
            "0 grows from nothing",
            &mut m.size,
            1.0,
            (0.0, 4.0),
            "",
        );
    }
    if matches!(m.what, What::Arrive | What::Join) {
        w::slider(
            ui,
            c,
            "Turned at first",
            "",
            &mut m.turn,
            (-360.0, 360.0),
            "°",
            Some(0.0),
        );
    }
    if matches!(m.what, What::Arrive | What::Join | What::Appear) {
        may(
            ui,
            "Seen before",
            "How much of it can be seen until then",
            &mut m.before,
            plain.before(),
            (0.0, 1.0),
            "",
        );
    }
    if !m.what.places() {
        may(ui, "Strength", "", &mut m.power, 1.0, (0.0, 3.0), "");
        if m.what == What::Sparks {
            may(ui, "Size", "", &mut m.size, 1.0, (0.3, 5.0), "");
            w::switch(
                ui,
                c,
                "Gather",
                "They fly to the edge instead of away from it",
                &mut m.inwards,
            );
        }
        w::maybe(
            ui,
            c,
            "Own colour",
            "That of the layer otherwise",
            &mut m.color,
            Rgb([0xff, 0xff, 0xff]),
        );
        w::slider(
            ui,
            c,
            "Comes again after",
            "0 is only once. A badge that rests costs a game nothing, so use it rarely",
            &mut m.again,
            (0.0, 12.0),
            "s",
            Some(0.0),
        );
    }
    done
}

/// What an ease looks like.
fn ease_curve(ui: &mut Ui, c: &Palette, e: Ease) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, look::round(12.0), c.fill);
    let q = r.shrink2(vec2(14.0, 15.0));
    for y in [q.top(), q.bottom()] {
        p.hline(q.x_range(), y, Stroke::new(1.0, c.dots));
    }
    p.add(egui::Shape::line(
        (0..=60)
            .map(|i| {
                pos2(
                    egui::lerp(q.x_range(), i as f32 / 60.0),
                    egui::lerp(q.bottom()..=q.top(), e.at(i as f32 / 60.0)),
                )
            })
            .collect(),
        Stroke::new(2.5, look::ORANGE),
    ));
}

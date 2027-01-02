//! The page for building blocks: all of them with a picture, and the chosen one on a turntable.

use super::widgets::{self as w, Kind, icon, look, spoken};
use super::{Action, Editor, Facts, history, stage};
use crate::character;
use crate::doc::Doc;
use crate::kit;
use egui::{Align2, Color32, PointerButton, Rect, ScrollArea, Sense, Ui, Vec2, pos2, vec2};
use railshot_front::home::Desk;

pub struct Page {
    theme: Option<&'static str>,
    /// The models of the project instead of the blocks.
    yours: bool,
    find: String,
    /// Model name of what stands on the turntable.
    chosen: String,
    variant: u32,
    /// The model that has to be photographed, and since when it stands there.
    photo: Option<(String, f64)>,
    /// While the pictures of all blocks are taken: how far that is, in two steps for each.
    taking: Option<usize>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            theme: None,
            yours: false,
            find: String::new(),
            chosen: kit::model_name("well", 1),
            variant: 1,
            photo: None,
            taking: None,
        }
    }
}

/// The themes of all blocks, in their order.
pub fn themes() -> Vec<&'static str> {
    let mut all = vec![];
    for b in kit::all().filter(|b| !b.theme.is_empty()) {
        if !all.contains(&b.theme) {
            all.push(b.theme);
        }
    }
    all
}

impl Editor {
    /// Take the pictures of all blocks that come with the engine.
    pub fn take_block_pictures(&mut self) {
        self.blocks.taking = Some(0);
    }
    /// One step of that. They are always taken in the light theme.
    fn take(
        &mut self,
        step: usize,
        doc: &mut Doc,
        actions: &mut Vec<Action>,
    ) -> Result<(), String> {
        let all: Vec<&str> = kit::all()
            .filter(|b| !b.theme.is_empty())
            .map(|b| b.name)
            .collect();
        let Some(name) = all.get(step / 2).map(|n| kit::model_name(n, 1)) else {
            self.blocks.taking = None;
            self.pictures.write_blocks(&all)?;
            actions.push(Action::Do(super::Next::Close));
            return Ok(());
        };
        self.stage.show(doc, &name, false)?;
        self.stage.aim(stage::WHOLE);
        self.stage.jump();
        // It has to be on the graphics card before it can be seen.
        if step % 2 == 1 {
            actions.push(Action::Portrait(name));
        }
        self.blocks.taking = Some(step + 1);
        Ok(())
    }

    pub(super) fn blocks_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        _: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        if let Some(step) = self.blocks.taking {
            if let Err(e) = self.take(step, doc, actions) {
                eprintln!("{e}");
                self.blocks.taking = None;
            }
            ui.ctx().request_repaint();
            return;
        }
        let before = self.stage.model().to_string();
        if let Err(e) = self.stage.show(doc, &self.blocks.chosen.clone(), c.dark) {
            actions.push(Action::Note(e));
            self.blocks.chosen = kit::model_name("well", 1);
        }
        let wide = (body.width() * 0.46).clamp(330.0, 620.0);
        let left = Rect::from_min_max(
            body.min + Vec2::splat(14.0),
            pos2(body.left() + wide, body.bottom() - 14.0),
        );
        if before != self.stage.model() {
            self.stage.aim(stage::OPEN);
            if base(&before) != base(self.stage.model()) {
                self.stage.face_front();
                self.stage.jump();
            }
        }
        self.stage.beside = (left.right() - body.left()) * 0.5 / body.height();
        self.turntable(ui, body);
        self.gallery(ui, left, doc, actions);

        let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
        let name = self.blocks.chosen.clone();
        let block = name
            .strip_prefix(kit::PREFIX)
            .and_then(|n| kit::find(n.split('/').next().unwrap_or(n)));
        let p = ui.painter().clone();
        let at = right.min + vec2(16.0, 24.0);
        let ink = if c.dark { Color32::WHITE } else { c.ink };
        look::text(
            &p,
            at,
            Align2::LEFT_TOP,
            &block.map_or_else(|| spoken(&name), |b| spoken(b.name)),
            30.0,
            650.0,
            ink,
        );
        let about = block.map_or("A model of this project", |b| b.about);
        look::lines(
            &p,
            at + vec2(0.0, 42.0),
            Align2::LEFT_TOP,
            about,
            15.0,
            430.0,
            if c.dark {
                c.muted
            } else {
                look::mix(c.ink, c.muted, 0.5)
            },
            (right.width() - 32.0).min(420.0),
        );
        if let Some(m) = doc.library.find(&name).map(|i| &doc.library.models[i].1) {
            let count = m.mesh.indices.len() / 3;
            let words = format!(
                "{} x {} x {} m    {} triangles",
                w::plain(m.size.x, 1),
                w::plain(m.size.y, 1),
                w::plain(m.size.z, 1),
                if count > 9999 {
                    format!("{} thousand", count / 1000)
                } else {
                    count.to_string()
                }
            );
            look::text(
                &p,
                pos2(right.center().x, right.bottom() - 92.0),
                Align2::CENTER_CENTER,
                &words,
                13.5,
                500.0,
                if c.dark {
                    c.muted
                } else {
                    look::mix(c.ink, c.muted, 0.5)
                },
            );
        }
        // What can be done with it.
        let y = right.bottom() - 70.0;
        let kinds = block.is_some();
        let full = 176.0 + if kinds { 238.0 } else { 0.0 };
        let mut x = right.center().x - full * 0.5;
        if kinds {
            let r = Rect::from_min_size(pos2(x, y), vec2(228.0, 50.0));
            let p = w::float(ui, &c, r, 25.0);
            let n = self.blocks.variant;
            let mut to = n;
            if w::tool_if(
                ui,
                &c,
                pos2(r.left() + 27.0, r.center().y),
                "The one before",
                "",
                icon::LEFT,
                n > 1,
            ) {
                to -= 1;
            }
            look::text(
                &p,
                r.center() - vec2(18.0, 0.0),
                Align2::CENTER_CENTER,
                &format!("Kind {n}"),
                14.5,
                600.0,
                c.ink,
            );
            if w::tool(
                ui,
                &c,
                pos2(r.right() - 65.0, r.center().y),
                "The next one. Each number has its own shape",
                "",
                icon::RIGHT,
                false,
            ) {
                to += 1;
            }
            if w::tool(
                ui,
                &c,
                pos2(r.right() - 27.0, r.center().y),
                "Surprise me",
                "",
                icon::DICE,
                false,
            ) {
                to = ui.input(|i| (i.time * 1000.0) as u32) % 60 + 1;
            }
            if let Some(b) = block
                && to != n
            {
                self.blocks.variant = to;
                self.blocks.chosen = kit::model_name(b.name, to);
            }
            x += 238.0;
        }
        let (a, _) = look::pill(
            ui,
            &c,
            pos2(x, y),
            false,
            50.0,
            Kind::Hot,
            Some(icon::PLUS),
            "Add to scene",
        );
        if a.clicked() {
            match self.add_model(doc, name.clone(), None) {
                Ok(()) => {
                    self.next_desk = Some(Desk::Scene);
                    actions.push(Action::Note(format!(
                        "{} is in the scene",
                        spoken(block.map_or(&name, |b| b.name))
                    )));
                }
                Err(e) => actions.push(Action::Note(e)),
            }
        }
        history(ui, &c, pos2(head.right(), head.center().y), doc, actions);

        // Models of the project have no picture until they stood here once.
        if let Some((m, since)) = self.blocks.photo.clone() {
            if m != name {
                self.blocks.photo = None;
            } else if self.time - since > 1.2 && self.stage.rests() {
                self.blocks.photo = None;
                actions.push(Action::Portrait(m));
            }
        }
    }

    /// Turn what stands on the stage with the mouse.
    pub(super) fn turntable(&mut self, ui: &mut Ui, body: Rect) {
        let r = ui.interact(body, ui.scope_id().with("stage"), Sense::click_and_drag());
        let d = r.drag_delta();
        if r.dragged_by(PointerButton::Middle) || r.dragged_by(PointerButton::Secondary) {
            self.stage.lift(d.y * 0.0016);
        } else if r.dragged() {
            self.stage.turning = false;
            self.stage.orbit(d.x * 0.008, d.y * 0.006);
        }
        if r.hovered() {
            self.stage
                .closer(ui.input(|i| i.smooth_scroll_delta().y) * 0.0022);
            ui.ctx().set_cursor_icon(if r.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        if r.double_clicked() {
            self.stage.aim(stage::OPEN);
            self.stage.face_front();
        }
    }

    fn gallery(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let find = Rect::from_min_size(r.min + vec2(14.0, 14.0), vec2(r.width() - 28.0, 42.0));
        w::field(
            ui,
            &c,
            find,
            &mut self.blocks.find,
            "Find a block or a model",
            Some(icon::SEARCH),
        );
        let chips = Rect::from_min_size(r.min + vec2(14.0, 66.0), vec2(r.width() - 28.0, 100.0));
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                let b = &mut self.blocks;
                if super::scene::chip(ui, &c, "All", b.theme.is_none() && !b.yours) {
                    (b.theme, b.yours) = (None, false);
                }
                for t in themes() {
                    if super::scene::chip(ui, &c, &spoken(t), b.theme == Some(t) && !b.yours) {
                        (b.theme, b.yours) = (Some(t), false);
                    }
                }
                if super::scene::chip(ui, &c, "My models", b.yours) {
                    b.yours = true;
                }
            });
        });
        let top = used.response.rect.bottom() + 12.0;
        let place = Rect::from_min_max(pos2(r.left() + 14.0, top), r.max - vec2(8.0, 10.0));
        let words = self.blocks.find.trim().to_lowercase();
        let fits = |n: &str, about: &str| {
            words.is_empty()
                || n.replace('-', " ").contains(&words)
                || about.to_lowercase().contains(&words)
        };
        // Searching goes through everything.
        let all: Vec<(String, String)> = if self.blocks.yours {
            doc.model_files()
                .into_iter()
                .filter(|m| !m.starts_with(character::PREFIX) && fits(m, ""))
                .map(|m| (m.clone(), spoken(&m)))
                .collect()
        } else {
            let theme = self.blocks.theme.filter(|_| words.is_empty());
            kit::all()
                .filter(|b| {
                    !b.theme.is_empty()
                        && theme.is_none_or(|t| t == b.theme)
                        && fits(b.name, b.about)
                })
                .map(|b| (kit::model_name(b.name, 1), spoken(b.name)))
                .collect()
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical()
                .id_salt(("gallery", self.blocks.theme, self.blocks.yours))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let room = ui.available_width() - 8.0;
                    let n = (room / 118.0).floor().max(2.0);
                    let side = (room - (n - 1.0) * 10.0) / n;
                    let step = vec2(side + 10.0, side + 34.0);
                    let more = self.blocks.yours as usize;
                    let rows = ((all.len() + more) as f32 / n).ceil();
                    let (whole, _) =
                        ui.allocate_exact_size(vec2(room, rows * step.y), Sense::hover());
                    let at = |i: usize| {
                        Rect::from_min_size(
                            whole.min
                                + vec2(
                                    (i % n as usize) as f32 * step.x,
                                    (i / n as usize) as f32 * step.y,
                                ),
                            vec2(side, side + 24.0),
                        )
                    };
                    if more == 1
                        && w::card(
                            ui,
                            &c,
                            at(0),
                            "Import",
                            None,
                            icon::IMPORT,
                            false,
                            Sense::click(),
                        )
                        .on_hover_text("GLB, glTF, FBX, OBJ, STL or a 3D Builds export")
                        .clicked()
                    {
                        actions.push(Action::Choose { folder: false });
                    }
                    let now = base(&self.blocks.chosen).to_string();
                    for (i, (model, name)) in all.iter().enumerate() {
                        let q = at(i + more);
                        if !ui.is_rect_visible(q) {
                            continue;
                        }
                        let picture = self.picture_of(ui, doc, model);
                        let none = picture.is_none();
                        if w::card(
                            ui,
                            &c,
                            q,
                            name,
                            picture,
                            icon::CUBE,
                            base(model) == now,
                            Sense::click(),
                        )
                        .clicked()
                        {
                            (self.blocks.chosen, self.blocks.variant) = (model.clone(), 1);
                            self.blocks.photo =
                                (none && self.blocks.yours).then(|| (model.clone(), self.time));
                        }
                    }
                    if all.is_empty() && more == 0 {
                        look::text(
                            ui.painter(),
                            whole.left_top() + vec2(4.0, 20.0),
                            Align2::LEFT_CENTER,
                            "No block is called that. Ask AI to build it from others.",
                            14.5,
                            450.0,
                            c.muted,
                        );
                    }
                });
        });
    }
}

/// The name of a block without the number of its kind.
fn base(model: &str) -> &str {
    if model.starts_with(kit::PREFIX) {
        model.rsplit_once('/').map_or(model, |x| x.0)
    } else {
        model
    }
}

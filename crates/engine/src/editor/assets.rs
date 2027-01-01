//! The page for assets: NVIDIA's SimReady collection with a picture of each, and the chosen one to turn, to pull at and to take along.

use super::widgets::{self as w, Kind, Palette, Texture, icon, look};
use super::{Action, Editor, Facts, history, pull};
use crate::doc::Doc;
use crate::simready::{self, Fits, Small, fetch::Got};
use egui::{Align2, Color32, Rect, ScrollArea, Sense, Ui, Vec2, pos2, vec2};
use railshot_front::home::Desk;
use std::collections::HashMap;
use std::rc::Rc;

/// Larger ones are only fetched when the person presses the button for it.
const QUICK: f32 = 250.0;

#[derive(Default)]
pub struct Page {
    find: String,
    group: Option<&'static str>,
    maker: Option<&'static str>,
    /// What was found for which words. Searched anew only when they change.
    found: Option<(String, Option<&'static str>, Option<&'static str>, Rc<Vec<usize>>)>,
    chosen: Option<usize>,
    full: bool,
    got: Option<Got>,
    /// Small pictures on the graphics card, and when each was last seen.
    shown: HashMap<usize, (egui::TextureHandle, f64)>,
    puller: pull::Puller,
    /// Since when all joints show what they can do.
    moving: Option<f64>,
    /// Only the asset, without the panels.
    alone: bool,
}

impl Page {
    /// Something on its way has arrived, or didn't.
    pub fn arrived(&mut self, i: usize, r: &Result<Got, String>) {
        if let (Some(c), Ok(g)) = (self.chosen, r)
            && c == i
        {
            self.got = Some(g.clone());
        }
    }
    /// A cupboard with a door and a drawer that nobody has to fetch.
    #[cfg(test)]
    pub fn try_one(&mut self, doc: &mut Doc, here: bool) {
        use crate::{assets::{Library, Reading}, simready::Source};
        self.alone = false;
        self.chosen = self.chosen.or(Some(0));
        self.got = here.then(|| {
            let name = format!("{}cupboard", simready::PREFIX);
            if doc.library.find(&name).is_none() {
                let at = doc.root.join("cupboard.usda");
                std::fs::write(&at, crate::usd::tests::CUPBOARD).unwrap();
                let mut l = Library::default();
                l.import(&doc.root.join("trying"), "cupboard", &at, Reading::default()).unwrap();
                Rc::make_mut(&mut doc.library).models.push((name.clone(), l.models.pop().unwrap().1));
                doc.assets_revision += 1;
            }
            Got { model: name, source: Source { licence: "CC BY 4.0".into(), ..Default::default() } }
        });
    }
    fn choose(&mut self, doc: &mut Doc, i: usize) {
        if self.chosen == Some(i) && (self.got.is_some() || doc.simready.busy()) {
            return;
        }
        (self.chosen, self.got, self.moving) = (Some(i), None, None);
        doc.simready.stop();
        doc.simready.problem = None;
        if simready::all()[i].megabytes <= QUICK || simready::here(i, self.full) {
            doc.simready.begin(i, self.full);
        }
    }
}

impl Editor {
    pub(super) fn assets_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, _: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        // Of no use once the page shows another one.
        let model = self.assets.got.as_ref().map(|g| g.model.clone());
        if doc.library.models.iter().any(|m| m.0.starts_with(simready::PREFIX) && Some(&m.0) != model.as_ref()) && doc.simready.now().is_none() {
            Rc::make_mut(&mut doc.library).models.retain(|m| !m.0.starts_with(simready::PREFIX) || Some(&m.0) == model.as_ref());
            doc.assets_revision += 1;
        }
        let before = self.stage.model().to_string();
        match &model {
            Some(m) => {
                if let Err(e) = self.stage.show(doc, m, c.dark) {
                    actions.push(Action::Note(e));
                    self.assets.got = None;
                }
            }
            None => self.stage.clear(c.dark),
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.assets.alone = false;
        }
        let wide = if self.assets.alone { 0.0 } else { (body.width() * 0.42).clamp(330.0, 600.0) };
        let left = Rect::from_min_max(body.min + Vec2::splat(14.0), pos2(body.left() + wide, body.bottom() - 14.0));
        let rest = Rect::from_min_max(pos2(if self.assets.alone { body.left() } else { left.right() + 14.0 }, body.top()), body.max);
        let chosen = self.assets.chosen;
        let rig = model.as_ref().and_then(|m| doc.library.find(m)).and_then(|i| doc.library.models[i].1.rig.clone()).filter(|r| r.hinges.iter().any(pull::loose));
        // The list of joints only where there is room beside the asset.
        let side = if rig.is_some() && rest.width() > 620.0 && !self.assets.alone { 268.0 } else { 0.0 };
        self.stage.beside = (rest.left() - body.left() - side) * 0.5 / body.height();
        if before != self.stage.model() {
            self.stage.fit((rest.width() - side) / body.height() * 0.9, 0.62);
            self.stage.face_front();
            self.stage.jump();
        }

        // Dragging turns the camera, except on something that moves.
        let a = ui.interact(body, ui.scope_id().with("asset"), Sense::click_and_drag());
        let mut busy = false;
        if let Some(i) = model.as_ref().and_then(|m| doc.library.find(m)) {
            let (name, m) = &doc.library.models[i];
            let p = ui.painter().with_clip_rect(body);
            busy = self.assets.puller.show(&a, &p, body, &mut self.stage, name, m, c.dark);
            if self.assets.puller.holds() {
                self.assets.moving = None;
            }
        }
        self.orbit(ui, &a, busy);
        if let (Some(since), Some(r)) = (self.assets.moving, &rig) {
            self.stage.joints = pull::show_off(r, (self.time - since) as f32);
            ui.ctx().request_repaint();
        }

        if !self.assets.alone {
            self.find_assets(ui, left, doc);
        }
        match chosen {
            None => welcome(ui, &c, rest),
            Some(i) => self.one_asset(ui, rest, side, doc, i, actions),
        }
        if let Some(r) = rig.filter(|_| side > 0.0) {
            let count = r.hinges.iter().filter(|h| pull::loose(h)).count();
            let q = Rect::from_min_size(pos2(rest.right() - side - 2.0, rest.top() + 130.0), vec2(side - 12.0, (62.0 + count as f32 * 42.0).min(rest.height() - 130.0 - 100.0)));
            w::float(ui, &c, q, 20.0);
            let joints = &mut self.stage.joints;
            let mut moved = false;
            w::column(ui, "joints", q.shrink2(vec2(14.0, 12.0)), |ui| {
                w::title(ui, &c, if count == 1 { "One moving part" } else { "Moving parts" });
                moved = pull::sliders(ui, &c, &r, joints);
            });
            if moved {
                self.assets.moving = None;
            }
        }
        history(ui, &c, pos2(head.right(), head.center().y), doc, actions);
        if doc.simready.busy() {
            ui.ctx().request_repaint();
        }
    }

    /// What is known about the chosen one, and what can be done with it.
    fn one_asset(&mut self, ui: &mut Ui, r: Rect, side: f32, doc: &mut Doc, i: usize, actions: &mut Vec<Action>) {
        let c = self.colours;
        let item = &simready::all()[i];
        let p = ui.painter().clone();
        let (ink, soft) = (if c.dark { Color32::WHITE } else { c.ink }, if c.dark { c.muted } else { look::mix(c.ink, c.muted, 0.5) });
        let at = r.min + vec2(18.0, 22.0);
        look::short(&p, at + vec2(0.0, 17.0), item.title, 28.0, 650.0, ink, r.width() - 36.0);
        let licence = self.assets.got.as_ref().map_or_else(|| if item.licence == "?" { String::new() } else { simready::licence(item.licence).0 }, |g| g.source.licence.clone());
        look::text(&p, at + vec2(0.0, 40.0), Align2::LEFT_TOP, &format!("By {}    {licence}", item.maker), 14.5, 500.0, soft);
        if look::pill(ui, &c, at + vec2(0.0, 64.0), false, 30.0, Kind::Plain, None, "See it on Hugging Face").0.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(item.page()));
        }
        let y = r.bottom() - 70.0;
        let Some(got) = self.assets.got.clone() else {
            // Its small picture stands here until it has arrived.
            let side = (r.height() * 0.42).min(r.width() * 0.6).min(330.0);
            let q = Rect::from_center_size(r.center() - vec2(0.0, 26.0), Vec2::splat(side));
            if let Some(t) = self.asset_picture(ui, doc, i) {
                look::picture(&p, t, q, 26.0, Color32::WHITE);
            }
            let under = q.center_bottom() + vec2(0.0, 30.0);
            if let Some((_, step)) = doc.simready.now().filter(|n| n.0 == i) {
                let bar = Rect::from_center_size(under, vec2(side, 8.0));
                p.rect_filled(bar, look::round(4.0), c.fill);
                let t = ui.ctx().animate_value_with_time(ui.scope_id().with(("part", i)), step.part(), 0.3);
                p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * t, 8.0)), look::round(4.0), w::ORANGE);
                look::text(&p, under + vec2(0.0, 24.0), Align2::CENTER_CENTER, &step.words(), 14.5, 500.0, ink);
                if look::pill(ui, &c, pos2(under.x - 40.0, under.y + 44.0), false, 36.0, Kind::Plain, None, "Stop").0.clicked() {
                    doc.simready.stop();
                }
                return;
            }
            let problem = doc.simready.problem.as_ref().filter(|x| x.0 == i).map(|x| x.1.clone());
            if let Some(e) = &problem {
                let mut e = e.clone();
                if let Some(f) = e.get(..1) {
                    e = f.to_uppercase() + &e[1..];
                }
                look::lines(&p, under, Align2::CENTER_TOP, &format!("{e}."), 15.0, 500.0, ink, (r.width() - 60.0).min(460.0));
            }
            if !matches!(simready::fits(item.licence), Fits::No(_)) {
                let words = if problem.is_some() { "Try again".into() } else if item.megabytes > 0.0 { format!("Download {:.0} MB", item.megabytes.max(1.0)) } else { "Open it".to_string() };
                let (a, _) = look::pill(ui, &c, pos2(under.x - 76.0, under.y + if problem.is_some() { 56.0 } else { 6.0 }), false, 46.0, Kind::Hot, Some(icon::DOWNLOAD), &words);
                if a.clicked() {
                    doc.simready.begin(i, self.assets.full);
                }
            }
            return;
        };

        let Some(m) = doc.library.find(&got.model).map(|i| &doc.library.models[i].1) else { return };
        // The middle of what the list of joints leaves free.
        let middle = r.center().x - side * 0.5;
        let moves = m.rig.as_ref().is_some_and(|r| r.hinges.iter().any(pull::loose));
        let count = m.mesh.indices.len() / 3;
        let words = format!("{} x {} x {} m    {} triangles", w::plain(m.size.x, 2), w::plain(m.size.y, 2), w::plain(m.size.z, 2), if count > 9999 { format!("{} thousand", count / 1000) } else { count.to_string() });
        look::text(&p, pos2(middle, y - 22.0), Align2::CENTER_CENTER, &words, 13.5, 500.0, soft);

        // What can be done with it, in one bar.
        let tools = 2 + 2 * moves as usize;
        let bar = vec2(20.0 + tools as f32 * 44.0, 50.0);
        let full = bar.x + 12.0 + 178.0;
        let q = Rect::from_min_size(pos2((middle - full * 0.5).max(r.left() + 8.0), y), bar);
        w::float(ui, &c, q, 25.0);
        let mut x = q.left() + 32.0;
        let mut next = || {
            x += 44.0;
            pos2(x - 44.0, q.center().y)
        };
        if w::tool(ui, &c, next(), if self.assets.alone { "Show the list again" } else { "Only the asset" }, "", icon::FRAME, self.assets.alone) {
            self.assets.alone = !self.assets.alone;
        }
        if w::tool(ui, &c, next(), if self.assets.full { "Every detail of the original. Slower in games" } else { "A lighter version for games. Press for every detail" }, "", icon::GEM, self.assets.full) {
            self.assets.full = !self.assets.full;
            self.assets.got = None;
            doc.simready.begin(i, self.assets.full);
        }
        if moves {
            if w::tool(ui, &c, next(), "Show how it moves", "", if self.assets.moving.is_some() { icon::PAUSE } else { icon::PLAY }, self.assets.moving.is_some()) {
                self.assets.moving = if self.assets.moving.is_some() { None } else { Some(self.time) };
            }
            if w::tool(ui, &c, next(), "All parts as they were", "", icon::AGAIN, false) {
                self.stage.joints.clear();
                self.assets.moving = None;
            }
        }
        let (a, _) = look::pill(ui, &c, pos2(q.right() + 12.0, y), false, 50.0, Kind::Hot, Some(icon::PLUS), "Add to scene");
        if a.clicked() {
            let done = simready::keep(&doc.root.join("models"), i, self.assets.full).and_then(|name| {
                self.add_model(doc, name, None)?;
                // It stands there as the person has left it here.
                if let Some(mut o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() {
                    (o.name, o.joints) = (item.title.into(), self.stage.joints.clone());
                    doc.edit_live(o);
                    doc.commit();
                }
                Ok(())
            });
            match done {
                Ok(()) => {
                    self.next_desk = Some(Desk::Scene);
                    actions.push(Action::Note(format!("{} is in the scene. Your game will name {} in its credits", item.title, item.maker)));
                }
                Err(e) => actions.push(Action::Note(e)),
            }
        }
    }

    fn asset_picture(&mut self, ui: &Ui, doc: &mut Doc, i: usize) -> Option<Texture> {
        let now = self.time;
        if let Some((t, seen)) = self.assets.shown.get_mut(&i) {
            *seen = now;
            return Some((t.id(), t.resolution_vec2()));
        }
        let Small::Here(file) = doc.simready.picture(i) else { return None };
        let image = image::open(file).ok()?.to_rgba8();
        let image = egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image);
        let t = ui.ctx().load_texture(format!("asset {i}"), image, egui::TextureOptions::LINEAR);
        // A few pages of them stay. Thousands would fill the graphics card.
        if self.assets.shown.len() > 400 {
            self.assets.shown.retain(|_, s| now - s.1 < 2.0);
        }
        let out = (t.id(), t.resolution_vec2());
        self.assets.shown.insert(i, (t, now));
        Some(out)
    }

    fn find_assets(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let find = Rect::from_min_size(r.min + vec2(14.0, 14.0), vec2(r.width() - 28.0, 42.0));
        w::field(ui, &c, find, &mut self.assets.find, "Find a robot, a chair, a pear", Some(icon::SEARCH));
        let chips = Rect::from_min_size(r.min + vec2(14.0, 66.0), vec2(r.width() - 28.0, 100.0));
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                let a = &mut self.assets;
                if super::scene::chip(ui, &c, "All", a.group.is_none()) {
                    a.group = None;
                }
                for (g, _) in simready::groups() {
                    if super::scene::chip(ui, &c, g, a.group == Some(g)) {
                        a.group = Some(g);
                    }
                }
                let b = w::pick(ui, &c, a.maker.unwrap_or("All makers"), None);
                w::menu(&c, &b, 230.0, |ui| {
                    if w::entry(ui, &c, "All makers", "", a.maker.is_none()) {
                        a.maker = None;
                        ui.close();
                    }
                    for m in simready::makers() {
                        if w::entry(ui, &c, m, "", a.maker == Some(m)) {
                            a.maker = Some(m);
                            ui.close();
                        }
                    }
                });
            });
        });
        let a = &mut self.assets;
        let (words, group, maker) = (a.find.trim().to_lowercase(), a.group, a.maker);
        let found = match &a.found {
            Some(f) if f.0 == words && f.1 == group && f.2 == maker => f.3.clone(),
            _ => {
                let all = Rc::new(simready::search(&words, group, maker));
                a.found = Some((words.clone(), group, maker, all.clone()));
                all
            }
        };
        let top = used.response.rect.bottom() + 8.0;
        let count = match found.len() {
            1 => "1 asset".to_string(),
            n if n > 999 => format!("{},{:03} assets", n / 1000, n % 1000),
            n => format!("{n} assets"),
        };
        look::text(ui.painter(), pos2(r.left() + 17.0, top + 8.0), Align2::LEFT_CENTER, &count, 13.0, 500.0, c.muted);
        let place = Rect::from_min_max(pos2(r.left() + 14.0, top + 24.0), r.max - vec2(8.0, 10.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical().id_salt(("assets", &words, group, maker)).auto_shrink(false).show(ui, |ui| {
                let room = ui.available_width() - 8.0;
                let n = (room / 118.0).floor().max(2.0);
                let side = (room - (n - 1.0) * 10.0) / n;
                let step = vec2(side + 10.0, side + 34.0);
                let rows = (found.len() as f32 / n).ceil();
                let (whole, _) = ui.allocate_exact_size(vec2(room, rows.max(1.0) * step.y), Sense::hover());
                // Only the rows that are seen are looked at, or thousands would be.
                let seen = ui.clip_rect();
                let first = (((seen.top() - whole.top()) / step.y).floor().max(0.0) * n) as usize;
                let last = (((seen.bottom() - whole.top()) / step.y).ceil().max(0.0) * n) as usize;
                for k in first..last.min(found.len()) {
                    let i = found[k];
                    let q = Rect::from_min_size(whole.min + vec2((k % n as usize) as f32 * step.x, (k / n as usize) as f32 * step.y), vec2(side, side + 24.0));
                    let item = &simready::all()[i];
                    let picture = self.asset_picture(ui, doc, i);
                    let a = ui.push_id(i, |ui| w::card(ui, &c, q, item.title, picture, icon::BOX, self.assets.chosen == Some(i), Sense::click())).inner;
                    if a.on_hover_text(format!("{}\nBy {}", item.title, item.maker)).clicked() {
                        self.assets.choose(doc, i);
                    }
                }
                if found.is_empty() {
                    look::text(ui.painter(), whole.left_top() + vec2(4.0, 20.0), Align2::LEFT_CENTER, "Nothing is called that. Try one simple English word.", 14.5, 450.0, c.muted);
                }
            });
        });
    }
}

fn welcome(ui: &Ui, c: &Palette, r: Rect) {
    let p = ui.painter();
    let (ink, soft) = (if c.dark { Color32::WHITE } else { c.ink }, if c.dark { c.muted } else { look::mix(c.ink, c.muted, 0.5) });
    let at = r.center() - vec2(0.0, 50.0);
    let wide = (r.width() - 60.0).min(440.0);
    look::text(p, at, Align2::CENTER_CENTER, "Pick something", 30.0, 650.0, ink);
    let about = "Detailed objects that NVIDIA has checked, from many makers. Doors, drawers and robot arms really move: pull them by their round handles. \
        Each comes from Hugging Face when you pick it. You may use them in games that you sell, and Railshot writes the makers into your credits by itself.";
    look::lines(p, at + vec2(0.0, 32.0), Align2::CENTER_TOP, about, 15.0, 450.0, soft, wide);
}

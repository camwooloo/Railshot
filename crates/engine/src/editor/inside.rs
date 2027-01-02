//! Looking into a game from Unreal: everything in it with a picture, the chosen one to turn or to hear, and what is ticked to bring in.
//! It has the same shelf and the same stage as the page for assets.

use super::shelf::{self, Card, Did, Pictures};
use super::unreal::Ask;
use super::widgets::{self as w, Kind, ORANGE, Palette, RED, icon, look, round};
use super::{Action, Editor, Facts};
use crate::doc::Doc;
use crate::unreal::inside::{Heard, Inside, Seen, Sort, counts, search};
use egui::{Align2, Color32, ColorImage, Rect, Sense, Ui, Vec2, pos2, vec2};
use railshot_front::home::Desk;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Duration;

/// Before the names of models that are only looked at.
const VIEW: &str = "unreal-inside/";

/// The chosen thing, as soon as it has been read.
enum Shown {
    Model { name: String, clip: Option<String>, size: glam::Vec3, triangles: usize, clips: Vec<String> },
    Picture(egui::TextureHandle),
    Sound(Box<Heard>),
    Problem(String),
}

/// A game that is open, and where the person is in it.
pub struct Look {
    pub game: Inside,
    find: String,
    kind: Option<Sort>,
    found: Option<(String, Option<Sort>, Rc<Vec<usize>>)>,
    count: BTreeMap<Sort, usize>,
    chosen: Option<usize>,
    pub ticked: BTreeSet<usize>,
    pictures: Pictures,
    shown: Option<Shown>,
    /// A picture that has just arrived, for which a texture is needed.
    fresh: Option<image::RgbaImage>,
    /// Since when the chosen sound plays.
    playing: Option<f64>,
    alone: bool,
    /// The chosen one has to be read once more.
    again: bool,
    /// The models that things became in this project, by their files in the game.
    here: BTreeMap<String, String>,
    /// What came of the last import, until the person has seen it.
    pub told: Option<(Result<String, String>, Vec<String>)>,
    /// What the person can pass on when something is missing, and whether they have copied it.
    pub report: String,
    copied: bool,
}

impl Look {
    pub fn new(game: Inside) -> Self {
        let count = counts(&game.items);
        Self { game, find: String::new(), kind: None, found: None, count, chosen: None, ticked: BTreeSet::new(), pictures: Pictures::default(), shown: None, fresh: None, playing: None, alone: false, again: false, here: BTreeMap::new(), told: None, report: String::new(), copied: false }
    }

    /// Whether the chosen thing stands on the stage.
    pub fn on_stage(&self) -> bool {
        matches!(self.shown, Some(Shown::Model { .. }))
    }
    pub fn heard(&self) -> Option<&Heard> {
        match &self.shown {
            Some(Shown::Sound(h)) => Some(h),
            _ => None,
        }
    }
    /// What was made of the things that were brought in.
    pub fn arrived(&mut self, m: &crate::unreal::Made) {
        for (path, names) in &m.names {
            if let Some(n) = names.first() {
                self.here.insert(path.clone(), n.clone());
            }
        }
        self.ticked.clear();
    }
    fn choose(&mut self, i: usize) {
        if self.chosen != Some(i) || matches!(self.shown, Some(Shown::Problem(_))) {
            (self.chosen, self.shown, self.playing) = (Some(i), None, None);
            self.game.look_at(i);
        }
    }

    /// Another page is open. The list stays, but nothing large.
    pub fn put_away(&mut self) {
        if self.on_stage() {
            (self.shown, self.again) = (None, true);
        }
    }

    /// Takes what has been read of the chosen thing.
    fn step(&mut self, doc: &mut Doc) {
        if let (true, Some(i)) = (std::mem::take(&mut self.again), self.chosen) {
            self.game.look_at(i);
        }
        let Some((i, seen)) = self.game.seen().filter(|s| Some(s.0) == self.chosen) else { return };
        self.shown = Some(match seen {
            Ok(Seen::Model(m, clip)) => {
                let name = format!("{VIEW}{i}");
                let clips = m.rig.as_ref().map_or(vec![], |r| r.names().iter().map(|n| n.to_string()).collect());
                let shown = Shown::Model { name: name.clone(), clip, size: m.size, triangles: m.mesh.indices.len() / 3, clips };
                away(doc, None);
                Rc::make_mut(&mut doc.library).models.push((name, *m));
                doc.assets_revision += 1;
                shown
            }
            Ok(Seen::Picture(p)) => {
                self.fresh = Some(p);
                return;
            }
            Ok(Seen::Sound(h)) => Shown::Sound(h),
            Err(e) => Shown::Problem(e),
        });
    }

    /// Something in place of what a real game would have, for trying out the page.
    #[cfg(test)]
    pub fn pretend(doc: &mut Doc, state: usize) -> Self {
        let mut l = Self::new(Inside::pretend());
        match state {
            1 => {
                l.chosen = Some(0);
                let name = format!("{VIEW}0");
                let m = crate::rig::tests::model();
                l.shown = Some(Shown::Model { name: name.clone(), clip: None, size: m.size, triangles: 1234, clips: vec!["Idle".into(), "Walk".into()] });
                away(doc, None);
                Rc::make_mut(&mut doc.library).models.push((name, m));
                doc.assets_revision += 1;
                l.ticked = [0, 2, 5].into();
            }
            2 => {
                l.chosen = Some(13);
                let data = kira::sound::static_sound::StaticSoundData { sample_rate: 100, frames: vec![kira::Frame::ZERO; 250].into(), settings: Default::default(), slice: None };
                l.shown = Some(Shown::Sound(Box::new(Heard { data, seconds: 2.5, loud: (0..220).map(|i| (i as f32 * 0.07).sin().abs() * (1.0 - i as f32 / 220.0)).collect() })));
                l.told = Some((Ok("12 models are here".into()), vec!["The animations came with the character SK_Hero, because they need somebody to move".into()]));
            }
            3 => {
                l.chosen = Some(11);
                l.fresh = Some(image::RgbaImage::from_fn(64, 64, |x, y| image::Rgba([x as u8 * 4, y as u8 * 4, 90, 255])));
            }
            _ => l.game.notes = vec!["A part of the game stayed closed: this game is encrypted".into(), "40 of 320 files couldn't be read. One of them says: an object has no place".into()],
        }
        l
    }
}

/// Models that were only looked at don't stay. `but` is the one that still is.
pub fn away(doc: &mut Doc, but: Option<&str>) {
    let old = |n: &String| n.starts_with(VIEW) && Some(n.as_str()) != but;
    if doc.library.models.iter().any(|m| old(&m.0)) {
        Rc::make_mut(&mut doc.library).models.retain(|m| !old(&m.0));
        doc.assets_revision += 1;
    }
}

fn picture_of(kind: Sort) -> &'static str {
    match kind {
        Sort::Model => icon::CUBE,
        Sort::Character => icon::BODY,
        Sort::Animation => icon::PLAY,
        Sort::Material => icon::BALL,
        Sort::Picture => icon::FRAME,
        Sort::Sound => icon::MUSIC,
    }
}
fn one(kind: Sort) -> &'static str {
    match kind {
        Sort::Model => "Model",
        Sort::Character => "Character",
        Sort::Animation => "Animation",
        Sort::Material => "Material",
        Sort::Picture => "Picture",
        Sort::Sound => "Sound",
    }
}
fn thousands(n: usize) -> String {
    if n > 999 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
}
fn colours(p: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([p.width() as usize, p.height() as usize], p)
}

impl Editor {
    /// Whether a model of a game from Unreal stands on the stage.
    pub(super) fn inside_on_stage(&self) -> bool {
        self.unreal.inside.as_ref().is_some_and(Look::on_stage)
    }

    pub(super) fn inside_page(&mut self, ui: &mut Ui, body: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        let Some(mut l) = self.unreal.inside.take() else { return };
        l.step(doc);
        if let Some(p) = l.fresh.take() {
            l.shown = Some(Shown::Picture(ui.ctx().load_texture("unreal picture", colours(&p), egui::TextureOptions::LINEAR)));
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            l.alone = false;
        }
        let alone = l.alone && l.on_stage();
        let wide = if alone { 0.0 } else { (body.width() * 0.42).clamp(330.0, 600.0) };
        let left = Rect::from_min_max(body.min + Vec2::splat(14.0), pos2(body.left() + wide, body.bottom() - 14.0));
        let rest = Rect::from_min_max(pos2(if alone { body.left() } else { left.right() + 14.0 }, body.top()), body.max);

        self.view = body;
        let p = ui.painter().clone();
        look::shadow(&p, &c, body, 30.0, 20, 60, 0.14);
        let before = self.stage.model().to_string();
        let model = match &l.shown {
            Some(Shown::Model { name, clip, .. }) => Some((name.clone(), clip.clone())),
            _ => None,
        };
        match model {
            Some((name, clip)) => {
                if let Err(e) = self.stage.show(doc, &name, c.dark) {
                    l.shown = Some(Shown::Problem(e));
                }
                self.stage.beside = (rest.left() - body.left()) * 0.5 / body.height();
                if before != self.stage.model() {
                    self.stage.clip = clip;
                    self.stage.fit(rest.width() / body.height() * 0.9, 0.62);
                    self.stage.face_front();
                    self.stage.jump();
                }
                match self.picture.filter(|_| facts.ready) {
                    Some(t) => look::picture(&p, (t, body.size()), body, 30.0, Color32::WHITE),
                    None => {
                        p.rect_filled(body, round(30.0), c.tile);
                        super::filling(ui, rest.center(), self.time);
                    }
                }
                let a = ui.interact(body, ui.scope_id().with("unreal thing"), Sense::click_and_drag());
                self.orbit(ui, &a, false);
            }
            None => drop(p.rect_filled(body, round(30.0), if c.dark { c.tile } else { look::mix(c.panel, c.fill, 0.55) })),
        }
        let root = doc.root.clone();
        if !alone {
            self.inside_list(ui, left, &mut l, &root, actions);
        }
        let close = self.inside_thing(ui, rest, &mut l, doc, actions);
        if l.game.busy() || l.chosen.is_some() && l.shown.is_none() || self.unreal.busy().is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        if close {
            away(doc, None);
            actions.push(Action::Unreal(Ask::Listen(false)));
            self.unreal.leave();
        } else {
            self.unreal.inside = Some(l);
        }
    }

    /// The shelf with everything that was found, and below it what is ticked.
    fn inside_list(&mut self, ui: &mut Ui, r: Rect, l: &mut Look, root: &std::path::Path, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let find = Rect::from_min_size(r.min + vec2(14.0, 14.0), vec2(r.width() - 28.0, 42.0));
        w::field(ui, &c, find, &mut l.find, "Find by name or folder", Some(icon::SEARCH));
        let chips = Rect::from_min_size(r.min + vec2(14.0, 66.0), vec2(r.width() - 28.0, 100.0));
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                if super::scene::chip(ui, &c, "All", l.kind.is_none()) {
                    l.kind = None;
                }
                for (k, n) in &l.count {
                    if super::scene::chip(ui, &c, &format!("{} {}", k.many(), thousands(*n)), l.kind == Some(*k)) {
                        l.kind = Some(*k);
                    }
                }
            });
        });
        let words = l.find.trim().to_lowercase();
        let found = match &l.found {
            Some(f) if f.0 == words && f.1 == l.kind => f.2.clone(),
            _ => {
                let all = Rc::new(search(&l.game.items, &words, l.kind));
                l.found = Some((words.clone(), l.kind, all.clone()));
                all
            }
        };
        let top = used.response.rect.bottom() + 8.0;
        look::text(ui.painter(), pos2(r.left() + 17.0, top + 11.0), Align2::LEFT_CENTER, &format!("{} {}", thousands(found.len()), if found.len() == 1 { "thing" } else { "things" }), 13.0, 500.0, c.muted);
        let all = !found.is_empty() && found.iter().all(|i| l.ticked.contains(i));
        if !found.is_empty() && look::pill(ui, &c, pos2(r.right() - 14.0, top - 2.0), true, 26.0, Kind::Plain, None, if all { "Untick these" } else { "Tick these" }).0.clicked() {
            for i in found.iter() {
                if all { l.ticked.remove(i) } else { l.ticked.insert(*i) };
            }
        }
        let foot = Rect::from_min_max(pos2(r.left() + 14.0, r.bottom() - 64.0), r.max - vec2(14.0, 12.0));
        let place = Rect::from_min_max(pos2(r.left() + 14.0, top + 30.0), pos2(r.right() - 8.0, foot.top() - 8.0));
        let (game, pictures, now, chosen, ticked) = (&l.game, &mut l.pictures, self.time, l.chosen, &l.ticked);
        let card = |i: usize| {
            let x = &game.items[i];
            Card { title: x.name.clone(), about: format!("{}\n{} in {}", x.name, one(x.kind), x.folder()), icon: picture_of(x.kind), chosen: chosen == Some(i), ticked: Some(ticked.contains(&i)) }
        };
        // Both white and black things have to stand out from it.
        let back = if c.dark { look::mix(c.fill, Color32::WHITE, 0.14) } else { look::mix(c.fill, Color32::BLACK, 0.13) };
        let empty = "Nothing here is called that. Part of a name or a folder is enough.";
        let did = shelf::show(ui, &c, place, ("unreal things", &words, l.kind), &found, empty, card, |ui, i| pictures.get(ui, i, now, || game.small(i).map(|p| on(&p, back))));
        match did {
            Some(Did::Choose(i)) => l.choose(i),
            Some(Did::Tick(i)) if !l.ticked.remove(&i) => drop(l.ticked.insert(i)),
            _ => {}
        }

        // What happens with the ticked ones.
        let p = ui.painter().clone();
        let line = |t: &str, color| look::short(&p, pos2(foot.left() + 4.0, foot.center().y), t, 14.0, 500.0, color, foot.width() - 190.0);
        if let Some(now) = self.unreal.busy() {
            let bar = Rect::from_min_size(foot.left_bottom() - vec2(0.0, 6.0), vec2(foot.width(), 6.0));
            p.rect_filled(bar, round(3.0), c.fill);
            p.rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * now.part).max(6.0), 6.0)), round(3.0), ORANGE);
            line(&format!("{:.0}%  {}", now.part * 100.0, now.words), c.ink);
            if look::pill(ui, &c, pos2(foot.right(), foot.top() + 4.0), true, 36.0, Kind::Plain, None, "Stop").0.clicked() {
                self.unreal.stop();
            }
        } else if l.ticked.is_empty() {
            look::lines(&p, pos2(foot.left() + 4.0, foot.top() + 6.0), Align2::LEFT_TOP, "Tick what you want in your project, or press one to see it large. Characters bring their most useful animations along.", 13.5, 450.0, c.muted, foot.width() - 8.0);
        } else {
            let n = l.ticked.len();
            line(&format!("{} ticked", thousands(n)), c.ink);
            let (a, q) = look::pill(ui, &c, pos2(foot.right(), foot.top() + 4.0), true, 44.0, Kind::Hot, Some(icon::IMPORT), &format!("Bring in {}", thousands(n)));
            if a.clicked() {
                l.told = None;
                if let Err(e) = self.unreal.take(&l.game, l.ticked.iter().copied().collect(), root.to_path_buf()) {
                    actions.push(Action::Note(e));
                }
            }
            if look::pill(ui, &c, pos2(q.left() - 8.0, foot.top() + 8.0), true, 36.0, Kind::Plain, None, "Clear").0.clicked() {
                l.ticked.clear();
            }
        }
    }

    /// The chosen thing, large. Says whether the person wants to leave the game.
    fn inside_thing(&mut self, ui: &mut Ui, r: Rect, l: &mut Look, doc: &mut Doc, actions: &mut Vec<Action>) -> bool {
        let c = self.colours;
        let p = ui.painter().clone();
        let (ink, soft) = (if c.dark { Color32::WHITE } else { c.ink }, if c.dark { c.muted } else { look::mix(c.ink, c.muted, 0.5) });
        let busy = self.unreal.busy().is_some();
        let (close, q) = look::pill(ui, &c, pos2(r.right() - 16.0, r.top() + 16.0), true, 34.0, Kind::Plain, Some(icon::LEFT), "Another game");
        let leave = close.clicked() && !busy;
        let at = r.min + vec2(18.0, 22.0);
        let item = l.chosen.and_then(|i| l.game.items.get(i)).cloned();
        let room = (q.left() - at.x - 16.0).max(60.0);
        let Some(item) = item else {
            look::short(&p, at + vec2(0.0, 17.0), &l.game.game, 28.0, 650.0, ink, room);
            let middle = r.center() - vec2(0.0, 50.0);
            look::text(&p, middle, Align2::CENTER_CENTER, "Look around", 30.0, 650.0, ink);
            look::lines(&p, middle + vec2(0.0, 32.0), Align2::CENTER_TOP, "Everything in this game that Railshot can use. Press something to see it large, and tick what you want. Only for games that you made, or have the rights to.", 15.0, 450.0, soft, (r.width() - 60.0).min(440.0));
            // What is missing stays readable here, and never only as an empty list.
            let mut wrong = l.game.notes.clone();
            if let Some(e) = l.game.no_pictures() {
                wrong.insert(0, format!("None of the small pictures could be made. {e}"));
            }
            let wide = (r.width() - 60.0).min(480.0);
            let q = Rect::from_min_max(pos2(middle.x - wide / 2.0, middle.y + 130.0), pos2(middle.x + wide / 2.0, r.bottom() - 16.0));
            w::column(ui, "unreal wrong", q, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for n in &wrong {
                    super::roblox::note(ui, &c, ORANGE, icon::STAR, n);
                }
                let words = if l.copied { "Copied. Paste it where you ask for help" } else { "Something missing? Copy a report" };
                if w::wide(ui, &c, words, Some(if l.copied { icon::CHECK } else { icon::COPY }), Kind::Plain) {
                    ui.ctx().copy_text(format!("{}{}{}\n", l.report, l.game.went(), wrong.join("\n")));
                    l.copied = true;
                }
            });
            told(ui, &c, r, l);
            return leave;
        };
        look::short(&p, at + vec2(0.0, 17.0), &item.name, 28.0, 650.0, ink, room);
        look::short(&p, at + vec2(0.0, 50.0), &format!("{} in {}", one(item.kind), item.folder()), 14.5, 500.0, soft, r.width() - 40.0);

        let middle = r.center();
        let y = r.bottom() - 70.0;
        match &mut l.shown {
            None => {
                super::filling(ui, middle, self.time);
                look::text(&p, middle + vec2(0.0, 44.0), Align2::CENTER_CENTER, if busy { "It is shown when the others are here" } else { "Reading it" }, 14.5, 500.0, soft);
            }
            Some(Shown::Problem(e)) => {
                let mut e = e.clone();
                if let Some(f) = e.get(..1) {
                    e = f.to_uppercase() + &e[1..];
                }
                look::icon(&p, icon::CLOSE, middle - vec2(0.0, 40.0), 30.0, 2.0, RED);
                look::lines(&p, middle, Align2::CENTER_TOP, &format!("{e}."), 15.0, 500.0, ink, (r.width() - 60.0).min(460.0));
            }
            Some(Shown::Picture(t)) => {
                let (room, size) = (vec2(r.width() - 60.0, r.height() - 230.0).max(Vec2::splat(40.0)), t.resolution_vec2());
                let k = (room / size).min_elem().min(4.0);
                look::picture(&p, (t.id(), size), Rect::from_center_size(middle + vec2(0.0, 6.0), size * k), 12.0, Color32::WHITE);
                look::text(&p, pos2(middle.x, y - 22.0), Align2::CENTER_CENTER, &format!("{} x {} dots", size.x, size.y), 13.5, 500.0, soft);
            }
            Some(Shown::Sound(h)) => {
                let q = Rect::from_center_size(middle, vec2((r.width() - 80.0).min(640.0), (r.height() * 0.3).min(190.0)));
                let played = l.playing.map(|since| ((self.time - since) as f32 / h.seconds.max(0.01)).min(1.0));
                let step = q.width() / h.loud.len().max(1) as f32;
                for (i, v) in h.loud.iter().enumerate() {
                    let x = q.left() + (i as f32 + 0.5) * step;
                    let done = played.is_some_and(|t| i as f32 / h.loud.len() as f32 <= t);
                    let bar = Rect::from_center_size(pos2(x, q.center().y), vec2((step * 0.62).max(1.0), (v * q.height()).max(3.0)));
                    p.rect_filled(bar, round(1.5), if done { ORANGE } else { soft });
                }
                look::text(&p, pos2(middle.x, y - 22.0), Align2::CENTER_CENTER, &format!("{:.1} seconds", h.seconds), 13.5, 500.0, soft);
                if played == Some(1.0) {
                    l.playing = None;
                } else if played.is_some() {
                    ui.ctx().request_repaint();
                }
                let words = if l.playing.is_some() { "Stop" } else { "Listen" };
                if look::pill(ui, &c, pos2(middle.x - 56.0, q.bottom() + 26.0), false, 42.0, Kind::Main, Some(if l.playing.is_some() { icon::STOP } else { icon::PLAY }), words).0.clicked() {
                    l.playing = if l.playing.is_some() { None } else { Some(self.time) };
                    actions.push(Action::Unreal(Ask::Listen(l.playing.is_some())));
                }
            }
            Some(Shown::Model { size, triangles, clips, clip, .. }) => {
                let words = match item.kind {
                    Sort::Material => "On a ball of half a metre".into(),
                    _ => format!("{} x {} x {} m    {} triangles", w::plain(size.x, 2), w::plain(size.y, 2), w::plain(size.z, 2), if *triangles > 9999 { format!("{} thousand", *triangles / 1000) } else { triangles.to_string() }),
                };
                look::text(&p, pos2(middle.x, y - 22.0), Align2::CENTER_CENTER, &words, 13.5, 500.0, soft);
                if item.kind == Sort::Character && !clips.is_empty() {
                    let q = Rect::from_min_size(at + vec2(0.0, 72.0), vec2(300.0, 32.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(q), |ui| {
                        let b = w::pick(ui, &c, self.stage.clip.as_deref().unwrap_or("Standing"), None);
                        w::menu(&c, &b, 280.0, |ui| {
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                if w::entry(ui, &c, "Standing", "", self.stage.clip.is_none()) {
                                    (self.stage.clip, *clip) = (None, None);
                                    ui.close();
                                }
                                for n in clips.iter() {
                                    if w::entry(ui, &c, n, "", self.stage.clip.as_deref() == Some(n)) {
                                        (self.stage.clip, *clip) = (Some(n.clone()), Some(n.clone()));
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                }
                // On the other side of the button that brings it in.
                let bar = Rect::from_min_size(pos2(r.right() - 16.0 - 108.0, y), vec2(108.0, 50.0));
                w::float(ui, &c, bar, 25.0);
                if w::tool(ui, &c, pos2(bar.left() + 32.0, bar.center().y), if l.alone { "Show the list again" } else { "Only this" }, "", icon::FRAME, l.alone) {
                    l.alone = !l.alone;
                }
                if w::tool(ui, &c, pos2(bar.left() + 76.0, bar.center().y), "Turn by itself", "", icon::AGAIN, self.stage.turning) {
                    self.stage.turning = !self.stage.turning;
                }
            }
        }

        // Bring it in, or use it when it is here already.
        let model = l.here.get(&item.place.path).cloned().filter(|_| matches!(item.kind, Sort::Model | Sort::Character));
        let left = pos2(r.left() + 16.0, y);
        if let Some(name) = model {
            if look::pill(ui, &c, left, false, 50.0, Kind::Hot, Some(icon::PLUS), "Add to scene").0.clicked() {
                match self.add_model(doc, name, None) {
                    Ok(()) => {
                        self.next_desk = Some(Desk::Scene);
                        actions.push(Action::Note(format!("{} is in the scene", item.name)));
                    }
                    Err(e) => actions.push(Action::Note(e)),
                }
            }
        } else if !busy && !matches!(l.shown, Some(Shown::Problem(_))) && look::pill(ui, &c, left, false, 50.0, Kind::Hot, Some(icon::IMPORT), "Bring it in").0.clicked() {
            l.told = None;
            if let Err(e) = self.unreal.take(&l.game, l.chosen.into_iter().collect(), doc.root.clone()) {
                actions.push(Action::Note(e));
            }
        }
        told(ui, &c, r, l);
        leave
    }
}

/// What came of the last import, on a card that can be closed.
fn told(ui: &mut Ui, c: &Palette, r: Rect, l: &mut Look) {
    let Some((said, notes)) = &l.told else { return };
    let wide = (r.width() - 36.0).min(460.0);
    let mut all = vec![match said {
        Ok(s) => (w::LEAF, icon::CHECK, s.clone()),
        Err(e) => (RED, icon::CLOSE, e.clone()),
    }];
    all.extend(notes.iter().take(4).map(|n| (ORANGE, icon::STAR, n.clone())));
    if notes.len() > 4 {
        all.push((ORANGE, icon::STAR, format!("{} more notes", notes.len() - 4)));
    }
    let tall: f32 = all.iter().map(|(_, _, s)| look::galley(ui.painter(), s, 14.0, 430.0, c.ink, wide - 28.0 - 44.0 - 30.0).size().y.max(28.0) + 10.0).sum::<f32>() + 22.0;
    let q = Rect::from_min_size(pos2(r.right() - 16.0 - wide, r.top() + 112.0), vec2(wide, tall.min(r.height() - 220.0)));
    w::float(ui, c, q, 20.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(q.min + vec2(14.0, 12.0), q.max - vec2(44.0, 8.0))), |ui| {
        ui.set_clip_rect(q.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.y = 6.0;
        for (color, path, s) in &all {
            super::roblox::note(ui, c, *color, path, s);
        }
    });
    if w::tool(ui, c, q.right_top() + vec2(-26.0, 26.0), "Close", "", icon::CLOSE, false) {
        l.told = None;
    }
}

/// A small picture before the colour of its card.
fn on(p: &image::RgbaImage, back: Color32) -> ColorImage {
    let pixels = p.pixels().map(|d| look::mix(back, Color32::from_rgb(d.0[0], d.0[1], d.0[2]), d.0[3] as f32 / 255.0)).collect();
    ColorImage::new([p.width() as usize, p.height() as usize], pixels)
}

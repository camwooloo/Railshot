//! Everything for making a game by hand, in the frame of the program: the scene, characters, looks, blocks and music.

mod blocks;
mod characters;
mod looks;
mod pictures;
mod scene;
mod stage;
mod view;
pub mod widgets;

use crate::character;
use crate::doc::Doc;
use crate::perf::{Perf, Stats};
use crate::reflex::Reflex;
use crate::render::{GpuTimes, Quality, Upscale, View};
use crate::scene::{Object, Shape};
use crate::studio::panel::Go;
use egui::{Align2, Color32, Key, Modifiers, Order, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use glam::{Quat, Vec3};
use railshot_front::home::{Desk, Home, Want};
use railshot_front::window::Asks;
use std::path::{Path, PathBuf};
use widgets::{Kind, Palette, Texture, icon, look};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Play,
    /// From the running game back to the editor.
    Edit,
    /// Start the running game anew.
    Again,
    Full,
    Note(String),
    Quality(Quality),
    Upscale(Upscale),
    Dlss(bool),
    Rays(bool),
    Reflex(Reflex),
    /// Ask for a model file, or for a folder with a model or pictures.
    Choose { folder: bool },
    /// Files or folders dropped on the window.
    BringIn(Vec<PathBuf>),
    /// Keep the picture on the stage for the card of this character.
    Portrait(String),
    Do(Next),
}

/// What replaces the open scene, so that its changes have to be kept or given up first.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Want(Want),
    Close,
    /// Another piece in the studio, which leaves the scene as it is.
    Sound(Go),
}

pub struct Facts<'a> {
    pub perf: &'a Perf,
    pub stats: Stats,
    pub gpu: GpuTimes,
    pub triangles: u32,
    pub draw_calls: u32,
    pub adapter: &'a str,
    pub quality: Quality,
    pub upscale: Upscale,
    /// None when the build or the graphics card can't do it.
    pub dlss: Option<bool>,
    /// None when the graphics card can't do it.
    pub rays: Option<bool>,
    pub reflex: Option<Reflex>,
    /// The renderer is there, so scenes can be shown.
    pub ready: bool,
    pub full: bool,
}

pub struct Editor {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    speed: f32,
    /// Where the camera glides to, and how far it is.
    glide: Option<Glide>,
    /// The right mouse button is held over the room: look around and fly.
    pub flying: bool,
    /// Where music and sound effects are made.
    pub studio: crate::studio::panel::Studio,
    home: Option<Home>,
    colours: Palette,
    /// Where the scene shows in the window, in points. Empty while a page without one is open.
    view: Rect,
    /// The picture of it.
    pub picture: Option<egui::TextureId>,
    waiting: Option<Next>,
    /// A button on one page that leads to another.
    next_desk: Option<Desk>,
    time: f64,
    scene: scene::Page,
    characters: characters::Page,
    looks: looks::Page,
    blocks: blocks::Page,
    stage: stage::Stage,
    pictures: pictures::Pictures,
}

struct Glide {
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    part: f32,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            eye: Vec3::new(3.6, 3.1, 7.0),
            yaw: 0.42,
            pitch: -0.25,
            fov: 65f32.to_radians(),
            speed: 5.0,
            glide: None,
            flying: false,
            studio: crate::studio::panel::Studio::new(),
            home: None,
            colours: look::LIGHT,
            view: Rect::NOTHING,
            picture: None,
            waiting: None,
            next_desk: None,
            time: 0.0,
            scene: Default::default(),
            characters: Default::default(),
            looks: Default::default(),
            blocks: Default::default(),
            stage: Default::default(),
            pictures: Default::default(),
        }
    }

    /// Put the editor into the frame of the program, with this page open.
    pub fn move_in(&mut self, mut home: Home, desk: Option<Desk>) {
        home.open(desk);
        self.home = Some(home);
    }
    pub fn desk(&self) -> Option<Desk> {
        self.home.as_ref().and_then(|h| h.desk)
    }
    pub fn open(&mut self, desk: Desk) {
        if let Some(h) = &mut self.home {
            h.open(Some(desk));
        }
    }
    /// The graphics card was given back, and every picture with it.
    pub fn forget_pictures(&mut self, doc: &Doc) {
        let desk = self.desk();
        (self.picture, self.pictures) = (None, Default::default());
        self.move_in(Home::guest(doc.root.clone()), desk);
    }
    pub fn say(&mut self, ctx: &egui::Context, words: &str) {
        let low = words.to_lowercase();
        let bad = ["could not", "can't", "error", "there is no", "problem", "failed"].iter().any(|w| low.contains(w));
        if let Some(h) = &mut self.home {
            h.say(words, bad, ctx.input(|i| i.time));
        }
        ctx.request_repaint();
    }

    /// Whether the open page shows a scene, and not only an interface.
    pub fn shows_scene(&self) -> bool {
        self.desk().is_some_and(|d| d != Desk::Music)
    }
    pub fn calm(&self) -> bool {
        !self.shows_scene()
    }
    /// The size of the picture of the scene, in real pixels.
    pub fn pane(&self, pixels_per_point: f32) -> Option<(u32, u32)> {
        let s = self.view.size() * pixels_per_point;
        (self.shows_scene() && s.x >= 1.0 && s.y >= 1.0).then(|| (s.x.round() as u32, s.y.round() as u32))
    }
    /// What is shown instead of the open scene.
    pub fn stage(&self) -> Option<&stage::Stage> {
        matches!(self.desk(), Some(Desk::Characters | Desk::Blocks)).then_some(&self.stage)
    }
    /// Time goes on for what moves by itself.
    pub fn step(&mut self, dt: f32, doc: &Doc) {
        if let Some(g) = &mut self.glide {
            g.part = (g.part + dt / 0.35).min(1.0);
            let k = 1.0 - (1.0 - g.part).powi(3);
            let (at, rot) = (g.from.0.lerp(g.to.0, k), g.from.1.slerp(g.to.1, k));
            self.eye = at;
            self.turn_to(rot * Vec3::NEG_Z);
            if self.glide.as_ref().is_some_and(|g| g.part >= 1.0) {
                self.glide = None;
            }
        }
        if matches!(self.desk(), Some(Desk::Characters | Desk::Blocks)) {
            self.stage.step(dt, doc);
        }
    }

    pub fn view(&self) -> View {
        match self.stage() {
            Some(s) => s.view(),
            None => View { eye: self.eye, rot: Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch), fov: self.fov },
        }
    }
    pub fn look(&mut self, right: f32, down: f32) {
        self.yaw = (self.yaw - right).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - down).clamp(-1.55, 1.55);
    }
    /// x: right, y: up, z: back.
    pub fn fly(&mut self, dt: f32, wish: Vec3, fast: bool) {
        self.glide = None;
        self.eye += self.view().rot * wish.clamp_length_max(1.0) * self.speed * if fast { 3.0 } else { 1.0 } * dt;
        self.eye = self.eye.clamp(Vec3::splat(-9000.0), Vec3::splat(9000.0));
    }
    fn turn_to(&mut self, d: Vec3) {
        let d = d.normalize_or(Vec3::NEG_Z);
        if d.x.abs() + d.z.abs() > 1e-4 {
            self.yaw = (-d.x).atan2(-d.z).rem_euclid(std::f32::consts::TAU);
        }
        self.pitch = d.y.clamp(-1.0, 1.0).asin().clamp(-1.55, 1.55);
    }
    pub fn look_at(&mut self, target: Vec3) {
        self.glide = None;
        self.turn_to(target - self.eye);
    }
    pub fn focus(&mut self, o: &Object) {
        self.glide = None;
        self.eye = self.before(o);
    }
    /// From where an object fills a good part of the view.
    fn before(&self, o: &Object) -> Vec3 {
        let away = (o.scale().length() * 1.1).max(1.0);
        o.pos() + self.view().rot * Vec3::Z * away
    }
    fn glide_to(&mut self, eye: Vec3, rot: Quat) {
        self.glide = Some(Glide { from: (self.eye, self.view().rot), to: (eye, rot), part: 0.0 });
    }
    /// Another scene was opened: stand where its player starts, a few steps back.
    pub fn arrive(&mut self, doc: &Doc) {
        let s = &doc.scene;
        let turn = Quat::from_rotation_y(s.spawn_yaw.to_radians());
        let feet = Vec3::from(s.spawn);
        let (low, high) = doc.room();
        self.eye = (feet + Vec3::Y * 2.4 + turn * Vec3::Z * 3.0).clamp(low + 0.3, (high - 0.3).max(low + 0.3));
        self.look_at(feet + Vec3::Y * 1.2 + turn * Vec3::NEG_Z * 4.0);
        self.scene = Default::default();
    }

    /// True if the person has to decide about their changes first. What is next then waits for that.
    pub fn ask_first(&mut self, doc: &mut Doc, next: Next) -> bool {
        doc.commit();
        if !doc.unsaved() && !doc.desk.unsaved() {
            return false;
        }
        self.waiting = Some(next);
        true
    }

    /// Paint the whole window.
    pub fn show(&mut self, ui: &mut Ui, doc: &mut Doc, facts: &Facts, asks: &mut Asks) -> Vec<Action> {
        let Some(mut home) = self.home.take() else { return vec![] };
        self.time = ui.input(|i| i.time);
        match self.studio.wanted.take() {
            Some(true) => home.open(Some(Desk::Music)),
            Some(false) if home.desk == Some(Desk::Music) => home.open(Some(Desk::Scene)),
            _ => {}
        }
        (self.colours, self.view) = (home.colours(), Rect::NOTHING);
        let mut actions = vec![];
        if self.waiting.is_none() {
            self.keys(ui, doc, home.desk, &mut actions);
        }
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            home.open(Some(Desk::Scene));
            actions.push(Action::BringIn(dropped));
        }
        let before = home.desk;
        home.show(ui, asks, &mut |ui, desk, body, head| {
            self.colours = self.home_colours(ui);
            self.page(ui, desk, body, head, doc, facts, &mut actions);
        });
        if let Some(d) = self.next_desk.take() {
            home.open(Some(d));
        }
        if before != home.desk {
            self.left(before, doc);
        }
        for w in std::mem::take(&mut home.wants) {
            let same = matches!(&w, Want::Scene { name, .. } if *name == doc.file);
            let replaces = matches!(w, Want::Scene { .. } | Want::Game { .. } | Want::Project(_)) && !same;
            if !replaces || !self.ask_first(doc, Next::Want(w.clone())) {
                actions.push(Action::Do(Next::Want(w)));
            }
        }
        self.home = Some(home);
        self.question(ui, doc, &mut actions);
        // Letting go of the mouse or a text field ends one undo step.
        if !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            doc.commit();
        }
        actions
    }

    fn home_colours(&self, ui: &Ui) -> Palette {
        if ui.visuals().dark_mode { look::DARK } else { look::LIGHT }
    }

    /// A page was left for another one.
    fn left(&mut self, page: Option<Desk>, _doc: &mut Doc) {
        self.flying = false;
        if page == Some(Desk::Music) {
            self.studio.silence();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn page(&mut self, ui: &mut Ui, desk: Desk, body: Rect, head: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        if desk == Desk::Music {
            self.studio.show(ui, self.colours, body, head, doc, actions);
            match self.studio.wish.take() {
                Some(go) if doc.desk.unsaved() => self.waiting = Some(Next::Sound(go)),
                Some(go) => self.hear(doc, go, actions),
                None => {}
            }
            return;
        }
        self.view = body;
        let p = ui.painter().clone();
        let c = self.colours;
        look::shadow(&p, &c, body, 30.0, 20, 60, 0.14);
        match self.picture.filter(|_| facts.ready) {
            Some(t) => look::picture(&p, (t, body.size()), body, 30.0, Color32::WHITE),
            None => {
                p.rect_filled(body, look::round(30.0), c.tile);
                filling(ui, body.center(), self.time);
            }
        }
        if !facts.ready {
            return;
        }
        match desk {
            Desk::Scene => self.scene_page(ui, body, head, doc, facts, actions),
            Desk::Characters => self.characters_page(ui, body, head, doc, facts, actions),
            Desk::Looks => self.looks_page(ui, body, head, doc, facts, actions),
            Desk::Blocks => self.blocks_page(ui, body, head, doc, facts, actions),
            Desk::Music => {}
        }
    }

    fn hear(&mut self, doc: &mut Doc, go: Go, actions: &mut Vec<Action>) {
        if let Err(e) = self.studio.go(doc, go) {
            actions.push(Action::Note(e));
        }
    }

    fn keys(&mut self, ui: &Ui, doc: &mut Doc, desk: Option<Desk>, actions: &mut Vec<Action>) {
        if ui.ctx().egui_wants_keyboard_input() || self.flying || desk.is_none() {
            return;
        }
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if desk == Some(Desk::Music) {
            return;
        }
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            doc.redo();
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            doc.undo();
        }
        if hit(Modifiers::COMMAND, Key::S) {
            actions.push(save(doc));
        }
        if desk == Some(Desk::Scene) {
            self.scene_keys(ui, doc);
        }
    }

    /// Ask what happens to changes that aren't saved.
    fn question(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let Some(next) = self.waiting.clone() else { return };
        let (c, all) = (self.colours, ui.ctx().content_rect());
        let layer = egui::LayerId::new(Order::Tooltip, ui.scope_id().with("question"));
        let sound = doc.desk.unsaved();
        let scene = doc.unsaved() && !matches!(next, Next::Sound(_));
        let what = match (scene, sound) {
            (true, true) => "The scene and the sound have changes",
            (_, true) => "The sound has changes",
            _ => "The scene has changes",
        };
        let mut done = None;
        ui.scope_builder(egui::UiBuilder::new().layer_id(layer).max_rect(all), |ui| {
            let p = ui.painter().clone();
            ui.interact(all, ui.scope_id().with("behind"), Sense::click_and_drag());
            p.rect_filled(all, 0.0, Color32::from_black_alpha(if c.dark { 150 } else { 90 }));
            let r = Rect::from_center_size(all.center(), vec2(480.0, 236.0));
            look::shadow(&p, &c, r, 32.0, 30, 80, 0.3);
            p.rect_filled(r, look::round(32.0), c.panel);
            look::mark(&p, r.min + vec2(50.0, 48.0), 42.0, c.ink);
            look::text(&p, r.min + vec2(28.0, 82.0), Align2::LEFT_TOP, what, 21.0, 600.0, c.ink);
            let about = match next {
                Next::Close => "Keep them before Railshot closes?",
                Next::Want(_) => "Keep them before another scene opens?",
                Next::Sound(_) => "Keep them before something else opens?",
            };
            look::text(&p, r.min + vec2(28.0, 114.0), Align2::LEFT_TOP, about, 15.0, 400.0, c.muted);
            let y = r.bottom() - 72.0;
            let (a, q) = look::pill(ui, &c, pos2(r.left() + 26.0, y), false, 46.0, Kind::Hot, Some(icon::SAVE), "Save");
            let (b, q) = look::pill(ui, &c, pos2(q.right() + 10.0, y), false, 46.0, Kind::Plain, None, "Don't save");
            let (x, _) = look::pill(ui, &c, pos2(q.right() + 10.0, y), false, 46.0, Kind::Plain, None, "Cancel");
            if a.clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                done = Some(true);
            } else if b.clicked() {
                done = Some(false);
            } else if x.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.waiting = None;
            }
        });
        let Some(keep) = done else { return };
        self.waiting = None;
        if keep {
            let scene = if scene { doc.save(None).map(drop) } else { Ok(()) };
            let sound = if sound { doc.desk.save().map(drop) } else { Ok(()) };
            if let Err(e) = scene.and(sound) {
                return actions.push(Action::Note(format!("It could not be saved: {e}")));
            }
        } else {
            if scene {
                doc.give_up();
            }
            doc.desk.close();
        }
        match next {
            Next::Sound(go) => self.hear(doc, go, actions),
            next => actions.push(Action::Do(next)),
        }
    }

    pub fn add_model(&mut self, doc: &mut Doc, name: String, at: Option<Vec3>) -> Result<(), String> {
        let folder = doc.root.join("models");
        let new = std::rc::Rc::make_mut(&mut doc.library).need(&folder, &name)?;
        doc.assets_revision += new as u64;
        let i = doc.library.find(&name).ok_or("the model is missing")?;
        let size = doc.library.models[i].1.size.to_array();
        let called = name.strip_prefix(crate::kit::PREFIX).and_then(|n| n.split('/').next()).unwrap_or(&name);
        self.add(doc, Object { name: widgets::spoken(called), shape: Shape::Model, model: Some(name.clone()), size, ..Default::default() }, at)
    }

    /// Put something in front of the camera, or let it stand at a place. It is selected then.
    pub fn add(&mut self, doc: &mut Doc, mut o: Object, at: Option<Vec3>) -> Result<(), String> {
        let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch);
        let mut p = at.map_or_else(|| self.eye + rot * Vec3::NEG_Z * 3.5f32.max(o.scale().length() * 1.2), |p| p + Vec3::Y * if o.shape == Shape::None { 1.0 } else { o.size[1] * 0.5 });
        if at.is_none() && o.shape != Shape::None {
            p.y = p.y.max(o.size[1] * 0.5);
        }
        o.position = (p * 100.0).round().to_array().map(|v| v / 100.0);
        doc.selected = Some(doc.edit(|s, _| Ok(s.add(o)))?);
        self.scene.more.clear();
        Ok(())
    }

    /// Make an anime character. It is open on the page for characters then.
    pub fn new_character(&mut self, doc: &mut Doc) -> Result<(), String> {
        let taken = doc.model_files();
        let name = (1..).map(|n| format!("character-{n}")).find(|n| !taken.contains(&format!("{}{n}", character::PREFIX))).unwrap_or_default();
        doc.make_character(&name, &serde_json::Value::Null, None)?;
        self.characters.choose(format!("{}{name}", character::PREFIX));
        Ok(())
    }

    /// Import a model and put it in the scene, or import a material and put it on the selected object.
    /// Returns what to tell the person.
    pub fn bring_in(&mut self, doc: &mut Doc, source: &Path) -> String {
        let base = crate::surface::tidy_name(source.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
        let base = if base.is_empty() { "imported".to_string() } else { base };
        let free = |taken: Vec<String>| {
            let mut name = base.clone();
            let mut n = 2;
            while taken.contains(&name) {
                name = format!("{base}-{n}");
                n += 1;
            }
            name
        };
        let only_pictures = source.is_dir() && !crate::assets::holds_model(source);
        let done = if only_pictures {
            let name = free(doc.material_files());
            doc.import_material(&name, source, &serde_json::Value::Null, false).map(|_| {
                if let Some(mut o) = doc.selected.and_then(|id| doc.scene.get(id)).filter(|o| o.shape != Shape::Model && o.shape != Shape::None).cloned() {
                    o.surface = Some(name.clone());
                    doc.edit_live(o);
                    doc.commit();
                }
                format!("Imported the material {name}")
            })
        } else {
            let name = free(doc.model_files());
            // A file with nothing but movements is for the character that is selected.
            let character = doc.selected.and_then(|id| doc.scene.get(id)).filter(|o| doc.library.rig(o).is_some()).and_then(|o| o.model.clone());
            let first = doc.import_model(&name, source, Default::default());
            if let (Err(_), Some(model)) = (&first, character)
                && let Ok(about) = doc.import_animations(&model, source, None)
            {
                let added: Vec<&str> = about["added"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect();
                return format!("{model} can do this now: {}", added.join(", "));
            }
            first.map(|about| {
                let _ = self.add_model(doc, name.clone(), None);
                doc.commit();
                let notes: Vec<&str> = about["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect();
                [vec![format!("Imported {name}").as_str()], notes].concat().join(". ")
            })
        };
        done.unwrap_or_else(|e| format!("Could not import {}: {e}", source.file_name().unwrap_or_default().to_string_lossy()))
    }

    /// Something heard from a page about the picture on its stage.
    pub fn keep_portrait(&mut self, ctx: &egui::Context, doc: &Doc, name: &str, image: crate::render::Image) {
        self.pictures.keep(ctx, doc, name, image);
    }

    /// A small picture of a model, or nothing as long as there is none.
    fn picture_of(&mut self, ui: &Ui, doc: &Doc, name: &str) -> Option<Texture> {
        self.pictures.get(ui.ctx(), doc, name)
    }
}

/// Save the open scene under its own name.
fn save(doc: &mut Doc) -> Action {
    doc.commit();
    Action::Note(doc.save(None).map_or_else(|e| format!("It could not be saved: {e}"), |f| format!("Saved {f}")))
}

/// Our R, filling up while the renderer is made.
fn filling(ui: &Ui, at: Pos2, time: f64) {
    let p = ui.painter();
    look::glow(p, at, 260.0, look::ORANGE, 0.22);
    look::mark(p, at, 120.0, Color32::from_gray(0x3a));
    let t = ((time * 0.45).fract() as f32 * 1.25).min(1.0);
    let r = look::mark_rect(p, at, 120.0);
    for (path, color) in [(look::MARK_BODY, Color32::WHITE), (look::MARK_CUT, look::ORANGE)] {
        look::mark_part(p, path, at, 120.0, color, 1.0 - t);
    }
    look::text(p, pos2(at.x, r.bottom() + 34.0), Align2::CENTER_CENTER, "Getting the graphics ready", 16.0, 450.0, Color32::from_gray(0xb8));
    ui.ctx().request_repaint();
}

/// Undo, redo and save, from the right to the left. Gives back where they begin.
fn history(ui: &Ui, c: &Palette, right: Pos2, doc: &mut Doc, actions: &mut Vec<Action>) -> f32 {
    let r = Rect::from_min_max(pos2(right.x - 134.0, right.y - 23.0), pos2(right.x, right.y + 23.0));
    let p = ui.painter();
    p.rect_filled(r, look::round(23.0), c.panel);
    let at = |i: f32| pos2(r.left() + 25.0 + i * 42.0, r.center().y);
    if widgets::tool_if(ui, c, at(0.0), "Undo", "Ctrl Z", icon::UNDO, doc.can_undo()) {
        doc.undo();
    }
    if widgets::tool_if(ui, c, at(1.0), "Redo", "Ctrl Y", icon::REDO, doc.can_redo()) {
        doc.redo();
    }
    if widgets::tool_if(ui, c, at(2.0), "Save", "Ctrl S", icon::SAVE, doc.unsaved()) {
        actions.push(save(doc));
    }
    if doc.unsaved() {
        p.circle_filled(at(2.0) + Vec2::new(11.0, -11.0), 4.0, look::ORANGE);
    }
    r.left()
}

// TESTS

//! Everything for making a game by hand, in the frame of the program: the scene, characters, looks, blocks, effects, cutscenes and music.

mod assets;
mod blocks;
pub mod builder;
mod characters;
mod controls;
mod curves;
mod cutscenes;
mod effects;
mod motions;
pub mod export;
mod fight;
mod graphics;
pub mod inside;
mod land;
mod looks;
mod map;
mod matches;
pub mod menus;
mod pictures;
mod pull;
pub mod roblox;
pub mod scripts;
pub mod unreal;
mod scene;
mod shelf;
pub mod stage;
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
pub use map::even_light;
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
    /// Ask for a recording of a movement.
    ChooseMotion,
    /// Ask for a picture of a sky and light the scene with it.
    Sky,
    /// Files or folders dropped on the window.
    BringIn(Vec<PathBuf>),
    /// Play this sound once, this loud.
    Hear(String, f32),
    /// Keep the picture on the stage for the card of this character.
    Portrait(String),
    /// Something for the window that exports a game.
    Ship(export::Ship),
    /// Something for games on Roblox.
    Roblox(roblox::Ask),
    Unreal(unreal::Ask),
    Do(Next),
    /// The same, once the person has decided about changes that aren't saved.
    AskFirst(Next),
}

/// What replaces the open scene, so that its changes have to be kept or given up first.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Want(Want),
    Close,
    /// Another piece in the studio, which leaves the scene as it is.
    Sound(Go),
    /// Another menu in the designer.
    Menu(menus::Go),
    /// Go on with this saved game.
    Saved(String),
    /// A scene of its own for a new map, made with this change.
    Map(serde_json::Value),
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
    /// Buttons, settings and saved games of whoever plays here.
    pub store: &'a crate::save::Store,
    pub pad: &'a crate::pad::Held,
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
    /// The person goes away from this scene, so its picture is kept for the homepage.
    pub left_scene: Option<String>,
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
    land: land::Page,
    looks: looks::Page,
    map: map::Page,
    graphics: graphics::Page,
    blocks: blocks::Page,
    pub assets: assets::Page,
    effects: effects::Page,
    motions: motions::Page,
    pub menus: menus::Page,
    cutscenes: cutscenes::Page,
    pub controls: controls::Page,
    pub roblox: roblox::Page,
    pub scripts: scripts::Page,
    pub unreal: unreal::Page,
    stage: stage::Stage,
    pictures: pictures::Pictures,
    export: Option<export::Card>,
    /// Somebody builds from inside the map.
    builder: Option<builder::Builder>,
    wants_in: bool,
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
            left_scene: None,
            colours: look::LIGHT,
            view: Rect::NOTHING,
            picture: None,
            waiting: None,
            next_desk: None,
            time: 0.0,
            scene: Default::default(),
            characters: Default::default(),
            land: Default::default(),
            looks: Default::default(),
            map: Default::default(),
            graphics: Default::default(),
            blocks: Default::default(),
            assets: Default::default(),
            effects: Default::default(),
            motions: Default::default(),
            menus: Default::default(),
            cutscenes: Default::default(),
            controls: Default::default(),
            roblox: Default::default(),
            scripts: Default::default(),
            unreal: Default::default(),
            stage: Default::default(),
            pictures: Default::default(),
            export: None,
            builder: None,
            wants_in: false,
        }
    }

    /// The window goes over to another project.
    pub fn gone_to(&mut self, folder: &std::path::Path) {
        if let Some(h) = &mut self.home {
            h.gone_to(folder);
        }
    }

    /// Put the editor into the frame of the program, with this page open.
    pub fn move_in(&mut self, mut home: Home, desk: Option<Desk>) {
        home.open(desk);
        self.home = Some(home);
    }
    /// One of the pages for the world is open.
    pub fn in_world(&self) -> bool {
        in_world(self.desk())
    }
    pub fn keep_scene(&mut self, ctx: &egui::Context, scene: &str, i: crate::render::Image) {
        if let Some(h) = &mut self.home {
            h.keep_picture(ctx, scene, i.width, i.height, i.rgba);
        }
    }
    pub fn go_to(&mut self, desk: Desk) {
        if let Some(h) = &mut self.home {
            h.open(Some(desk));
        }
    }
    pub fn desk(&self) -> Option<Desk> {
        self.home.as_ref().and_then(|h| h.desk)
    }
    /// The graphics card was given back, and every picture with it.
    pub fn forget_pictures(&mut self, doc: &Doc) {
        let desk = self.desk();
        (self.picture, self.pictures) = (None, Default::default());
        self.land.forget_pictures();
        self.effects = Default::default();
        self.motions = Default::default();
        self.new_icon();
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
        self.desk().is_some_and(|d| !d.flat() || d == Desk::Unreal && self.inside_on_stage())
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
        matches!(self.desk(), Some(Desk::Characters | Desk::Motions | Desk::Blocks | Desk::Assets | Desk::Effects)).then_some(&self.stage).or_else(|| (self.desk() == Some(Desk::Unreal) && self.inside_on_stage()).then_some(&self.stage))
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
        self.stage.even = matches!(self.desk(), Some(Desk::Assets | Desk::Unreal));
        if self.desk() == Some(Desk::Effects) {
            self.effects_step(dt, doc);
        } else {
            self.stage.effects = vec![];
            if self.desk() != Some(Desk::Motions) {
                self.stage.above = 0.0;
            }
        }
        if self.stage().is_some() {
            self.stage.step(dt, doc);
        }
        self.step_film(dt, doc);
    }

    pub fn view(&self) -> View {
        match self.stage() {
            Some(s) => s.view(),
            None => self.film_view().unwrap_or_else(|| self.free_view()),
        }
    }
    /// From where the person has flown to in the scene.
    fn free_view(&self) -> View {
        View { eye: self.eye, rot: Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch), fov: self.fov }
    }
    pub fn look(&mut self, right: f32, down: f32) {
        if self.turn_held(right, down) {
            return;
        }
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
        if let Some(l) = &s.land {
            self.eye.y = self.eye.y.max(l.height(glam::Vec2::new(self.eye.x, self.eye.z)) + 1.5);
        }
        self.look_at(feet + Vec3::Y * 1.2 + turn * Vec3::NEG_Z * 4.0);
        self.scene = Default::default();
    }

    /// True if the person has to decide about their changes first. What is next then waits for that.
    pub fn ask_first(&mut self, doc: &mut Doc, next: Next) -> bool {
        doc.commit();
        if !doc.unsaved() && !doc.desk.unsaved() && !doc.menu_desk.unsaved() && !doc.badge_desk.unsaved() {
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
        if self.builder.is_some() {
            self.home = Some(home);
            self.builder_view(ui, doc, facts.ready, &mut actions);
            if !self.carrying() {
                doc.commit();
            }
            return actions;
        }
        if self.waiting.is_none() && self.export.is_none() {
            self.keys(ui, doc, home.desk, &mut actions);
        }
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            home.open(Some(Desk::Scene));
            actions.push(Action::BringIn(dropped));
        }
        let before = home.desk;
        (home.scene, home.roblox) = (Some(doc.file.clone()), doc.scene.roblox.is_some());
        home.show(ui, asks, &mut |ui, desk, body, head| {
            self.colours = self.home_colours(ui);
            self.page(ui, desk, body, head, doc, facts, &mut actions);
        });
        if let Some(d) = self.next_desk.take() {
            home.open(Some(d));
        }
        let in_world = in_world(before);
        let leaves = before != home.desk || home.wants.iter().any(|w| matches!(w, Want::Scene { .. } | Want::Game { .. } | Want::Project(_)));
        if in_world && leaves {
            self.left_scene = Some(doc.file.clone());
        }
        if before != home.desk {
            self.left(before, doc, facts);
        }
        for w in std::mem::take(&mut home.wants) {
            match w {
                Want::Play => {
                    actions.push(Action::Play);
                    continue;
                }
                // A game with Roblox's own scripts runs there, so it becomes a place and not a program.
                Want::Export { roblox } => {
                    if let Err(e) = self.open_export(doc, roblox || doc.scene.roblox.is_some()) {
                        actions.push(Action::Note(format!("The game can't be exported: {e}")));
                    }
                    continue;
                }
                Want::BringMotion => {
                    self.next_desk = Some(Desk::Motions);
                    actions.push(Action::ChooseMotion);
                    continue;
                }
                Want::BringRoblox => {
                    actions.push(Action::Roblox(roblox::Ask::Choose));
                    continue;
                }
                _ => {}
            }
            let same = matches!(&w, Want::Scene { name, .. } if *name == doc.file);
            let replaces = matches!(w, Want::Scene { .. } | Want::Game { .. } | Want::Project(_)) && !same;
            if !replaces || !self.ask_first(doc, Next::Want(w.clone())) {
                actions.push(Action::Do(Next::Want(w)));
            }
        }
        self.home = Some(home);
        if std::mem::take(&mut self.wants_in) && self.waiting.is_none() {
            self.build(doc);
        }
        self.export_card(ui, doc, &mut actions);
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
    fn left(&mut self, page: Option<Desk>, doc: &mut Doc, facts: &Facts) {
        self.flying = false;
        if page == Some(Desk::Land) {
            self.lift_brush(doc);
        }
        if page == Some(Desk::Map) {
            self.lift_pen(doc);
        }
        if page == Some(Desk::Music) {
            self.studio.silence();
        }
        if page == Some(Desk::Motions) {
            self.motions.leave();
            self.stage.end_motion();
        }
        if page == Some(Desk::Effects) {
            let _ = doc.effects.commit(&self.effects.name());
        }
        if page == Some(Desk::Controls) {
            self.controls.let_go();
            if let Err(e) = self.controls.settle(facts.store, doc) {
                eprintln!("{e}");
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn page(&mut self, ui: &mut Ui, desk: Desk, body: Rect, head: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        if desk != Desk::Unreal {
            self.unreal.put_away(doc);
        }
        if desk == Desk::Music {
            self.studio.show(ui, self.colours, body, head, doc, actions);
            match self.studio.wish.take() {
                Some(go) if doc.desk.unsaved() => self.waiting = Some(Next::Sound(go)),
                Some(go) => self.hear(doc, go, actions),
                None => {}
            }
            return;
        }
        if desk == Desk::Menus {
            self.menus_page(ui, body, head, doc, facts, actions);
            match self.menus.wish.take() {
                Some(go) if if go.is_badge() { doc.badge_desk.unsaved() } else { doc.menu_desk.unsaved() } => self.waiting = Some(Next::Menu(go)),
                Some(go) => self.design(doc, go, actions),
                None => {}
            }
            return;
        }
        if desk == Desk::Controls {
            return self.controls_page(ui, body, head, doc, facts, actions);
        }
        if desk == Desk::Scripts {
            return self.scripts_page(ui, body, head, doc, actions);
        }
        if desk == Desk::Unreal {
            return self.unreal_page(ui, body, head, doc, facts, actions);
        }
        let whole = body;
        let body = match desk {
            Desk::Cutscenes => cutscenes::screen(body, self.no_cutscenes(doc)),
            Desk::Map => map::screen(body, self.no_map(doc)),
            _ => body,
        };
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
            Desk::Map => {
                self.map_page(ui, whole, head, doc, facts, actions);
                if let Some(next) = self.map_wish()
                    && !self.ask_first(doc, next.clone())
                    && let Next::Map(op) = next
                {
                    self.new_map(doc, &op, actions);
                }
            }
            Desk::Land => self.land_page(ui, body, head, doc, facts, actions),
            Desk::Characters => self.characters_page(ui, body, head, doc, facts, actions),
            Desk::Motions => self.motions_page(ui, body, head, doc, facts, actions),
            Desk::Looks => self.looks_page(ui, body, head, doc, facts, actions),
            Desk::Graphics => self.graphics_page(ui, body, head, doc, facts, actions),
            Desk::Blocks => self.blocks_page(ui, body, head, doc, facts, actions),
            Desk::Assets => self.assets_page(ui, body, head, doc, facts, actions),
            Desk::Effects => self.effects_page(ui, body, head, doc, facts, actions),
            Desk::Cutscenes => self.cutscenes_page(ui, whole, head, doc, facts, actions),
            Desk::Music | Desk::Menus | Desk::Controls | Desk::Scripts | Desk::Unreal => {}
        }
    }

    fn design(&mut self, doc: &mut Doc, go: menus::Go, actions: &mut Vec<Action>) {
        if let Err(e) = self.open_menu(doc, go) {
            actions.push(Action::Note(e));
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
        if desk.is_some_and(Desk::flat) && !matches!(desk, Some(Desk::Scripts | Desk::Unreal)) {
            return;
        }
        if desk == Some(Desk::Effects) {
            return self.effects_keys(ui, doc);
        }
        if desk == Some(Desk::Motions) {
            return self.motions_keys(ui, doc, actions);
        }
        if desk == Some(Desk::Menus) {
            return self.menu_keys(ui, doc, actions);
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
        if matches!(desk, Some(Desk::Scene | Desk::Map)) && hit(Modifiers::NONE, Key::B) {
            self.wants_in = true;
        }
        if desk == Some(Desk::Scene) {
            self.scene_keys(ui, doc);
        }
        if desk == Some(Desk::Map) {
            self.map_keys(ui);
        }
        if desk == Some(Desk::Land) {
            self.land_keys(ui);
        }
    }

    /// Ask what happens to changes that aren't saved.
    fn question(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let Some(next) = self.waiting.clone() else { return };
        let (c, all) = (self.colours, ui.ctx().content_rect());
        let layer = egui::LayerId::new(Order::Tooltip, ui.scope_id().with("question"));
        let sound = doc.desk.unsaved() && !matches!(next, Next::Menu(_));
        // Another badge leaves the open screen as it is, and the other way around.
        let (to_badge, to_menu) = match &next {
            Next::Menu(go) => (go.is_badge(), !go.is_badge()),
            _ => (false, false),
        };
        let menu = doc.menu_desk.unsaved() && !matches!(next, Next::Sound(_)) && !to_badge;
        let badge = doc.badge_desk.unsaved() && !matches!(next, Next::Sound(_)) && !to_menu;
        let scene = doc.unsaved() && !matches!(next, Next::Sound(_) | Next::Menu(_));
        let all_of: Vec<&str> = [(scene, "the scene"), (sound, "the sound"), (menu, "the menu"), (badge, "the badge")].into_iter().filter(|w| w.0).map(|w| w.1).collect();
        let what = match &all_of[..] {
            [one] => format!("{} has changes", widgets::spoken(one)),
            [a, b] => format!("{} and {b} have changes", widgets::spoken(a)),
            more => format!("{} things have changes", more.len()),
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
            look::text(&p, r.min + vec2(28.0, 82.0), Align2::LEFT_TOP, &what, 21.0, 600.0, c.ink);
            let about = match next {
                Next::Close => "Keep them before Railshot closes?",
                Next::Want(_) | Next::Saved(_) | Next::Map(_) => "Keep them before another scene opens?",
                Next::Sound(_) | Next::Menu(_) => "Keep them before something else opens?",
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
            let menu = if menu { doc.menu_desk.save().map(drop) } else { Ok(()) };
            let badge = if badge { doc.badge_desk.save().map(drop) } else { Ok(()) };
            self.forget_menus();
            if let Err(e) = scene.and(sound).and(menu).and(badge) {
                return actions.push(Action::Note(format!("It could not be saved: {e}")));
            }
        } else {
            if scene {
                doc.give_up();
            }
            if sound {
                doc.desk.close();
            }
            if menu {
                doc.menu_desk.close();
            }
            if badge {
                doc.badge_desk.close();
            }
        }
        match next {
            Next::Sound(go) => self.hear(doc, go, actions),
            Next::Menu(go) => self.design(doc, go, actions),
            Next::Map(op) => self.new_map(doc, &op, actions),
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

    /// Make an anime character, as a copy of a ready one if there is one in `from`. It is open on the page for characters then.
    pub fn new_character(&mut self, doc: &mut Doc, from: Option<&str>) -> Result<(), String> {
        let taken = doc.model_files();
        let free = |n: &String| !taken.contains(&format!("{}{n}", character::PREFIX));
        let name = match from {
            Some(f) => std::iter::once(f.to_string()).chain((2..).map(|n| format!("{f}-{n}"))).find(free),
            None => (1..).map(|n| format!("character-{n}")).find(free),
        };
        let name = name.unwrap_or_default();
        doc.make_character(&name, &serde_json::Value::Null, from)?;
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

fn in_world(desk: Option<Desk>) -> bool {
    matches!(desk, Some(Desk::Scene | Desk::Map | Desk::Land | Desk::Looks | Desk::Graphics))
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

#[cfg(test)]
mod tests {
    use super::view::{Handle, Lens, hit_box, slide};
    use super::*;
    use crate::character::Character;
    use crate::scene::{Rgb, Shape};
    use egui::{Pos2, pos2, vec2};

    fn lens() -> Lens {
        let mut e = Editor::new();
        e.eye = Vec3::new(2.0, 3.0, 6.0);
        e.look_at(Vec3::new(0.0, 1.0, 0.0));
        Lens { view: e.view(), rect: Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)) }
    }

    /// Runs the whole editor with made-up mouse and key input, without a window.
    struct Bench {
        ctx: egui::Context,
        editor: Editor,
        doc: Doc,
        time: f64,
        size: egui::Vec2,
        store: crate::save::Store,
        pad: crate::pad::Held,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("railshot-editor-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let ctx = egui::Context::default();
            look::dress(&ctx);
            crate::menu::paint::dress(&ctx);
            let mut d = Self { ctx, editor: Editor::new(), doc: Doc::open(&root, None).unwrap(), time: 0.0, size: vec2(1600.0, 900.0), store: Default::default(), pad: Default::default() };
            // Not the person's own settings and Claude: what those say would change where the buttons are, at any moment.
            d.editor.move_in(Home::demo("closed", false, root), Some(Desk::Scene));
            d.editor.eye = Vec3::new(-1.2, 2.2, 4.6);
            d.editor.look_at(Vec3::new(2.8, 0.7, 0.6));
            d.frame(vec![]);
            d.frame(vec![]);
            d
        }
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Action> {
            self.time += 1.0 / 60.0;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
            let raw = egui::RawInput { screen_rect, events, time: Some(self.time), focused: true, ..Default::default() };
            let perf = Perf::new(1.0);
            let facts = Facts {
                perf: &perf,
                stats: Stats::default(),
                gpu: GpuTimes::default(),
                quality: Default::default(),
                upscale: Default::default(),
                dlss: None,
                rays: None,
                reflex: None,
                triangles: 0,
                draw_calls: 0,
                adapter: "",
                ready: true,
                store: &self.store,
                pad: &self.pad,
            };
            let (editor, doc) = (&mut self.editor, &mut self.doc);
            editor.step(1.0 / 60.0, doc);
            let mut done = vec![];
            let mut out = self.ctx.run_ui(raw, |ui| done = editor.show(ui, doc, &facts, &mut Asks::default()));
            out.textures_delta.clear();
            done
        }
        fn mouse(&mut self, from: Pos2, to: Pos2) {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![egui::Event::PointerMoved(from)]);
            self.frame(vec![button(from, true)]);
            for i in 1..=5 {
                self.frame(vec![egui::Event::PointerMoved(from + (to - from) * (i as f32 / 5.0))]);
            }
            self.frame(vec![button(to, false)]);
            self.frame(vec![]);
        }
        fn key(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
            for pressed in [true, false] {
                self.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
            }
        }
        fn lens(&self) -> Lens {
            Lens { view: self.editor.view(), rect: self.editor.view }
        }
    }
    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.doc.root);
        }
    }

    /// Flies through a small place and builds there with keys, mouse and gamepad.
    #[test]
    fn somebody_builds_from_inside() {
        use super::builder::Mods;
        let mut d = Bench::new("inside");
        d.doc.edit(|s, _| {
            s.objects.clear();
            s.scripts.clear();
            s.add(Object { name: "Ground".into(), position: [0.0, -0.5, 0.0], size: [40.0, 1.0, 40.0], locked: true, ..Default::default() });
            s.add(Object { name: "Wall".into(), position: [0.0, 1.5, -4.0], size: [12.0, 3.0, 0.5], ..Default::default() });
            s.add(Object { name: "Crate".into(), position: [2.0, 0.5, 0.0], size: [1.0; 3], ..Default::default() });
            Ok(())
        }).unwrap();
        let [wall, one] = ["Wall", "Crate"].map(|n| d.doc.scene.objects.iter().find(|o| o.name == n).unwrap().id);
        d.key(egui::Key::B, Modifiers::NONE);
        d.frame(vec![]);
        assert!(d.editor.building() && d.editor.takes_mouse());
        assert_eq!(d.editor.view.size(), d.size, "the whole window");
        let none = Mods::default();
        let tap = |d: &mut Bench, k: &str| [true, false].into_iter().for_each(|on| d.editor.press(k, on, none, &mut d.doc));
        let wait = |d: &mut Bench| (0..30).for_each(|_| {
            d.editor.step_building(1.0 / 30.0, Vec3::ZERO, false, [0.0; 2], &mut d.doc);
            d.frame(vec![]);
        });
        let aim = |d: &mut Bench, eye: [f32; 3], at: [f32; 3]| {
            d.editor.glide = None;
            d.editor.eye = eye.into();
            d.editor.look_at(at.into());
            d.editor.step_building(0.001, Vec3::ZERO, false, [0.0; 2], &mut d.doc);
        };
        let at = |d: &Bench, id: u32| d.doc.scene.get(id).unwrap().pos();

        // Nothing happens to the ground.
        aim(&mut d, [2.0, 2.0, 6.0], [2.0, 0.0, 4.0]);
        tap(&mut d, "mouse1");
        assert_eq!(d.editor.in_hand(), None);
        // Taken and set down at once, it is where it was.
        aim(&mut d, [2.0, 2.0, 6.0], [2.0, 0.6, 0.5]);
        tap(&mut d, "mouse1");
        assert_eq!(d.editor.in_hand(), Some(one));
        wait(&mut d);
        tap(&mut d, "mouse1");
        assert_eq!((d.editor.in_hand(), at(&d, one)), (None, Vec3::new(2.0, 0.5, 0.0)));
        assert!(!d.doc.scene.get(one).unwrap().locked);
        // Carried to the wall, it stands on the ground against it.
        tap(&mut d, "mouse1");
        d.editor.wheel(6.0, none, &mut d.doc);
        d.editor.look_at(Vec3::new(-1.0, 0.1, -3.4));
        wait(&mut d);
        assert!((at(&d, one).z + 3.25).abs() < 0.01 && (at(&d, one).y - 0.5).abs() < 0.01, "{:?}", at(&d, one));
        tap(&mut d, "e");
        wait(&mut d);
        assert!((d.doc.scene.get(one).unwrap().rotation[1].abs() - 45.0).abs() < 0.1);
        tap(&mut d, "mouse1");
        let set = at(&d, one);
        let ctrl = Mods { ctrl: true, ..none };
        d.editor.press("z", true, ctrl, &mut d.doc);
        assert_eq!(at(&d, one), Vec3::new(2.0, 0.5, 0.0), "all of it is one undo step");
        d.editor.press("y", true, ctrl, &mut d.doc);
        assert_eq!(at(&d, one), set);
        // Put back as if nothing had been.
        aim(&mut d, [0.0, 2.0, 3.0], [-5.0, 2.0, -4.0]);
        tap(&mut d, "mouse1");
        assert_eq!(d.editor.in_hand(), Some(wall));
        d.editor.look_at(Vec3::new(5.0, 2.0, 3.0));
        wait(&mut d);
        assert!(at(&d, wall).x > 1.0);
        tap(&mut d, "escape");
        assert_eq!((at(&d, wall), d.editor.building()), (Vec3::new(0.0, 1.5, -4.0), true));
        // A new piece under its number, two copies of it in a row, and the last one taken away again.
        let count = |d: &Bench| d.doc.scene.objects.len();
        let before = count(&d);
        aim(&mut d, [5.0, 2.0, 9.0], [5.0, 0.0, 5.0]);
        tap(&mut d, "1");
        wait(&mut d);
        assert_eq!(count(&d), before + 1);
        for x in [7.0, 9.0] {
            tap(&mut d, "f");
            d.editor.look_at(Vec3::new(x, 0.0, 5.0));
            wait(&mut d);
        }
        assert_eq!(count(&d), before + 3);
        tap(&mut d, "x");
        assert_eq!((count(&d), d.editor.in_hand()), (before + 2, None));
        d.editor.press("z", true, ctrl, &mut d.doc);
        assert_eq!(count(&d), before + 1, "every piece is a step");
        // With the trigger of a gamepad, and turned with the other one.
        aim(&mut d, [5.0, 2.0, 9.0], [5.0, 0.6, 5.0]);
        d.editor.step_building(0.01, Vec3::ZERO, false, [1.0, 0.0], &mut d.doc);
        assert!(d.editor.in_hand().is_some());
        let yaw = d.editor.yaw;
        d.editor.look(0.5, 0.0);
        assert_eq!(d.editor.yaw, yaw, "it turns, and the view doesn't");
        d.editor.step_building(0.01, Vec3::ZERO, false, [0.0; 2], &mut d.doc);
        assert!(d.editor.in_hand().is_none());
        assert!(d.doc.scene.objects.last().unwrap().rotation[1].abs() > 10.0);
        // Held up in the air and let down.
        aim(&mut d, [-8.0, 4.0, 9.0], [-8.0, 5.0, 0.0]);
        tap(&mut d, "1");
        wait(&mut d);
        let id = d.editor.in_hand().unwrap();
        assert!(at(&d, id).y > 2.0);
        tap(&mut d, "v");
        assert!(d.editor.in_hand().is_none() && (at(&d, id).y - d.doc.scene.get(id).unwrap().size[1] * 0.5).abs() < 1e-3);
        // All pieces: a press on a card puts it into the hand.
        tap(&mut d, "tab");
        assert!(!d.editor.takes_mouse());
        for _ in 0..3 {
            d.frame(vec![]);
        }
        let card = buttons(&d).into_iter().filter(|b| b.1.y > 200.0 && b.1.y < 300.0 && b.1.x < 800.0).map(|b| b.1).next().unwrap();
        let before = count(&d);
        d.mouse(card, card);
        assert_eq!((count(&d), d.editor.in_hand().is_some(), d.editor.takes_mouse()), (before + 1, true, true));
        // Played from here, and built on where the player stood.
        tap(&mut d, "escape");
        aim(&mut d, [-6.0, 4.0, 3.0], [-6.0, 4.0, -3.0]);
        let way = d.editor.start_here(&d.doc);
        assert!((Vec3::from(way.at.unwrap()) - Vec3::new(-6.0, 0.05, 3.0)).length() < 0.01, "{way:?}");
        d.editor.build_on(View { eye: Vec3::new(1.0, 1.7, 8.0), rot: Quat::from_rotation_y(0.5), fov: 1.2 });
        assert!((d.editor.eye.z, (d.editor.yaw - 0.5).abs() < 1e-3) == (8.0, true));
        tap(&mut d, "escape");
        d.frame(vec![]);
        assert!(!d.editor.building() && !d.editor.takes_mouse());
        assert!(d.editor.start_here(&d.doc).at.is_none());
    }

    #[test]
    fn select_move_undo_and_delete_with_the_mouse() {
        let mut d = Bench::new("mouse");
        let case = d.doc.scene.objects.iter().find(|o| o.name == "Ceramic case").unwrap().clone();
        let at = d.lens().point(case.pos()).unwrap();
        d.mouse(at, at);
        assert_eq!(d.doc.selected, Some(case.id), "a click selects");

        // Pull the red arrow one metre to the right.
        let lens = d.lens();
        let grip = case.pos() + Vec3::X * 0.5;
        let (from, to) = (lens.point(grip).unwrap(), lens.point(grip + Vec3::X).unwrap());
        d.mouse(from, to);
        let moved = d.doc.scene.get(case.id).unwrap().pos() - case.pos();
        assert!((moved - Vec3::X).length() < 0.02, "moved by {moved:?}");
        assert_eq!(d.doc.selected, Some(case.id), "still selected after moving");

        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(d.doc.scene.get(case.id).unwrap().pos(), case.pos(), "one undo takes the whole move back");
        d.key(egui::Key::D, egui::Modifiers::COMMAND);
        assert_ne!(d.doc.selected, Some(case.id));
        let count = d.doc.scene.objects.len();
        d.key(egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!((d.doc.scene.objects.len(), d.doc.selected), (count - 1, None));

        // A click on bare wall selects nothing.
        d.doc.selected = Some(case.id);
        let wall = d.lens().point(Vec3::new(3.0, 3.2, -8.0)).unwrap();
        d.mouse(wall, wall);
        assert_eq!(d.doc.selected, None);
    }

    #[test]
    fn an_enemy_gets_its_way_to_walk_with_the_mouse() {
        let mut d = Bench::new("enemy");
        d.editor.eye = Vec3::new(0.0, 6.0, 7.0);
        d.editor.look_at(Vec3::ZERO);
        d.doc.edit(|s, _| {
            s.objects.clear();
            s.scripts.clear();
            Ok(s.add(Object { name: "Ground".into(), position: [0.0, -0.5, 0.0], size: [40.0, 1.0, 40.0], locked: true, ..Default::default() }))
        })
        .unwrap();
        d.editor.add_enemy(&mut d.doc, &crate::foes::KINDS[1], Some(Vec3::ZERO)).unwrap();
        d.doc.commit();
        let id = d.doc.selected.unwrap();
        let stops = |d: &Bench| crate::foes::patrol(d.doc.scene.get(id).unwrap());
        assert_eq!((d.doc.scene.scripts.len(), d.doc.scene.get(id).unwrap().script.as_deref()), (2, Some("enemy")));
        d.frame(vec![]);
        d.editor.scene.route = Some(id);
        let goals = [Vec3::new(-2.0, 0.0, 1.5), Vec3::new(2.0, 0.0, 1.5)];
        for g in goals {
            let at = d.lens().point(g).unwrap();
            d.mouse(at, at);
        }
        assert!(stops(&d).len() == 2 && stops(&d).iter().zip(goals).all(|(a, b)| a.distance(b) < 0.05), "{:?}", stops(&d));
        // Another place for the second one, then no more of them.
        let (from, to) = (d.lens().point(goals[1]).unwrap(), d.lens().point(Vec3::new(3.0, 0.0, 0.5)).unwrap());
        d.mouse(from, to);
        assert!(stops(&d)[1].distance(Vec3::new(3.0, 0.0, 0.5)) < 0.15, "{:?}", stops(&d));
        d.key(egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!((d.editor.scene.route, d.doc.selected), (None, Some(id)));
        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert!(stops(&d)[1].distance(goals[1]) < 0.05, "one undo takes back one pull");
    }

    #[test]
    fn screen_and_room_agree() {
        let l = lens();
        let centre = l.point(Vec3::new(0.0, 1.0, 0.0)).unwrap();
        assert!(centre.distance(pos2(800.0, 450.0)) < 0.5, "{centre:?}");
        for p in [Vec3::new(1.0, 0.5, -2.0), Vec3::new(-2.0, 2.0, 1.0)] {
            let r = l.ray(l.point(p).unwrap());
            let off = (p - r.from).cross(r.dir).length();
            assert!(off < 1e-3, "{off}");
        }
    }

    #[test]
    fn handles_move_along_their_axis() {
        let l = lens();
        let at = Vec3::new(0.0, 1.0, 0.0);
        for i in 0..3 {
            let goal = at + Vec3::AXES[i] * 1.5;
            let to = slide(Handle::Axis(i), at, Quat::IDENTITY, &l.ray(l.point(goal).unwrap())).unwrap();
            assert!((to - goal).length() < 1e-2, "axis {i}: {to:?}");
        }
        let goal = Vec3::new(1.2, 1.0, -0.7);
        let to = slide(Handle::Plane(1), at, Quat::IDENTITY, &l.ray(l.point(goal).unwrap())).unwrap();
        assert!((to - goal).length() < 1e-2);
    }

    #[test]
    fn clicks_find_the_nearest_box() {
        let o = Object { position: [0.0, 1.0, 0.0], rotation: [0.0, 45.0, 0.0], ..Default::default() };
        let l = lens();
        let t = hit_box(&o, &l.ray(pos2(800.0, 450.0))).unwrap();
        let far = (l.view.eye - o.pos()).length();
        assert!(t < far && t > far - 1.0);
        assert!(hit_box(&o, &l.ray(pos2(100.0, 100.0))).is_none());
    }

    #[test]
    fn characters_change_and_keep_their_feet_on_the_ground() {
        let mut d = Bench::new("character");
        d.doc.make_character("rin", &serde_json::json!({ "hair": { "color": "#d8c8a0" } }), None).unwrap();
        d.editor.add_model(&mut d.doc, "character/rin".into(), None).unwrap();
        d.doc.commit();
        let id = d.doc.selected.unwrap();
        let old = d.doc.character("character/rin").unwrap();
        let mut c = old.clone();
        (c.height, c.hair.tips) = (1.4, Some(Rgb::hex(0xff0000)));
        let foot = |o: &Object| o.position[1] - o.size[1] * 0.5;
        let before = d.doc.scene.get(id).unwrap().clone();
        d.doc.keep_character("character/rin", &c).unwrap();
        d.doc.show_character("character/rin", c.make().unwrap());
        assert_eq!(d.doc.character("character/rin").unwrap(), c);
        let after = d.doc.scene.get(id).unwrap();
        assert!(after.size[1] < before.size[1] * 0.81 && (foot(after) - foot(&before)).abs() < 0.001, "{:?} {:?}", before.size, after.size);
        // Under another name it stays in the scene.
        let new = d.doc.rename_character("character/rin", "aki").unwrap();
        assert_eq!(new, "character/aki");
        assert_eq!(d.doc.scene.get(id).unwrap().model.as_deref(), Some("character/aki"));
        // Another one that begins as a copy.
        d.doc.make_character("twin", &serde_json::json!({ "height": 1.5 }), Some("aki")).unwrap();
        assert_eq!(d.doc.character("character/twin").unwrap(), Character { height: 1.5, ..c });
        assert!(d.doc.make_character("third", &serde_json::Value::Null, Some("nobody")).is_err());
    }

    #[test]
    fn a_ready_character_moves_in_and_puts_on_new_clothes() {
        use crate::clothes::{Info, Replaces, tests::put};
        let mut d = Bench::new("cast");
        // The page to choose somebody, without anybody and then with somebody.
        for _ in 0..2 {
            d.editor.home.as_mut().unwrap().open(Some(Desk::Characters));
            d.editor.meet();
            d.frame(vec![]);
            d.editor.new_character(&mut d.doc, Some("night-owl")).unwrap();
            d.frame(vec![]);
        }
        assert!(d.doc.model_files().iter().any(|m| m == "character/night-owl-2"));
        for (name, replaces) in [("hood", Replaces::Top), ("coat", Replaces::Top), ("bag", Replaces::Nothing)] {
            put(&d.doc.root, name, &Info { replaces, ..Default::default() });
            d.doc.wear(name, &["night-owl".into()]).unwrap();
        }
        // The second top took the place of the first.
        let worn: Vec<String> = d.doc.character("character/night-owl").unwrap().outfit.pieces.into_iter().map(|p| p.name).collect();
        assert_eq!(worn, ["coat", "bag"]);
        d.editor.forget_clothes();
        d.frame(vec![]);
        assert!(d.doc.wear("bag", &["nobody".into()]).is_err());
    }

    #[test]
    fn every_page_opens_and_nothing_is_lost_without_asking() {
        let mut d = Bench::new("pages");
        for desk in Desk::ALL {
            d.editor.home.as_mut().unwrap().open(Some(desk));
            d.frame(vec![]);
            d.frame(vec![]);
            assert_eq!(d.editor.desk(), Some(desk));
            assert_eq!(d.editor.shows_scene(), !desk.flat());
        }
        assert!(!d.editor.ask_first(&mut d.doc, Next::Close), "there is nothing to lose yet");
        d.doc.scene.objects.pop();
        d.doc.revision += 1;
        assert!(d.editor.ask_first(&mut d.doc, Next::Close));
        // While the question is open, no shortcut changes anything.
        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert!(d.doc.unsaved());
    }

    /// A cutscene with something in every row.
    fn example(doc: &Doc) -> Vec<crate::cutscene::Cutscene> {
        let id = doc.scene.objects.iter().find(|o| !o.locked).unwrap().id;
        let cut = serde_json::json!({"name": "intro", "seconds": 5,
            "camera": [{"at": 0, "eye": [0, 2, 5]}, {"at": 2, "eye": [3, 2, 4], "look": id}, {"at": 3, "eye": [0, 3, 3], "way": "cut"}],
            "actors": [{"object": id, "path": [{"at": 0, "position": [0, 1, 0]}, {"at": 2, "position": [1, 1, 0], "rotation": [0, 40, 0]}], "animations": [{"at": 1, "name": "Wave"}, {"at": 2, "name": "Sit", "seconds": 1}], "faces": [{"at": 1, "name": "smile"}]}],
            "words": [{"at": 1, "seconds": 2, "who": "Aki", "text": "Hello"}], "sounds": [{"at": 1}], "events": [{"at": 2, "send": "go", "value": 3}]});
        vec![serde_json::from_value(cut).unwrap()]
    }

    #[test]
    fn a_cutscene_is_made_with_the_mouse_and_taken_back() {
        let mut d = Bench::new("film");
        d.editor.home.as_mut().unwrap().open(Some(Desk::Cutscenes));
        d.frame(vec![]);
        d.frame(vec![]);
        let seen = d.editor.view();
        let button = d.editor.view.center() + vec2(-150.0, 72.0);
        d.mouse(button, button);
        let cut = d.doc.scene.cutscenes[0].clone();
        assert!(cut.start && Vec3::from(cut.camera[0].eye).distance(seen.eye) < 0.01, "it begins with what was seen");
        d.frame(vec![]);
        assert!(d.editor.view().rot.angle_between(seen.rot) < 0.01 && d.editor.film().is_some());
        // Another view two seconds later, from somewhere else.
        for _ in 0..20 {
            d.key(egui::Key::ArrowRight, egui::Modifiers::NONE);
        }
        d.key(egui::Key::V, egui::Modifiers::NONE);
        d.editor.eye = Vec3::new(0.0, 2.0, 5.0);
        d.key(egui::Key::C, egui::Modifiers::NONE);
        d.frame(vec![]);
        let all = &d.doc.scene.cutscenes[0].camera;
        assert!(all.len() == 2 && (all[1].at - 2.0).abs() < 0.02 && all[1].eye == [0.0, 2.0, 5.0], "{all:?}");
        d.key(egui::Key::V, egui::Modifiers::NONE);
        d.key(egui::Key::Space, egui::Modifiers::NONE);
        for _ in 0..30 {
            d.frame(vec![]);
        }
        let (time, playing, _) = d.editor.cutscenes.now();
        assert!(playing && time > 2.4, "{time}");
        d.key(egui::Key::Space, egui::Modifiers::NONE);
        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(d.doc.scene.cutscenes[0].camera.len(), 1, "one undo takes the key away again");
        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert!(d.doc.scene.cutscenes.is_empty());
        d.frame(vec![]);
        d.frame(vec![]);
    }

    /// What can be pressed now: the layer and the middle of each.
    fn buttons(d: &Bench) -> Vec<(egui::LayerId, Pos2)> {
        d.ctx.viewport(|v| {
            let all = v.prev_pass.widgets.layers().flat_map(|(l, w)| w.iter().map(|w| (*l, w)));
            // Not the rail and not the corner with Connect and close, which reach beyond the editor.
            all.filter(|(_, w)| w.sense.interactive() && w.enabled && w.interact_rect.is_positive() && w.interact_rect.area() < 400_000.0)
                .map(|(l, w)| (l, w.interact_rect.center()))
                .filter(|(_, at)| at.x > 140.0 && !(at.x > 950.0 && at.y < 76.0))
                .collect()
        })
    }

    /// Presses or pulls everything on every page. A lock taken twice would stop the whole program here.
    #[test]
    fn every_button_can_be_pressed_and_pulled() {
        // The high window shows all settings at once.
        for height in [900.0, 2600.0] {
            let mut d = Bench::new(&format!("buttons-{height}"));
            d.size.y = height;
            if height > 1000.0 {
                // The button to connect Claude moves those beside it.
                d.editor.move_in(Home::demo("closed,off", false, d.doc.root.clone()), Some(Desk::Scene));
            }
            d.editor.add_enemy(&mut d.doc, &crate::foes::KINDS[0], Some(Vec3::new(1.5, 0.0, 0.0))).unwrap();
            for (desk, pull) in Desk::ALL.into_iter().flat_map(|d| [(d, 0.0), (d, 24.0)]) {
                // DESK=Scripts tries only that page while somebody works on it.
                if std::env::var("DESK").is_ok_and(|only| only != format!("{desk:?}")) {
                    continue;
                }
                let (mut pressed, mut idle) = (std::collections::HashSet::new(), 0);
                for round in 0..600 {
                    if d.doc.scene.objects.is_empty() {
                        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
                    }
                    // The brushes are only there with land, and one of the buttons takes it away.
                    if desk == Desk::Land && round % 12 == 0 && d.doc.scene.land.is_none() {
                        d.doc.edit(|s, l| crate::doc::apply(s, &serde_json::json!({ "op": "land", "do": "make", "shape": "flat", "size": 128 }), l)).unwrap();
                    }
                    // The page before there is a map, and then every tool and tab of it.
                    if desk == Desk::Map && round % 12 == 0 {
                        if round % 48 != 0 && d.editor.no_map(&d.doc) {
                            let op = serde_json::json!({ "op": "plan", "rows": ["#######", "#S.D.T#", "#######"], "place": "plain" });
                            d.doc.edit(|s, l| crate::plan::change(s, &op, l)).unwrap();
                        }
                        d.editor.map.turn_to(round / 12);
                    }
                    // Every kind of object, as each has settings of its own.
                    if desk == Desk::Scene && round % 12 == 0 {
                        d.doc.selected = d.doc.scene.objects.get(round / 12 * 7 % d.doc.scene.objects.len().max(1)).map(|o| o.id);
                    }
                    // Each part of this page is pressed for a while, and so is the page before there is a game.
                    if desk == Desk::Scripts && round % 12 == 0 {
                        d.doc.edit(|s, _| {
                            s.roblox = (round % 48 != 0).then(Default::default);
                            Ok(())
                        }).unwrap();
                    }
                    if desk == Desk::Unreal && round % 12 == 0 {
                        d.editor.unreal.show(&mut d.doc, round / 12);
                    }
                    if desk == Desk::Cutscenes && round % 12 == 0 {
                        if d.doc.scene.cutscenes.is_empty() && round > 0 {
                            d.doc.scene.cutscenes = example(&d.doc);
                            d.doc.revision += 1;
                            d.frame(vec![]);
                        }
                        d.editor.cutscenes.choose_any(&d.doc, round / 12);
                    }
                    // Each way of drawing somebody has settings of its own.
                    if desk == Desk::Characters && round % 12 == 0 {
                        d.editor.characters.turn_to(round / 12);
                    }
                    // As if an asset had just arrived, every other time.
                    if desk == Desk::Assets && round % 12 == 0 {
                        d.editor.assets.try_one(&mut d.doc, round % 24 == 0);
                    }
                    // Menus and badges share a page.
                    if desk == Desk::Menus && round % 12 == 0 {
                        d.editor.menus.choose_any(&d.doc, round / 12);
                    }
                    // One of the buttons hides all others.
                    d.editor.scene.bare = false;
                    d.editor.stop_building(&mut d.doc);
                    d.editor.land.show_panels();
                    d.editor.home.as_mut().unwrap().open(Some(desk));
                    d.frame(vec![]);
                    let key = |(l, at): &(egui::LayerId, Pos2)| (*l, at.x as i32 / 6, at.y as i32 / 6);
                    // What lies in front comes first, such as the lines of an open menu.
                    let mut all = buttons(&d);
                    all.sort_by_key(|(l, _)| std::cmp::Reverse(l.order));
                    all.retain(|b| !pressed.contains(&key(b)));
                    let front = all.iter().take_while(|(l, _)| l.order == all[0].0.order).count();
                    // In a mixed order, so that one choice doesn't always follow another.
                    let Some(&next) = all.get(round * 7919 % front.max(1)) else {
                        // What was taken away comes back every 12 rounds, and may bring more.
                        idle += 1;
                        if idle > 12 {
                            break;
                        }
                        continue;
                    };
                    idle = 0;
                    pressed.insert(key(&next));
                    if std::env::var("LOUD").is_ok() {
                        eprintln!("{desk:?} {height} {pull} {round} {:?} {:?}", next.0.order, next.1);
                    }
                    d.mouse(next.1, next.1 + vec2(pull, 0.0));
                }
                assert!(pressed.len() > if matches!(desk, Desk::Unreal | Desk::Scripts) { 9 } else { 20 }, "{desk:?} only has {} buttons", pressed.len());
                d.key(egui::Key::Escape, egui::Modifiers::NONE);
            }
        }
    }

    /// Somebody makes a map, paints on the plan and in the place, and takes it back. DESIGNER=folder makes pictures.
    #[test]
    fn a_map_is_painted_by_hand() {
        use glam::ivec2;
        let mut d = Bench::new("map");
        d.editor.go_to(Desk::Map);
        d.frame(vec![]);
        // What is open has changes, so the page asks first.
        d.doc.scene.objects.pop();
        d.doc.revision += 1;
        let op = serde_json::json!({ "op": "plan", "layout": "empty", "place": "plain", "size": { "places": 12, "rows": 12 } });
        assert!(d.editor.ask_first(&mut d.doc, Next::Map(op.clone())));
        d.key(egui::Key::Enter, egui::Modifiers::NONE);
        d.frame(vec![]);
        assert!(d.doc.file.starts_with("map") && !d.editor.no_map(&d.doc), "{}", d.doc.file);
        let of = |d: &Bench| crate::plan::known(&d.doc.scene).unwrap();
        let first = of(&d);
        // A wall across the yard, in one pull.
        d.editor.map.take('#');
        let (a, b) = (d.editor.map.spot(ivec2(3, 5)), d.editor.map.spot(ivec2(8, 5)));
        d.mouse(a, b);
        assert!((3..=8).all(|x| of(&d).kind(ivec2(x, 5)) == '#'), "{}", of(&d).write());
        assert!(d.editor.map.numbers().1 > 0, "nobody gets to the other half");
        // A door through it, painted in the place itself.
        d.editor.map.take('D');
        d.editor.glide = None;
        (d.editor.eye, d.editor.pitch) = (Vec3::new(2.0, 60.0, 0.1), 0.0);
        d.editor.look_at(Vec3::new(2.0, 0.0, 0.0));
        d.frame(vec![]);
        let door = d.lens().point(Vec3::new(2.0, 3.95, -2.0)).unwrap();
        d.mouse(door, door);
        assert_eq!(of(&d).kind(ivec2(6, 5)), 'D', "{}", of(&d).write());
        assert_eq!(d.editor.map.numbers().1, 0, "{}", of(&d).write());
        // Raise a corner by two metres, and lead stairs up to it. They turn by themselves.
        d.key(egui::Key::Num4, egui::Modifiers::NONE);
        for _ in 0..2 {
            let at = d.editor.map.spot(ivec2(3, 3));
            d.mouse(at, at);
        }
        d.editor.map.take('/');
        let at = d.editor.map.spot(ivec2(4, 3));
        d.mouse(at, at);
        assert_eq!((of(&d).level(ivec2(3, 3)), of(&d).kind(ivec2(4, 3))), (2, '<'));
        for _ in 0..5 {
            d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        }
        assert_eq!(of(&d), first, "every stroke is one undo step");
        // On a slow computer a whole click fits into one picture, and has to count with every tool.
        for (x, tool) in [(3, egui::Key::Num1), (5, egui::Key::Num2)] {
            d.editor.map.take('#');
            d.key(tool, egui::Modifiers::NONE);
            let pos = d.editor.map.spot(ivec2(x, 7));
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            d.frame(vec![egui::Event::PointerMoved(pos)]);
            d.frame(vec![button(true), button(false)]);
            d.frame(vec![]);
            assert_eq!(of(&d).kind(ivec2(x, 7)), '#');
        }

        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let perf = Perf::new(1.0);
        for (i, (layout, place, dark)) in [("", "", false), ("rooms", "dungeon", false), ("teams", "harbour", true), ("arena", "forest", false)].into_iter().enumerate() {
            if layout.is_empty() {
                d.doc.edit(|s, _| {
                    s.objects.clear();
                    Ok(())
                }).unwrap();
            } else {
                d.editor.new_map(&mut d.doc, &serde_json::json!({ "op": "plan", "layout": layout, "place": place, "seed": 3, "size": { "places": 26, "rows": 22 } }), &mut vec![]);
            }
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            e.home = Some(Home::demo("village-quest", dark, d.doc.root.clone()));
            e.go_to(Desk::Map);
            e.map.turn_to(i);
            let doc = &mut d.doc;
            let picture = crate::menu::photo::take((1600, 950), None, |ui| {
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
                e.show(ui, doc, &facts, &mut Asks::default());
            });
            d.editor = e;
            picture.save(format!("{folder}/map-{i}.png")).unwrap();
        }
    }

    /// The settings of a match: each thing that plays a part in one, with everything pressed and pulled. DESIGNER=folder makes pictures.
    #[test]
    fn a_match_can_be_changed_by_hand() {
        let mut d = Bench::new("match");
        let op = serde_json::json!({ "op": "lanes", "lanes": 2, "length": 150, "heroes": 2 });
        d.doc.load_for(std::slice::from_ref(&op)).unwrap();
        d.doc.edit(|s, l| crate::doc::apply(s, &op, l)).unwrap();
        let first = d.doc.scene.clone();
        let of = |s: &str| first.objects.iter().find(|o| o.script.as_deref() == Some(s)).unwrap_or_else(|| panic!("no {s}")).id;
        d.size.y = 4200.0;
        for part in ["lanes", "champion", "tower", "camp", "boon", "market"] {
            if std::env::var("PART").is_ok_and(|p| p != part) {
                continue;
            }
            let (mut pressed, mut changed) = (std::collections::HashSet::new(), 0);
            for round in 0..500 {
                // Every press starts from the same match, on this page.
                d.editor.home.as_mut().unwrap().open(Some(Desk::Scene));
                d.editor.scene.more.clear();
                d.doc.scene = first.clone();
                d.doc.revision += 1;
                d.doc.selected = Some(of(part));
                d.frame(vec![]);
                d.frame(vec![]);
                let mut all = buttons(&d);
                all.sort_by_key(|(l, _)| std::cmp::Reverse(l.order));
                all.retain(|(l, at)| (l.order > egui::Order::Background || at.x > 1230.0) && !pressed.contains(&(at.x as i32 / 6, at.y as i32 / 6)));
                let front = all.iter().take_while(|(l, _)| l.order == all[0].0.order).count();
                let Some(&(_, at)) = all.get(round * 7919 % front.max(1)) else { break };
                if std::env::var("LOUD").is_ok() {
                    eprintln!("{part} {round} {:?} {at:?}", all[0].0.order);
                }
                pressed.insert((at.x as i32 / 6, at.y as i32 / 6));
                d.mouse(at, at + vec2(if round % 2 == 0 { 0.0 } else { 15.0 }, 0.0));
                d.frame(vec![]);
                d.doc.scene.check().unwrap_or_else(|e| panic!("{part}: {e}"));
                changed += (d.doc.scene.objects != first.objects) as usize;
            }
            assert!(pressed.len() > 8 && changed > 2, "{part}: {} buttons, {changed} changes", pressed.len());
        }
        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let perf = Perf::new(1.0);
        d.doc.scene = first.clone();
        let doc_root = d.doc.root.clone();
        for dark in [false, true] {
            for part in ["lanes", "champion", "tower", "market", ""] {
                d.doc.selected = (!part.is_empty()).then(|| of(part));
                let mut e = std::mem::replace(&mut d.editor, Editor::new());
                e.home = Some(Home::demo("village-quest", dark, doc_root.clone()));
                e.home.as_mut().unwrap().open(Some(Desk::Scene));
                let doc = &mut d.doc;
                let picture = crate::menu::photo::take((1600, 1500), None, |ui| {
                    let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
                    e.show(ui, doc, &facts, &mut Asks::default());
                });
                d.editor = e;
                picture.save(format!("{folder}/match-{part}{}.png", if dark { "-dark" } else { "" })).unwrap();
            }
        }
    }

    /// Pictures of the page for menus, without a window or graphics card, for whoever changes it: DESIGNER=folder.
    #[test]
    fn the_designer_works() {
        let mut d = Bench::new("designer");
        d.editor.home.as_mut().unwrap().open(Some(Desk::Menus));
        d.frame(vec![]);
        d.frame(vec![]);
        assert!(d.doc.menu_desk.is_open());
        let count = |d: &Bench| d.doc.menu_desk.sheet.elements.len();
        let before = count(&d);
        // A button from the palette lands on the screen, and is chosen.
        let middle = d.editor.menus.canvas_middle();
        d.mouse(pos2(210.0, 165.0), middle);
        assert!(count(&d) > before, "nothing was added");
        let id = d.editor.menus.chosen[0].clone();
        let at = |d: &Bench| d.doc.menu_desk.sheet.get(&id).map(|e| (e.x, e.y)).unwrap();
        let old = at(&d);
        d.key(egui::Key::ArrowRight, egui::Modifiers::SHIFT);
        assert_eq!(at(&d).0.round(), (old.0 + 10.0).round());
        // Undo takes back the step, then the button.
        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(at(&d), old);
        d.key(egui::Key::D, egui::Modifiers::COMMAND);
        let twice = count(&d);
        d.key(egui::Key::Delete, egui::Modifiers::NONE);
        assert!(count(&d) < twice);
        assert!(d.editor.ask_first(&mut d.doc, Next::Close), "the changes would be lost");
        d.editor.waiting = None;
        d.key(egui::Key::S, egui::Modifiers::COMMAND);
        assert!(!d.doc.menu_desk.unsaved() && d.doc.menu_desk.folder.join("title.json").is_file());

        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let perf = Perf::new(1.0);
        for (i, (name, chosen, window)) in [("title", "play", vec2(1600.0, 900.0)), ("hud-action", "", vec2(1600.0, 900.0)), ("inventory", "slot", vec2(1280.0, 720.0))].into_iter().enumerate() {
            d.editor.open_menu(&mut d.doc, menus::Go::Open(name.into())).unwrap();
            let mut first = true;
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            let doc = &mut d.doc;
            let picture = crate::menu::photo::take((window.x as u32, window.y as u32), None, |ui| {
                if first {
                    e.menus.chosen = Some(chosen.to_string()).filter(|c| !c.is_empty()).into_iter().collect();
                    first = false;
                }
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: false };
                e.show(ui, doc, &facts, &mut Asks::default());
            });
            d.editor = e;
            picture.save(format!("{folder}/designer-{i}.png")).unwrap();
        }
    }

    /// Sewn clothes take the place of the others, each with the colours of its own cloth. With DESIGNER=folder it makes a picture.
    #[test]
    fn sewn_clothes_are_worn_on_the_page() {
        let mut d = Bench::new("sewn");
        d.doc.make_character("blue", &serde_json::json!({ "outfit": { "sewn": ["linen-shirt", { "name": "circle-skirt", "colors": { "satin": "#204060" } }] } }), None).unwrap();
        d.editor.home.as_mut().unwrap().open(Some(Desk::Characters));
        d.editor.characters.choose("character/blue".into());
        d.frame(vec![]);
        d.editor.characters.turn_to(12);
        d.frame(vec![]);
        // Looking at it changes nothing.
        let worn = d.doc.character("character/blue").unwrap().outfit.sewn;
        assert!(worn.len() == 2 && worn[1].color("satin") == Some(crate::scene::Rgb::hex(0x204060)) && worn[1].color("band").is_none());
        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let (perf, doc) = (Perf::new(1.0), &mut d.doc);
        let mut e = std::mem::replace(&mut d.editor, Editor::new());
        let picture = crate::menu::photo::take((1440, 1500), None, |ui| {
            let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
            e.show(ui, doc, &facts, &mut Asks::default());
        });
        picture.save(format!("{folder}/sewn.png")).unwrap();
    }
    /// A hero has parts, a build and colours. With DESIGNER=folder it makes pictures of them.
    #[test]
    fn heroes_have_settings_of_their_own() {
        let mut d = Bench::new("heroes");
        d.editor.home.as_mut().unwrap().open(Some(Desk::Characters));
        d.editor.new_character(&mut d.doc, Some("beekeeper")).unwrap();
        for (i, name) in ["parts", "build", "colours"].into_iter().enumerate() {
            d.frame(vec![]);
            d.editor.characters.turn_to(2 + 3 * i);
            d.frame(vec![]);
            let Ok(folder) = std::env::var("DESIGNER") else { continue };
            let (perf, doc) = (Perf::new(1.0), &mut d.doc);
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            let picture = crate::menu::photo::take((1440, 900), None, |ui| {
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
                e.show(ui, doc, &facts, &mut Asks::default());
            });
            d.editor = e;
            picture.save(format!("{folder}/hero-{name}.png")).unwrap();
        }
        assert_eq!(d.doc.character("character/beekeeper").unwrap().hero.name, "beekeeper");
    }

    /// A motion is changed on its page, becomes a copy of one's own, and is given to everybody. With DESIGNER=folder it also makes pictures of the page.
    #[test]
    fn a_motion_is_changed_on_its_page() {
        let mut d = Bench::new("motions");
        d.editor.home.as_mut().unwrap().open(Some(Desk::Motions));
        let wait = |d: &mut Bench| {
            for _ in 0..600 {
                d.frame(vec![]);
                if d.editor.motion_ready() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            panic!("the motion never came");
        };
        wait(&mut d);
        d.editor.open_motion(&d.doc, "Vault").unwrap();
        wait(&mut d);
        let long = d.editor.stage.trial.as_ref().unwrap().seconds;
        // Time goes on by itself, until somebody pauses it.
        for _ in 0..30 {
            d.frame(vec![]);
        }
        let time = |d: &Bench| d.editor.stage.trial.as_ref().unwrap().time;
        assert!(time(&d) > 0.2);
        d.key(Key::Space, Modifiers::NONE);
        let at = time(&d);
        d.frame(vec![]);
        assert_eq!(time(&d), at);
        // The end of the part that is used is pulled to the left. The library stays as it is.
        let end = d.editor.motions.end_of_part;
        d.mouse(end, end - vec2(150.0, 0.0));
        wait(&mut d);
        let file = d.doc.root.join("motions/my-vault.json");
        assert!(file.is_file(), "it became an own one");
        assert!(d.editor.stage.trial.as_ref().unwrap().seconds < long - 0.3);
        d.key(Key::Z, Modifiers::COMMAND);
        wait(&mut d);
        assert!((d.editor.stage.trial.as_ref().unwrap().seconds - long).abs() < 0.02, "undo brings it back");
        d.key(Key::Y, Modifiers::COMMAND);
        wait(&mut d);
        // Another name goes along with whoever has it.
        crate::motion::tools::hand(&mut d.doc, "*", "Vault", Some("my-vault")).unwrap();
        crate::motion::tools::rename(&mut d.doc, "my-vault", "over-it").unwrap();
        assert_eq!(crate::motion::give::given(&d.doc.root)["*"]["Vault"], "over-it");
        assert!(!file.exists() && d.editor.open_motion(&d.doc, "over-it").is_ok());

        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let perf = Perf::new(1.0);
        use crate::motion::tools;
        let rich = serde_json::json!({ "motion": "Jog", "to": 2.4, "lean": 8, "then": [{ "motion": "Vault", "from": 1.2, "to": 3.0 }],
            "over": [{ "motion": "Turn and wave", "part": "right_arm", "at": 0.4, "from": 1, "to": 2 }], "edits": [{ "joint": "Head", "keys": [[0.3, 0, 0, 0], [0.8, 0, 40, 0], [1.3, 0, 0, 0]] }] });
        tools::keep(&mut d.doc, "run-and-vault", &tools::recipe(&rich).unwrap()).unwrap();
        for (i, (name, dark, window)) in [("run-and-vault", true, vec2(1600.0, 900.0)), ("Jog", false, vec2(1600.0, 900.0)), ("run-and-vault", false, vec2(1280.0, 720.0))].into_iter().enumerate() {
            d.editor.home = Some(Home::demo("village-quest", dark, d.doc.root.clone()));
            d.editor.home.as_mut().unwrap().open(Some(Desk::Motions));
            d.editor.open_motion(&d.doc, name).unwrap();
            d.editor.motions.again();
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            let doc = &mut d.doc;
            let picture = crate::menu::photo::take((window.x as u32, window.y as u32), None, |ui| {
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
                for _ in 0..40 {
                    e.show(&mut ui.new_child(egui::UiBuilder::new().invisible()), doc, &facts, &mut Asks::default());
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
                e.show(ui, doc, &facts, &mut Asks::default());
            });
            d.editor = e;
            picture.save(format!("{folder}/motions-{i}.png")).unwrap();
        }
    }

    /// A badge is built, moved on its timeline and saved. With DESIGNER=folder it also makes pictures of the page.
    #[test]
    fn badges_are_made_on_their_page() {
        let mut d = Bench::new("badges");
        d.editor.home.as_mut().unwrap().open(Some(Desk::Menus));
        d.frame(vec![]);
        d.editor.open_menu(&mut d.doc, menus::Go::NewBadge(None)).unwrap();
        d.frame(vec![]);
        d.frame(vec![]);
        let count = |d: &Bench| (d.doc.badge_desk.sheet.layers.len(), d.doc.badge_desk.sheet.moves.len());
        let before = count(&d);
        // The middle of the badge is its foremost layer, which goes where the mouse pulls it.
        let middle = d.editor.menus.badges.middle();
        d.mouse(middle, middle);
        assert_eq!(d.editor.menus.badges.chosen.as_deref(), Some("field"));
        d.mouse(middle, middle + vec2(60.0, 0.0));
        let at = |d: &Bench| d.doc.badge_desk.sheet.get("field").unwrap().x;
        assert!(at(&d) > 5.0, "{}", at(&d));
        d.key(egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(at(&d), 0.0);
        // A copy takes its moves along, and both go together.
        d.key(egui::Key::D, egui::Modifiers::COMMAND);
        assert_eq!(count(&d).0, before.0 + 1);
        d.key(egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(count(&d), before);
        d.key(egui::Key::Space, egui::Modifiers::NONE);
        d.frame(vec![]);
        assert!(d.editor.ask_first(&mut d.doc, Next::Close), "the badge would be lost");
        d.editor.waiting = None;
        d.key(egui::Key::S, egui::Modifiers::COMMAND);
        assert!(!d.doc.badge_desk.unsaved() && d.doc.root.join("badges/badge.json").is_file());

        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let perf = Perf::new(1.0);
        for (i, (name, chosen, step, all, dark, window)) in [("rank-legend", "", None, false, true, vec2(1600.0, 900.0)), ("rank-gold", "star", None, false, false, vec2(1600.0, 900.0)), ("rank-amethyst", "", Some(1), true, true, vec2(1600.0, 900.0)), ("crowned", "", None, true, false, vec2(1280.0, 720.0))].into_iter().enumerate() {
            d.editor.home = Some(Home::demo("village-quest", dark, d.doc.root.clone()));
            d.editor.home.as_mut().unwrap().open(Some(Desk::Menus));
            d.editor.open_menu(&mut d.doc, menus::Go::Badge(name.into())).unwrap();
            d.editor.menus.badges.show(chosen, step, all);
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            let doc = &mut d.doc;
            let picture = crate::menu::photo::take((window.x as u32, window.y as u32), None, |ui| {
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: false };
                e.show(ui, doc, &facts, &mut Asks::default());
                // The small pictures are made meanwhile.
                std::thread::sleep(std::time::Duration::from_secs(if all { 4 } else { 1 }));
            });
            d.editor = e;
            picture.save(format!("{folder}/badges-{i}.png")).unwrap();
        }
    }

    /// A script is written on the page, its mistakes show, and nothing of it is lost. With DESIGNER=folder it also makes pictures of the page.
    #[test]
    fn a_roblox_script_is_written_on_its_page() {
        let mut d = Bench::new("roblox");
        d.editor.home.as_mut().unwrap().open(Some(Desk::Scripts));
        d.frame(vec![]);
        d.doc.start_game("roblox-obby", None, None, None).unwrap();
        d.frame(vec![]);
        let name = crate::roblox::tools::beginning(crate::roblox::Side::Server);
        crate::roblox::save(&d.doc.root, "mine.server", name).unwrap();
        crate::roblox::tools::take(&mut d.doc, &["mine.server".into()], &[]).unwrap();
        d.editor.scripts.open_script(&d.doc, "mine.server");
        d.frame(vec![]);
        d.frame(vec![]);
        let middle = pos2(d.size.x * 0.7, d.size.y * 0.5);
        d.mouse(middle, middle);
        d.key(Key::End, Modifiers::COMMAND);
        d.frame(vec![egui::Event::Text("\nlocal = 3".into())]);
        d.frame(vec![]);
        let text = || crate::roblox::source(&d.doc.root, "mine.server").unwrap();
        assert!(text().ends_with("local = 3"), "{}", text());
        let wrong = d.editor.scripts.mistake().expect("the mistake is seen");
        assert_eq!(wrong, text().lines().count());
        assert!(crate::roblox::tools::export(&mut d.doc, false, None).is_err_and(|e| e.contains("mine.server")));

        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let perf = Perf::new(1.0);
        d.editor.scripts.keep_log(&["Checkpoint 2".into(), "warning: no Sound with this id".into(), "error: mine.server:12: attempt to index nil".into()]);
        // Light and dark: the scripts of a Roblox game, those of any other, the export window before and after, the settings of the scene.
        let game = d.doc.scene.roblox.clone();
        for i in std::env::var("ONLY").ok().and_then(|n| n.parse().ok()).map_or(0..11, |n: usize| n..n + 1) {
            let window = if i == 10 { vec2(1280.0, 720.0) } else { vec2(1600.0, 900.0) };
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            e.home = Some(Home::demo("roblox-obby", i % 2 == 1, d.doc.root.clone()));
            e.home.as_mut().unwrap().open(Some(if i / 2 < 4 { Desk::Scripts } else { Desk::Scene }));
            d.doc.scene.roblox = if matches!(i, 2 | 3 | 5) { None } else { game.clone() };
            d.doc.selected = None;
            (e.export, e.roblox.made) = (None, None);
            match i {
                0 => e.scripts.open_script(&d.doc, "checkpoints.server"),
                1 => e.scripts.open_script(&d.doc, "mine.server"),
                2 | 3 => e.scripts.open_script(&d.doc, "coin"),
                4..8 => {
                    e.open_export(&d.doc, true).unwrap();
                    if i > 5 {
                        e.roblox.said = Some(Ok("obby.rbxl is ready, with 212 parts and 6 scripts".into()));
                        e.roblox.made = Some(("obby.rbxl".into(), vec!["Characters become simple Roblox bodies in their colours. Their hair, clothes and faces can't come along".into()]));
                    }
                }
                _ => {}
            }
            let doc = &mut d.doc;
            let picture = crate::menu::photo::take((window.x as u32, window.y as u32), None, |ui| {
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
                e.show(ui, doc, &facts, &mut Asks::default());
            });
            d.editor = e;
            picture.save(format!("{folder}/roblox-{i}.png")).unwrap();
        }
    }

    /// Pictures of the page for Unreal: `DESIGNER=folder cargo test -p railshot pictures_of_the_unreal_page`.
    #[test]
    fn pictures_of_the_unreal_page() {
        let Ok(folder) = std::env::var("DESIGNER") else { return };
        let mut d = Bench::new("unreal");
        let perf = Perf::new(1.0);
        for i in 0..20 {
            let window = if i == 3 || i == 15 { vec2(1280.0, 720.0) } else { vec2(1600.0, 900.0) };
            let mut e = std::mem::replace(&mut d.editor, Editor::new());
            e.home = Some(Home::demo("closed", i % 2 == 1, d.doc.root.clone()));
            e.home.as_mut().unwrap().open(Some(Desk::Unreal));
            e.unreal.show(&mut d.doc, i);
            e.unreal.source = (i > 0).then(|| "MyGame.exe".into());
            let doc = &mut d.doc;
            let picture = crate::menu::photo::take((window.x as u32, window.y as u32), None, |ui| {
                let facts = Facts { store: &d.store, pad: &d.pad, perf: &perf, stats: Stats::default(), gpu: GpuTimes::default(), quality: Default::default(), upscale: Default::default(), dlss: None, rays: None, reflex: None, triangles: 0, draw_calls: 0, adapter: "", ready: true };
                e.show(ui, doc, &facts, &mut Asks::default());
            });
            d.editor = e;
            picture.save(format!("{folder}/unreal-{i}.png")).unwrap();
        }
    }

    /// The window for exporting has everything in reach, and does nothing beyond the project by itself.
    #[test]
    fn a_game_gets_its_settings_in_the_export_window() {
        let mut d = Bench::new("export");
        d.size.y = 1400.0;
        d.doc.save(None).unwrap();
        let mut asked = std::collections::HashSet::new();
        for pull in [0.0, 24.0] {
            let mut pressed = std::collections::HashSet::new();
            for round in 0..300 {
                if d.editor.export.is_none() {
                    d.editor.open_export(&d.doc, false).unwrap();
                    d.frame(vec![]);
                }
                d.frame(vec![]);
                let key = |at: &Pos2| (at.x as i32 / 6, at.y as i32 / 6);
                let mut all: Vec<Pos2> = buttons(&d).into_iter().filter(|(l, _)| l.order != egui::Order::Background).map(|b| b.1).collect();
                all.retain(|at| !pressed.contains(&key(at)));
                let Some(&at) = all.get(round * 7919 % all.len().max(1)) else { break };
                pressed.insert(key(&at));
                let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                let to = at + vec2(pull, 0.0);
                for e in [egui::Event::PointerMoved(at), button(at, true), egui::Event::PointerMoved(to), button(to, false)] {
                    for a in d.frame(vec![e]) {
                        match a {
                            Action::Ship(s) => drop(asked.insert(format!("{s:?}"))),
                            Action::Roblox(r) => drop(asked.insert(format!("Roblox {r:?}"))),
                            _ => {}
                        }
                    }
                }
            }
            assert!(pressed.len() > 30, "only {} buttons", pressed.len());
        }
        for what in ["Export", "Try", "ChooseIcon", "TakeIcon", "Roblox Export"] {
            assert!(asked.contains(what), "{what} can't be reached: {asked:?}");
        }
        assert!(!d.doc.root.join("exports").exists());
        // What was changed is kept in the project.
        let kept = crate::ship::Project::load(&d.doc.root).unwrap().unwrap();
        assert!(kept.check().is_ok());
        d.editor.export = None;
        d.editor.open_export(&d.doc, false).unwrap();
        assert_eq!(d.editor.before_export(&mut d.doc).unwrap(), kept);
    }

    #[test]
    fn land_is_sculpted_painted_crossed_and_planted_with_the_mouse() {
        let mut d = Bench::new("land");
        d.doc.edit(|s, l| crate::doc::apply(s, &serde_json::json!({ "op": "land", "do": "make", "shape": "flat", "size": 256 }), l)).unwrap();
        d.editor.home.as_mut().unwrap().open(Some(Desk::Land));
        d.editor.eye = Vec3::new(0.0, 60.0, 70.0);
        d.editor.look_at(Vec3::new(0.0, 0.0, 0.0));
        d.frame(vec![]);
        let count = d.doc.scene.objects.len();
        let height = |d: &Bench, x: f32, z: f32| d.doc.scene.land.as_ref().unwrap().height(glam::Vec2::new(x, z));
        let layer = |d: &Bench, x: f32, z: f32| d.doc.scene.land.as_ref().unwrap().layer_at(glam::Vec2::new(x, z));
        let pull = |d: &mut Bench, key, from: Vec3, to: Vec3| {
            d.key(key, egui::Modifiers::NONE);
            let l = d.lens();
            d.mouse(l.point(from).unwrap(), l.point(to).unwrap());
        };
        let (a, b) = (Vec3::new(-25.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0));
        pull(&mut d, Key::Num1, a, b);
        assert!(height(&d, -10.0, 0.0) > 0.05 && height(&d, -10.0, 60.0) == 0.0);
        d.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(height(&d, -10.0, 0.0), 0.0, "one undo takes the whole stroke back");
        d.key(Key::Y, Modifiers::COMMAND);
        assert!(height(&d, -10.0, 0.0) > 0.05);
        d.key(Key::Z, Modifiers::COMMAND);
        pull(&mut d, Key::Num8, a, b);
        assert!(layer(&d, -10.0, 0.0) == 1 && layer(&d, -10.0, 12.0) == 0, "a road of earth");
        pull(&mut d, Key::Num9, a, b);
        let new = &d.doc.scene.objects[count..];
        assert!(new.len() > 3, "{} plants", new.len());
        assert!(new.iter().all(|o| layer(&d, o.position[0], o.position[2]) == 0), "nothing grows on the road");
        d.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(d.doc.scene.objects.len(), count);
        // A whole new shape, made on another thread.
        d.editor.land_page_make(&d.doc);
        for _ in 0..2000 {
            d.frame(vec![]);
            std::thread::sleep(std::time::Duration::from_millis(5));
            if d.doc.scene.land.as_ref().unwrap().size() > 1000.0 {
                break;
            }
        }
        let [low, high] = d.doc.scene.land.as_ref().unwrap().bounds();
        assert!(high - low > 10.0 && d.doc.scene.load_distance > 0.0);
    }

    #[test]
    fn dropped_files_become_models_and_materials() {
        let mut d = Bench::new("import");
        let from = d.doc.root.join("downloads");
        std::fs::create_dir_all(from.join("Red Tiles")).unwrap();
        std::fs::write(from.join("Old Sign.obj"), "o Sign\nv 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\nf 1 2 3 4\n").unwrap();
        image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 10, 10, 255])).save(from.join("Red Tiles/tiles_basecolor.png")).unwrap();
        let before = d.doc.scene.objects.len();
        for name in ["old-sign", "old-sign-2"] {
            let said = d.editor.bring_in(&mut d.doc, &from.join("Old Sign.obj"));
            assert!(said.starts_with("Imported"), "{said}");
            let o = d.doc.selected.and_then(|id| d.doc.scene.get(id)).unwrap();
            assert_eq!(o.model.as_deref(), Some(name));
        }
        assert_eq!(d.doc.scene.objects.len(), before + 2);
        d.doc.selected = d.doc.scene.objects.iter().find(|o| o.shape == Shape::Box).map(|o| o.id);
        let said = d.editor.bring_in(&mut d.doc, &from.join("Red Tiles"));
        assert!(said.starts_with("Imported"), "{said}");
        assert_eq!(d.doc.selected.and_then(|id| d.doc.scene.get(id)).unwrap().surface.as_deref(), Some("red-tiles"));
        assert!(d.editor.bring_in(&mut d.doc, &from.join("missing.glb")).starts_with("Could not import"));
    }
}

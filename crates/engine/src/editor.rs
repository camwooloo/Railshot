//! The visual editor: a list of objects, their settings, and handles for moving them in the room.

use crate::doc::Doc;
use crate::perf::{Perf, Stats};
use crate::look::{Knob, Tone};
use crate::reflex::Reflex;
use crate::render::{Quality, Upscale, GpuTimes, NEAR, View};
use crate::character::{self, Amount, Character, HairStyle, Maybe};
use crate::scene::{Light, LightKind, Material, Object, PlayerKind, Rgb, Shape};
use egui::{Align, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, TextStyle, pos2, vec2};
use glam::{Quat, Vec3, Vec4};
use std::path::{Path, PathBuf};
use crate::surface::tidy_name;

// Colours from the weapon style guide.
pub const INK: Color32 = Color32::from_rgb(0xf3, 0xf1, 0xec);
pub const MUTED: Color32 = Color32::from_rgb(0xb3, 0xb2, 0xb0);
pub const GROUND: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0c);
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x1a);
pub const LINE: Color32 = Color32::from_rgb(0x34, 0x34, 0x3d);
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x5a, 0x10);
pub const HOT: Color32 = Color32::from_rgb(0xff, 0xd4, 0x8a);
const AXES: [Color32; 3] =
    [Color32::from_rgb(0xff, 0x4d, 0x4d), Color32::from_rgb(0x6f, 0xe0, 0x5a), Color32::from_rgb(0x4d, 0xa3, 0xff)];

/// Set fonts and colours once.
pub fn dress(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let folder = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    if let Ok(font) = std::fs::read(format!("{folder}\\Fonts\\bahnschrift.ttf")) {
        fonts.font_data.insert("bahnschrift".into(), std::sync::Arc::new(egui::FontData::from_owned(font)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "bahnschrift".into());
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        for (style, size) in
            [(TextStyle::Body, 13.5), (TextStyle::Button, 13.5), (TextStyle::Small, 11.5), (TextStyle::Heading, 17.0)]
        {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 4.0);
        s.interaction.selectable_labels = false;
        s.animation_time = 0.08;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.extreme_bg_color = GROUND;
        v.faint_bg_color = Color32::from_rgb(0x1b, 0x1b, 0x21);
        v.selection.bg_fill = Color32::from_rgb(0x6b, 0x2a, 0x0c);
        v.selection.stroke = Stroke::new(1.0, HOT);
        v.hyperlink_color = HOT;
        v.window_corner_radius = CornerRadius::same(4);
        v.menu_corner_radius = CornerRadius::same(4);
        let w = &mut v.widgets;
        for (state, fill, line, text) in [
            (&mut w.noninteractive, PANEL, LINE, MUTED),
            (&mut w.inactive, Color32::from_rgb(0x23, 0x23, 0x2a), LINE, INK),
            (&mut w.hovered, Color32::from_rgb(0x2e, 0x2e, 0x37), MUTED, INK),
            (&mut w.active, Color32::from_rgb(0x3a, 0x3a, 0x45), ACCENT, INK),
            (&mut w.open, Color32::from_rgb(0x2e, 0x2e, 0x37), LINE, INK),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.fg_stroke = Stroke::new(1.0, text);
            state.corner_radius = CornerRadius::same(2);
            state.expansion = 0.0;
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Axis(usize),
    /// Moves along the two axes other than this one.
    Plane(usize),
}

struct Drag {
    handle: Handle,
    start: Vec3,
    grab: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Play,
    /// Put this starter game in the place of the open scene.
    StartGame(&'static str),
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
}

pub struct Editor {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    speed: f32,
    drag: Option<Drag>,
    search: String,
    save_name: Option<String>,
    snap: bool,
    /// The right mouse button is held over the room: look around and fly.
    pub flying: bool,
    /// Where music and sound effects are made. While it is open, it takes the place of everything else.
    pub studio: crate::studio::panel::Studio,
    /// Where the room shows between the panels, in points.
    pub viewport: Rect,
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
    pub note: Option<&'a str>,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            eye: Vec3::new(3.6, 3.1, 7.0),
            yaw: 0.42,
            pitch: -0.25,
            fov: 65f32.to_radians(),
            speed: 5.0,
            drag: None,
            search: String::new(),
            save_name: None,
            snap: false,
            flying: false,
            studio: crate::studio::panel::Studio::new(),
            viewport: Rect::ZERO,
        }
    }

    pub fn view(&self) -> View {
        View { eye: self.eye, rot: Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch), fov: self.fov }
    }
    pub fn look(&mut self, right: f32, down: f32) {
        self.yaw = (self.yaw - right).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - down).clamp(-1.55, 1.55);
    }
    /// x: right, y: up, z: back.
    pub fn fly(&mut self, dt: f32, wish: Vec3, fast: bool) {
        self.eye += self.view().rot * wish.clamp_length_max(1.0) * self.speed * if fast { 3.0 } else { 1.0 } * dt;
        self.eye = self.eye.clamp(Vec3::splat(-9000.0), Vec3::splat(9000.0));
    }
    pub fn look_at(&mut self, target: Vec3) {
        let d = (target - self.eye).normalize_or(Vec3::NEG_Z);
        self.yaw = (-d.x).atan2(-d.z).rem_euclid(std::f32::consts::TAU);
        self.pitch = d.y.clamp(-1.0, 1.0).asin().clamp(-1.55, 1.55);
    }
    pub fn focus(&mut self, o: &Object) {
        let away = (o.scale().length() * 1.1).max(1.0);
        self.eye = o.pos() + self.view().rot * Vec3::Z * away;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, doc: &mut Doc, facts: &Facts) -> Vec<Action> {
        if ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            if self.studio.open { self.studio.leave() } else { self.studio.open = true }
        }
        if self.studio.open {
            self.flying = false;
            return self.studio.show(ui, doc, facts.note);
        }
        let mut actions = vec![];
        self.keys(ui, doc, &mut actions);
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            actions.push(Action::BringIn(dropped));
        }
        let bar = egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(10, 6));
        egui::Panel::top("bar").frame(bar).show(ui, |ui| self.toolbar(ui, doc, facts, &mut actions));
        egui::Panel::bottom("speed").frame(bar).exact_size(74.0).show(ui, |ui| performance(ui, facts, &mut actions));
        let side = egui::Frame::new().fill(PANEL).inner_margin(Margin::same(10));
        egui::Panel::left("objects").frame(side).default_size(220.0).show(ui, |ui| self.list(ui, doc));
        egui::Panel::right("settings").frame(side).default_size(300.0).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| inspector(ui, doc));
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.room(ui, doc));
        // Letting go of the mouse or a text field ends one undo step.
        if !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            doc.commit();
        }
        actions
    }

    fn keys(&mut self, ui: &egui::Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        if ui.ctx().egui_wants_keyboard_input() || self.flying {
            return;
        }
        use egui::{Key, Modifiers};
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            doc.redo();
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            doc.undo();
        }
        if hit(Modifiers::COMMAND, Key::S) {
            actions.push(Action::Note(doc.save(None).map_or_else(|e| e, |f| format!("Saved {f}"))));
        }
        if hit(Modifiers::COMMAND, Key::D) {
            duplicate(doc);
        }
        if hit(Modifiers::NONE, Key::Delete) {
            delete(doc);
        }
        if hit(Modifiers::NONE, Key::Escape) {
            doc.selected = None;
        }
        if hit(Modifiers::NONE, Key::F)
            && let Some(o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned()
        {
            self.focus(&o);
        }
    }

    fn add_model(&mut self, doc: &mut Doc, name: String, actions: &mut Vec<Action>) {
        let i = doc.library.find(&name).unwrap_or(0);
        let size = doc.library.models[i].1.size.to_array();
        self.add(doc, Object { name: name.clone(), shape: Shape::Model, model: Some(name), size, ..Default::default() }, actions);
    }

    /// Make an anime character and put it in the scene, selected, so that its settings are open.
    pub fn new_character(&mut self, doc: &mut Doc) -> Result<(), String> {
        let taken = doc.model_files();
        let name = (1..).map(|n| format!("character-{n}")).find(|n| !taken.contains(&format!("{}{n}", character::PREFIX))).unwrap_or_default();
        doc.make_character(&name, &serde_json::Value::Null, None)?;
        let mut problems = vec![];
        self.add_model(doc, format!("{}{name}", character::PREFIX), &mut problems);
        problems.into_iter().find_map(|p| if let Action::Note(n) = p { Some(Err(n)) } else { None }).unwrap_or(Ok(()))
    }

    /// Import a model and put it in the scene, or import a material and put it on the selected object.
    /// Returns what to tell the person.
    pub fn bring_in(&mut self, doc: &mut Doc, source: &Path) -> String {
        let base = tidy_name(source.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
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
                let mut actions = vec![];
                self.add_model(doc, name.clone(), &mut actions);
                doc.commit();
                let notes: Vec<&str> = about["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect();
                [vec![format!("Imported {name}").as_str()], notes].concat().join(". ")
            })
        };
        done.unwrap_or_else(|e| format!("Could not import {}: {e}", source.file_name().unwrap_or_default().to_string_lossy()))
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            let play = egui::Button::new(RichText::new("Play").color(GROUND).strong()).fill(HOT);
            if ui.add(play).on_hover_text("Walk around the room (F1)").clicked() {
                actions.push(Action::Play);
            }
            if ui.button("Studio").on_hover_text("Make music and sound effects (F2)").clicked() {
                self.studio.open = true;
            }
            ui.separator();
            ui.menu_button("Scene", |ui| {
                if ui.button("Save  (Ctrl S)").clicked() {
                    actions.push(Action::Note(doc.save(None).map_or_else(|e| e, |f| format!("Saved {f}"))));
                    ui.close();
                }
                if ui.button("Save under a new name…").clicked() {
                    self.save_name = Some(format!("{}-2", doc.file));
                    ui.close();
                }
                ui.menu_button("New from a starter game", |ui| {
                    for s in crate::starters::ALL {
                        if ui.button(s.name).on_hover_text(s.about).clicked() {
                            actions.push(if doc.unsaved() {
                                Action::Note("Save this scene or undo its changes before starting another.".into())
                            } else {
                                Action::StartGame(s.name)
                            });
                            ui.close();
                        }
                    }
                });
                ui.separator();
                ui.label("Open");
                for name in doc.scenes() {
                    if ui.selectable_label(name == doc.file, &name).clicked() {
                        if doc.unsaved() {
                            actions.push(Action::Note("Save this scene or undo its changes before opening another.".into()));
                        } else {
                            match doc.load(&name) {
                                Ok(w) => actions.extend(w.into_iter().map(Action::Note)),
                                Err(e) => actions.push(Action::Note(e)),
                            }
                        }
                        ui.close();
                    }
                }
            });
            ui.menu_button("Add", |ui| {
                for shape in Shape::ALL.into_iter().filter(|s| *s != Shape::None) {
                    if ui.button(shape.label()).clicked() {
                        self.add(doc, Object { name: shape.label().into(), shape, ..Default::default() }, actions);
                        ui.close();
                    }
                }
                if ui.button("Light").clicked() {
                    let light = Object {
                        name: "Light".into(),
                        shape: Shape::None,
                        solid: false,
                        size: [0.3; 3],
                        light: Some(Light::default()),
                        ..Default::default()
                    };
                    self.add(doc, light, actions);
                    ui.close();
                }
                ui.menu_button("Building blocks", |ui| {
                    let mut themes: Vec<&str> = crate::kit::all().map(|b| b.theme).filter(|t| !t.is_empty()).collect();
                    themes.dedup();
                    for theme in themes {
                        ui.menu_button(theme, |ui| {
                            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                                for b in crate::kit::all().filter(|b| b.theme == theme) {
                                    if ui.button(b.name).on_hover_text(b.about).clicked() {
                                        let name = crate::kit::model_name(b.name, 1);
                                        match std::rc::Rc::make_mut(&mut doc.library).need(Path::new(""), &name) {
                                            Ok(new) => {
                                                doc.assets_revision += new as u64;
                                                self.add_model(doc, name, actions);
                                            }
                                            Err(e) => actions.push(Action::Note(e)),
                                        }
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                });
                ui.separator();
                if ui.button("Import a model...").on_hover_text("GLB, glTF, FBX, OBJ, STL or a 3D Builds export. You can also drop files on the window").clicked() {
                    actions.push(Action::Choose { folder: false });
                    ui.close();
                }
                if ui.button("Import a folder...").on_hover_text("An unpacked download with a model and its pictures, or only the pictures of a material").clicked() {
                    actions.push(Action::Choose { folder: true });
                    ui.close();
                }
                if ui.button("New character").on_hover_text("An anime character made by the engine. Change its face, hair and clothes in the panel on the right").clicked() {
                    if let Err(e) = self.new_character(doc) {
                        actions.push(Action::Note(e));
                    }
                    ui.close();
                }
                let models = doc.model_files();
                if !models.is_empty() {
                    ui.separator();
                    ui.label("Models");
                }
                for name in models {
                    if ui.button(&name).clicked() {
                        let folder = doc.root.join("models");
                        match std::rc::Rc::make_mut(&mut doc.library).need(&folder, &name) {
                            Ok(new) => {
                                doc.assets_revision += new as u64;
                                self.add_model(doc, name, actions);
                            }
                            Err(e) => actions.push(Action::Note(e)),
                        }
                        ui.close();
                    }
                }
            });
            if ui.add_enabled(doc.can_undo(), egui::Button::new("Undo")).clicked() {
                doc.undo();
            }
            if ui.add_enabled(doc.can_redo(), egui::Button::new("Redo")).clicked() {
                doc.redo();
            }
            ui.checkbox(&mut self.snap, "Snap").on_hover_text("Move in steps of 0.25 m. Holding Ctrl does the same.");
            ui.separator();
            if let Some(name) = &mut self.save_name {
                ui.add(egui::TextEdit::singleline(name).desired_width(140.0));
                let name = name.clone();
                if ui.button("Save").clicked() {
                    actions.push(Action::Note(match doc.save(Some(&name)) {
                        Ok(f) => {
                            self.save_name = None;
                            format!("Saved {f}")
                        }
                        Err(e) => e,
                    }));
                } else if ui.button("Cancel").clicked() {
                    self.save_name = None;
                }
            } else {
                let dot = if doc.unsaved() { "  (not saved)" } else { "" };
                ui.label(RichText::new(format!("{}{dot}", doc.scene.name)).color(INK));
            }
            if let Some(note) = facts.note {
                ui.label(RichText::new(note).color(HOT));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Right mouse: look and fly with WASD, Q, E   ·   F: focus").small());
            });
        });
    }

    fn add(&mut self, doc: &mut Doc, mut o: Object, actions: &mut Vec<Action>) {
        let at = self.eye + self.view().rot * Vec3::NEG_Z * 3.5f32.max(o.scale().length() * 1.2);
        o.position = (at * 100.0).round().to_array().map(|v| v / 100.0);
        if o.shape != Shape::None {
            o.position[1] = o.position[1].max(o.size[1] * 0.5);
        }
        match doc.edit(|s, _| Ok(s.add(o))) {
            Ok(id) => doc.selected = Some(id),
            Err(e) => actions.push(Action::Note(e)),
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, doc: &mut Doc) {
        ui.label(RichText::new("Objects").heading().color(INK));
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Find").desired_width(f32::INFINITY));
        let find = self.search.to_lowercase();
        let rows: Vec<(u32, String, bool)> = doc
            .scene
            .objects
            .iter()
            .filter(|o| find.is_empty() || o.name.to_lowercase().contains(&find))
            .map(|o| (o.id, o.name.clone(), o.locked))
            .collect();
        ui.spacing_mut().item_spacing.y = 1.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 20.0, rows.len(), |ui, range| {
            for (id, name, locked) in &rows[range] {
                let on = doc.selected == Some(*id);
                let text = RichText::new(name).color(if on { INK } else if *locked { LINE.gamma_multiply(2.0) } else { MUTED });
                let row = ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
                    ui.add(egui::Button::selectable(on, text).truncate().min_size(vec2(0.0, 20.0)))
                });
                let row = row.inner;
                if row.clicked() {
                    doc.selected = Some(*id);
                }
                if row.double_clicked()
                    && let Some(o) = doc.scene.get(*id).cloned()
                {
                    self.focus(&o);
                }
            }
        });
    }

    /// The part of the window where the room shows: picking, handles and flying.
    fn room(&mut self, ui: &mut egui::Ui, doc: &mut Doc) {
        let rect = ui.max_rect();
        self.viewport = rect;
        let r = ui.allocate_rect(rect, Sense::click_and_drag());
        let full = ui.ctx().content_rect();
        let lens = Lens { view: self.view(), rect: full };
        let paint = ui.painter_at(rect);
        if r.drag_started_by(egui::PointerButton::Secondary) || (r.hovered() && ui.input(|i| i.pointer.secondary_pressed())) {
            self.flying = true;
        }
        if r.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta().y);
            if self.flying {
                self.speed = (self.speed * (scroll * 0.004).exp()).clamp(0.5, 60.0);
            } else if scroll != 0.0 {
                self.eye += self.view().rot * Vec3::NEG_Z * scroll * 0.012;
            }
        }

        // Lights have no body, so they get a mark that can be clicked.
        let mut marks = vec![];
        for o in doc.scene.objects.iter().filter(|o| o.light.is_some() && o.shape == Shape::None) {
            if let Some(p) = lens.point(o.pos()) {
                let on = doc.selected == Some(o.id);
                paint.circle(p, 7.0, GROUND.gamma_multiply(0.6), Stroke::new(1.5, if on { ACCENT } else { HOT }));
                paint.circle_filled(p, 2.5, HOT);
                marks.push((o.id, p));
            }
        }

        let pointer = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p) || self.drag.is_some());
        let mut hot = None;
        if let Some(o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() {
            outline(&paint, &lens, &o);
            let handles = handles(&lens, o.pos());
            hot = self.drag.as_ref().map(|d| d.handle).or_else(|| {
                let p = pointer.filter(|_| r.hovered() && !self.flying)?;
                handles.iter().rev().find(|h| h.near(p)).map(|h| h.handle)
            });
            for h in &handles {
                h.draw(&paint, hot == Some(h.handle));
            }
            if let Some(p) = pointer {
                let ray = lens.ray(p);
                if self.drag.is_none()
                    && ui.input(|i| i.pointer.primary_pressed())
                    && let Some(handle) = hot
                    && let Some(grab) = slide(handle, o.pos(), &ray)
                {
                    self.drag = Some(Drag { handle, start: o.pos(), grab });
                }
                if let Some(d) = &self.drag
                    && let Some(now) = slide(d.handle, d.start, &ray)
                {
                    let mut to = d.start + (now - d.grab);
                    if self.snap || ui.input(|i| i.modifiers.command) {
                        for i in 0..3 {
                            if (to[i] - d.start[i]).abs() > 1e-5 {
                                to[i] = (to[i] / 0.25).round() * 0.25;
                            }
                        }
                    }
                    doc.edit_live(Object { position: to.to_array(), ..o.clone() });
                    paint.text(
                        p + vec2(16.0, 16.0),
                        egui::Align2::LEFT_TOP,
                        format!("{:.2}  {:.2}  {:.2}", to.x, to.y, to.z),
                        FontId::proportional(13.0),
                        INK,
                    );
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        if r.clicked_by(egui::PointerButton::Primary)
            && hot.is_none()
            && let Some(p) = pointer
        {
            let mark = marks.iter().find(|(_, at)| at.distance(p) < 10.0).map(|m| m.0);
            doc.selected = mark.or_else(|| pick(doc, &lens.ray(p)));
        }
        if hot.is_some() {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
}

fn duplicate(doc: &mut Doc) {
    let Some(mut o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() else { return };
    o.position[0] += o.size[0].max(0.25);
    if !o.name.ends_with(" copy") {
        o.name += " copy";
    }
    if let Ok(id) = doc.edit(|s, _| Ok(s.add(o))) {
        doc.selected = Some(id);
    }
}
fn delete(doc: &mut Doc) {
    if let Some(id) = doc.selected {
        let _ = doc.edit(|s, _| {
            s.objects.retain(|o| o.id != id);
            Ok(())
        });
    }
}

struct Ray {
    from: Vec3,
    dir: Vec3,
}

/// Turns places in the room into places on screen and back.
struct Lens {
    view: View,
    rect: Rect,
}

impl Lens {
    fn clip(&self, p: Vec3) -> Vec4 {
        self.view.matrix(self.rect.aspect_ratio()) * p.extend(1.0)
    }
    fn to_screen(&self, c: Vec4) -> Pos2 {
        let n = c / c.w;
        self.rect.min + vec2((n.x * 0.5 + 0.5) * self.rect.width(), (0.5 - n.y * 0.5) * self.rect.height())
    }
    fn point(&self, p: Vec3) -> Option<Pos2> {
        let c = self.clip(p);
        (c.w > NEAR).then(|| self.to_screen(c))
    }
    /// A line, cut off where it passes behind the eye.
    fn line(&self, a: Vec3, b: Vec3) -> Option<[Pos2; 2]> {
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
    fn ray(&self, p: Pos2) -> Ray {
        let x = (p.x - self.rect.min.x) / self.rect.width() * 2.0 - 1.0;
        let y = 1.0 - (p.y - self.rect.min.y) / self.rect.height() * 2.0;
        let t = (self.view.fov * 0.5).tan();
        let dir = self.view.rot * Vec3::new(x * t * self.rect.aspect_ratio(), y * t, -1.0).normalize();
        Ray { from: self.view.eye, dir }
    }
}

/// How far along the ray it enters the object's box.
fn hit_box(o: &Object, ray: &Ray) -> Option<f32> {
    let back = o.quat().inverse();
    let (from, dir) = (back * (ray.from - o.pos()), back * ray.dir);
    let h = o.scale() * 0.5;
    let (a, b) = ((-h - from) / dir, (h - from) / dir);
    let (enter, leave) = (a.min(b).max_element(), a.max(b).min_element());
    // Starting inside a box doesn't count, or a large one would swallow every click.
    (enter <= leave && enter > 0.0).then_some(enter)
}

fn pick(doc: &Doc, ray: &Ray) -> Option<u32> {
    let nearest = |locked: bool| {
        doc.scene
            .objects
            .iter()
            .filter(|o| o.shape != Shape::None && o.locked == locked)
            .filter_map(|o| Some((hit_box(o, ray)?, o.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    // Locked walls can't be picked, but they do hide what is behind them.
    let wall = nearest(true).map_or(f32::INFINITY, |w| w.0);
    nearest(false).filter(|n| n.0 < wall + 0.3).map(|n| n.1)
}

/// The point on the handle's line or plane that the ray points at.
fn slide(handle: Handle, at: Vec3, ray: &Ray) -> Option<Vec3> {
    match handle {
        Handle::Axis(i) => {
            let axis = Vec3::AXES[i];
            let across = axis.dot(ray.dir);
            let down = 1.0 - across * across;
            if down < 1e-4 {
                return None;
            }
            let w = at - ray.from;
            let t = (across * ray.dir.dot(w) - axis.dot(w)) / down;
            Some(at + axis * t.clamp(-500.0, 500.0))
        }
        Handle::Plane(i) => {
            let normal = Vec3::AXES[i];
            let slope = ray.dir.dot(normal);
            let t = (at - ray.from).dot(normal) / slope;
            (slope.abs() > 0.02 && t > 0.0 && t < 500.0).then(|| ray.from + ray.dir * t)
        }
    }
}

struct Shown {
    handle: Handle,
    points: Vec<Pos2>,
}

fn handles(lens: &Lens, at: Vec3) -> Vec<Shown> {
    let mut all = vec![];
    // Always the same size on screen.
    let size = (at - lens.view.eye).length() * (lens.view.fov * 0.5).tan() * 0.24;
    if lens.point(at).is_none() {
        return all;
    }
    for i in 0..3 {
        let (a, b) = (Vec3::AXES[(i + 1) % 3], Vec3::AXES[(i + 2) % 3]);
        let corners = [(0.28, 0.28), (0.52, 0.28), (0.52, 0.52), (0.28, 0.52)].map(|(x, y)| lens.point(at + (a * x + b * y) * size));
        if let Some(points) = corners.into_iter().collect() {
            all.push(Shown { handle: Handle::Plane(i), points });
        }
    }
    for i in 0..3 {
        if let Some(l) = lens.line(at, at + Vec3::AXES[i] * size) {
            all.push(Shown { handle: Handle::Axis(i), points: l.to_vec() });
        }
    }
    all
}

impl Shown {
    fn near(&self, p: Pos2) -> bool {
        match self.handle {
            Handle::Axis(_) => {
                let (a, b) = (self.points[0], self.points[1]);
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
                d.length() > 6.0 && p.distance(a + d * t) < 8.0
            }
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
    fn draw(&self, paint: &egui::Painter, hot: bool) {
        match self.handle {
            Handle::Axis(i) => {
                let c = if hot { HOT } else { AXES[i] };
                let (a, b) = (self.points[0], self.points[1]);
                paint.line_segment([a, b], Stroke::new(5.0, GROUND.gamma_multiply(0.5)));
                paint.line_segment([a, b], Stroke::new(if hot { 4.0 } else { 2.5 }, c));
                let d = (b - a).normalized();
                let n = vec2(-d.y, d.x);
                let tip = vec![b + d * 13.0, b + n * 5.5, b - n * 5.5];
                paint.add(egui::Shape::convex_polygon(tip, c, Stroke::NONE));
            }
            Handle::Plane(i) => {
                let c = if hot { HOT } else { AXES[i] };
                let fill = c.gamma_multiply(if hot { 0.7 } else { 0.35 });
                paint.add(egui::Shape::convex_polygon(self.points.clone(), fill, Stroke::new(1.0, c)));
            }
        }
    }
}

fn outline(paint: &egui::Painter, lens: &Lens, o: &Object) {
    let corner = |i: usize| {
        let s = Vec3::new((i & 1) as f32 - 0.5, (i >> 1 & 1) as f32 - 0.5, (i >> 2 & 1) as f32 - 0.5);
        o.pos() + o.quat() * (s * o.scale())
    };
    for i in 0..8 {
        for bit in [1, 2, 4] {
            if i & bit == 0
                && let Some(l) = lens.line(corner(i), corner(i | bit))
            {
                paint.line_segment(l, Stroke::new(1.5, ACCENT));
            }
        }
    }
}

fn performance(ui: &mut egui::Ui, f: &Facts, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        let number = |ui: &mut egui::Ui, value: String, name: &str| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(value).size(20.0).color(INK));
                ui.label(RichText::new(name).small());
            });
            ui.add_space(12.0);
        };
        let s = &f.stats;
        number(ui, format!("{:.0}", s.fps_average), "FPS (capped here)");
        number(ui, format!("{:.2} ms", s.cpu_ms), "Processor");
        number(ui, format!("{:.2} ms", f.gpu.total()), "Graphics card");
        number(ui, format!("{}", f.draw_calls), "Draw calls");
        number(ui, format!("{:.1}k", f.triangles as f32 / 1000.0), "Triangles");
        ui.vertical(|ui| {
            let mut quality = f.quality;
            egui::ComboBox::from_id_salt("quality").width(76.0).selected_text(quality.label()).show_ui(ui, |ui| {
                for q in Quality::ALL {
                    ui.selectable_value(&mut quality, q, q.label());
                }
            });
            ui.label(RichText::new("Quality").small());
            if quality != f.quality {
                actions.push(Action::Quality(quality));
            }
        });
        ui.vertical(|ui| {
            let mut upscale = f.upscale;
            egui::ComboBox::from_id_salt("upscale").width(96.0).selected_text(upscale.label()).show_ui(ui, |ui| {
                for u in Upscale::ALL {
                    ui.selectable_value(&mut upscale, u, u.label());
                }
            });
            ui.label(RichText::new("Upscaling").small()).on_hover_text("Draw the scene smaller and build the full picture from several frames");
            if upscale != f.upscale {
                actions.push(Action::Upscale(upscale));
            }
        });
        if let Some(mut on) = f.dlss
            && ui.checkbox(&mut on, "DLSS").on_hover_text("NVIDIA's network does the upscaling. Calmer and sharper than the engine's own way, but slower").changed()
        {
            actions.push(Action::Dlss(on));
        }
        if let Some(mut mode) = f.reflex {
            ui.horizontal(|ui| {
                ui.label("Reflex").on_hover_text("Less delay between the mouse and the picture. Costs a few frames per second");
                let before = mode;
                egui::ComboBox::from_id_salt("reflex").selected_text(mode.label()).show_ui(ui, |ui| {
                    for m in Reflex::ALL {
                        ui.selectable_value(&mut mode, m, m.label());
                    }
                });
                if mode != before {
                    actions.push(Action::Reflex(mode));
                }
            });
        }
        if let Some(mut on) = f.rays
            && ui.checkbox(&mut on, "Ray tracing").on_hover_text("Exact shadows and reflections. Needs much more of the graphics card").changed()
        {
            actions.push(Action::Rays(on));
        }
        ui.add_space(12.0);
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, GROUND);
            let times: Vec<f32> = f.perf.recent(240).collect();
            let top = times.iter().copied().fold(8.0, f32::max);
            let w = rect.width() / 240.0;
            let points: Vec<Pos2> = times
                .iter()
                .enumerate()
                .map(|(i, t)| pos2(rect.min.x + i as f32 * w, rect.max.y - 2.0 - t / top * (rect.height() - 4.0)))
                .collect();
            p.add(egui::Shape::line(points, Stroke::new(1.0, ACCENT)));
            ui.label(RichText::new(format!("Frame times, up to {top:.0} ms   ·   {}", f.adapter)).small());
        });
    });
}

fn inspector(ui: &mut egui::Ui, doc: &mut Doc) {
    let Some(old) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() else {
        room_settings(ui, doc);
        return;
    };
    let mut o = old.clone();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(200.0));
        ui.label(RichText::new(format!("id {}", o.id)).small());
    });
    ui.horizontal(|ui| {
        if ui.button("Duplicate").on_hover_text("Ctrl D").clicked() {
            duplicate(doc);
        }
        if ui.button("Delete").on_hover_text("Del").clicked() {
            delete(doc);
        }
    });
    if doc.selected != Some(old.id) {
        return;
    }
    ui.separator();
    let row = |ui: &mut egui::Ui, name: &str, v: &mut [f32; 3], speed: f32, low: f32| {
        ui.horizontal(|ui| {
            ui.set_height(24.0);
            ui.allocate_ui_with_layout(vec2(54.0, 24.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(vec2(54.0, 24.0));
                ui.label(name);
            });
            for (i, v) in v.iter_mut().enumerate() {
                ui.visuals_mut().widgets.inactive.bg_stroke.color = AXES[i].gamma_multiply(0.45);
                ui.add_sized([68.0, 24.0], egui::DragValue::new(v).speed(speed).range(low..=9999.0).max_decimals(3));
            }
        });
    };
    row(ui, "Position", &mut o.position, 0.02, -9999.0);
    row(ui, "Turn °", &mut o.rotation, 0.5, -9999.0);
    row(ui, "Size", &mut o.size, 0.01, 0.005);
    ui.separator();
    if let Some(full) = o.model.clone().filter(|m| o.shape == Shape::Model && m.starts_with(character::PREFIX)) {
        let before = o.clone();
        character_settings(ui, doc, &full);
        // Its height may have changed the object.
        if let Some(now) = doc.scene.get(old.id).filter(|now| now.size != old.size) {
            let size = now.size;
            if before == old {
                o = now.clone();
            }
            o.size = size;
        }
    }

    let names: Vec<String> = doc.style.elements.iter().map(|e| e.name.clone()).collect();
    egui::Grid::new("look").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Shape");
        if o.shape == Shape::Model {
            ui.label(RichText::new(format!("Model: {}", o.model.as_deref().unwrap_or("none"))).color(INK));
        } else {
            egui::ComboBox::from_id_salt("shape").selected_text(o.shape.label()).show_ui(ui, |ui| {
                for s in Shape::ALL {
                    ui.selectable_value(&mut o.shape, s, s.label());
                }
            });
        }
        ui.end_row();
        if o.shape != Shape::None {
            if o.shape != Shape::Model {
                ui.label("Material");
                egui::ComboBox::from_id_salt("material").selected_text(o.surface.as_deref().unwrap_or(o.material.label())).show_ui(ui, |ui| {
                    for m in Material::ALL {
                        if ui.selectable_label(o.surface.is_none() && o.material == m, m.label()).clicked() {
                            (o.material, o.surface) = (m, None);
                        }
                    }
                    for m in doc.material_files() {
                        if ui.selectable_label(o.surface.as_ref() == Some(&m), &m).clicked() {
                            o.surface = Some(m);
                        }
                    }
                });
                ui.end_row();
            }
            if let Some(r) = doc.library.rig(&o) {
                ui.label("Animation").on_hover_text("To add more, drop animation files for the same skeleton on this window");
                egui::ComboBox::from_id_salt("animation").selected_text(o.animation.as_deref().unwrap_or("By itself")).show_ui(ui, |ui| {
                    ui.selectable_value(&mut o.animation, None, "By itself").on_hover_text("Stands, walks, runs and jumps as it is moved");
                    ui.selectable_value(&mut o.animation, Some("none".into()), "None");
                    for name in r.names() {
                        ui.selectable_value(&mut o.animation, Some(name.into()), name);
                    }
                });
                ui.end_row();
            }
            ui.label("Colour");
            ui.horizontal(|ui| {
                let mut own = o.tint.is_some();
                ui.checkbox(&mut own, "");
                if own {
                    ui.color_edit_button_srgb(&mut o.tint.get_or_insert(Rgb::hex(0xb3b2b0)).0);
                } else {
                    o.tint = None;
                    ui.label("From the material");
                }
            });
            ui.end_row();
        }
        if matches!(o.material, Material::EmberBasalt | Material::Glowing) && o.surface.is_none() && o.shape != Shape::None && o.shape != Shape::Model {
            if o.material == Material::EmberBasalt {
                ui.label("Element");
                element(ui, "element", &mut o.element, &names);
                ui.end_row();
            }
            ui.label("Glow");
            ui.add(egui::Slider::new(&mut o.glow, 0.0..=3.0));
            ui.end_row();
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut o.solid, "Solid").on_hover_text("The player and loose objects can't pass through it");
        ui.add_enabled(o.solid, egui::Checkbox::new(&mut o.dynamic, "Loose")).on_hover_text("It can be pushed and falls");
        ui.checkbox(&mut o.visible, "Visible").on_hover_text("Turn it off for invisible walls and zones");
        ui.checkbox(&mut o.locked, "Locked").on_hover_text("Can't be picked by clicking in the room");
    });
    ui.horizontal(|ui| {
        ui.label("Script").on_hover_text("What it does while playing. Scripts are files in the scripts folder");
        script_choice(ui, "script", &mut o.script, doc);
    });
    ui.separator();
    let mut lit = o.light.is_some();
    ui.checkbox(&mut lit, "Gives light");
    if !lit {
        o.light = None;
    } else {
        let l = o.light.get_or_insert_default();
        egui::Grid::new("light").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Kind");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut l.kind, LightKind::Point, "All around");
                ui.selectable_value(&mut l.kind, LightKind::Spot, "Lamp");
            });
            ui.end_row();
            ui.label("Colour");
            ui.horizontal(|ui| {
                let mut name = l.element.clone().unwrap_or("own colour".into());
                let mut all = vec!["own colour".to_string()];
                all.extend(names.iter().cloned());
                element(ui, "light element", &mut name, &all);
                l.element = (name != all[0]).then_some(name);
                if l.element.is_none() {
                    ui.color_edit_button_srgb(&mut l.color.0);
                }
            });
            ui.end_row();
            ui.label("Strength");
            ui.add(egui::DragValue::new(&mut l.intensity).speed(0.2).range(0.0..=9999.0));
            ui.end_row();
            ui.label("Reach");
            ui.add(egui::DragValue::new(&mut l.range).speed(0.1).range(0.1..=1000.0).suffix(" m"));
            ui.end_row();
            if l.kind == LightKind::Spot {
                ui.label("Opening");
                ui.add(egui::Slider::new(&mut l.angle, 5.0..=160.0).suffix("°"));
                ui.end_row();
                ui.label("Shadows");
                ui.checkbox(&mut l.shadows, "").on_hover_text("One lamp in the scene can cast shadows");
                ui.end_row();
            }
            ui.label("Bounces");
            ui.checkbox(&mut l.bounce, "").on_hover_text("Off for short flashes and lamps that fly around, which makes them cheaper");
            ui.end_row();
        });
    }
    if o != old {
        doc.edit_live(o);
    }
}

/// Everything about a character's looks. The model is made anew when a slider or a colour is let go.
fn character_settings(ui: &mut egui::Ui, doc: &mut Doc, full: &str) {
    let at = egui::Id::unique(("character", full, doc.assets_revision));
    let Some(old) = ui.data_mut(|d| d.get_temp::<Character>(at)).or_else(|| doc.character(full).ok()) else {
        ui.label("The file of this character can't be read");
        return;
    };
    let mut c = old.clone();
    let share = |ui: &mut egui::Ui, name: &str, v: &mut f32| {
        ui.label(name);
        ui.add(egui::Slider::new(v, 0.0..=1.0).max_decimals(2));
        ui.end_row();
    };
    let color = |ui: &mut egui::Ui, name: &str, v: &mut Rgb| {
        ui.label(name);
        ui.color_edit_button_srgb(&mut v.0);
        ui.end_row();
    };
    // Colours that follow another one until they are chosen.
    let maybe = |ui: &mut egui::Ui, name: &str, v: &mut Option<Rgb>, usual: Rgb| {
        ui.label(name);
        ui.horizontal(|ui| {
            let mut own = v.is_some();
            if ui.checkbox(&mut own, "").on_hover_text("Choose this colour yourself").changed() {
                *v = own.then_some(usual);
            }
            if let Some(v) = v {
                ui.color_edit_button_srgb(&mut v.0);
            }
        });
        ui.end_row();
    };
    let group = |ui: &mut egui::Ui, name: &str, open: bool, add: &mut dyn FnMut(&mut egui::Ui)| {
        egui::CollapsingHeader::new(name).id_salt(("character", name)).default_open(open).show(ui, |ui| {
            egui::Grid::new(("character grid", name)).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| add(ui));
        });
    };
    if character::KINDS.len() > 1 {
        ui.horizontal(|ui| {
            ui.label("Look");
            for (kind, name) in character::KINDS {
                ui.selectable_value(&mut c.look, *kind, *name);
            }
        });
    }
    group(ui, "Face", true, &mut |ui| {
        color(ui, "Skin", &mut c.skin);
        share(ui, "Width", &mut c.face.width);
        share(ui, "Length", &mut c.face.length);
        share(ui, "Jaw", &mut c.face.jaw);
        share(ui, "Pointed chin", &mut c.face.chin);
        share(ui, "Nose", &mut c.face.nose);
        share(ui, "Mouth", &mut c.face.mouth);
        share(ui, "Brows", &mut c.face.brows);
        share(ui, "Stern", &mut c.face.mood);
        share(ui, "Age", &mut c.face.age);
        ui.label("Mark");
        ui.horizontal_wrapped(|ui| {
            use character::Mark::*;
            for s in [None, Scar, Freckles, Paint, Mole] {
                ui.selectable_value(&mut c.face.mark, s, format!("{s:?}"));
            }
        });
        ui.end_row();
        share(ui, "Build", &mut c.build);
        share(ui, "Head", &mut c.head);
        ui.label("Stance");
        egui::ComboBox::from_id_salt("stance").selected_text(format!("{:?}", c.stance)).show_ui(ui, |ui| {
            use character::Stance::*;
            for s in [Relaxed, Proud, Wary, Weary, Graceful, Bold] {
                ui.selectable_value(&mut c.stance, s, format!("{s:?}"));
            }
        });
        ui.end_row();
        ui.label("Height");
        ui.add(egui::DragValue::new(&mut c.height).speed(0.01).range(0.3..=10.0).max_decimals(2).suffix(" m"));
        ui.end_row();
    });
    group(ui, "Eyes", true, &mut |ui| {
        color(ui, "Colour", &mut c.eyes.color);
        ui.label("Shape");
        ui.horizontal_wrapped(|ui| {
            use character::EyeShape::*;
            for s in [Almond, Round, Sharp, Soft] {
                ui.selectable_value(&mut c.eyes.shape, s, format!("{s:?}"));
            }
        });
        ui.end_row();
        share(ui, "Size", &mut c.eyes.size);
        share(ui, "Tilt", &mut c.eyes.tilt);
        share(ui, "Open", &mut c.eyes.open);
        share(ui, "Lashes", &mut c.eyes.lashes);
    });
    group(ui, "Hair", true, &mut |ui| {
        ui.label("Style");
        ui.horizontal_wrapped(|ui| {
            for (s, name) in [(HairStyle::Long, "Long"), (HairStyle::Ponytail, "Ponytail"), (HairStyle::Short, "Short"), (HairStyle::Bob, "Bob"), (HairStyle::Bun, "Bun"), (HairStyle::Braid, "Braid"), (HairStyle::Twin, "Twin tails")] {
                ui.selectable_value(&mut c.hair.style, s, name);
            }
        });
        ui.end_row();
        color(ui, "Colour", &mut c.hair.color);
        maybe(ui, "Ends", &mut c.hair.tips, c.hair.color);
        maybe(ui, "Lines", &mut c.hair.lines, c.hair.color);
        share(ui, "Length", &mut c.hair.length);
        share(ui, "Fringe", &mut c.hair.fringe);
        ui.label("Curl on top");
        ui.checkbox(&mut c.hair.curl, "");
        ui.end_row();
        ui.label("Pin");
        ui.checkbox(&mut c.hair.pin, "");
        ui.end_row();
    });
    group(ui, "Clothes", true, &mut |ui| {
        ui.label("Top");
        ui.horizontal_wrapped(|ui| {
            use character::Top::*;
            for s in [Jacket, Wrap, Breastplate, Shirt] {
                ui.selectable_value(&mut c.outfit.top, s, format!("{s:?}"));
            }
        });
        ui.end_row();
        share(ui, "Jacket length", &mut c.outfit.length);
        ui.label("Waist");
        ui.horizontal(|ui| {
            use character::Waist::*;
            for s in [Corset, Belt, Sash] {
                ui.selectable_value(&mut c.outfit.waist, s, format!("{s:?}"));
            }
        });
        ui.end_row();
        ui.label("Cut");
        ui.horizontal(|ui| {
            for (s, name) in [(character::Cut::Skirts, "Skirts"), (character::Cut::Coat, "Long coat"), (character::Cut::Robe, "Robe")] {
                ui.selectable_value(&mut c.outfit.cut, s, name);
            }
        });
        ui.end_row();
        color(ui, "Coat", &mut c.outfit.main);
        color(ui, "Skirt", &mut c.outfit.second);
        color(ui, "Ornament", &mut c.outfit.accent);
        maybe(ui, "Lining", &mut c.outfit.lining, c.outfit.main);
        let mut scarf = c.scarf();
        maybe(ui, "Scarf", &mut scarf, character::SCARF);
        c.outfit.scarf = scarf.map_or(Maybe::On(false), Maybe::Color);
        ui.label("Cape");
        ui.checkbox(&mut c.outfit.cape, "");
        ui.end_row();
        ui.label("Crown");
        ui.horizontal(|ui| {
            for (s, name) in [(character::Crown::None, "None"), (character::Crown::Crown, "Crown"), (character::Crown::Mask, "Mask"), (character::Crown::Royal, "Royal"), (character::Crown::Raven, "Raven")] {
                ui.selectable_value(&mut c.outfit.crown, s, name);
            }
        });
        ui.end_row();
        share(ui, "Torn", &mut c.outfit.torn);
    });
    group(ui, "Armour", true, &mut |ui| {
        ui.label("How much");
        ui.horizontal(|ui| {
            for (a, name) in [(Amount::None, "None"), (Amount::Light, "Light"), (Amount::Full, "Full")] {
                ui.selectable_value(&mut c.armour.amount, a, name);
            }
        });
        ui.end_row();
        ui.label("Style");
        ui.horizontal(|ui| {
            for s in [character::Style::Thorn, character::Style::Knight, character::Style::Ranger] {
                ui.selectable_value(&mut c.armour.style, s, format!("{s:?}"));
            }
        });
        ui.end_row();
        color(ui, "Metal", &mut c.armour.metal);
        maybe(ui, "Inlay", &mut c.armour.accent, c.outfit.accent);
    });
    if c != old {
        ui.data_mut(|d| d.insert_temp(at, c.clone()));
    }
    let busy = ui.ctx().input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
    if !busy && ui.data_mut(|d| d.get_temp::<Character>(at)).is_some() {
        ui.data_mut(|d| d.remove_temp::<Character>(at));
        if let Err(e) = doc.set_character(full, &c) {
            ui.label(e);
        }
    }
    ui.separator();
}

fn element(ui: &mut egui::Ui, id: &str, value: &mut String, names: &[String]) {
    egui::ComboBox::from_id_salt(id).selected_text(value.clone()).show_ui(ui, |ui| {
        for n in names {
            ui.selectable_value(value, n.clone(), n);
        }
    });
}

/// Choose one of the project's scripts, or none.
fn script_choice(ui: &mut egui::Ui, id: &str, value: &mut Option<String>, doc: &Doc) {
    egui::ComboBox::from_id_salt(id).selected_text(value.as_deref().unwrap_or("None")).show_ui(ui, |ui| {
        ui.selectable_value(value, None, "None");
        for f in doc.script_files() {
            ui.selectable_value(value, Some(f.clone()), f);
        }
    });
}

fn player_settings(ui: &mut egui::Ui, doc: &mut Doc) {
    ui.label(RichText::new("Player").heading().color(INK));
    let (mut p, mut scripts) = (doc.scene.player.clone(), doc.scene.scripts.clone());
    egui::Grid::new("player").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Camera");
        egui::ComboBox::from_id_salt("kind").selected_text(p.kind.label()).show_ui(ui, |ui| {
            for k in PlayerKind::ALL {
                ui.selectable_value(&mut p.kind, k, k.label());
            }
        });
        ui.end_row();
        let mut number = |name: &str, v: &mut f32, low: f32, high: f32, unit: &str| {
            ui.label(name);
            ui.add(egui::DragValue::new(v).speed(0.05).range(low..=high).suffix(unit));
            ui.end_row();
        };
        if p.kind != PlayerKind::None {
            number("Walks", &mut p.walk_speed, 0.0, 200.0, " m/s");
            number("Runs", &mut p.run_speed, 0.0, 200.0, " m/s");
            number("Jumps", &mut p.jump_height, 0.0, 100.0, " m");
            let mut jumps = p.jumps as f32;
            number("Jumps in a row", &mut jumps, 0.0, 100.0, "");
            p.jumps = jumps.round() as u32;
            number("Steers in the air", &mut p.air_control, 0.0, 1.0, "");
            number("Camera motion", &mut p.camera_motion, 0.0, 2.0, "");
            number("Height", &mut p.height, 0.2, 20.0, " m");
        }
        if !matches!(p.kind, PlayerKind::None | PlayerKind::FirstPerson) {
            number("Distance", &mut p.camera_distance, 0.5, 500.0, " m");
        }
        if p.kind == PlayerKind::TopDown {
            number("Tilt", &mut p.camera_tilt, 10.0, 90.0, "°");
        }
        number("Field of view", &mut p.fov, 10.0, 130.0, "°");
        ui.label("Game script").on_hover_text("Runs for the whole scene. Scripts are files in the scripts folder");
        let mut first = scripts.first().cloned();
        let old = first.clone();
        script_choice(ui, "game script", &mut first, doc);
        if first != old {
            scripts.splice(..scripts.len().min(1), first);
        }
        ui.end_row();
    });
    if p != doc.scene.player || scripts != doc.scene.scripts {
        doc.edit_rules(p, scripts);
    }
    ui.separator();
}

fn discord_settings(ui: &mut egui::Ui, doc: &mut Doc) {
    egui::CollapsingHeader::new("Discord").show(ui, |ui| {
        let id = egui::Id::unique("discord draft");
        let mut d = ui.data(|m| m.get_temp(id)).unwrap_or_else(|| doc.discord.clone());
        let mut done = false;
        egui::Grid::new("discord").num_columns(2).show(ui, |ui| {
            let mut text = |ui: &mut egui::Ui, name: &str, about: &str, value: &mut String| {
                ui.label(name).on_hover_text(about);
                done |= ui.add(egui::TextEdit::singleline(value).desired_width(150.0)).lost_focus();
                ui.end_row();
            };
            text(ui, "Application id", "The long number of your game's application on discord.com/developers/applications", &mut d.application_id);
            text(ui, "Picture", "The name of a picture you uploaded there, under Rich Presence, Art Assets", &mut d.image);
            text(ui, "Picture text", "Shown when pointing at the picture", &mut d.image_text);
        });
        done |= ui.checkbox(&mut d.start_from_invites, "Invites can start the game")
            .on_hover_text("Tells Windows about this game the next time it is played, for your user only").changed();
        let checked = d.clone().checked();
        if let Err(e) = &checked {
            ui.label(RichText::new(e).small());
        }
        if done && d != doc.discord
            && let Ok(new) = checked
            && new.save(&doc.root).is_ok()
        {
            doc.discord = new;
        }
        ui.data_mut(|m| if d == doc.discord { m.remove::<crate::discord::Settings>(id); } else { m.insert_temp(id, d); });
        ui.label(RichText::new("Friends see the game while you play it in this window. Scripts decide what it says.").small());
    });
}

fn sound_settings(ui: &mut egui::Ui, doc: &mut Doc) {
    egui::CollapsingHeader::new("Sound").show(ui, |ui| {
        let mut s = doc.scene.sound.clone();
        egui::Grid::new("sound").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Volume").on_hover_text("Of everything together");
            ui.add(egui::Slider::new(&mut s.volume, 0.0..=2.0));
            ui.end_row();
            ui.label("Music").on_hover_text("A piece from the studio, or a sound file of the project");
            egui::ComboBox::from_id_salt("music").width(150.0).selected_text(&s.music).show_ui(ui, |ui| {
                let folder = doc.sounds();
                let files = crate::audio::files(&folder).into_iter().map(|f| f.0);
                for name in std::iter::once("none".to_string()).chain(crate::studio::names(&folder)).chain(files) {
                    ui.selectable_value(&mut s.music, name.clone(), name);
                }
            });
            ui.end_row();
            ui.label("Music volume");
            ui.add(egui::Slider::new(&mut s.music_volume, 0.0..=2.0));
            ui.end_row();
            ui.label("Around").on_hover_text("What can always be heard. Auto fits the weather");
            egui::ComboBox::from_id_salt("ambience").width(150.0).selected_text(&s.ambience).show_ui(ui, |ui| {
                let endless = crate::sound::SOUNDS.iter().filter(|x| x.endless).map(|x| x.name);
                for name in ["auto", "none"].into_iter().chain(endless) {
                    ui.selectable_value(&mut s.ambience, name.to_string(), name);
                }
            });
            ui.end_row();
            ui.label("Steps and jumps");
            ui.checkbox(&mut s.movement, "");
            ui.end_row();
            ui.label("Falling objects");
            ui.checkbox(&mut s.impacts, "");
            ui.end_row();
        });
        if s != doc.scene.sound {
            doc.edit_sound(s);
        }
    });
}

fn room_settings(ui: &mut egui::Ui, doc: &mut Doc) {
    player_settings(ui, doc);
    sound_settings(ui, doc);
    discord_settings(ui, doc);
    ui.label(RichText::new("Graphics style").heading().color(INK));
    let mut e = doc.scene.environment.clone();
    let styles = doc.graphics_styles();
    let now = styles.iter().find(|s| doc.graphics_style(&s.0).is_ok_and(|x| x == e));
    egui::ComboBox::from_id_salt("graphics style").width(220.0).selected_text(now.map_or("My own", |s| &s.0)).show_ui(ui, |ui| {
        for (name, about) in &styles {
            if ui.selectable_label(now.is_some_and(|n| n.0 == *name), name).on_hover_text(about).clicked()
                && let Ok(chosen) = doc.graphics_style(name)
            {
                e = chosen;
            }
        }
    });
    let mut group = "";
    let mut settings = e.all();
    while let Some(first) = settings.first().map(|s| s.group) {
        let rest = settings.split_off(settings.iter().position(|s| s.group != first).unwrap_or(settings.len()));
        let mut title = first.to_string();
        title[..1].make_ascii_uppercase();
        egui::CollapsingHeader::new(title).id_salt(first).default_open(group.is_empty()).show(ui, |ui| {
            egui::Grid::new(first).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                for s in settings {
                    let mut name = s.name.replace('_', " ");
                    name[..1].make_ascii_uppercase();
                    ui.label(name).on_hover_text(s.about);
                    match s.knob {
                        Knob::Number(v, (low, high)) => {
                            ui.add(egui::Slider::new(v, low..=high));
                        }
                        Knob::Colour(c) => {
                            ui.color_edit_button_srgb(&mut c.0);
                        }
                        Knob::Switch(b) => {
                            ui.checkbox(b, "");
                        }
                        Knob::Curve(t) => {
                            egui::ComboBox::from_id_salt("tone").selected_text(t.label()).show_ui(ui, |ui| {
                                for x in Tone::ALL {
                                    ui.selectable_value(t, x, x.label());
                                }
                            });
                        }
                    }
                    ui.end_row();
                }
            });
        });
        group = first;
        settings = rest;
    }
    if e != doc.scene.environment {
        doc.edit_environment(e);
    }
    ui.separator();
    ui.label("Click an object in the room or in the list to change it.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lens() -> Lens {
        let mut e = Editor::new();
        e.eye = Vec3::new(2.0, 3.0, 6.0);
        e.look_at(Vec3::new(0.0, 1.0, 0.0));
        Lens { view: e.view(), rect: Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)) }
    }

    /// Runs the whole editor with made-up mouse and key input, without a window.
    struct Desk {
        ctx: egui::Context,
        editor: Editor,
        doc: Doc,
        time: f64,
    }

    impl Desk {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("railshot-editor-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let ctx = egui::Context::default();
            dress(&ctx);
            let mut d = Self { ctx, editor: Editor::new(), doc: Doc::open(&root, None).unwrap(), time: 0.0 };
            d.editor.eye = Vec3::new(-1.2, 2.2, 4.6);
            d.editor.look_at(Vec3::new(2.8, 0.7, 0.6));
            d.frame(vec![]);
            d.frame(vec![]);
            d
        }
        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 1.0 / 60.0;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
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
                note: None,
            };
            let (editor, doc) = (&mut self.editor, &mut self.doc);
            let mut out = self.ctx.run_ui(raw, |ui| drop(editor.show(ui, doc, &facts)));
            out.textures_delta.clear();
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
            Lens { view: self.editor.view(), rect: Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)) }
        }
    }
    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.doc.root);
        }
    }

    #[test]
    fn select_move_undo_and_delete_with_the_mouse() {
        let mut d = Desk::new("mouse");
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
            let to = slide(Handle::Axis(i), at, &l.ray(l.point(goal).unwrap())).unwrap();
            assert!((to - goal).length() < 1e-2, "axis {i}: {to:?}");
        }
        let goal = Vec3::new(1.2, 1.0, -0.7);
        let to = slide(Handle::Plane(1), at, &l.ray(l.point(goal).unwrap())).unwrap();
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
    fn characters_change_in_the_panel() {
        let mut d = Desk::new("character");
        d.doc.make_character("rin", &serde_json::json!({ "hair": { "color": "#d8c8a0" } }), None).unwrap();
        d.editor.add_model(&mut d.doc, "character/rin".into(), &mut vec![]);
        d.doc.commit();
        let id = d.doc.selected.unwrap();
        d.frame(vec![]);
        let old = d.doc.character("character/rin").unwrap();
        let mut c = old.clone();
        (c.height, c.hair.tips) = (1.4, Some(Rgb::hex(0xff0000)));
        // As the panel leaves it when a slider is let go.
        let at = egui::Id::unique(("character", "character/rin", d.doc.assets_revision));
        d.ctx.data_mut(|m| m.insert_temp(at, c.clone()));
        let foot = |o: &Object| o.position[1] - o.size[1] * 0.5;
        let before = d.doc.scene.get(id).unwrap().clone();
        d.frame(vec![]);
        d.frame(vec![]);
        assert_eq!(d.doc.character("character/rin").unwrap(), c);
        let after = d.doc.scene.get(id).unwrap();
        assert!(after.size[1] < before.size[1] * 0.81 && (foot(after) - foot(&before)).abs() < 0.001, "{:?} {:?}", before.size, after.size);
        // A colour that isn't chosen any more follows its usual one again.
        d.doc.set_character("character/rin", &old).unwrap();
        assert_eq!(d.doc.character("character/rin").unwrap(), old);
        // Another one that begins as a copy.
        d.doc.make_character("twin", &serde_json::json!({ "height": 1.5 }), Some("rin")).unwrap();
        assert_eq!(d.doc.character("character/twin").unwrap(), Character { height: 1.5, ..old });
        assert!(d.doc.make_character("third", &serde_json::Value::Null, Some("nobody")).is_err());
    }

    #[test]
    fn dropped_files_become_models_and_materials() {
        let mut d = Desk::new("import");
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

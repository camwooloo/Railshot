//! The page for characters: one of them on a stage, and everything about their body, face, hair and clothes.

use super::stage::{OPEN, Shot, WHOLE};
use super::widgets::{self as w, Kind, Palette, icon, look, spoken};
use super::{Action, Editor, Facts};
use crate::assets::Model;
use crate::character::{self, Amount, Character, Crown, Cut, HairStyle, Maybe, PREFIX, Stance};
use crate::clothes;
use crate::doc::Doc;
use crate::kit::hero::{self, Hero};
use crate::scene::Rgb;
use crate::tailor;
use egui::{Align2, Key, Rect, ScrollArea, Sense, Stroke, Ui, Vec2, pos2, vec2};
use railshot_front::home::Desk;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    Body,
    Face,
    Eyes,
    Hair,
    Clothes,
    Armour,
    Parts,
    Colours,
}
const TABS: [(Tab, &str, &str, Shot); 6] = [
    (Tab::Body, "Body", icon::BODY, OPEN),
    (Tab::Face, "Face", icon::SMILE, Shot { at: 0.885, tall: 0.34 }),
    (Tab::Eyes, "Eyes", icon::EYE, Shot { at: 0.895, tall: 0.2 }),
    (Tab::Hair, "Hair", icon::HAIR, Shot { at: 0.85, tall: 0.5 }),
    (Tab::Clothes, "Clothes", icon::SHIRT, Shot { at: 0.56, tall: 1.0 }),
    (Tab::Armour, "Armour", icon::SHIELD, Shot { at: 0.6, tall: 0.9 }),
];

/// A painted hero has a body, parts of several heroes, and colours.
const HERO_TABS: [(Tab, &str, &str, Shot); 3] = [(Tab::Parts, "Parts", icon::SHIRT, OPEN), (Tab::Body, "Build", icon::BODY, OPEN), (Tab::Colours, "Colours", icon::BRUSH, OPEN)];
fn tabs(k: character::Kind) -> &'static [(Tab, &'static str, &'static str, Shot)] {
    if k == character::Kind::Hero { &HERO_TABS } else { &TABS }
}

/// For a portrait on a card.
const PORTRAIT: Shot = Shot { at: 0.895, tall: 0.42 };

type Made = Result<Model, String>;
type Painted = std::collections::BTreeMap<String, Rgb>;

pub struct Page {
    /// The full name of the open one.
    open: String,
    /// Its settings as they are being changed.
    now: Character,
    /// What its file has.
    kept: Character,
    /// Steps back and forward.
    back: Vec<Character>,
    forth: Vec<Character>,
    /// A model that is being made on another thread, and the settings it has.
    making: Option<(Character, Receiver<Made>)>,
    tab: Tab,
    name: String,
    /// The settings of all, for the little pictures of those without a portrait.
    known: HashMap<String, Character>,
    /// Time since it last changed, for the portrait.
    rested: f64,
    photo: bool,
    /// Stand on the stage again with the camera where it belongs.
    fresh: bool,
    /// Choose whom a new character begins as.
    meeting: bool,
    /// The project's own clothes. Read again when somebody else is opened, and when new ones were made.
    wardrobe: Option<Vec<(String, clothes::Info)>>,
    /// The sewn clothes there are, as their patterns.
    garments: Option<Vec<(String, tailor::Garment)>>,
    /// The heroes that parts can be taken from, each with its colours. Read again together with the clothes.
    heroes: Option<Vec<(String, Painted)>>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            open: String::new(),
            now: Character::default(),
            kept: Character::default(),
            back: vec![],
            forth: vec![],
            making: None,
            tab: Tab::Body,
            name: String::new(),
            known: HashMap::new(),
            rested: 0.0,
            photo: false,
            fresh: true,
            meeting: false,
            wardrobe: None,
            garments: None,
            heroes: None,
        }
    }
}

impl Page {
    /// Show one of the ways of drawing with one of its tabs, for tests.
    #[cfg(test)]
    pub fn turn_to(&mut self, n: usize) {
        self.now.look = character::KINDS[n % character::KINDS.len()].0;
        let tabs = tabs(self.now.look);
        self.tab = tabs[n / character::KINDS.len() % tabs.len()].0;
    }
    pub fn choose(&mut self, full: String) {
        let known = std::mem::take(&mut self.known);
        *self = Self { open: full, known, tab: self.tab, ..Default::default() };
    }
}

/// Colours that suit, to press instead of searching for them.
const SKINS: [u32; 8] = [0xfbe2d4, 0xf7d3bd, 0xeebf9f, 0xd9a27c, 0xb97d57, 0x93603f, 0x6e452d, 0x4b2e20];
const HAIRS: [u32; 10] = [0xc4c2d0, 0xf0e4d2, 0xe2b96a, 0xb5743c, 0x6b4029, 0x2a2226, 0x8c2f2c, 0xd76f86, 0x5d78b8, 0x6fa79a];
const EYES: [u32; 8] = [0xe07a1e, 0xd9a92f, 0x6aa84f, 0x3f9fb0, 0x3d6fd0, 0x8a5fd0, 0xc93a4b, 0x8c8f99];
const CLOTHES: [u32; 10] = [0x34323e, 0x1f2a44, 0x4a3b5c, 0x5b2530, 0x7a4a2c, 0x3d5240, 0x6d7480, 0xded5c8, 0xa3262c, 0xd2913f];
const METALS: [u32; 7] = [0x686672, 0xb9bcc6, 0x3a3a42, 0xb98d50, 0xd7b26a, 0x8a5a44, 0x59707a];

fn swatches(ui: &mut Ui, c: &Palette, name: &str, v: &mut Rgb, all: &[u32]) {
    w::color(ui, c, name, "", v);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let step = ((r.width() - 8.0) / all.len() as f32).min(34.0);
    for (i, x) in all.iter().enumerate() {
        let (x, at) = (Rgb::hex(*x), pos2(r.left() + 16.0 + i as f32 * step, r.center().y));
        let a = look::tap(ui, &format!("{name} {i}"), Rect::from_center_size(at, Vec2::splat(26.0)));
        let p = ui.painter();
        p.circle(at, 10.0 + 1.5 * look::lit(ui, &a), w::paint(x), Stroke::new(1.0, c.ink.gamma_multiply(0.2)));
        if *v == x {
            p.circle_stroke(at, 13.0, Stroke::new(2.0, look::ORANGE));
        }
        if a.clicked() {
            *v = x;
        }
    }
}

impl Editor {
    pub(super) fn characters_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, _: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        let all: Vec<String> = doc.model_files().into_iter().filter(|m| m.starts_with(PREFIX)).collect();
        if !all.contains(&self.characters.open) {
            match all.first() {
                Some(first) => self.characters.choose(first.clone()),
                None => return self.newcomers(ui, body, doc, true, actions),
            }
        }
        if self.characters.meeting {
            return self.newcomers(ui, body, doc, false, actions);
        }
        if self.characters.fresh {
            let p = &mut self.characters;
            match doc.character(&p.open) {
                Ok(x) => (p.now, p.kept) = (x.clone(), x),
                Err(e) => actions.push(Action::Note(e)),
            }
            p.name = p.open[PREFIX.len()..].into();
            (p.fresh, p.rested) = (false, self.time);
            if let Err(e) = self.stage.show(doc, &self.characters.open.clone(), c.dark) {
                actions.push(Action::Note(e));
            }
            self.aim();
            self.stage.face_front();
            self.stage.jump();
        }
        self.keep_up(ui, doc, actions);
        let open = self.characters.open.clone();
        // A block may have stood here in the meantime.
        let back = !self.stage.model().starts_with(PREFIX);
        if let Err(e) = self.stage.show(doc, &open, c.dark) {
            actions.push(Action::Note(e));
        }
        if back {
            self.aim();
            self.stage.face_front();
            self.stage.jump();
        }
        // The middle of what the two panels leave free.
        self.stage.beside = (226.0 - 344.0) * 0.5 / body.height();

        let left = Rect::from_min_max(body.min + Vec2::splat(14.0), pos2(body.left() + 226.0, body.bottom() - 14.0));
        let right = Rect::from_min_max(pos2(body.right() - 344.0, body.top() + 14.0), body.max - Vec2::splat(14.0));
        self.turntable(ui, body);
        self.cast(ui, left, doc, &all, actions);
        let middle = Rect::from_min_max(pos2(left.right() + 14.0, body.top() + 14.0), pos2(right.left() - 14.0, body.bottom() - 14.0));
        self.moves(ui, middle, doc);
        self.person(ui, right, doc);
        self.character_head(ui, head, doc, actions);

        // Once somebody looks as they should, their card gets a portrait.
        let p = &mut self.characters;
        let ready = p.making.is_none() && p.now == p.kept && self.stage.rests() && self.time - p.rested > 1.0;
        if ready && !p.photo {
            p.photo = true;
            actions.push(Action::Portrait(open));
        }
    }

    fn aim(&mut self) {
        let shot = tabs(self.characters.now.look).iter().find(|t| t.0 == self.characters.tab).map_or(OPEN, |t| t.3);
        self.stage.aim(if shot == OPEN { shot } else { self.lower(shot) });
    }
    fn lower(&self, shot: Shot) -> Shot {
        let c = &self.characters.now;
        // The head of somebody small is large, and sits lower. Above those in 3D there is room for crowns and horns.
        let low = (c.head - 0.5) * 0.05 + match c.look {
            character::Kind::Solid => shot.at * 0.1,
            character::Kind::Hero => shot.at * 0.13,
            character::Kind::Flat => 0.0,
        };
        Shot { at: shot.at - low, ..shot }
    }

    /// The camera for the portrait, whatever the person is looking at.
    pub fn portrait_view(&self) -> crate::render::View {
        self.stage.still(if self.desk() == Some(Desk::Characters) { self.lower(PORTRAIT) } else { WHOLE })
    }

    /// Make the model anew on another thread while settings change, and write the file when the person lets go.
    fn keep_up(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let busy = ui.ctx().input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        let p = &mut self.characters;
        if let Some((with, made)) = &p.making {
            ui.ctx().request_repaint();
            if let Ok(made) = made.try_recv() {
                match made {
                    Ok(model) => doc.show_character(&p.open, model),
                    Err(e) => {
                        actions.push(Action::Note(e));
                        p.now = p.kept.clone();
                    }
                }
                if p.now == *with && !busy {
                    p.rested = self.time;
                }
                let with = with.clone();
                p.making = None;
                p.known.insert(p.open.clone(), with);
            }
        }
        let shown = p.known.get(&p.open).cloned().unwrap_or_else(|| p.kept.clone());
        if p.making.is_none() && shown != p.now {
            let (send, made) = channel();
            let (now, ctx, home) = (p.now.clone(), ui.ctx().clone(), doc.root.clone());
            p.making = Some((now.clone(), made));
            std::thread::spawn(move || {
                let _ = send.send(now.make_in(&home));
                ctx.request_repaint();
            });
        }
        if !busy && p.now != p.kept {
            match doc.keep_character(&p.open, &p.now) {
                Ok(()) => {
                    p.back.push(std::mem::replace(&mut p.kept, p.now.clone()));
                    p.forth.clear();
                    (p.photo, p.rested) = (false, self.time);
                }
                Err(e) => {
                    actions.push(Action::Note(e));
                    p.now = p.kept.clone();
                }
            }
        }
    }

    /// Choose whom to begin as. `first` when nobody lives here yet.
    fn newcomers(&mut self, ui: &mut Ui, body: Rect, doc: &mut Doc, first: bool, actions: &mut Vec<Action>) {
        let c = self.colours;
        let p = w::float(ui, &c, body.shrink(14.0), 30.0);
        let all: Vec<Option<&str>> = character::CAST.iter().map(|x| Some(x.0)).chain([None]).collect();
        // As large as fits in two rows.
        let gap = 16.0;
        let across = all.len().div_ceil(2);
        let side = ((body.width() - 120.0) / across as f32 - gap).min((body.height() - 210.0) * 0.5 - gap - 24.0).clamp(60.0, 230.0);
        let (wide, high) = (across as f32 * (side + gap) - gap, 2.0 * (side + 24.0) + gap);
        let from = pos2(body.center().x - wide * 0.5, body.center().y - high * 0.5 + 32.0);
        look::text(&p, pos2(body.center().x, from.y - 66.0), Align2::CENTER_CENTER, if first { "Nobody lives here yet. Who comes first?" } else { "Who is coming?" }, 24.0, 600.0, c.ink);
        look::text(&p, pos2(body.center().x, from.y - 34.0), Align2::CENTER_CENTER, "Every face, colour and piece of clothing can be changed afterwards.", 14.0, 450.0, c.muted);
        let mut chosen = None;
        for (i, who) in all.iter().enumerate() {
            let q = Rect::from_min_size(from + vec2((i % across) as f32 * (side + gap), (i / across) as f32 * (side + 24.0 + gap)), vec2(side, side + 24.0));
            let picture = self.picture_of(ui, doc, &format!("{}{}", super::pictures::CAST, who.unwrap_or("plain")));
            let a = w::card(ui, &c, q, &who.map_or("Painted".into(), spoken), picture, icon::PLUS, false, Sense::click());
            let about = who.and_then(|n| character::CAST.iter().find(|x| x.0 == n)).and_then(|x| Character::read(x.1).ok()).map_or("In the painted look, in a jacket and torn skirts".into(), |x| x.about);
            if a.on_hover_text(about).clicked() {
                chosen = Some(*who);
            }
        }
        if !first && w::tool(ui, &c, pos2(body.right() - 44.0, body.top() + 44.0), "Back", "Esc", icon::CLOSE, false) | ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.characters.meeting = false;
        }
        if let Some(who) = chosen && let Err(e) = self.new_character(doc, who) {
            actions.push(Action::Note(e));
        }
    }
    /// Choose whom a new character begins as.
    pub fn meet(&mut self) {
        self.characters.meeting = true;
    }
    /// Look for new clothes of the project.
    pub fn forget_clothes(&mut self) {
        (self.characters.wardrobe, self.characters.garments, self.characters.heroes) = (None, None, None);
    }

    /// Everyone in this project.
    fn cast(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, all: &[String], actions: &mut Vec<Action>) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        look::text(&p, r.min + vec2(18.0, 28.0), Align2::LEFT_CENTER, "Everyone", 17.0, 600.0, c.ink);
        if w::tool(ui, &c, pos2(r.right() - 28.0, r.top() + 28.0), "A new character", "", icon::PLUS, false) {
            self.characters.meeting = true;
        }
        if w::tool(ui, &c, pos2(r.right() - 64.0, r.top() + 28.0), "Another one like this", "", icon::COPY, false) {
            let from = self.characters.open.clone();
            let base = from[PREFIX.len()..].to_string();
            if let Some(name) = (2..).map(|n| format!("{base}-{n}")).find(|n| !all.contains(&format!("{PREFIX}{n}"))) {
                match doc.make_character(&name, &serde_json::Value::Null, Some(&base)) {
                    Ok(_) => self.characters.choose(format!("{PREFIX}{name}")),
                    Err(e) => actions.push(Action::Note(e)),
                }
            }
        }
        let place = Rect::from_min_max(r.min + vec2(12.0, 54.0), r.max - vec2(8.0, 12.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical().id_salt("cast").auto_shrink(false).show(ui, |ui| {
                let side = (ui.available_width() - 18.0) * 0.5;
                let step = vec2(side + 10.0, side + 32.0);
                let (whole, _) = ui.allocate_exact_size(vec2(side * 2.0 + 10.0, (all.len() as f32 / 2.0).ceil() * step.y), Sense::hover());
                for (i, full) in all.iter().enumerate() {
                    let q = Rect::from_min_size(whole.min + vec2((i % 2) as f32 * step.x, (i / 2) as f32 * step.y), vec2(side, side + 24.0));
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let picture = self.picture_of(ui, doc, full);
                    let none = picture.is_none();
                    let a = w::card(ui, &c, q, &spoken(full), picture, "", self.characters.open == *full, Sense::click());
                    if none {
                        let known = self.characters.known.entry(full.clone()).or_insert_with(|| doc.character(full).unwrap_or_default());
                        avatar(ui, Rect::from_min_size(q.min, Vec2::splat(side)), known);
                    }
                    if a.clicked() && self.characters.open != *full {
                        self.characters.choose(full.clone());
                    }
                }
            });
        });
    }

    /// What they can do, and the faces they can make.
    fn moves(&mut self, ui: &mut Ui, r: Rect, doc: &Doc) {
        let c = self.colours;
        let Some(m) = doc.library.find(&self.characters.open).map(|i| &doc.library.models[i].1) else { return };
        let clips: Vec<String> = m.rig.iter().flat_map(|r| r.names()).map(String::from).collect();
        let faces = m.faces();
        let tall = 52.0;
        let row = |ui: &mut Ui, n: f32, title: &str, path: &str, all: &[(String, bool)]| -> Option<usize> {
            let q = Rect::from_min_size(pos2(r.left(), r.bottom() - tall - n * (tall + 8.0)), vec2(r.width(), tall));
            let p = w::float(ui, &c, q, 26.0);
            look::icon(&p, path, pos2(q.left() + 26.0, q.center().y), 19.0, 1.9, look::ORANGE);
            look::text(&p, pos2(q.left() + 42.0, q.center().y), Align2::LEFT_CENTER, title, 14.0, 600.0, c.ink);
            let mut pressed = None;
            let place = Rect::from_min_max(pos2(q.left() + 98.0, q.top() + 12.0), q.max - vec2(14.0, 8.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
                if ui.rect_contains_pointer(q) {
                    ui.input_mut(|i| {
                        if i.smooth_scroll_delta.x == 0.0 {
                            i.smooth_scroll_delta = vec2(i.smooth_scroll_delta.y, 0.0);
                        }
                    });
                }
                ScrollArea::horizontal().id_salt(title).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for (i, (name, on)) in all.iter().enumerate() {
                            if super::scene::chip(ui, &c, name, *on) {
                                pressed = Some(i);
                            }
                        }
                    });
                });
            });
            pressed
        };
        let list: Vec<(String, bool)> = clips.iter().map(|n| (spoken(n), self.stage.clip.as_deref() == Some(n))).collect();
        if let Some(i) = row(ui, 0.0, "Moves", icon::PLAY, &list) {
            self.stage.clip = (!list[i].1).then(|| clips[i].clone());
        }
        if !faces.is_empty() {
            let list: Vec<(String, bool)> = faces.iter().enumerate().map(|(i, n)| (spoken(n), self.stage.face == Some(i as u8))).collect();
            if let Some(i) = row(ui, 1.0, "Faces", icon::SMILE, &list) {
                self.stage.face = (!list[i].1).then_some(i as u8);
            }
        }
        // Where the light comes from.
        let at = pos2(r.right() - 34.0, r.top() + 34.0);
        let q = Rect::from_center_size(at, Vec2::splat(64.0));
        let a = ui.interact(q, ui.scope_id().with("light"), Sense::click_and_drag());
        let p = ui.painter();
        look::shadow(p, &c, q, 32.0, 8, 26, 0.16);
        p.circle_filled(at, 32.0, c.panel);
        p.circle_stroke(at, 21.0, Stroke::new(1.5, c.dots));
        if let Some(m) = a.interact_pointer_pos().filter(|_| a.is_pointer_button_down_on()) {
            let d = m - at;
            let sun = d.x.atan2(d.y).to_degrees().round();
            if sun != self.stage.sun {
                self.stage.sun = sun;
                self.stage.build();
            }
        }
        let t = self.stage.sun.to_radians();
        look::icon(p, icon::SUN, at + vec2(t.sin(), t.cos()) * 21.0, 17.0, 2.0, look::ORANGE);
        a.on_hover_text("Pull the light around");
    }

    fn character_head(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        let y = r.center().y;
        let (a, q) = look::pill(ui, &c, pos2(r.right(), y - 23.0), true, 46.0, Kind::Hot, Some(icon::PLUS), "Add to scene");
        if a.clicked() {
            match self.add_model(doc, self.characters.open.clone(), None) {
                Ok(()) => {
                    self.next_desk = Some(Desk::Scene);
                    actions.push(Action::Note(format!("{} is in the scene", spoken(&self.characters.name))));
                }
                Err(e) => actions.push(Action::Note(e)),
            }
        }
        let q = Rect::from_min_max(pos2(q.left() - 142.0, y - 23.0), pos2(q.left() - 8.0, y + 23.0));
        ui.painter().rect_filled(q, look::round(23.0), c.panel);
        let at = |i: f32| pos2(q.left() + 25.0 + i * 42.0, y);
        let keys = !ui.ctx().egui_wants_keyboard_input();
        let hit = |m, k| keys && ui.ctx().input_mut(|i| i.consume_key(m, k));
        let p = &self.characters;
        let (can_back, can_forth) = (!p.back.is_empty(), !p.forth.is_empty());
        let back = w::tool_if(ui, &c, at(0.0), "Undo", "Ctrl Z", icon::UNDO, can_back) || hit(egui::Modifiers::COMMAND, Key::Z) && can_back;
        let forth = w::tool_if(ui, &c, at(1.0), "Redo", "Ctrl Y", icon::REDO, can_forth) || hit(egui::Modifiers::COMMAND, Key::Y) && can_forth;
        if back || forth {
            self.step_back(doc, back, actions);
        }
        if w::tool(ui, &c, at(2.0), "Surprise me", "", icon::DICE, false) {
            let p = &mut self.characters;
            p.now = chance(ui.input(|i| (i.time * 7919.0) as u32), &p.now);
        }
    }

    fn step_back(&mut self, doc: &mut Doc, back: bool, actions: &mut Vec<Action>) {
        let p = &mut self.characters;
        let (from, to) = if back { (&mut p.back, &mut p.forth) } else { (&mut p.forth, &mut p.back) };
        if let Some(x) = from.pop() {
            to.push(std::mem::replace(&mut p.kept, x.clone()));
            p.now = x;
            (p.photo, p.rested) = (false, self.time);
            if let Err(e) = doc.keep_character(&p.open, &p.now) {
                actions.push(Action::Note(e));
            }
        }
    }

    /// The settings at the right.
    fn person(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let y = r.top() + 32.0;
        let bare = Palette { fill: c.panel, ..c };
        let mut name = self.characters.name.clone();
        let a = w::field(ui, &bare, Rect::from_min_max(pos2(r.left() + 8.0, y - 20.0), pos2(r.right() - 164.0, y + 20.0)), &mut name, "Name", None);
        if a.changed() {
            self.characters.name = name.clone();
        }
        if a.lost_focus() && name != self.characters.open[PREFIX.len()..] {
            let old = self.characters.open.clone();
            match doc.rename_character(&old, &crate::surface::tidy_name(name.trim())) {
                Ok(full) => self.characters.choose(full),
                Err(e) => {
                    self.characters.name = old[PREFIX.len()..].into();
                    self.say(ui.ctx(), &e);
                }
            }
        }
        let mut kind = self.characters.now.look;
        for (i, (k, n)) in character::KINDS.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.right() - 156.0 + i as f32 * 48.0, y - 17.0), vec2(46.0, 34.0));
            let a = look::tap(ui, n, q);
            let on = kind == *k;
            ui.painter().rect_filled(q, look::round(17.0), if on { c.main } else { look::hover(&c, c.fill, look::lit(ui, &a)) });
            look::text(ui.painter(), q.center(), Align2::CENTER_CENTER, n, 13.5, 600.0, if on { c.on_main } else { c.ink });
            if a.on_hover_text(match k {
                character::Kind::Solid => "An anime character for games in space",
                character::Kind::Flat => "Drawn in layers, for 2D games",
                character::Kind::Hero => "A painted hero for brawlers and lane games, mixed from the parts of several",
            }).clicked() {
                kind = *k;
            }
        }
        self.characters.now.look = kind;
        let tabs = tabs(kind);
        if !tabs.iter().any(|t| t.0 == self.characters.tab) {
            self.characters.tab = tabs[0].0;
            self.aim();
        }

        let step = (r.width() - 24.0) / tabs.len() as f32;
        for (i, (tab, name, path, _)) in tabs.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + 12.0 + i as f32 * step, r.top() + 62.0), vec2(step - 4.0, 54.0));
            let a = look::tap(ui, name, q);
            let t = ui.ctx().animate_bool_with_time(a.id.with("on"), self.characters.tab == *tab, 0.14);
            let p = ui.painter();
            p.rect_filled(q, look::round(14.0), look::mix(look::hover(&c, c.fill, look::lit(ui, &a)), c.main, t));
            look::icon(p, path, pos2(q.center().x, q.top() + 19.0), 19.0, 1.8, look::mix(c.ink, c.main_icon, t));
            look::text(p, pos2(q.center().x, q.bottom() - 12.0), Align2::CENTER_CENTER, name, 11.0, 550.0, look::mix(c.muted, c.on_main, t));
            look::focus(p, &a, q, 14.0);
            if a.clicked() {
                self.characters.tab = *tab;
                self.aim();
                self.stage.face_front();
            }
        }
        let place = Rect::from_min_max(pos2(r.left() + 12.0, r.top() + 126.0), r.max - Vec2::splat(10.0));
        let tab = self.characters.tab;
        let page = &mut self.characters;
        let own = page.wardrobe.get_or_insert_with(|| clothes::names(&doc.root).into_iter().filter_map(|n| Some((clothes::info(&doc.root, &n).ok()?, n))).map(|(i, n)| (n, i)).collect());
        let garments = page.garments.get_or_insert_with(|| tailor::names(&doc.root).into_iter().filter_map(|n| Some((n.clone(), tailor::open(&doc.root, &n).ok()?))).collect());
        let heroes = page.heroes.get_or_insert_with(|| hero::names(&doc.root).into_iter().map(|n| (n.clone(), hero::palette(&n, &doc.root))).collect());
        let x = &mut page.now;
        w::column(ui, &format!("person {tab:?}"), place, |ui| match tab {
            Tab::Body if kind == character::Kind::Hero => build(ui, &c, x),
            Tab::Parts => parts(ui, &c, &mut x.hero, heroes),
            Tab::Colours => colours(ui, &c, &mut x.hero, heroes),
            Tab::Body => body(ui, &c, x),
            Tab::Face => face(ui, &c, x),
            Tab::Eyes => eyes(ui, &c, x),
            Tab::Hair => hair(ui, &c, x),
            Tab::Clothes => {
                let sewn = sewing(ui, &c, x, garments);
                if !sewn {
                    dressed(ui, &c, x);
                    wardrobe(ui, &c, x, own);
                }
            }
            Tab::Armour => armour(ui, &c, x),
        });
    }
}

/// Whose parts a hero wears.
fn parts(ui: &mut Ui, c: &Palette, h: &mut Hero, all: &[(String, Painted)]) {
    let names: Vec<String> = all.iter().map(|a| spoken(&a.0)).collect();
    let heroes: Vec<(&str, &str)> = all.iter().zip(&names).map(|(a, n)| (a.0.as_str(), n.as_str())).collect();
    let bare: Vec<(&str, &str)> = [("none", "Nothing")].into_iter().chain(heroes.iter().copied()).collect();
    let was = h.name.clone();
    let mut body = was.as_str();
    if w::choice(ui, c, "Body and clothes", &mut body, &heroes) {
        h.name = body.into();
    }
    let usual = h.name.clone();
    for (name, v, all) in [("Head", &mut h.head, &heroes), ("Hat", &mut h.hat, &bare), ("On the back", &mut h.back, &bare), ("Moves and fights like", &mut h.moves, &heroes)] {
        let now = v.clone().unwrap_or_else(|| usual.clone());
        let mut one = now.as_str();
        if w::choice(ui, c, name, &mut one, all) {
            *v = (one != usual).then(|| one.into());
        }
    }
    w::about(ui, c, "What you don't choose yourself comes with the body. Under Build and Colours you make them your own.");
}
fn build(ui: &mut Ui, c: &Palette, x: &mut Character) {
    w::slider(ui, c, "Height", "", &mut x.height, (0.3, 3.0), " m", Some(1.9));
    let b = &mut x.hero.build;
    for (name, hint, v) in [
        ("Legs", "How long they are. The height stays", &mut b.legs),
        ("Arms", "How long they are", &mut b.arms),
        ("Shoulders", "From narrow to broad", &mut b.shoulders),
        ("Body", "From slim to stout", &mut b.bulk),
        ("Head", "", &mut b.head),
        ("Hands", "", &mut b.hands),
    ] {
        w::slider(ui, c, name, hint, v, (0.6, 1.6), "", Some(1.0));
    }
}
/// What the parts of the palette are for people, and whether they belong to the head.
const PAINTS: [(&str, &str, bool, &[u32]); 5] =
    [("main", "Coat", false, &CLOTHES), ("second", "Second cloth", false, &CLOTHES), ("scarf", "Scarf and hat", false, &CLOTHES), ("hair", "Hair", true, &HAIRS), ("skin", "Skin", true, &SKINS)];
const MORE_PAINTS: [(&str, &str, bool); 8] =
    [("trousers", "Trousers", false), ("leather", "Leather", false), ("boots", "Boots", false), ("lining", "Lining", false), ("brass", "Brass", false), ("iron", "Iron", false), ("eyes", "Eyes", true), ("flame", "Glow", false)];
fn colours(ui: &mut Ui, c: &Palette, h: &mut Hero, all: &[(String, Painted)]) {
    let of = |name: &str, key: &str| all.iter().find(|a| a.0 == name).and_then(|a| a.1.get(key)).copied().unwrap_or(Rgb::hex(0x808080));
    let (body, head) = (h.name.clone(), h.head.clone().unwrap_or_else(|| h.name.clone()));
    for (key, name, high, some) in PAINTS {
        let usual = of(if high { &head } else { &body }, key);
        let mut v = h.colors.get(key).copied().unwrap_or(usual);
        let old = v;
        swatches(ui, c, name, &mut v, some);
        if v != old {
            h.colors.insert(key.into(), v);
        }
    }
    for (key, name, high) in MORE_PAINTS {
        let mut v = h.colors.get(key).copied();
        if w::maybe(ui, c, name, "Another colour than it was painted in", &mut v, of(if high { &head } else { &body }, key)) {
            match v {
                Some(v) => h.colors.insert(key.into(), v),
                None => h.colors.remove(key),
            };
        }
    }
    if !h.colors.is_empty() && w::wide(ui, c, "As they were painted", Some(icon::UNDO), Kind::Plain) {
        h.colors.clear();
    }
}

fn share(ui: &mut Ui, c: &Palette, name: &str, hint: &str, v: &mut f32) {
    w::slider(ui, c, name, hint, v, (0.0, 1.0), "", Some(0.5));
}

fn body(ui: &mut Ui, c: &Palette, x: &mut Character) {
    w::slider(ui, c, "Height", "", &mut x.height, (0.3, 3.0), " m", Some(1.75));
    share(ui, c, "Build", "From slim to broad shoulders and a strong body", &mut x.build);
    share(ui, c, "Head", "Small as on a tall adult, or large as in drawn comedies", &mut x.head);
    swatches(ui, c, "Skin", &mut x.skin, &SKINS);
    w::choice(ui, c, "How they stand", &mut x.stance, &[(Stance::Relaxed, "Relaxed"), (Stance::Proud, "Proud"), (Stance::Wary, "Wary"), (Stance::Weary, "Weary"), (Stance::Graceful, "Graceful"), (Stance::Bold, "Bold"), (Stance::Casual, "Casual")]);
    w::slider(ui, c, "Drawn", "From painted with soft light to a flat drawing in bold ink", &mut x.drawn, (0.0, 1.0), "", Some(0.0));
}
fn face(ui: &mut Ui, c: &Palette, x: &mut Character) {
    use character::Mark;
    let f = &mut x.face;
    share(ui, c, "Width", "", &mut f.width);
    share(ui, c, "Length", "", &mut f.length);
    share(ui, c, "Jaw", "From slim to strong", &mut f.jaw);
    share(ui, c, "Chin", "From round to pointed", &mut f.chin);
    share(ui, c, "Nose", "", &mut f.nose);
    share(ui, c, "Mouth", "", &mut f.mouth);
    share(ui, c, "Brows", "From thin to thick", &mut f.brows);
    share(ui, c, "Mood", "From gentle to stern", &mut f.mood);
    w::slider(ui, c, "Age", "From a young adult to an old person", &mut f.age, (0.0, 1.0), "", Some(0.0));
    w::choice(ui, c, "Mark", &mut f.mark, &[(Mark::None, "None"), (Mark::Scar, "Scar"), (Mark::Freckles, "Freckles"), (Mark::Paint, "Paint"), (Mark::Mole, "Mole")]);
}
fn eyes(ui: &mut Ui, c: &Palette, x: &mut Character) {
    use character::EyeShape::*;
    let e = &mut x.eyes;
    swatches(ui, c, "Colour", &mut e.color, &EYES);
    w::choice(ui, c, "Shape", &mut e.shape, &[(Almond, "Almond"), (Round, "Round"), (Sharp, "Sharp"), (Soft, "Soft")]);
    share(ui, c, "Size", "", &mut e.size);
    share(ui, c, "Tilt", "How high the outer corners are", &mut e.tilt);
    share(ui, c, "Open", "", &mut e.open);
    share(ui, c, "Lashes", "", &mut e.lashes);
}
fn hair(ui: &mut Ui, c: &Palette, x: &mut Character) {
    use HairStyle::*;
    let h = &mut x.hair;
    w::choice(ui, c, "Style", &mut h.style, &[(Long, "Long"), (Ponytail, "Ponytail"), (Short, "Short"), (Bob, "Bob"), (Bun, "Bun"), (Braid, "Braid"), (Twin, "Twin tails"), (Wild, "Wild")]);
    swatches(ui, c, "Colour", &mut h.color, &HAIRS);
    w::maybe(ui, c, "Ends", "Another colour towards the ends", &mut h.tips, h.color);
    w::maybe(ui, c, "Lines", "The colour of the drawn lines", &mut h.lines, h.color);
    share(ui, c, "Length", "", &mut h.length);
    share(ui, c, "Fringe", "", &mut h.fringe);
    w::slider(ui, c, "Loose strands", "Thin ones that stick out by themselves", &mut h.loose, (0.0, 1.0), "", Some(0.0));
    w::switch(ui, c, "Curl on top", "One that stands up", &mut h.curl);
    w::switch(ui, c, "Feathered pin", "", &mut h.pin);
}
fn dressed(ui: &mut Ui, c: &Palette, x: &mut Character) {
    use character::{Top, Waist};
    let mut scarf = x.scarf();
    let o = &mut x.outfit;
    let mut gown = o.gown.is_some();
    w::switch(ui, c, "Gown", "A long dress of real cloth, in place of everything else", &mut gown);
    if gown != o.gown.is_some() {
        o.gown = gown.then(Default::default);
    }
    if let Some(g) = &mut o.gown {
        return gowned(ui, c, g);
    }
    w::choice(ui, c, "Top", &mut o.top, &[(Top::Jacket, "Jacket"), (Top::Wrap, "Wrap"), (Top::Breastplate, "Breastplate"), (Top::Shirt, "Shirt"), (Top::Tee, "T-shirt"), (Top::Vest, "Vest with pouches")]);
    if o.top == Top::Vest {
        w::maybe(ui, c, "Vest", "In the metal of the armour without one", &mut o.gear, x.armour.metal);
    }
    if o.top == Top::Jacket {
        w::slider(ui, c, "Length", "Of the jacket", &mut o.length, (0.0, 1.0), "", Some(0.4));
    }
    w::choice(ui, c, "Waist", &mut o.waist, &[(Waist::Corset, "Corset"), (Waist::Belt, "Belt"), (Waist::Sash, "Sash")]);
    w::choice(ui, c, "Below the belt", &mut o.cut, &[(Cut::Skirts, "Skirts"), (Cut::Coat, "Long coat"), (Cut::Robe, "Robe"), (Cut::Trousers, "Baggy trousers")]);
    if o.cut == Cut::Trousers {
        w::maybe(ui, c, "Shoes", "", &mut o.shoes, Rgb::hex(0xe9e5e0));
        w::switch(ui, c, "Knee pads", "In the metal of the armour", &mut o.knee_pads);
    }
    swatches(ui, c, "Coat", &mut o.main, &CLOTHES);
    swatches(ui, c, "Skirt", &mut o.second, &CLOTHES);
    swatches(ui, c, "Ornament", &mut o.accent, &METALS);
    w::maybe(ui, c, "Lining", "The inside of coat and cape", &mut o.lining, o.main);
    w::maybe(ui, c, "Scarf", "Without one there is a high collar with a stone", &mut scarf, character::SCARF);
    o.scarf = scarf.map_or(Maybe::On(false), Maybe::Color);
    w::switch(ui, c, "Cape", "", &mut o.cape);
    share(ui, c, "Torn", "How worn the cloth is", &mut o.torn);
    w::choice(ui, c, "On the head", &mut o.crown, &[(Crown::None, "Nothing"), (Crown::Crown, "Crown"), (Crown::Royal, "Royal crown"), (Crown::Mask, "Mask"), (Crown::Raven, "Raven mask"), (Crown::Headphones, "Headphones"), (Crown::Headset, "Headset"), (Crown::Helmet, "Helmet")]);
}
fn gowned(ui: &mut Ui, c: &Palette, g: &mut character::Gown) {
    use character::{Neckline, Silk};
    w::choice(ui, c, "Cloth", &mut g.fabric, &[(Silk::Satin, "Satin"), (Silk::Brocade, "Brocade")]);
    swatches(ui, c, "Colour", &mut g.color, &CLOTHES);
    if g.fabric == Silk::Brocade {
        swatches(ui, c, "Pattern", &mut g.second, &METALS);
    }
    w::choice(ui, c, "Neckline", &mut g.neckline, &[(Neckline::OneShoulder, "One shoulder"), (Neckline::Straps, "Straps"), (Neckline::Strapless, "Strapless")]);
    share(ui, c, "Length", "From the knee to the ground", &mut g.length);
    share(ui, c, "Full", "How much cloth is in it", &mut g.full);
    share(ui, c, "Train", "How much longer it is behind", &mut g.train);
    share(ui, c, "Slit", "How high it is open at one side", &mut g.slit);
    for (name, about, value, usual) in [("Thin silk", "A second skirt over it that lets light through", &mut g.sheer, 0x9fd0cf), ("Band", "Stitched leaves along the hem", &mut g.trim, 0xd9b46a)] {
        let mut color = value.or(Rgb::hex(usual));
        w::maybe(ui, c, name, about, &mut color, Rgb::hex(usual));
        *value = color.map_or(Maybe::On(false), Maybe::Color);
    }
}
/// Clothes that were cut and sewn. Says whether any are worn, which take the place of all others.
fn sewing(ui: &mut Ui, c: &Palette, x: &mut Character, all: &[(String, tailor::Garment)]) -> bool {
    if x.look != character::Kind::Solid {
        return false;
    }
    let worn = &mut x.outfit.sewn;
    let mut on = !worn.is_empty();
    let was = on;
    w::switch(ui, c, "Sewn clothes", "Cut from flat pieces and sewn, as a tailor does. They hang and move as real cloth", &mut on);
    if on != was {
        worn.clear();
        if let (true, Some(first)) = (on, all.iter().find(|g| g.0 == "summer-dress").or(all.first())) {
            worn.push(tailor::Worn::Name(first.0.clone()));
        }
    }
    if worn.is_empty() {
        return false;
    }
    let mut move_up = None;
    for (name, g) in all {
        let at = worn.iter().position(|p| p.name() == name);
        let (mut on, was) = (at.is_some(), at.is_some());
        w::switch(ui, c, &spoken(name), &g.about, &mut on);
        if on && !was {
            if worn.len() == tailor::MOST_WORN {
                worn.pop();
            }
            worn.push(tailor::Worn::Name(name.clone()));
        } else if was && !on && worn.len() > 1 {
            worn.retain(|p| p.name() != name);
        } else if let Some(i) = at.filter(|i| *i < worn.len()) {
            ui.push_id(name, |ui| {
                for (fabric, stuff) in &g.fabrics {
                    let old = worn[i].color(fabric).unwrap_or(stuff.color);
                    let mut now = old;
                    swatches(ui, c, if fabric == "main" { "Colour".into() } else { spoken(fabric) }.as_str(), &mut now, &CLOTHES);
                    if now != old {
                        worn[i].set(fabric, now);
                    }
                }
                if i + 1 < worn.len() && w::wide(ui, c, "Wear it over the others", Some(icon::RAISE), Kind::Plain) {
                    move_up = Some(i);
                }
            });
        }
    }
    if let Some(i) = move_up {
        let one = worn.remove(i);
        worn.push(one);
    }
    w::about(ui, c, "Ask Claude for others, in words or with a picture, such as a long red coat with brass buttons. It cuts and sews them here, and nothing has to be installed.");
    true
}
/// What was made for this project.
fn wardrobe(ui: &mut Ui, c: &Palette, x: &mut Character, own: &[(String, clothes::Info)]) {
    if x.look != character::Kind::Solid {
        return;
    }
    w::title(ui, c, "Made for this project");
    if own.is_empty() {
        w::about(ui, c, "Nothing yet. Ask Claude for a piece, such as a hooded jumper. It makes new clothes with Blender, which is free, once you allow it in the settings.");
    }
    let pieces = &mut x.outfit.pieces;
    for (name, info) in own {
        let at = pieces.iter().position(|p| p.name == *name);
        let (mut on, was) = (at.is_some(), at.is_some());
        w::switch(ui, c, &spoken(name), &info.about, &mut on);
        if on && !was {
            // It takes the place of the one that was worn there.
            pieces.retain(|p| info.replaces == clothes::Replaces::Nothing || own.iter().all(|o| o.0 != p.name || o.1.replaces != info.replaces));
            pieces.push(clothes::Worn { name: name.clone(), color: None, detail: None, trim: None });
        } else if was && !on {
            pieces.retain(|p| p.name != *name);
        } else if let Some(p) = at.map(|i| &mut pieces[i]) {
            ui.push_id(name, |ui| {
                w::maybe(ui, c, "Colour", "", &mut p.color, info.color);
                w::maybe(ui, c, "Details", "Prints, seams and edges", &mut p.detail, info.detail);
                w::maybe(ui, c, "Trim", "Straps, buckles and what is worn below", &mut p.trim, info.trim);
            });
        }
    }
}
fn armour(ui: &mut Ui, c: &Palette, x: &mut Character) {
    use character::Style;
    let usual = x.outfit.accent;
    let a = &mut x.armour;
    w::choice(ui, c, "How much", &mut a.amount, &[(Amount::None, "None"), (Amount::Light, "Light"), (Amount::Full, "Full")]);
    if a.amount == Amount::None && x.outfit.top != character::Top::Breastplate && x.outfit.crown == Crown::None && x.outfit.top != character::Top::Vest && !x.outfit.knee_pads {
        w::about(ui, c, "Choose light or full to give them armour.");
        return;
    }
    w::choice(ui, c, "Style", &mut a.style, &[(Style::Thorn, "Thorn"), (Style::Knight, "Knight"), (Style::Ranger, "Ranger")]);
    swatches(ui, c, "Metal", &mut a.metal, &METALS);
    w::maybe(ui, c, "Inlay", "The lines in the metal", &mut a.accent, usual);
}

/// Somebody new by chance, in colours that go together. Height and the way of drawing stay.
fn chance(seed: u32, old: &Character) -> Character {
    let mut s = seed.wrapping_mul(0x9e37_79b1) | 1;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    let mut x = old.clone();
    if x.look == character::Kind::Hero {
        // Parts of everybody, a clearly different build, and a few colours. Leather, metal and boots stay as they were painted.
        let mut who = || hero::HEROES[next() as usize % hero::HEROES.len()].0.to_string();
        let (name, head, hat, back) = (who(), who(), who(), who());
        x.hero = Hero { moves: None, head: Some(head).filter(|h| *h != name), hat: Some(hat).filter(|h| *h != name), back: Some(back).filter(|h| *h != name), name, ..Default::default() };
        let mut part = |least: f32, most: f32| ((least + (next() % 1000) as f32 / 1000.0 * (most - least)) * 100.0).round() / 100.0;
        x.hero.build = hero::Build { legs: part(0.85, 1.15), arms: part(0.92, 1.1), shoulders: part(0.82, 1.25), bulk: part(0.82, 1.2), head: part(0.94, 1.1), hands: part(0.95, 1.2) };
        for (key, all) in [("main", &CLOTHES[..]), ("second", &CLOTHES), ("scarf", &CLOTHES), ("hair", &HAIRS), ("skin", &SKINS)] {
            x.hero.colors.insert(key.into(), Rgb::hex(all[next() as usize % all.len()]));
        }
        return x;
    }
    let mut pick = |all: &[u32]| Rgb::hex(all[next() as usize % all.len()]);
    x.skin = pick(&SKINS);
    x.eyes.color = pick(&EYES);
    x.hair.color = pick(&HAIRS);
    (x.outfit.main, x.outfit.second, x.outfit.accent) = (pick(&CLOTHES), pick(&CLOTHES), pick(&METALS));
    x.armour.metal = pick(&METALS);
    (x.hair.tips, x.hair.lines, x.outfit.lining, x.armour.accent) = (None, None, None, None);
    let scarf = pick(&CLOTHES);
    // Most people are near the middle.
    let mut part = || ((next() % 1000 + next() % 1000) as f32 / 2000.0 * 100.0).round() / 100.0;
    for v in [&mut x.build, &mut x.face.width, &mut x.face.length, &mut x.face.jaw, &mut x.face.chin, &mut x.face.nose, &mut x.face.mouth, &mut x.face.brows, &mut x.face.mood, &mut x.eyes.size, &mut x.eyes.tilt, &mut x.eyes.open, &mut x.eyes.lashes, &mut x.hair.length, &mut x.hair.fringe, &mut x.outfit.length, &mut x.outfit.torn] {
        *v = part();
    }
    fn one<T: Copy>(n: u32, all: &[T]) -> T {
        all[n as usize % all.len()]
    }
    use character::{EyeShape, Style, Top, Waist};
    x.stance = one(next(), &[Stance::Relaxed, Stance::Proud, Stance::Wary, Stance::Graceful, Stance::Bold]);
    x.eyes.shape = one(next(), &[EyeShape::Almond, EyeShape::Round, EyeShape::Sharp, EyeShape::Soft]);
    x.hair.style = one(next(), &[HairStyle::Long, HairStyle::Ponytail, HairStyle::Short, HairStyle::Bob, HairStyle::Bun, HairStyle::Braid, HairStyle::Twin, HairStyle::Wild]);
    (x.hair.curl, x.hair.pin) = (next() % 4 == 0, next() % 3 == 0);
    x.outfit.top = one(next(), &[Top::Jacket, Top::Wrap, Top::Breastplate, Top::Shirt, Top::Tee]);
    x.outfit.waist = one(next(), &[Waist::Corset, Waist::Belt, Waist::Sash]);
    // Plain clothes go together.
    x.outfit.cut = if x.outfit.top == Top::Tee { Cut::Trousers } else { one(next(), &[Cut::Skirts, Cut::Coat, Cut::Robe]) };
    x.outfit.scarf = if next() % 2 == 0 { Maybe::Color(scarf) } else { Maybe::On(false) };
    x.outfit.cape = next() % 2 == 0;
    x.outfit.crown = one(next(), &[Crown::None, Crown::None, Crown::None, Crown::None, Crown::Crown, Crown::Mask, Crown::Raven]);
    x.armour.amount = one(next(), &[Amount::None, Amount::Light, Amount::Light, Amount::Full]);
    x.armour.style = one(next(), &[Style::Thorn, Style::Knight, Style::Ranger]);
    x
}

/// A small drawing of somebody in their colours, until there is a portrait.
fn avatar(ui: &Ui, r: Rect, x: &Character) {
    let p = ui.painter().with_clip_rect(r.shrink(2.0).intersect(ui.clip_rect()));
    let (at, s) = (r.center() - vec2(0.0, r.height() * 0.04), r.height());
    let (mut hair, mut skin, mut coat, mut eyes) = (x.hair.color, x.skin, x.outfit.main, x.eyes.color);
    if x.look == character::Kind::Hero {
        let own = hero::palette(&x.hero.name, std::path::Path::new(""));
        let of = |key: &str, other: Rgb| x.hero.colors.get(key).or(own.get(key)).copied().unwrap_or(other);
        (hair, skin, coat, eyes) = (of("hair", hair), of("skin", skin), of("main", coat), of("eyes", eyes));
    }
    let (hair, skin) = (w::paint(hair), w::paint(skin));
    let long = !matches!(x.hair.style, HairStyle::Short | HairStyle::Bob | HairStyle::Bun);
    p.rect_filled(Rect::from_center_size(at + vec2(0.0, s * if long { 0.14 } else { 0.0 }), vec2(s * 0.48, s * if long { 0.72 } else { 0.48 })), look::round(s * 0.22), hair);
    p.rect_filled(Rect::from_min_max(at + vec2(-s * 0.3, s * 0.3), at + vec2(s * 0.3, s * 0.7)), look::round(s * 0.14), w::paint(coat));
    p.rect_filled(Rect::from_center_size(at + vec2(0.0, s * 0.26), vec2(s * 0.13, s * 0.16)), look::round(s * 0.05), skin.gamma_multiply(0.9));
    p.rect_filled(Rect::from_center_size(at + vec2(0.0, s * 0.04), vec2(s * 0.34, s * 0.4)), look::round(s * 0.17), skin);
    p.rect_filled(Rect::from_center_size(at - vec2(0.0, s * 0.13), vec2(s * 0.4, s * 0.15)), look::round(s * 0.07), hair);
    for side in [-1.0, 1.0] {
        p.rect_filled(Rect::from_center_size(at + vec2(side * s * 0.082, s * 0.055), vec2(s * 0.055, s * 0.075)), look::round(s * 0.027), w::paint(eyes));
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heroes_by_chance_can_be_made_and_differ() {
        let hero = Character { look: character::Kind::Hero, ..Default::default() };
        let all: Vec<Character> = (1..40).map(|n| chance(n * 977, &hero)).collect();
        assert!(all.iter().all(|x| x.check().is_ok() && x.look == hero.look && x.height == hero.height));
        assert!(all.windows(2).all(|x| x[0] != x[1]) && hero::HEROES.iter().all(|h| all.iter().any(|x| x.hero.name == h.0)));
        for x in &all[..3] {
            x.make().unwrap();
        }
    }
}

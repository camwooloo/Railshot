//! The page for menus and displays: one screen large over the scene, its parts in layers, and everything about a part.
//! It works on the same screen as the AI tools do, so what they change shows at once.

pub mod badges;
mod canvas;
mod props;
mod shelf;

use super::widgets::{self as w, Kind as Button, Palette, icon, look};
use super::{Action, Editor, Facts};
use crate::doc::Doc;
use crate::menu::{
    self, Anchor, Do, Element, Flow, Kind, Nav, Paint, Role, Screen, Style, layout, run,
};
use crate::scene::MenuSettings;
use egui::{Align2, Color32, Key, Modifiers, Pos2, Rect, Ui, Vec2, pos2, vec2};
use serde_json::json;
use std::sync::Arc;

/// What is open in the designer next, once changes are kept or given up.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    Open(String),
    /// A new one with nothing on it: a menu or a display.
    New {
        menu: bool,
    },
    Badge(String),
    /// A new badge, as a copy of this one or with only a frame.
    NewBadge(Option<String>),
}

impl Go {
    pub fn is_badge(&self) -> bool {
        matches!(self, Self::Badge(_) | Self::NewBadge(_))
    }
}

pub struct Page {
    /// What is chosen, the last one in front.
    pub chosen: Vec<String>,
    pub wish: Option<Go>,
    pull: Option<canvas::Pull>,
    zoom: f32,
    pan: Vec2,
    /// How wide and high the window of a player is, for trying other shapes.
    window: (f32, f32),
    magnet: bool,
    /// Parts with a condition that isn't true are shown too.
    all: bool,
    /// Lines that something holds on to right now, in units: whether upright, and where.
    guides: Vec<(bool, f32)>,
    /// Where everything was in the last picture.
    placed: Vec<layout::Placed>,
    area: Rect,
    copied: Vec<Element>,
    /// The screen works as in a game.
    trying: Option<run::Menus>,
    /// Why the last change was not possible.
    problem: Option<String>,
    /// What is pulled out of the palette, and out of the layers.
    adding: Option<usize>,
    moving: Option<String>,
    /// Start typing the words of what is chosen.
    write: bool,
    shelf: Vec<(String, bool, Arc<Screen>)>,
    read: f64,
    name: Option<String>,
    pub badges: badges::Room,
    examples: (
        std::collections::BTreeMap<String, String>,
        menu::values::Values,
    ),
}

impl Default for Page {
    fn default() -> Self {
        Self {
            chosen: vec![],
            wish: None,
            pull: None,
            zoom: 1.0,
            pan: Vec2::ZERO,
            window: (1920.0, 1080.0),
            magnet: true,
            all: false,
            guides: vec![],
            placed: vec![],
            area: Rect::NOTHING,
            copied: vec![],
            trying: None,
            problem: None,
            adding: None,
            moving: None,
            write: false,
            shelf: vec![],
            read: -9.0,
            name: None,
            badges: Default::default(),
            examples: run::examples(),
        }
    }
}

#[cfg(test)]
impl Page {
    pub fn canvas_middle(&self) -> Pos2 {
        self.area.center()
    }

    /// Screens and badges in turn, with something else chosen each time, for the test that presses everything.
    pub fn choose_any(&mut self, doc: &crate::doc::Doc, n: usize) {
        self.badges.on = n % 2 == 1;
        if doc.badge_desk.is_open() && n % 2 == 1 {
            let b = &doc.badge_desk.sheet;
            let layer = b
                .layers
                .get(n / 2 % b.layers.len().max(1))
                .map(|l| l.id.clone())
                .unwrap_or_default();
            self.badges.show(
                &layer,
                (n % 4 == 3 && !b.moves.is_empty()).then(|| n * 5 % b.moves.len()),
                n % 10 == 9,
            );
        }
    }
}

/// Small pictures for the kinds of parts.
pub(super) fn kind_icon(k: Kind) -> &'static str {
    match k {
        Kind::Box => "M4 5h16v14H4z",
        Kind::Text => "M5 7V5h14v2M12 5v14M9 19h6",
        Kind::Picture => icon::SCENE,
        Kind::Button => "M3 8h18v8H3zM9 12h6",
        Kind::Bar => "M3 9h18v6H3zM6 12h7",
        Kind::Ring => "M12 4a8 8 0 1 1-8 8",
        Kind::Slider => "M3 12h9M18 12h3M15 9a3 3 0 1 0 .01 0",
        Kind::Switch => "M8 7h8a5 5 0 0 1 0 10H8A5 5 0 0 1 8 7zM16 10a2 2 0 1 0 .01 0",
        Kind::Choice => "M3 7h18v10H3zM8 10l-2 2 2 2M16 10l2 2-2 2",
        Kind::Input => "M3 7h18v10H3zM7 10v4",
        Kind::Key => "M5 4h14v16H5zM9 9h6M12 9v6",
        Kind::Badge => BADGE,
    }
}

/// A medal on its ribbon.
pub(super) const BADGE: &str = "M12 10a5.500 5.500 0 1 0 .01 0M8.500 10.500L6 3h4l2 5 2-5h4l-2.500 7.500M12 13l.9 1.800 2 .3-1.400 1.400.3 2-1.800-.9-1.800.9.3-2-1.400-1.400 2-.3z";

/// What can be put on a screen: its name, a picture and how it starts.
pub(super) const PARTS: [(&str, &str, fn() -> Vec<Element>); 16] = [
    ("Panel", "M4 5h16v14H4z", || {
        vec![Element {
            id: "panel".into(),
            style: Style::Main,
            w: 520.0,
            h: 360.0,
            flow: Flow::Column,
            gap: Some(16.0),
            pad: Some(32.0),
            ..Default::default()
        }]
    }),
    ("Group", "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4", || {
        vec![Element {
            id: "group".into(),
            flow: Flow::Row,
            gap: Some(16.0),
            w: 480.0,
            h: 120.0,
            ..Default::default()
        }]
    }),
    ("Title", "M5 7V4h14v3M12 4v16M8 20h8", || {
        vec![Element {
            id: "title".into(),
            kind: Kind::Text,
            text: "Title".into(),
            size: Some(84.0),
            font: Some("title".into()),
            ..Default::default()
        }]
    }),
    ("Text", "M4 7h16M4 12h16M4 17h10", || {
        vec![Element {
            id: "text".into(),
            kind: Kind::Text,
            text: "Some words".into(),
            ..Default::default()
        }]
    }),
    ("Button", "M3 8h18v8H3zM9 12h6", || {
        vec![Element {
            id: "button".into(),
            kind: Kind::Button,
            text: "Press me".into(),
            w: 340.0,
            ..Default::default()
        }]
    }),
    ("Picture", icon::SCENE, || {
        vec![Element {
            id: "picture".into(),
            kind: Kind::Picture,
            picture: "icon:star".into(),
            w: 128.0,
            h: 128.0,
            ..Default::default()
        }]
    }),
    ("Bar", "M3 9h18v6H3zM6 12h7", || {
        vec![Element {
            id: "health".into(),
            kind: Kind::Bar,
            value: "health".into(),
            max: "100".into(),
            w: 420.0,
            h: 26.0,
            ..Default::default()
        }]
    }),
    (
        "Hearts",
        "M12 20C5 15.500 3 12 3 8.500A4.700 4.700 0 0 1 12 7a4.700 4.700 0 0 1 9 1.500c0 3.500-2 7-9 11.500z",
        || {
            vec![Element {
                id: "hearts".into(),
                kind: Kind::Bar,
                value: "hearts".into(),
                max: "5".into(),
                parts: 5,
                picture: "icon:heart".into(),
                color: Some(Paint::role(Role::Bad)),
                w: 260.0,
                h: 44.0,
                ..Default::default()
            }]
        },
    ),
    ("Ring", "M12 4a8 8 0 1 1-8 8", || {
        vec![Element {
            id: "ring".into(),
            kind: Kind::Ring,
            value: "power".into(),
            max: "100".into(),
            picture: "icon:bolt".into(),
            w: 110.0,
            h: 110.0,
            ..Default::default()
        }]
    }),
    ("Slider", "M3 12h9M18 12h3M15 9a3 3 0 1 0 .01 0", || {
        vec![Element {
            id: "slider".into(),
            kind: Kind::Slider,
            text: "Volume".into(),
            value: "setting:volume".into(),
            max: "1".into(),
            ..Default::default()
        }]
    }),
    (
        "Switch",
        "M8 7h8a5 5 0 0 1 0 10H8A5 5 0 0 1 8 7zM16 10a2 2 0 1 0 .01 0",
        || {
            vec![Element {
                id: "switch".into(),
                kind: Kind::Switch,
                text: "Full screen".into(),
                value: "setting:full_screen".into(),
                ..Default::default()
            }]
        },
    ),
    (
        "Choice",
        "M3 7h18v10H3zM8 10l-2 2 2 2M16 10l2 2-2 2",
        || {
            vec![Element {
                id: "choice".into(),
                kind: Kind::Choice,
                text: "How hard".into(),
                value: "difficulty".into(),
                options: ["easy=Easy", "normal=Normal", "hard=Hard"]
                    .map(String::from)
                    .to_vec(),
                ..Default::default()
            }]
        },
    ),
    ("Field", "M3 7h18v10H3zM7 10v4", || {
        vec![Element {
            id: "field".into(),
            kind: Kind::Input,
            text: "Your name".into(),
            value: "player_name".into(),
            ..Default::default()
        }]
    }),
    ("Key", "M5 4h14v16H5zM9 9h6M12 9v6", || {
        vec![Element {
            id: "key".into(),
            kind: Kind::Key,
            text: "Open".into(),
            action: "use".into(),
            ..Default::default()
        }]
    }),
    ("Badge", BADGE, || {
        vec![Element {
            id: "badge".into(),
            kind: Kind::Badge,
            picture: "rank-gold".into(),
            w: 320.0,
            h: 320.0,
            ..Default::default()
        }]
    }),
    ("Slots", icon::BLOCKS, || {
        vec![
            Element {
                id: "slots".into(),
                flow: Flow::Grid,
                columns: 6,
                gap: Some(10.0),
                each: "items".into(),
                least: 12,
                ..Default::default()
            },
            Element {
                id: "slot".into(),
                kind: Kind::Button,
                parent: "slots".into(),
                style: Style::Quiet,
                w: 96.0,
                h: 96.0,
                does: vec![Do::Set("picked".into(), json!("{item}"))],
                ..Default::default()
            },
            Element {
                id: "slot-icon".into(),
                kind: Kind::Picture,
                parent: "slot".into(),
                at: Anchor::Center,
                picture: "icon:{icon}".into(),
                only: "item".into(),
                w: 52.0,
                h: 52.0,
                ..Default::default()
            },
            Element {
                id: "slot-count".into(),
                kind: Kind::Text,
                parent: "slot".into(),
                at: Anchor::BottomRight,
                x: 8.0,
                y: 4.0,
                text: "{count}".into(),
                size: Some(20.0),
                only: "count > 1".into(),
                ..Default::default()
            },
        ]
    }),
];

/// Example values, so that a new part shows something.
fn example(s: &mut Screen, part: &str) {
    let all = match part {
        "Bar" => vec![("health", json!(70))],
        "Hearts" => vec![("hearts", json!(3))],
        "Ring" => vec![("power", json!(65))],
        "Choice" => vec![("difficulty", json!("normal"))],
        "Slots" => vec![(
            "items",
            json!([{ "name": "Potion", "icon": "potion", "count": 3 }, { "name": "Key", "icon": "key" }]),
        )],
        _ => vec![],
    };
    for (k, v) in all {
        s.examples.entry(k).or_insert(v);
    }
}

impl Editor {
    /// Show a screen in the designer. Nothing of a changed one gets lost, because the caller asks before.
    pub fn open_menu(&mut self, doc: &mut Doc, go: Go) -> Result<(), String> {
        if go.is_badge() {
            return self.open_badge(doc, go);
        }
        self.menus.badges.on = false;
        match go {
            Go::Open(name) => doc.menu_desk.open(&name)?,
            Go::New { menu } => {
                let taken = menu::names(&doc.menus());
                let like = if menu { "menu" } else { "display" };
                let name = (1..)
                    .map(|n| {
                        if n == 1 {
                            like.to_string()
                        } else {
                            format!("{like}-{n}")
                        }
                    })
                    .find(|n| !taken.contains(n))
                    .unwrap_or_default();
                let behind = menu.then_some(Paint::role(Role::Back).with(70));
                doc.menu_desk.begin(
                    &name,
                    Screen {
                        menu,
                        pauses: menu,
                        behind,
                        ..Default::default()
                    },
                );
            }
            _ => {}
        }
        let p = &mut self.menus;
        (p.chosen, p.pull, p.trying, p.problem, p.name) = (vec![], None, None, None, None);
        (p.zoom, p.pan) = (1.0, Vec2::ZERO);
        Ok(())
    }
    pub fn forget_menus(&mut self) {
        self.menus.read = -9.0;
        self.menus.badges.forget();
    }

    pub(super) fn menus_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        facts: &Facts,
        actions: &mut Vec<Action>,
    ) {
        if self.menus.badges.on {
            return self.badge_page(ui, body, head, doc, facts, actions);
        }
        let c = self.colours;
        if !doc.menu_desk.is_open() {
            let first = doc
                .scene
                .menus
                .show
                .iter()
                .find(|n| menu::load(&doc.menus(), n).is_ok())
                .cloned()
                .unwrap_or("title".into());
            if let Err(e) = self.open_menu(doc, Go::Open(first)) {
                actions.push(Action::Note(e));
                let _ = self.open_menu(doc, Go::New { menu: true });
            }
        }
        // AI tools may have taken away what was chosen.
        let screen = doc.menu_desk.sheet.clone();
        self.menus.chosen.retain(|id| screen.get(id).is_some());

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
            pos2(left.right() + 14.0, body.bottom() - 148.0),
            pos2(right.left() - 14.0, body.bottom() - 14.0),
        );
        let middle = Rect::from_min_max(
            pos2(left.right() + 14.0, body.top() + 14.0),
            pos2(right.left() - 14.0, strip.top() - 14.0),
        );

        self.canvas(ui, middle, doc, facts);
        w::float(ui, &c, left, 24.0);
        self.palette_and_layers(ui, left, doc);
        w::float(ui, &c, strip, 24.0);
        self.screens(ui, strip, doc);
        w::float(ui, &c, right, 24.0);
        self.props(ui, right, doc);
        self.menu_head(ui, head, doc, actions);
        self.pulled_out(ui, doc);
    }

    /// The name, trying it out, and undo.
    fn menu_head(&mut self, ui: &mut Ui, head: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let (c, y) = (self.colours, head.center().y);
        let r = Rect::from_min_max(
            pos2(head.right() - 134.0, y - 23.0),
            pos2(head.right(), y + 23.0),
        );
        ui.painter().rect_filled(r, look::round(23.0), c.panel);
        let at = |i: f32| pos2(r.left() + 25.0 + i * 42.0, y);
        let (back, on) = doc.menu_desk.can();
        if w::tool_if(ui, &c, at(0.0), "Undo", "Ctrl Z", icon::UNDO, back) {
            doc.menu_desk.undo();
        }
        if w::tool_if(ui, &c, at(1.0), "Redo", "Ctrl Y", icon::REDO, on) {
            doc.menu_desk.redo();
        }
        let unsaved = doc.menu_desk.unsaved();
        if w::tool_if(ui, &c, at(2.0), "Save", "Ctrl S", icon::SAVE, unsaved) {
            actions.push(self.save_menu(doc));
        }
        if unsaved {
            ui.painter()
                .circle_filled(at(2.0) + vec2(11.0, -11.0), 4.0, look::ORANGE);
        }
        let trying = self.menus.trying.is_some();
        let (a, q) = look::pill(
            ui,
            &c,
            pos2(r.left() - 10.0, y - 23.0),
            true,
            46.0,
            if trying { Button::Main } else { Button::Hot },
            Some(if trying { icon::STOP } else { icon::PLAY }),
            if trying { "Stop trying" } else { "Try it" },
        );
        if a.on_hover_text("Press its buttons as in a game").clicked() {
            self.try_menu(doc, !trying);
        }

        let x = self.screens_or_badges(ui, head);
        if let Some(mut name) = self.menus.name.take() {
            let f = w::field(
                ui,
                &c,
                Rect::from_min_size(pos2(x, y - 19.0), vec2(240.0, 38.0)),
                &mut name,
                "Name of the screen",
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
                let taken = name != doc.menu_desk.name && menu::own(&doc.menus()).contains(&name);
                let done = if taken {
                    Err(format!("there is a screen '{name}' already"))
                } else {
                    doc.menu_desk.save_as(&name)
                };
                actions.push(Action::Note(done.map_or_else(
                    |e| format!("It could not be saved: {e}"),
                    |f| format!("Saved {f}"),
                )));
                self.forget_menus();
            } else if !no.clicked() && !ui.input(|i| i.key_pressed(Key::Escape)) {
                self.menus.name = Some(name);
            }
            return;
        }
        let d = &doc.menu_desk;
        let g = look::galley(
            ui.painter(),
            &w::spoken(&d.name),
            21.0,
            600.0,
            c.ink,
            f32::INFINITY,
        );
        let room = Rect::from_min_size(pos2(x - 6.0, y - 20.0), vec2(g.size().x + 38.0, 40.0));
        let a = look::tap(ui, "Save under another name", room);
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
        } else if d.sheet.menu {
            "Your menu"
        } else {
            "Your display"
        };
        let from = room.right() + 8.0;
        look::short(
            p,
            pos2(from, y),
            about,
            14.0,
            400.0,
            c.muted,
            (q.left() - 14.0 - from).max(0.0),
        );
        if a.on_hover_text("Save it under another name").clicked() {
            self.menus.name = Some(d.name.clone());
        }
    }

    pub(super) fn save_menu(&mut self, doc: &mut Doc) -> Action {
        self.forget_menus();
        Action::Note(doc.menu_desk.save().map_or_else(
            |e| format!("It could not be saved: {e}"),
            |f| format!("Saved {f}"),
        ))
    }

    fn try_menu(&mut self, doc: &Doc, on: bool) {
        self.menus.trying = on.then(|| {
            let mut m = run::Menus::new(&doc.root, &doc.scene.menus.theme, "none");
            (m.keys, m.settings) = self.menus.examples.clone();
            m.values = doc.menu_desk.sheet.example_values();
            m.show_this(&doc.menu_desk.name, (*doc.menu_desk.sheet).clone());
            m
        });
        self.menus.pull = None;
    }

    /// Change the open screen. What isn't allowed stays as it was, and the reason is shown.
    fn change(&mut self, doc: &mut Doc, f: impl FnOnce(&mut Screen)) {
        self.menus.problem = doc.menu_desk.edit(f).err();
    }

    pub(super) fn menu_keys(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        if self.menus.badges.on {
            return self.badge_keys(ui, doc, actions);
        }
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if let Some(m) = &mut self.menus.trying {
            let all = [
                (Key::ArrowUp, Nav::Up),
                (Key::ArrowDown, Nav::Down),
                (Key::ArrowLeft, Nav::Left),
                (Key::ArrowRight, Nav::Right),
                (Key::Enter, Nav::Accept),
                (Key::Escape, Nav::Back),
                (Key::Q, Nav::Previous),
                (Key::E, Nav::Next),
            ];
            if !m.is_writing() {
                for (k, n) in all {
                    if hit(Modifiers::NONE, k) {
                        m.navigate(n);
                    }
                }
            }
            return;
        }
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            doc.menu_desk.redo();
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            doc.menu_desk.undo();
        }
        if hit(Modifiers::COMMAND, Key::S) {
            actions.push(self.save_menu(doc));
        }
        if hit(Modifiers::COMMAND, Key::A) {
            self.menus.chosen = doc
                .menu_desk
                .sheet
                .elements
                .iter()
                .filter(|e| e.parent.is_empty() && !e.locked)
                .map(|e| e.id.clone())
                .collect();
        }
        // The window turns these into events of their own.
        let (mut copy, mut cut, mut paste) = (
            hit(Modifiers::COMMAND, Key::C),
            hit(Modifiers::COMMAND, Key::X),
            hit(Modifiers::COMMAND, Key::V),
        );
        ui.ctx().input(|i| {
            for e in &i.events {
                copy |= matches!(e, egui::Event::Copy);
                cut |= matches!(e, egui::Event::Cut);
                paste |= matches!(e, egui::Event::Paste(_));
            }
        });
        if copy || cut {
            self.menus.copied = self.with_insides(doc);
        }
        if cut {
            self.remove_parts(doc);
        }
        if paste {
            self.put_copies(doc, self.menus.copied.clone());
        }
        if hit(Modifiers::COMMAND, Key::D) {
            let all = self.with_insides(doc);
            self.put_copies(doc, all);
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.remove_parts(doc);
        }
        if hit(Modifiers::NONE, Key::Escape) {
            // First what it lies in, then nothing.
            let up = self
                .menus
                .chosen
                .last()
                .and_then(|id| doc.menu_desk.sheet.get(id))
                .map(|e| e.parent.clone())
                .filter(|p| !p.is_empty());
            self.menus.chosen = up.into_iter().collect();
        }
        if hit(Modifiers::NONE, Key::G) {
            self.menus.magnet = !self.menus.magnet;
        }
        if hit(Modifiers::NONE, Key::F) {
            (self.menus.zoom, self.menus.pan) = (1.0, Vec2::ZERO);
        }
        if hit(Modifiers::NONE, Key::Enter) {
            self.menus.write = true;
        }
        for (key, x, y) in [
            (Key::ArrowLeft, -1.0, 0.0),
            (Key::ArrowRight, 1.0, 0.0),
            (Key::ArrowUp, 0.0, -1.0),
            (Key::ArrowDown, 0.0, 1.0),
        ] {
            for (m, k) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
                if hit(m, key) {
                    self.nudge(doc, vec2(x, y) * k);
                }
            }
        }
        for (key, up) in [(Key::CloseBracket, true), (Key::OpenBracket, false)] {
            if hit(Modifiers::NONE, key) || hit(Modifiers::COMMAND, key) {
                self.reorder(doc, up);
            }
        }
    }

    /// What is chosen and everything in it, in the order of the screen.
    fn with_insides(&self, doc: &Doc) -> Vec<Element> {
        let s = &doc.menu_desk.sheet;
        s.elements
            .iter()
            .filter(|e| {
                self.menus
                    .chosen
                    .iter()
                    .any(|c| *c == e.id || s.lies_in(&e.id, c))
            })
            .cloned()
            .collect()
    }

    fn remove_parts(&mut self, doc: &mut Doc) {
        let all = std::mem::take(&mut self.menus.chosen);
        self.change(doc, |s| all.iter().for_each(|id| s.remove(id)));
        doc.menu_desk.commit();
    }

    /// Put these on the screen under names of their own, a little beside the first ones.
    fn put_copies(&mut self, doc: &mut Doc, all: Vec<Element>) {
        if all.is_empty() {
            return;
        }
        let mut made = vec![];
        self.change(doc, |s| {
            let mut names = std::collections::HashMap::new();
            for mut e in all {
                let id = s.free_id(&e.id);
                names.insert(std::mem::replace(&mut e.id, id.clone()), id.clone());
                match names.get(&e.parent) {
                    Some(new) => e.parent = new.clone(),
                    None => {
                        if s.get(&e.parent).is_none() {
                            e.parent.clear();
                        }
                        if s.get(&e.parent).is_none_or(|p| p.flow == Flow::Free) {
                            (e.x, e.y) = (e.x + 24.0, e.y + 24.0);
                        }
                        made.push(id);
                    }
                }
                s.elements.push(e);
            }
        });
        doc.menu_desk.commit();
        if self.menus.problem.is_none() {
            self.menus.chosen = made;
        }
    }

    /// Put a new part on the screen: at a place in units, or in the middle of what is chosen.
    fn put_part(&mut self, doc: &mut Doc, which: usize, at: Option<(String, Anchor, Vec2)>) {
        let (name, _, make) = PARTS[which];
        let chosen = self
            .menus
            .chosen
            .last()
            .and_then(|id| doc.menu_desk.sheet.get(id))
            .filter(|e| e.kind == Kind::Box && e.each.is_empty())
            .map(|e| e.id.clone());
        let (parent, anchor, off) =
            at.unwrap_or((chosen.unwrap_or_default(), Anchor::Center, Vec2::ZERO));
        let mut first = None;
        self.change(doc, |s| {
            let mut names = std::collections::HashMap::new();
            for mut e in make() {
                let id = s.free_id(&e.id);
                names.insert(std::mem::replace(&mut e.id, id.clone()), id.clone());
                if let Some(p) = names.get(&e.parent) {
                    e.parent = p.clone();
                } else {
                    (e.parent, e.at, e.x, e.y) =
                        (parent.clone(), anchor, off.x.round(), off.y.round());
                    first = Some(id);
                }
                s.elements.push(e);
            }
            example(s, name);
        });
        doc.menu_desk.commit();
        self.menus.chosen = first.into_iter().collect();
    }

    fn nudge(&mut self, doc: &mut Doc, by: Vec2) {
        let all = self.menus.chosen.clone();
        self.change(doc, |s| {
            for id in &all {
                if let Some(i) = s.at(id) {
                    shift(&mut s.elements[i], by);
                }
            }
        });
        doc.menu_desk.commit();
    }

    /// In front of or behind what lies beside it.
    fn reorder(&mut self, doc: &mut Doc, up: bool) {
        let Some(id) = self.menus.chosen.last().cloned() else {
            return;
        };
        self.change(doc, |s| {
            let Some(i) = s.at(&id) else { return };
            let same = |j: &usize| s.elements[*j].parent == s.elements[i].parent;
            let other = if up {
                (i + 1..s.elements.len()).find(same)
            } else {
                (0..i).rev().find(same)
            };
            if let Some(j) = other {
                let e = s.elements.remove(i);
                s.elements.insert(j, e);
            }
        });
        doc.menu_desk.commit();
    }

    fn edit_scene_menus(&mut self, doc: &mut Doc, f: impl FnOnce(&mut MenuSettings)) {
        let mut m = doc.scene.menus.clone();
        f(&mut m);
        if m != doc.scene.menus {
            doc.edit_menus(m);
        }
    }
}

/// Move something by so many units on the screen, whichever side it holds on to.
fn shift(e: &mut Element, by: Vec2) {
    let (sx, sy) = e.at.sides();
    e.x += if sx > 0 { -by.x } else { by.x };
    e.y += if sy > 0 { -by.y } else { by.y };
}

/// The element that a copy of a list belongs to.
fn plain_key(key: &str) -> &str {
    key.split('#').next().unwrap_or(key)
}

fn small_words(p: &egui::Painter, at: Pos2, words: &str, c: Color32) {
    look::text(p, at, Align2::CENTER_CENTER, words, 11.5, 500.0, c);
}
type Colours = Palette;

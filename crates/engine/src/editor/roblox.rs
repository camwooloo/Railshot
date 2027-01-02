//! The page for games on Roblox: their scripts with an editor, their settings, and making or sending the place.

use super::widgets::{
    self as w, BLUE, EMBER, Kind, LEAF, LINE, ORANGE, Palette, RED, icon, look, round, tap,
};
use super::{Action as Do, Editor, Facts, Next};
use crate::doc::Doc;
use crate::roblox::publish::Keys;
use crate::roblox::{self as rbx, READY, Side, tools};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Color32, FontId, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
    pos2, vec2,
};
use railshot_front::home::Want;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// Where people make a key, and what it needs.
const KEYS_PAGE: &str = "https://create.roblox.com/dashboard/credentials";
const CODE: f32 = 14.0;

/// What the window has to do for this page.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A file from Roblox, chosen by the person.
    Choose,
    Export,
    /// The folder with the place.
    Show,
    /// Open the place with whatever opens places.
    Studio,
    Web(&'static str),
    Send {
        live: bool,
    },
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Scripts,
    Settings,
    Sending,
}

/// The script in the editor.
#[derive(Default)]
struct Open {
    name: String,
    text: String,
    /// How it is in its file.
    kept: String,
    /// When the file was last looked at, because AI tools write scripts too.
    read: f64,
    /// Which line is wrong and why.
    wrong: Option<(usize, String)>,
    notes: Vec<String>,
    /// A new name while it is typed.
    title: String,
    naming: bool,
    /// Its file is deleted with the next press.
    sure: bool,
}

#[derive(Default)]
pub struct Page {
    tab: Tab,
    open: Open,
    /// What the last try-out has written.
    log: Vec<String>,
    key: String,
    place: Option<String>,
    /// The next press puts the game in front of players.
    sure: bool,
    /// Which scene the page was last shown for.
    scene: String,
    pub made: Option<(PathBuf, Vec<String>)>,
    /// What didn't come along from a place.
    pub brought: Vec<String>,
    pub said: Option<Result<String, String>>,
    pub sending: Option<Receiver<Result<Value, String>>>,
}

fn line_of(e: &str) -> usize {
    e.split(':')
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

impl Open {
    fn load(&mut self, doc: &Doc, name: &str, time: f64) {
        let text = rbx::source(&doc.root, name).unwrap_or_default();
        *self = Self {
            name: name.into(),
            title: name.rsplit_once('.').map_or(name, |n| n.0).into(),
            kept: text.clone(),
            text,
            read: time,
            ..Default::default()
        };
        self.check();
    }
    fn check(&mut self) {
        (self.wrong, self.notes) = match rbx::check(&self.name, &self.text) {
            Ok(n) => (None, n),
            Err(e) => (Some((line_of(&e), e)), vec![]),
        };
    }
    /// Every change goes into the file, also while there is still a mistake in it. Nothing can be lost.
    fn keep(&mut self, doc: &Doc) -> Result<(), String> {
        let path = rbx::file(&doc.root, &self.name)?;
        std::fs::create_dir_all(doc.root.join(rbx::FOLDER))
            .and_then(|_| std::fs::write(path, &self.text))
            .map_err(|e| format!("the script could not be saved: {e}"))?;
        self.kept = self.text.clone();
        Ok(())
    }
}

/// What a part of a script is, for its colour.
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    Plain,
    Word,
    Text,
    Number,
    Comment,
    Name,
}

const WORDS: &[&str] = &[
    "and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for",
    "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "self", "then",
    "true", "type", "until", "while",
];
const NAMES: &[&str] = &[
    "game",
    "workspace",
    "script",
    "task",
    "math",
    "string",
    "table",
    "Instance",
    "Vector3",
    "Vector2",
    "CFrame",
    "Color3",
    "UDim2",
    "UDim",
    "Enum",
    "TweenInfo",
    "RaycastParams",
    "Random",
    "print",
    "warn",
    "require",
    "pcall",
    "Ray",
    "BrickColor",
    "NumberRange",
    "ColorSequence",
    "NumberSequence",
    "typeof",
    "tostring",
    "tonumber",
    "ipairs",
    "pairs",
    "select",
    "os",
    "coroutine",
];

/// The pieces of a script with what they are.
fn pieces(text: &str) -> Vec<(Ink, &str)> {
    let b = text.as_bytes();
    let (mut out, mut i): (Vec<(Ink, &str)>, usize) = (vec![], 0);
    // The end of [[ ]] and [=[ ]=] that begins here.
    let long = |from: usize| -> Option<usize> {
        let eq = b[from + 1..].iter().take_while(|c| **c == b'=').count();
        (b.get(from) == Some(&b'[') && b.get(from + 1 + eq) == Some(&b'[')).then(|| {
            let end = format!("]{}]", "=".repeat(eq));
            text[from..]
                .find(&end)
                .map_or(b.len(), |n| from + n + end.len())
        })
    };
    while i < b.len() {
        let from = i;
        let ink = match b[i] {
            b'-' if b.get(i + 1) == Some(&b'-') => {
                i = (b.get(i + 2) == Some(&b'['))
                    .then(|| long(i + 2))
                    .flatten()
                    .unwrap_or_else(|| text[i..].find('\n').map_or(b.len(), |n| i + n));
                Ink::Comment
            }
            b'[' if long(i).is_some() => {
                i = long(i).unwrap_or(b.len());
                Ink::Text
            }
            q @ (b'"' | b'\'' | b'`') => {
                i += 1;
                while i < b.len() && b[i] != q && (b[i] != b'\n' || q == b'`') {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i = (i + 1).min(b.len());
                while !text.is_char_boundary(i) {
                    i += 1;
                }
                Ink::Text
            }
            c if c.is_ascii_digit() => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_')
                {
                    i += 1;
                }
                Ink::Number
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                let word = &text[from..i];
                let field = from > 0 && matches!(b[from - 1], b'.' | b':');
                if !field && WORDS.contains(&word) {
                    Ink::Word
                } else if !field && NAMES.contains(&word) {
                    Ink::Name
                } else {
                    Ink::Plain
                }
            }
            _ => {
                i += 1;
                while i < b.len()
                    && !(b[i].is_ascii_alphanumeric()
                        || matches!(b[i], b'_' | b'-' | b'"' | b'\'' | b'`' | b'['))
                {
                    i += 1;
                }
                Ink::Plain
            }
        };
        out.push((ink, &text[from..i]));
    }
    out
}

fn painted(c: &Palette, text: &str) -> LayoutJob {
    let of = |i: Ink| match (i, c.dark) {
        (Ink::Plain, _) => c.ink,
        (Ink::Comment, _) => c.muted,
        (Ink::Word, false) => Color32::from_rgb(0xb8, 0x46, 0x0a),
        (Ink::Word, true) => Color32::from_rgb(0xff, 0xa2, 0x5c),
        (Ink::Text, false) => Color32::from_rgb(0x1f, 0x7a, 0x43),
        (Ink::Text, true) => Color32::from_rgb(0x86, 0xd9, 0x9c),
        (Ink::Number, false) => Color32::from_rgb(0x8a, 0x3f, 0xb5),
        (Ink::Number, true) => Color32::from_rgb(0xd0, 0xa0, 0xf5),
        (Ink::Name, false) => Color32::from_rgb(0x1d, 0x62, 0xbd),
        (Ink::Name, true) => Color32::from_rgb(0x8a, 0xbd, 0xff),
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for (ink, words) in pieces(text) {
        job.append(
            words,
            0.0,
            TextFormat {
                font_id: FontId::monospace(CODE),
                color: of(ink),
                line_height: Some(20.0),
                ..Default::default()
            },
        );
    }
    job
}

fn side_of(name: &str) -> Side {
    rbx::part(name).map_or(Side::Server, |p| p.1)
}
fn side_words(s: Side) -> (&'static str, &'static str, Color32) {
    match s {
        Side::Server => (
            "Server",
            "Runs once for everybody, on Roblox's computer",
            ORANGE,
        ),
        Side::Client => ("Player", "Runs for each player, on their own device", BLUE),
        Side::Module => ("Shared", "Other scripts take it in with require", LEAF),
    }
}

impl Page {
    pub fn show_sending(&mut self) {
        self.tab = Tab::Sending;
    }
    /// Another part of the page, for the test that presses everything.
    #[cfg(test)]
    pub fn turn_to(&mut self, i: usize) {
        self.tab = [Tab::Scripts, Tab::Settings, Tab::Sending][i % 3];
    }
    #[cfg(test)]
    pub fn open_script(&mut self, doc: &Doc, name: &str) {
        self.scene.clone_from(&doc.file);
        self.open.load(doc, name, 0.0);
    }
    /// The line that can't be read.
    #[cfg(test)]
    pub fn mistake(&self) -> Option<usize> {
        self.open.wrong.as_ref().map(|w| w.0)
    }
    /// The last lines of a game that was tried out.
    pub fn keep_log(&mut self, lines: &[String]) {
        self.log = lines[lines.len().saturating_sub(60)..].to_vec();
    }

    /// A row in the list of scripts.
    fn script(&self, ui: &mut Ui, c: &Palette, doc: &Doc, name: &str) -> bool {
        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let on = name == self.open.name;
        let t = tap(ui, &format!("script {name}"), q);
        let p = ui.painter();
        p.rect_filled(
            q,
            round(14.0),
            if on {
                ORANGE.gamma_multiply(0.18)
            } else {
                c.fill.gamma_multiply(look::lit(ui, &t))
            },
        );
        let (side, _, color) = side_words(side_of(name));
        p.circle_filled(pos2(q.left() + 18.0, q.center().y), 5.0, color);
        let mine = rbx::file(&doc.root, name).is_ok_and(|f| f.exists());
        let about = if mine || READY.iter().all(|r| r.name != name) {
            side.to_string()
        } else {
            format!("{side}, ready-made")
        };
        look::short(
            p,
            pos2(q.left() + 34.0, q.center().y - 8.0),
            &rbx::spoken(name.rsplit_once('.').map_or(name, |n| n.0)),
            14.5,
            600.0,
            c.ink,
            q.width() - 46.0,
        );
        look::short(
            p,
            pos2(q.left() + 34.0, q.center().y + 10.0),
            &about,
            12.5,
            420.0,
            c.muted,
            q.width() - 46.0,
        );
        look::focus(p, &t, q, 14.0);
        t.clicked()
    }

    fn scripts(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        doc: &mut Doc,
        time: f64,
        done: &mut Result<(), String>,
    ) {
        let used = doc
            .scene
            .roblox
            .as_ref()
            .map(|p| p.scripts.clone())
            .unwrap_or_default();
        let mut choose = None;
        w::column(
            ui,
            "scripts",
            Rect::from_min_max(r.min, r.max - vec2(0.0, 100.0)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if used.is_empty() {
                    w::title(ui, c, "No scripts yet");
                    w::about(
                        ui,
                        c,
                        "Take in a ready-made one below. They look for things with a tag, which you give them on the page Scene. Or write your own.",
                    );
                }
                for name in &used {
                    if self.script(ui, c, doc, name) {
                        choose = Some(name.clone());
                    }
                }
                let rest: Vec<String> = rbx::own(&doc.root)
                    .into_iter()
                    .filter(|n| !used.contains(n))
                    .collect();
                if !rest.is_empty() {
                    w::label(ui, c, "Not in this game");
                }
                for name in &rest {
                    if self.script(ui, c, doc, name) {
                        choose = Some(name.clone());
                    }
                }
            },
        );
        let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - 90.0), r.max - vec2(4.0, 0.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(foot)
                .id_salt("script buttons"),
            |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let (q, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
                let a = tap(ui, "Ready-made scripts", q);
                button(ui, c, q, &a, Kind::Main, icon::PLUS, "Add a ready-made one");
                w::menu(c, &a, 330.0, |ui| {
                    ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        ui.set_width(322.0);
                        for r in READY {
                            let on = used.iter().any(|u| u == r.name);
                            if w::entry(
                                ui,
                                c,
                                &rbx::spoken(r.name.rsplit_once('.').map_or(r.name, |n| n.0)),
                                &r.about(),
                                on,
                            ) {
                                *done = tools::take(doc, &[r.name.into()], &[]);
                                choose = Some(r.name.into());
                            }
                        }
                    });
                });
                let (q, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
                let a = tap(ui, "New script", q);
                button(ui, c, q, &a, Kind::Plain, icon::COPY, "Write a new one");
                w::menu(c, &a, 300.0, |ui| {
                    for side in [Side::Server, Side::Client, Side::Module] {
                        let (name, about, _) = side_words(side);
                        if w::entry(
                            ui,
                            c,
                            &format!("For the {}", name.to_lowercase()),
                            about,
                            false,
                        ) {
                            let name = free(doc, "script", side);
                            *done = rbx::save(&doc.root, &name, tools::beginning(side))
                                .and_then(|_| tools::take(doc, std::slice::from_ref(&name), &[]));
                            choose = Some(name);
                        }
                    }
                });
            },
        );
        if let Some(name) = choose {
            self.open.load(doc, &name, time);
        }
    }

    fn settings(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        doc: &mut Doc,
        actions: &mut Vec<Do>,
    ) {
        let Some(old) = doc.scene.roblox.as_deref().cloned() else {
            return;
        };
        let mut p = old.clone();
        w::column(ui, "roblox settings", r, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            w::title(ui, c, "The player");
            w::slider_to(
                ui,
                c,
                "Walking",
                "Studs a second. 16 is usual on Roblox",
                &mut p.walk_speed,
                (4.0, 60.0),
                (0.0, 500.0),
                "",
                Some(16.0),
            );
            w::slider_to(
                ui,
                c,
                "Jump",
                "How many studs high. 7.2 is usual",
                &mut p.jump_height,
                (0.0, 40.0),
                (0.0, 300.0),
                "",
                Some(7.2),
            );
            w::slider_to(
                ui,
                c,
                "Health",
                "100 is usual",
                &mut p.health,
                (10.0, 500.0),
                (1.0, 1e6),
                "",
                Some(100.0),
            );
            w::slider(
                ui,
                c,
                "Back after",
                "Seconds until somebody who died is there again",
                &mut p.respawn,
                (0.0, 20.0),
                " s",
                Some(3.0),
            );
            w::slider_to(
                ui,
                c,
                "Camera",
                "How many studs it can go away. 0.5 keeps the game in first person",
                &mut p.camera_far,
                (0.5, 200.0),
                (0.5, 2000.0),
                "",
                Some(128.0),
            );
            w::gap_line(ui, c);
            w::title(ui, c, "The world");
            w::slider_to(
                ui,
                c,
                "Gravity",
                "196.2 is usual. Less makes long, floating jumps",
                &mut p.gravity,
                (10.0, 400.0),
                (1.0, 1000.0),
                "",
                Some(196.2),
            );
            w::slider_to(
                ui,
                c,
                "Lowest",
                "Who falls below this height in studs is out",
                &mut p.lowest,
                (-1000.0, 0.0),
                (-50_000.0, 0.0),
                "",
                Some(-200.0),
            );
            w::about(
                ui,
                c,
                "3 studs are 1 metre. Map, light and sky are made on the other pages, as for every game.",
            );
            w::gap_line(ui, c);
            w::title(ui, c, "Begin anew");
            games(ui, c, actions);
            if w::wide(ui, c, "Not a Roblox game any more", None, Kind::Plain) {
                let _ = doc.edit(|s, _| {
                    s.roblox = None;
                    Ok(())
                });
            }
        });
        if p != old && doc.scene.roblox.is_some() {
            let _ = doc.edit_all_live(|s, _| {
                s.roblox = Some(Box::new(p));
                Ok(())
            });
        }
    }

    fn sending(&mut self, ui: &mut Ui, c: &Palette, r: Rect, doc: &mut Doc, actions: &mut Vec<Do>) {
        let keys = Keys::mine();
        let busy = self.sending.is_some();
        w::column(ui, "sending", r, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            w::title(ui, c, "As a file");
            w::about(
                ui,
                c,
                "Roblox Studio opens it with a double click. Publish it from there, or test it with friends.",
            );
            if w::wide(ui, c, "Make the place", Some(icon::DOWNLOAD), Kind::Main) {
                actions.push(Do::Roblox(Ask::Export));
            }
            if self.made.is_some() {
                if w::wide(
                    ui,
                    c,
                    "Open it in Roblox Studio",
                    Some(icon::PLAY),
                    Kind::Plain,
                ) {
                    actions.push(Do::Roblox(Ask::Studio));
                }
                if w::wide(ui, c, "Show its folder", Some(icon::FOLDER), Kind::Plain) {
                    actions.push(Do::Roblox(Ask::Show));
                }
            }
            w::gap_line(ui, c);
            w::title(ui, c, "Straight to Roblox");
            let (has, place) = (keys.has_key(), keys.place(&doc.root, &doc.file));
            if has {
                let mut off = false;
                ui.horizontal(|ui| {
                    w::label(ui, c, "Your key is on this PC");
                });
                off |= w::wide(ui, c, "Take the key away", Some(icon::TRASH), Kind::Plain);
                if off {
                    self.say(
                        keys.set_key("")
                            .map(|()| "The key is gone from this PC".into()),
                    );
                }
            } else {
                w::about(
                    ui,
                    c,
                    "It needs a key that you make in Roblox's Creator Hub: give it access to your game, with the permission to write and publish places. It stays on this PC, outside of your project, and AI never sees it.",
                );
                if w::wide(
                    ui,
                    c,
                    "Open the Creator Hub",
                    Some(icon::GLOBE),
                    Kind::Plain,
                ) {
                    actions.push(Do::Roblox(Ask::Web(KEYS_PAGE)));
                }
                secret(ui, c, &mut self.key, "Paste the key here");
                if !self.key.trim().is_empty()
                    && w::wide(ui, c, "Keep the key", Some(icon::LOCK), Kind::Main)
                {
                    let kept = keys.set_key(&self.key);
                    if kept.is_ok() {
                        self.key.clear();
                    }
                    self.say(kept.map(|()| "The key is kept on this PC".into()));
                }
            }
            w::label(
                ui,
                c,
                "Your game on Roblox: its address, or the number of its place",
            );
            let words = self
                .place
                .get_or_insert_with(|| place.map(|p| p.to_string()).unwrap_or_default());
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
            if w::field(ui, c, q, words, "roblox.com/games/...", None).lost_focus() {
                let words = words.clone();
                match keys.set_place(&doc.root, &doc.file, &words) {
                    Ok(p) => self.place = Some(p.map(|p| p.to_string()).unwrap_or_default()),
                    Err(e) => self.say(Err(e)),
                }
            }
            if has && place.is_some() {
                if busy {
                    w::about(ui, c, "Sending...");
                } else {
                    if w::wide(ui, c, "Send as a new version", Some(icon::SAVE), Kind::Main) {
                        (self.sure, self.said) = (false, None);
                        actions.push(Do::Roblox(Ask::Send { live: false }));
                    }
                    let words = if self.sure {
                        "Yes, players get it now"
                    } else {
                        "Publish for players"
                    };
                    if w::wide(
                        ui,
                        c,
                        words,
                        Some(icon::GLOBE),
                        if self.sure { Kind::Hot } else { Kind::Plain },
                    ) {
                        if self.sure {
                            self.said = None;
                            actions.push(Do::Roblox(Ask::Send { live: true }));
                        }
                        self.sure = !self.sure;
                    }
                }
            }
            w::gap_line(ui, c);
            w::title(ui, c, "From Roblox");
            w::about(
                ui,
                c,
                "A place or model that you have saved as a file in Roblox Studio comes in with its parts and scripts. You can also drop it on this window.",
            );
            if w::wide(ui, c, "Bring in a place", Some(icon::IMPORT), Kind::Plain) {
                actions.push(Do::Roblox(Ask::Choose));
            }
        });
    }

    fn say(&mut self, r: Result<String, String>) {
        self.said = Some(r);
    }

    /// What there is to know about the place and how sending went, at the right.
    fn report(&self, ui: &mut Ui, c: &Palette, r: Rect, doc: &Doc) {
        w::float(ui, c, r, 24.0);
        w::column(ui, "report", r.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
            look::short(
                ui.painter(),
                pos2(q.left(), q.center().y),
                &doc.scene.name,
                26.0,
                650.0,
                c.ink,
                q.width(),
            );
            match &self.said {
                Some(Ok(s)) => note(ui, c, LEAF, icon::CHECK, s),
                Some(Err(e)) => note(ui, c, RED, icon::CLOSE, e),
                None if self.sending.is_some() => note(
                    ui,
                    c,
                    BLUE,
                    icon::GLOBE,
                    "Sending the place to Roblox. You can go on working.",
                ),
                None => w::about(
                    ui,
                    c,
                    "The map, the light and your scripts become one place file, a copy for Roblox. Your scene here stays as it is.",
                ),
            }
            let notes: Vec<&String> = self
                .made
                .iter()
                .flat_map(|m| &m.1)
                .chain(&self.brought)
                .collect();
            if !notes.is_empty() {
                w::title(ui, c, "Good to know");
                for n in notes {
                    note(ui, c, ORANGE, icon::STAR, n);
                }
            }
            w::title(ui, c, "What only Roblox can show");
            for n in [
                "Several players at once, and how it feels on a phone.",
                "Sounds, pictures and animations with an id from Roblox.",
                "Saving, purchases, badges and teleports.",
            ] {
                note(ui, c, c.dots, icon::GLOBE, n);
            }
        });
    }

    /// The editor for the open script.
    fn code(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        doc: &mut Doc,
        time: f64,
        done: &mut Result<(), String>,
    ) {
        let p = w::float(ui, c, r, 24.0);
        if self.open.name.is_empty() {
            look::lines(
                &p,
                r.center(),
                Align2::CENTER_CENTER,
                "Choose a script at the left, or write a new one.",
                16.0,
                450.0,
                c.muted,
                r.width() - 80.0,
            );
            return;
        }
        let name = self.open.name.clone();
        let side = side_of(&name);
        let ready = READY.iter().find(|r| r.name == name);
        let mine = rbx::file(&doc.root, &name).is_ok_and(|f| f.exists());
        let used = doc
            .scene
            .roblox
            .as_ref()
            .is_some_and(|p| p.scripts.contains(&name));

        // Its name, where it runs, and what can be done with it.
        let y = r.top() + 34.0;
        let mut x = r.right() - 16.0;
        let mut gone = false;
        if mine {
            let words = match (self.open.sure, ready.is_some()) {
                (true, true) => "Yes, as it came",
                (true, false) => "Yes, delete it",
                (false, true) => "As it came",
                _ => "Delete",
            };
            let (a, q) = look::pill(
                ui,
                c,
                pos2(x, y - 19.0),
                true,
                38.0,
                if self.open.sure {
                    Kind::Hot
                } else {
                    Kind::Plain
                },
                None,
                words,
            );
            x = q.left() - 8.0;
            if a.clicked() {
                if self.open.sure {
                    *done = rbx::file(&doc.root, &name)
                        .and_then(|f| std::fs::remove_file(f).map_err(|e| e.to_string()));
                    gone = true;
                    if done.is_ok() && ready.is_none() && used {
                        *done = tools::take(doc, &[], std::slice::from_ref(&name));
                    }
                }
                self.open.sure = !self.open.sure;
            }
        }
        let (a, q) = look::pill(
            ui,
            c,
            pos2(x, y - 19.0),
            true,
            38.0,
            if used { Kind::Plain } else { Kind::Main },
            None,
            if used {
                "Take out of the game"
            } else {
                "Use in the game"
            },
        );
        x = q.left() - 12.0;
        if a.clicked() {
            let this = std::slice::from_ref(&name);
            *done = if used {
                tools::take(doc, &[], this)
            } else {
                tools::take(doc, this, &[])
            };
        }
        if gone {
            if ready.is_some() {
                self.open.load(doc, &name, time)
            } else {
                self.open = Open::default()
            }
            return;
        }
        let (word, about, color) = side_words(side);
        let left = r.left() + 20.0;
        p.circle_filled(pos2(left + 6.0, y), 6.0, color);
        if mine && ready.is_none() {
            let q = Rect::from_min_max(
                pos2(left + 22.0, y - 17.0),
                pos2((left + 250.0).min(x - 90.0), y + 17.0),
            );
            let a = w::field(ui, c, q, &mut self.open.title, "Its name", None);
            if a.has_focus() {
                self.open.naming = true;
            } else if std::mem::take(&mut self.open.naming) {
                *done = self.rename(doc, side, time);
            }
            look::short(
                &p,
                pos2(q.right() + 12.0, y),
                word,
                13.5,
                450.0,
                c.muted,
                (x - q.right() - 12.0).max(1.0),
            );
        } else {
            let q = look::short(
                &p,
                pos2(left + 22.0, y),
                &rbx::spoken(name.rsplit_once('.').map_or(&*name, |n| n.0)),
                17.0,
                620.0,
                c.ink,
                (x - left - 110.0).max(40.0),
            );
            look::short(
                &p,
                pos2(q.right() + 12.0, y),
                &format!(
                    "{word}{}",
                    if ready.is_some() && !mine {
                        ", ready-made. A change makes it your own"
                    } else {
                        ""
                    }
                ),
                13.5,
                450.0,
                c.muted,
                (x - q.right() - 12.0).max(1.0),
            );
        }
        ui.interact(
            Rect::from_center_size(pos2(left + 6.0, y), Vec2::splat(20.0)),
            ui.scope_id().with("side"),
            Sense::hover(),
        )
        .on_hover_ui(|ui| w::tip(ui, c, about));

        // The words themselves.
        let low = if self.log.is_empty() {
            50.0
        } else {
            50.0 + (r.height() * 0.24).clamp(90.0, 190.0)
        };
        let sheet = Rect::from_min_max(
            pos2(r.left() + 12.0, r.top() + 64.0),
            pos2(r.right() - 12.0, r.bottom() - low),
        );
        p.rect_filled(sheet, round(16.0), c.fill.gamma_multiply(0.55));
        let lines = self.open.text.split('\n').count();
        let gutter = 18.0 + 8.6 * lines.to_string().len().max(2) as f32;
        let wrong = self.open.wrong.as_ref().map(|e| e.0);
        let mut changed = false;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(sheet.shrink(6.0))
                .id_salt(("code", &name)),
            |ui| {
                ui.set_clip_rect(sheet.shrink(2.0).intersect(ui.clip_rect()));
                let port = ui.available_size();
                ScrollArea::both()
                    .id_salt("code")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| {
                            ui.painter().layout_job(painted(c, t.as_str()))
                        };
                        let marks = ui.painter().add(egui::Shape::Noop);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(gutter);
                            let edit = TextEdit::multiline(&mut self.open.text)
                                .id(ui.scope_id().with(("words", &name)))
                                .code_editor()
                                .frame(egui::Frame::NONE)
                                .margin(egui::Margin::ZERO)
                                .desired_width((port.x - gutter - 14.0).max(40.0))
                                .min_size(vec2(0.0, port.y - 14.0))
                                .clip_text(false)
                                .layouter(&mut lay)
                                .show(ui);
                            changed = edit.response.changed();
                            let seen = ui.clip_rect();
                            let mut shapes = vec![];
                            for (i, row) in edit.galley.rows.iter().enumerate() {
                                let top = edit.galley_pos.y + row.pos.y;
                                if top + 24.0 < seen.top() || top > seen.bottom() {
                                    continue;
                                }
                                let bad = wrong == Some(i + 1);
                                if bad {
                                    shapes.push(egui::Shape::rect_filled(
                                        Rect::from_min_max(
                                            pos2(seen.left(), top),
                                            pos2(seen.right(), top + 20.0),
                                        ),
                                        round(4.0),
                                        RED.gamma_multiply(0.18),
                                    ));
                                }
                                ui.painter().text(
                                    pos2(edit.galley_pos.x - 12.0, top + 10.0),
                                    Align2::RIGHT_CENTER,
                                    (i + 1).to_string(),
                                    FontId::monospace(12.0),
                                    if bad {
                                        RED
                                    } else {
                                        c.muted.gamma_multiply(0.8)
                                    },
                                );
                            }
                            ui.painter().set(marks, egui::Shape::Vec(shapes));
                        });
                    });
            },
        );
        if changed {
            self.open.check();
            *done = self.open.keep(doc);
            self.open.read = time;
        } else if time - self.open.read > 1.0 || time < self.open.read {
            self.open.read = time;
            if rbx::source(&doc.root, &name).is_ok_and(|t| t != self.open.kept) {
                self.open.load(doc, &name, time);
            }
        }

        // What is wrong with it.
        let y = r.bottom() - low + 26.0;
        let (color, words) = match (&self.open.wrong, self.open.notes.first()) {
            (Some(e), _) => (RED, e.1.clone()),
            (_, Some(n)) => (
                ORANGE,
                if self.open.notes.len() > 1 {
                    format!("{n}  ({} more)", self.open.notes.len() - 1)
                } else {
                    n.clone()
                },
            ),
            _ => (LEAF, format!("No mistakes found, {lines} lines")),
        };
        p.circle_filled(pos2(r.left() + 26.0, y), 5.0, color);
        look::short(
            &p,
            pos2(r.left() + 40.0, y),
            &words,
            13.5,
            480.0,
            c.ink,
            r.width() - 64.0,
        );
        if self.open.notes.len() > 1 {
            let q = Rect::from_min_max(
                pos2(r.left() + 16.0, y - 14.0),
                pos2(r.right() - 16.0, y + 14.0),
            );
            ui.interact(q, ui.scope_id().with("notes"), Sense::hover())
                .on_hover_ui(|ui| w::tip(ui, c, &self.open.notes.join("\n")));
        }
        if !self.log.is_empty() {
            let q = Rect::from_min_max(pos2(r.left() + 12.0, y + 20.0), r.max - vec2(12.0, 12.0));
            p.rect_filled(q, round(16.0), c.tile);
            look::text(
                &p,
                pos2(q.left() + 16.0, q.top() + 17.0),
                Align2::LEFT_CENTER,
                "The last try",
                12.5,
                600.0,
                Color32::from_gray(170),
            );
            let inside = Rect::from_min_max(q.min + vec2(16.0, 32.0), q.max - vec2(10.0, 8.0));
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(inside).id_salt("log"),
                |ui| {
                    ui.set_clip_rect(inside.intersect(ui.clip_rect()));
                    ScrollArea::vertical()
                        .id_salt("log")
                        .auto_shrink(false)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for l in &self.log {
                                let color = if l.starts_with("error") {
                                    Color32::from_rgb(0xff, 0x8a, 0x80)
                                } else if l.starts_with("warning") {
                                    Color32::from_rgb(0xff, 0xc4, 0x7a)
                                } else {
                                    Color32::from_gray(0xe4)
                                };
                                let g = ui.painter().layout(
                                    l.clone(),
                                    FontId::monospace(12.5),
                                    color,
                                    ui.available_width() - 6.0,
                                );
                                let (q, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), g.size().y),
                                    Sense::hover(),
                                );
                                ui.painter().galley(q.min, g, color);
                            }
                        });
                },
            );
        }
    }

    fn rename(&mut self, doc: &mut Doc, side: Side, time: f64) -> Result<(), String> {
        let old = self.open.name.clone();
        let wish: String = self
            .open
            .title
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let wish = wish.trim_matches('-').to_string();
        if wish.is_empty() || old == format!("{wish}.{}", side.word()) {
            self.open.title = old.rsplit_once('.').map_or(&*old, |n| n.0).into();
            return Ok(());
        }
        let new = free(doc, &wish, side);
        let move_it = rbx::file(&doc.root, &old).and_then(|from| {
            rbx::file(&doc.root, &new)
                .and_then(|to| std::fs::rename(from, to).map_err(|e| e.to_string()))
        });
        move_it?;
        if doc
            .scene
            .roblox
            .as_ref()
            .is_some_and(|p| p.scripts.contains(&old))
        {
            doc.edit(|s, _| {
                if let Some(n) = s
                    .roblox
                    .as_mut()
                    .and_then(|p| p.scripts.iter_mut().find(|n| **n == old))
                {
                    *n = new.clone();
                }
                Ok(())
            })?;
        }
        self.open.load(doc, &new, time);
        Ok(())
    }

    /// For a scene that isn't for Roblox yet.
    fn welcome(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        body: Rect,
        doc: &mut Doc,
        actions: &mut Vec<Do>,
        done: &mut Result<(), String>,
    ) {
        let wide = (body.width() * 0.44).clamp(360.0, 560.0);
        let left = Rect::from_min_size(body.min, vec2(wide, body.height()));
        let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
        w::float(ui, c, left, 24.0);
        w::column(ui, "welcome", left.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let g = look::galley(
                ui.painter(),
                "Make games for Roblox without Roblox Studio",
                27.0,
                650.0,
                c.ink,
                ui.available_width(),
            );
            let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(q.min, g, c.ink);
            w::about(
                ui,
                c,
                "Build the map with everything you know from here, write Roblox's own Luau with an editor that finds mistakes, and press Play to try it at once. At the end you get a real Roblox place.",
            );
            ui.add_space(4.0);
            if w::wide(
                ui,
                c,
                "Make the open scene a Roblox game",
                Some(icon::CUBE),
                Kind::Hot,
            ) {
                *done = doc.edit(|s, _| {
                    s.roblox = Some(Default::default());
                    Ok(())
                });
            }
            if w::wide(
                ui,
                c,
                "Bring in a place from Roblox",
                Some(icon::IMPORT),
                Kind::Plain,
            ) {
                actions.push(Do::Roblox(Ask::Choose));
            }
            match &self.said {
                Some(Err(e)) => note(ui, c, RED, icon::CLOSE, e),
                Some(Ok(s)) => note(ui, c, LEAF, icon::CHECK, s),
                None => {}
            }
            ui.add_space(4.0);
            for (path, words) in [
                (
                    icon::SCENE,
                    "The map is a scene like any other. What you build becomes parts and models.",
                ),
                (
                    icon::KEYS,
                    "Ready-made scripts for coins, checkpoints, doors, platforms, rounds and a tycoon find their things by tags.",
                ),
                (
                    icon::SPARK,
                    "AI can do all of it too. Ask for a game, and it builds, writes, tries and fixes.",
                ),
            ] {
                note(ui, c, ORANGE, path, words);
            }
        });
        w::float(ui, c, right, 24.0);
        w::column(ui, "starters", right.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            w::title(ui, c, "Or start from a game that already plays");
            games(ui, c, actions);
        });
    }
}

/// A small name with a sentence and an icon.
fn note(ui: &mut Ui, c: &Palette, color: Color32, path: &str, words: &str) {
    let g = look::galley(
        ui.painter(),
        words,
        14.0,
        430.0,
        c.ink,
        ui.available_width() - 44.0,
    );
    let (r, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), g.size().y.max(28.0) + 4.0),
        Sense::hover(),
    );
    let p = ui.painter();
    p.circle_filled(r.min + vec2(15.0, 16.0), 13.0, color.gamma_multiply(0.22));
    look::icon(p, path, r.min + vec2(15.0, 16.0), 14.0, 2.0, c.ink);
    p.galley(
        pos2(
            r.left() + 40.0,
            r.top() + 16.0 - (g.size().y * 0.5).min(10.0),
        ),
        g,
        c.ink,
    );
}

fn button(ui: &Ui, c: &Palette, q: Rect, a: &egui::Response, kind: Kind, path: &str, words: &str) {
    let (p, t) = (ui.painter(), look::lit(ui, a));
    let (fill, ink) = match kind {
        Kind::Main => (look::mix(c.main, Color32::WHITE, t * 0.13), c.on_main),
        Kind::Hot => (look::mix(ORANGE, Color32::WHITE, t * 0.13), EMBER),
        Kind::Plain => (look::hover(c, c.fill, t), c.ink),
    };
    p.rect_filled(q, round(21.0), fill);
    let g = look::galley(p, words, 14.5, 550.0, ink, f32::INFINITY);
    let x = q.center().x - (g.size().x + 26.0) * 0.5;
    look::icon(p, path, pos2(x + 8.0, q.center().y), 17.0, 2.0, ink);
    p.galley(pos2(x + 26.0, q.center().y - g.size().y * 0.5), g, ink);
    look::focus(p, a, q, 21.0);
}

/// Words that nobody should read over the shoulder.
fn secret(ui: &mut Ui, c: &Palette, t: &mut String, hint: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(r, round(w::CORNER), c.fill);
    let inside = Rect::from_min_max(
        pos2(r.left() + 12.0, r.center().y - 9.0),
        pos2(r.right() - 10.0, r.center().y + 9.0),
    );
    let edit = TextEdit::singleline(t)
        .id(ui.scope_id().with("secret"))
        .password(true)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(FontId::proportional(14.0))
        .text_color(c.ink)
        .desired_width(inside.width());
    let a = ui.put(inside, edit);
    if t.is_empty() {
        look::text(
            &p,
            pos2(inside.left(), r.center().y),
            Align2::LEFT_CENTER,
            hint,
            14.0,
            400.0,
            c.muted,
        );
    }
    if a.has_focus() {
        p.rect_stroke(
            r,
            round(w::CORNER),
            Stroke::new(2.0, ORANGE),
            StrokeKind::Inside,
        );
    }
}

/// The starter games for Roblox, as rows that can be pressed.
fn games(ui: &mut Ui, c: &Palette, actions: &mut Vec<Do>) {
    for s in crate::starters::roblox::ALL {
        let g = look::galley(
            ui.painter(),
            s.about,
            13.5,
            420.0,
            c.muted,
            ui.available_width() - 76.0,
        );
        let (q, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), g.size().y + 42.0),
            Sense::hover(),
        );
        let a = tap(ui, s.name, q);
        let p = ui.painter();
        p.rect_filled(
            q,
            round(16.0),
            look::hover(c, c.fill.gamma_multiply(0.6), look::lit(ui, &a)),
        );
        look::tile(
            p,
            c,
            Rect::from_min_size(q.min + vec2(12.0, 12.0), Vec2::splat(38.0)),
            icon::CUBE,
            Color32::WHITE,
        );
        let name = rbx::spoken(s.name.trim_start_matches("roblox-"));
        look::text(
            p,
            q.min + vec2(62.0, 20.0),
            Align2::LEFT_CENTER,
            &name,
            15.5,
            620.0,
            c.ink,
        );
        p.galley(q.min + vec2(62.0, 32.0), g, c.muted);
        look::focus(p, &a, q, 16.0);
        if a.clicked() {
            actions.push(Do::AskFirst(Next::Want(Want::Game {
                id: s.name,
                play: false,
            })));
        }
    }
}

/// A name that no script has yet.
fn free(doc: &Doc, wish: &str, side: Side) -> String {
    let taken = |n: &str| rbx::source(&doc.root, n).is_ok();
    std::iter::once(wish.to_string())
        .chain((2..).map(|i| format!("{wish}-{i}")))
        .map(|n| format!("{n}.{}", side.word()))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

impl Editor {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn roblox_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        _: &Facts,
        actions: &mut Vec<Do>,
    ) {
        let (c, time) = (self.colours, self.time);
        let here: Pos2 = head.right_center();
        super::history(ui, &c, here, doc, actions);
        let page = &mut self.roblox;
        if let Some(r) = &page.sending {
            match r.try_recv() {
                Ok(Ok(v)) => {
                    page.sending = None;
                    page.said = Some(Ok(format!(
                        "Roblox has version {} of your game. {}",
                        v["version"].as_str().unwrap_or("?"),
                        if v["live"] == true {
                            "Players get it from now on."
                        } else {
                            "Players don't see it until you publish it."
                        }
                    )));
                }
                Ok(Err(e)) => (page.sending, page.said) = (None, Some(Err(e))),
                Err(TryRecvError::Disconnected) => {
                    (page.sending, page.said) = (None, Some(Err("sending was cut off".into())))
                }
                Err(TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(250))
                }
            }
        }
        if page.scene != doc.file {
            // Another game, with scripts and a place of its own.
            (page.scene, page.place, page.sure, page.made) = (doc.file.clone(), None, false, None);
            page.open = Open::default();
        }
        let mut done = Ok(());
        if doc.scene.roblox.is_none() {
            page.welcome(ui, &c, body, doc, actions, &mut done);
        } else {
            if page.open.name.is_empty()
                && let Some(n) = doc
                    .scene
                    .roblox
                    .as_ref()
                    .and_then(|p| p.scripts.first().cloned())
            {
                page.open.load(doc, &n, time);
            }
            // AI tools may write the open script too.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            let wide = (body.width() * 0.3).clamp(300.0, 400.0);
            let left = Rect::from_min_size(body.min, vec2(wide, body.height()));
            let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
            let top = Rect::from_min_size(left.min + vec2(14.0, 12.0), vec2(wide - 28.0, 40.0));
            let inside = Rect::from_min_max(
                pos2(left.left() + 14.0, top.bottom() + 12.0),
                left.max - vec2(10.0, 12.0),
            );
            w::float(ui, &c, left, 24.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(top).id_salt("tabs"), |ui| {
                w::choice(
                    ui,
                    &c,
                    "",
                    &mut page.tab,
                    &[
                        (Tab::Scripts, "Scripts"),
                        (Tab::Settings, "Settings"),
                        (Tab::Sending, "Place"),
                    ],
                );
            });
            match page.tab {
                Tab::Scripts => page.scripts(ui, &c, inside, doc, time, &mut done),
                Tab::Settings => page.settings(ui, &c, inside, doc, actions),
                Tab::Sending => page.sending(ui, &c, inside, doc, actions),
            }
            if page.tab == Tab::Sending {
                page.report(ui, &c, right, doc);
            } else {
                page.code(ui, &c, right, doc, time, &mut done);
            }
        }
        if let Err(e) = done {
            actions.push(Do::Note(e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_lose_no_letter() {
        for text in [
            "local a = \"ä\\\"b\" -- ü\nprint(a, 0x1F, [[long\n]], `x {a}`)",
            "--[[ a\nb ]] x",
            "'open\nlocal",
            "`open",
            "[==[ never ends",
            "é -- x",
            "a[1] = [[",
            "\"\\é",
        ] {
            assert_eq!(pieces(text).iter().map(|p| p.1).collect::<String>(), text);
        }
        let all = pieces("local part = workspace.game -- done");
        assert!(
            all.contains(&(Ink::Word, "local"))
                && all.contains(&(Ink::Name, "workspace"))
                && all.contains(&(Ink::Plain, "game"))
                && all.contains(&(Ink::Comment, "-- done"))
        );
        for r in READY {
            assert_eq!(
                pieces(r.source).iter().map(|p| p.1).collect::<String>(),
                r.source
            );
        }
    }
}

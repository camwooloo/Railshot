//! The script editor for every game: a project's own scripts in `scripts/`, and those of Roblox games in `roblox/`. Which of both
//! it shows follows from the open scene.

use super::widgets::{self as w, BLUE, Kind, LEAF, ORANGE, Palette, RED, icon, look, round, tap};
use super::roblox::button;
use super::{Action as Do, Editor};
use crate::doc::Doc;
use crate::roblox::{self as rbx, Side};
use crate::{ready, script};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Color32, FontId, Rect, ScrollArea, Sense, TextEdit, Ui, Vec2, pos2, vec2};
use std::path::PathBuf;
use std::time::Duration;

const CODE: f32 = 14.0;

/// The script in the editor.
#[derive(Default)]
struct Open {
    book: Option<Book>,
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
    open: Open,
    /// What the last try-out has written.
    log: Vec<String>,
    /// Which scene the page was last shown for, and whether that was one for Roblox.
    scene: (String, bool),
}

fn line_of(e: &str) -> usize {
    e.split(':').nth(1).and_then(|n| n.parse().ok()).unwrap_or(0)
}

impl Open {
    fn load(&mut self, doc: &Doc, name: &str, time: f64) {
        let book = Book::of(doc);
        let text = book.source(doc, name).unwrap_or_default();
        *self = Self { book: Some(book), name: name.into(), title: book.stem(name).into(), kept: text.clone(), text, read: time, ..Default::default() };
        self.check();
    }
    fn check(&mut self) {
        (self.wrong, self.notes) = match self.book.unwrap_or(Book::Own).check(&self.name, &self.text) {
            Ok(n) => (None, n),
            Err(e) => (Some((line_of(&e), e)), vec![]),
        };
    }
    /// Every change goes into the file, also while there is still a mistake in it. Nothing can be lost.
    fn keep(&mut self, doc: &Doc) -> Result<(), String> {
        let path = Book::of(doc).file(doc, &self.name)?;
        std::fs::create_dir_all(path.parent().unwrap_or(&doc.root)).and_then(|_| std::fs::write(path, &self.text)).map_err(|e| format!("the script could not be saved: {e}"))?;
        self.kept = self.text.clone();
        Ok(())
    }
}

/// Whose scripts these are. Everything that differs between both kinds of games stands here.
#[derive(Clone, Copy, PartialEq)]
enum Book {
    Own,
    Roblox,
}

impl Book {
    fn of(doc: &Doc) -> Self {
        if doc.scene.roblox.is_some() { Self::Roblox } else { Self::Own }
    }
    fn file(self, doc: &Doc, name: &str) -> Result<PathBuf, String> {
        match self {
            Self::Own => script::path(&doc.scripts(), name),
            Self::Roblox => rbx::file(&doc.root, name),
        }
    }
    fn source(self, doc: &Doc, name: &str) -> Result<String, String> {
        match self {
            Self::Own => script::source(&doc.scripts(), name),
            Self::Roblox => rbx::source(&doc.root, name),
        }
    }
    fn check(self, name: &str, text: &str) -> Result<Vec<String>, String> {
        match self {
            Self::Own => script::check(name, text).map(|()| vec![]),
            Self::Roblox => rbx::check(name, text),
        }
    }
    /// The names and what they do.
    fn ready(self) -> Vec<(&'static str, String)> {
        match self {
            Self::Own => ready::ALL.iter().map(|r| (r.name, r.about())).collect(),
            Self::Roblox => rbx::READY.iter().map(|r| (r.name, r.about())).collect(),
        }
    }
    fn is_ready(self, name: &str) -> bool {
        match self {
            Self::Own => ready::find(name).is_some(),
            Self::Roblox => rbx::READY.iter().any(|r| r.name == name),
        }
    }
    /// Those of the open scene, first the ones for all of it and then those of its objects.
    fn used(self, doc: &Doc) -> Vec<String> {
        match self {
            Self::Own => {
                let mut all = doc.scene.scripts.clone();
                for s in doc.scene.objects.iter().filter_map(|o| o.script.as_ref()) {
                    if !all.contains(s) {
                        all.push(s.clone());
                    }
                }
                all
            }
            Self::Roblox => doc.scene.roblox.as_ref().map(|p| p.scripts.clone()).unwrap_or_default(),
        }
    }
    fn whole(self, doc: &Doc, name: &str) -> bool {
        match self {
            Self::Own => doc.scene.scripts.iter().any(|s| s == name),
            Self::Roblox => doc.scene.roblox.as_ref().is_some_and(|p| p.scripts.iter().any(|s| s == name)),
        }
    }
    /// The files of the project.
    fn files(self, doc: &Doc) -> Vec<String> {
        match self {
            Self::Own => doc.script_files().into_iter().filter(|n| self.file(doc, n).is_ok_and(|f| f.exists())).collect(),
            Self::Roblox => rbx::own(&doc.root),
        }
    }
    /// Let one run for the whole game, or no longer.
    fn take(self, doc: &mut Doc, name: &str, on: bool) -> Result<(), String> {
        let this = [name.to_string()];
        match self {
            Self::Own => doc.edit(|s, _| {
                s.scripts.retain(|n| n != name);
                if on {
                    s.scripts.extend(this);
                }
                Ok(())
            }),
            Self::Roblox if on => rbx::tools::take(doc, &this, &[]),
            Self::Roblox => rbx::tools::take(doc, &[], &this),
        }
    }
    /// A name that no script has yet.
    fn free(self, doc: &Doc, wish: &str, side: Side) -> String {
        let whole = |n: String| if self == Self::Roblox { format!("{n}.{}", side.word()) } else { n };
        std::iter::once(wish.to_string()).chain((2..).map(|i| format!("{wish}-{i}"))).map(whole).find(|n| self.source(doc, n).is_err()).unwrap_or_default()
    }
    /// What it is without the word for where it runs.
    fn stem(self, name: &str) -> &str {
        if self == Self::Roblox { name.rsplit_once('.').map_or(name, |n| n.0) } else { name }
    }
    /// Where it runs in the open scene, what that means, and the colour for it.
    fn place(self, doc: &Doc, name: &str) -> (String, &'static str, Color32) {
        if self == Self::Roblox {
            let (word, about, color) = side_words(side_of(name));
            return (word.into(), about, color);
        }
        let on = doc.scene.objects.iter().filter(|o| o.script.as_deref() == Some(name)).count();
        match (self.whole(doc, name), on) {
            (true, _) => ("The whole scene".into(), "Runs once for the whole scene", ORANGE),
            (_, 0) => ("Not used here".into(), "Use it for the whole scene here, or give it to an object in the object's settings", Color32::from_gray(150)),
            (_, 1) => ("One object".into(), "Runs for the object that has it", BLUE),
            (_, n) => (format!("{n} objects"), "Runs for each object that has it", BLUE),
        }
    }
}

/// What a new script of a project begins with.
const BEGINNING: &str = "-- What this script does, in a line.\n\nfunction start()\n\tprint(\"The game has started\")\nend\n\nfunction update(dt)\nend\n";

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

const WORDS: &[&str] = &["and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "self", "then", "true", "type", "until", "while"];
const NAMES: &[&str] = &["player", "input", "menu", "save", "sound", "music", "effect", "scene", "vec", "game", "workspace", "script", "task", "math", "string", "table", "Instance", "Vector3", "Vector2", "CFrame", "Color3", "UDim2", "UDim", "Enum", "TweenInfo", "RaycastParams", "Random", "print", "warn", "require", "pcall", "Ray", "BrickColor", "NumberRange", "ColorSequence", "NumberSequence", "typeof", "tostring", "tonumber", "ipairs", "pairs", "select", "os", "coroutine"];

/// The pieces of a script with what they are.
fn pieces(text: &str) -> Vec<(Ink, &str)> {
    let b = text.as_bytes();
    let (mut out, mut i): (Vec<(Ink, &str)>, usize) = (vec![], 0);
    // The end of [[ ]] and [=[ ]=] that begins here.
    let long = |from: usize| -> Option<usize> {
        let eq = b[from + 1..].iter().take_while(|c| **c == b'=').count();
        (b.get(from) == Some(&b'[') && b.get(from + 1 + eq) == Some(&b'[')).then(|| {
            let end = format!("]{}]", "=".repeat(eq));
            text[from..].find(&end).map_or(b.len(), |n| from + n + end.len())
        })
    };
    while i < b.len() {
        let from = i;
        let ink = match b[i] {
            b'-' if b.get(i + 1) == Some(&b'-') => {
                i = (b.get(i + 2) == Some(&b'[')).then(|| long(i + 2)).flatten().unwrap_or_else(|| text[i..].find('\n').map_or(b.len(), |n| i + n));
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
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_') {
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
                if !field && WORDS.contains(&word) { Ink::Word } else if !field && NAMES.contains(&word) { Ink::Name } else { Ink::Plain }
            }
            _ => {
                i += 1;
                while i < b.len() && !(b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'-' | b'"' | b'\'' | b'`' | b'[')) {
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
        job.append(words, 0.0, TextFormat { font_id: FontId::monospace(CODE), color: of(ink), line_height: Some(20.0), ..Default::default() });
    }
    job
}

fn side_of(name: &str) -> Side {
    rbx::part(name).map_or(Side::Server, |p| p.1)
}
fn side_words(s: Side) -> (&'static str, &'static str, Color32) {
    match s {
        Side::Server => ("Server", "Runs once for everybody, on Roblox's computer", ORANGE),
        Side::Client => ("Player", "Runs for each player, on their own device", BLUE),
        Side::Module => ("Shared", "Other scripts take it in with require", LEAF),
    }
}

impl Page {
    #[cfg(test)]
    pub fn open_script(&mut self, doc: &Doc, name: &str) {
        self.scene = (doc.file.clone(), doc.scene.roblox.is_some());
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
        p.rect_filled(q, round(14.0), if on { ORANGE.gamma_multiply(0.18) } else { c.fill.gamma_multiply(look::lit(ui, &t)) });
        let book = Book::of(doc);
        let (side, _, color) = book.place(doc, name);
        p.circle_filled(pos2(q.left() + 18.0, q.center().y), 5.0, color);
        let mine = book.file(doc, name).is_ok_and(|f| f.exists());
        let about = if mine || !book.is_ready(name) { side } else { format!("{side}, ready-made") };
        look::short(p, pos2(q.left() + 34.0, q.center().y - 8.0), &rbx::spoken(book.stem(name)), 14.5, 600.0, c.ink, q.width() - 46.0);
        look::short(p, pos2(q.left() + 34.0, q.center().y + 10.0), &about, 12.5, 420.0, c.muted, q.width() - 46.0);
        look::focus(p, &t, q, 14.0);
        t.clicked()
    }

    fn scripts(&mut self, ui: &mut Ui, c: &Palette, r: Rect, doc: &mut Doc, time: f64, done: &mut Result<(), String>) {
        let book = Book::of(doc);
        let used = book.used(doc);
        let mut choose = None;
        w::column(ui, "scripts", Rect::from_min_max(r.min, r.max - vec2(0.0, 100.0)), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if used.is_empty() {
                w::title(ui, c, "No scripts yet");
                w::about(ui, c, if book == Book::Roblox { "Take in a ready-made one below. They look for things with a tag, which you give them where you build. Or write your own." } else { "Take in a ready-made one below, give one to an object in its settings, or write your own. A script is a file in the folder scripts." });
            }
            for name in &used {
                if self.script(ui, c, doc, name) {
                    choose = Some(name.clone());
                }
            }
            let rest: Vec<String> = book.files(doc).into_iter().filter(|n| !used.contains(n)).collect();
            if !rest.is_empty() {
                w::label(ui, c, if book == Book::Roblox { "Not in this game" } else { "Not in this scene" });
            }
            for name in &rest {
                if self.script(ui, c, doc, name) {
                    choose = Some(name.clone());
                }
            }
        });
        let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - 90.0), r.max - vec2(4.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(foot).id_salt("script buttons"), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            let a = tap(ui, "Ready-made scripts", q);
            button(ui, c, q, &a, Kind::Main, icon::PLUS, if book == Book::Roblox { "Add a ready-made one" } else { "Ready-made ones" });
            w::menu(c, &a, 330.0, |ui| {
                ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.set_width(322.0);
                    for (name, about) in book.ready() {
                        let on = used.iter().any(|u| u == name);
                        if w::entry(ui, c, &rbx::spoken(book.stem(name)), &about, on) {
                            // One that belongs to objects is only looked at, as it does nothing for the whole scene.
                            if book == Book::Roblox {
                                *done = book.take(doc, name, true);
                            }
                            choose = Some(name.into());
                        }
                    }
                });
            });
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            let a = tap(ui, "New script", q);
            button(ui, c, q, &a, Kind::Plain, icon::COPY, "Write a new one");
            if book == Book::Own && a.clicked() {
                let name = book.free(doc, "script", Side::Server);
                *done = book.file(doc, &name).and_then(|f| std::fs::create_dir_all(doc.scripts()).and_then(|()| std::fs::write(f, BEGINNING)).map_err(|e| format!("the script could not be saved: {e}")));
                choose = Some(name);
            }
            (book == Book::Roblox).then(|| w::menu(c, &a, 300.0, |ui| {
                for side in [Side::Server, Side::Client, Side::Module] {
                    let (name, about, _) = side_words(side);
                    if w::entry(ui, c, &format!("For the {}", name.to_lowercase()), about, false) {
                        let name = book.free(doc, "script", side);
                        *done = rbx::save(&doc.root, &name, rbx::tools::beginning(side)).and_then(|_| book.take(doc, &name, true));
                        choose = Some(name);
                    }
                }
            }));
        });
        if let Some(name) = choose {
            self.open.load(doc, &name, time);
        }
    }

    /// The editor for the open script.
    fn code(&mut self, ui: &mut Ui, c: &Palette, r: Rect, doc: &mut Doc, time: f64, done: &mut Result<(), String>) {
        let p = w::float(ui, c, r, 24.0);
        if self.open.name.is_empty() {
            look::lines(&p, r.center(), Align2::CENTER_CENTER, "Choose a script at the left, or write a new one.", 16.0, 450.0, c.muted, r.width() - 80.0);
            return;
        }
        let name = self.open.name.clone();
        let book = Book::of(doc);
        let (mine, ready, used) = (book.file(doc, &name).is_ok_and(|f| f.exists()), book.is_ready(&name), book.whole(doc, &name));

        // Its name, where it runs, and what can be done with it.
        let y = r.top() + 34.0;
        let mut x = r.right() - 16.0;
        let mut gone = false;
        if mine {
            let words = match (self.open.sure, ready) {
                (true, true) => "Yes, as it came",
                (true, false) => "Yes, delete it",
                (false, true) => "As it came",
                _ => "Delete",
            };
            let (a, q) = look::pill(ui, c, pos2(x, y - 19.0), true, 38.0, if self.open.sure { Kind::Hot } else { Kind::Plain }, None, words);
            x = q.left() - 8.0;
            if a.clicked() {
                if self.open.sure {
                    *done = book.file(doc, &name).and_then(|f| std::fs::remove_file(f).map_err(|e| e.to_string()));
                    gone = true;
                    if done.is_ok() && !ready && used {
                        *done = book.take(doc, &name, false);
                    }
                }
                self.open.sure = !self.open.sure;
            }
        }
        let (a, q) = look::pill(ui, c, pos2(x, y - 19.0), true, 38.0, if used { Kind::Plain } else { Kind::Main }, None, match (book, used) {
            (Book::Roblox, true) => "Take out of the game",
            (Book::Roblox, false) => "Use in the game",
            (_, true) => "Not for the whole scene",
            _ => "Use for the whole scene",
        });
        x = q.left() - 12.0;
        if a.clicked() {
            *done = book.take(doc, &name, !used);
        }
        if gone {
            if ready { self.open.load(doc, &name, time) } else { self.open = Open::default() }
            return;
        }
        let (word, about, color) = book.place(doc, &name);
        let left = r.left() + 20.0;
        p.circle_filled(pos2(left + 6.0, y), 6.0, color);
        if mine && !ready {
            let q = Rect::from_min_max(pos2(left + 22.0, y - 17.0), pos2((left + 250.0).min(x - 90.0), y + 17.0));
            let a = w::field(ui, c, q, &mut self.open.title, "Its name", None);
            if a.has_focus() {
                self.open.naming = true;
            } else if std::mem::take(&mut self.open.naming) {
                *done = self.rename(doc, time);
            }
            look::short(&p, pos2(q.right() + 12.0, y), &word, 13.5, 450.0, c.muted, (x - q.right() - 12.0).max(1.0));
        } else {
            let q = look::short(&p, pos2(left + 22.0, y), &rbx::spoken(book.stem(&name)), 17.0, 620.0, c.ink, (x - left - 110.0).max(40.0));
            look::short(&p, pos2(q.right() + 12.0, y), &format!("{word}{}", if ready && !mine { ", ready-made. A change makes it your own" } else { "" }), 13.5, 450.0, c.muted, (x - q.right() - 12.0).max(1.0));
        }
        ui.interact(Rect::from_center_size(pos2(left + 6.0, y), Vec2::splat(20.0)), ui.scope_id().with("side"), Sense::hover()).on_hover_ui(|ui| w::tip(ui, c, about));

        // The words themselves.
        let low = if self.log.is_empty() { 50.0 } else { 50.0 + (r.height() * 0.24).clamp(90.0, 190.0) };
        let sheet = Rect::from_min_max(pos2(r.left() + 12.0, r.top() + 64.0), pos2(r.right() - 12.0, r.bottom() - low));
        p.rect_filled(sheet, round(16.0), c.fill.gamma_multiply(0.55));
        let lines = self.open.text.split('\n').count();
        let gutter = 18.0 + 8.6 * lines.to_string().len().max(2) as f32;
        let wrong = self.open.wrong.as_ref().map(|e| e.0);
        let mut changed = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(sheet.shrink(6.0)).id_salt(("code", &name)), |ui| {
            ui.set_clip_rect(sheet.shrink(2.0).intersect(ui.clip_rect()));
            let port = ui.available_size();
            ScrollArea::both().id_salt("code").auto_shrink(false).show(ui, |ui| {
                let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| ui.painter().layout_job(painted(c, t.as_str()));
                let marks = ui.painter().add(egui::Shape::Noop);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(gutter);
                    let edit = TextEdit::multiline(&mut self.open.text).id(ui.scope_id().with(("words", &name))).code_editor().frame(egui::Frame::NONE).margin(egui::Margin::ZERO)
                        .desired_width((port.x - gutter - 14.0).max(40.0)).min_size(vec2(0.0, port.y - 14.0)).clip_text(false).layouter(&mut lay).show(ui);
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
                            shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(seen.left(), top), pos2(seen.right(), top + 20.0)), round(4.0), RED.gamma_multiply(0.18)));
                        }
                        ui.painter().text(pos2(edit.galley_pos.x - 12.0, top + 10.0), Align2::RIGHT_CENTER, (i + 1).to_string(), FontId::monospace(12.0), if bad { RED } else { c.muted.gamma_multiply(0.8) });
                    }
                    ui.painter().set(marks, egui::Shape::Vec(shapes));
                });
            });
        });
        if changed {
            self.open.check();
            *done = self.open.keep(doc);
            self.open.read = time;
        } else if time - self.open.read > 1.0 || time < self.open.read {
            self.open.read = time;
            if book.source(doc, &name).is_ok_and(|t| t != self.open.kept) {
                self.open.load(doc, &name, time);
            }
        }

        // What is wrong with it.
        let y = r.bottom() - low + 26.0;
        let (color, words) = match (&self.open.wrong, self.open.notes.first()) {
            (Some(e), _) => (RED, e.1.clone()),
            (_, Some(n)) => (ORANGE, if self.open.notes.len() > 1 { format!("{n}  ({} more)", self.open.notes.len() - 1) } else { n.clone() }),
            _ => (LEAF, format!("No mistakes found, {lines} lines")),
        };
        p.circle_filled(pos2(r.left() + 26.0, y), 5.0, color);
        look::short(&p, pos2(r.left() + 40.0, y), &words, 13.5, 480.0, c.ink, r.width() - 64.0);
        if self.open.notes.len() > 1 {
            let q = Rect::from_min_max(pos2(r.left() + 16.0, y - 14.0), pos2(r.right() - 16.0, y + 14.0));
            ui.interact(q, ui.scope_id().with("notes"), Sense::hover()).on_hover_ui(|ui| w::tip(ui, c, &self.open.notes.join("\n")));
        }
        if !self.log.is_empty() {
            let q = Rect::from_min_max(pos2(r.left() + 12.0, y + 20.0), r.max - vec2(12.0, 12.0));
            p.rect_filled(q, round(16.0), c.tile);
            look::text(&p, pos2(q.left() + 16.0, q.top() + 17.0), Align2::LEFT_CENTER, "The last try", 12.5, 600.0, Color32::from_gray(170));
            let inside = Rect::from_min_max(q.min + vec2(16.0, 32.0), q.max - vec2(10.0, 8.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inside).id_salt("log"), |ui| {
                ui.set_clip_rect(inside.intersect(ui.clip_rect()));
                ScrollArea::vertical().id_salt("log").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for l in &self.log {
                        let color = if l.starts_with("error") { Color32::from_rgb(0xff, 0x8a, 0x80) } else if l.starts_with("warning") { Color32::from_rgb(0xff, 0xc4, 0x7a) } else { Color32::from_gray(0xe4) };
                        let g = ui.painter().layout(l.clone(), FontId::monospace(12.5), color, ui.available_width() - 6.0);
                        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
                        ui.painter().galley(q.min, g, color);
                    }
                });
            });
        }
    }

    fn rename(&mut self, doc: &mut Doc, time: f64) -> Result<(), String> {
        let (old, book) = (self.open.name.clone(), Book::of(doc));
        let wish: String = self.open.title.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).collect();
        let wish = wish.trim_matches('-').to_string();
        self.open.title = book.stem(&old).into();
        if wish.is_empty() || wish == book.stem(&old) {
            return Ok(());
        }
        // Other scenes find it by its name.
        if let Some(other) = doc.scenes().into_iter().filter(|s| *s != doc.file).find(|s| std::fs::read_to_string(doc.root.join("scenes").join(format!("{s}.json"))).is_ok_and(|t| t.contains(&format!("\"{old}\"")))) {
            return Err(format!("the scene {other} uses this script too, so it keeps its name"));
        }
        let new = book.free(doc, &wish, side_of(&old));
        std::fs::rename(book.file(doc, &old)?, book.file(doc, &new)?).map_err(|e| e.to_string())?;
        doc.edit(|s, _| {
            let names = match &mut s.roblox {
                Some(p) => p.scripts.iter_mut(),
                None => s.scripts.iter_mut(),
            };
            names.filter(|n| **n == old).for_each(|n| n.clone_from(&new));
            if s.roblox.is_none() {
                s.objects.iter_mut().filter_map(|o| o.script.as_mut()).filter(|n| **n == old).for_each(|n| n.clone_from(&new));
            }
            Ok(())
        })?;
        self.open.load(doc, &new, time);
        Ok(())
    }
}

impl Editor {
    pub(super) fn scripts_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, actions: &mut Vec<Do>) {
        let (c, time) = (self.colours, self.time);
        super::history(ui, &c, head.right_center(), doc, actions);
        let (page, book) = (&mut self.scripts, Book::of(doc));
        let here = (doc.file.clone(), book == Book::Roblox);
        if page.scene != here {
            (page.scene, page.open) = (here, Open::default());
            page.log.clear();
        }
        if page.open.name.is_empty()
            && let Some(n) = book.used(doc).first().or(book.files(doc).first())
        {
            page.open.load(doc, n, time);
        }
        // AI tools may write the open script too.
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let wide = (body.width() * 0.26).clamp(270.0, 360.0);
        let left = Rect::from_min_size(body.min, vec2(wide, body.height()));
        let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
        w::float(ui, &c, left, 24.0);
        let mut done = Ok(());
        page.scripts(ui, &c, left.shrink2(vec2(12.0, 14.0)), doc, time, &mut done);
        page.code(ui, &c, right, doc, time, &mut done);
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
        for text in ["local a = \"ä\\\"b\" -- ü\nprint(a, 0x1F, [[long\n]], `x {a}`)", "--[[ a\nb ]] x", "'open\nlocal", "`open", "[==[ never ends", "é -- x", "a[1] = [[", "\"\\é"] {
            assert_eq!(pieces(text).iter().map(|p| p.1).collect::<String>(), text);
        }
        let all = pieces("local part = workspace.game -- done");
        assert!(all.contains(&(Ink::Word, "local")) && all.contains(&(Ink::Name, "workspace")) && all.contains(&(Ink::Plain, "game")) && all.contains(&(Ink::Comment, "-- done")));
        for r in rbx::READY {
            assert_eq!(pieces(r.source).iter().map(|p| p.1).collect::<String>(), r.source);
        }
    }
}

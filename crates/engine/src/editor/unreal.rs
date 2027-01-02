//! The page that brings games and projects over from Unreal Engine.

use super::roblox::{button, note, secret};
use super::widgets::{self as w, BLUE, Kind, LEAF, LINE, ORANGE, Palette, RED, icon, look, round, tap};
use super::inside::Look;
use super::{Action as Do, Editor, Facts, Next};
use crate::doc::Doc;
use crate::unreal::code::{self, Code};
use crate::unreal::packed;
use railshot_unreal::archive;
use crate::unreal::{Job, Made, Order, Outcome, Shown, version};
use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use railshot_front::home::Want;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the window has to do for this page.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A game or a project, chosen by the person.
    Choose(What),
    /// The same game once more.
    Again(PathBuf, What),
    /// The folder that a file is in.
    Show(PathBuf),
    /// Play the sound that is being looked at, or stop it.
    Listen(bool),
}

/// How much of a game the person wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// Open it, to pick single things.
    Look,
    All,
    /// What it does, written out for AI tools.
    Code,
    Usmap,
}

#[derive(Default)]
pub struct Page {
    version: String,
    key: String,
    /// What the person wanted of the game, to go on with once its key is there.
    what: Option<What>,
    more: bool,
    job: Option<Job>,
    /// What is being brought in, or was the last time.
    pub source: Option<PathBuf>,
    pub made: Option<Made>,
    usmap: Option<PathBuf>,
    pub code: Option<Code>,
    copied: bool,
    /// What the person can pass on when it went wrong.
    report: String,
    pub said: Option<Result<String, String>>,
    /// A game that is open, to pick single things from.
    pub inside: Option<Look>,
}

impl Page {
    pub fn busy(&self) -> Option<Shown> {
        self.job.as_ref().map(|j| j.progress.now())
    }
    pub fn usmap(&self) -> Option<&PathBuf> {
        self.usmap.as_ref()
    }
    pub fn stop(&self) {
        if let Some(j) = &self.job {
            j.progress.stop();
        }
    }

    /// Begin with what the person has chosen and written on this page.
    pub fn choose(&mut self, source: &Path, root: &Path, what: What) -> Result<(), String> {
        // A key belongs to one game.
        if self.source.as_deref() != Some(source) {
            self.key.clear();
        }
        self.what = Some(what);
        let mut order = Order::new(source.into(), root.into());
        (order.only_usmap, order.only_code, order.look) = (what == What::Usmap, what == What::Code, what == What::Look);
        if !self.version.trim().is_empty() {
            order.version = Some(version(&self.version)?);
        }
        order.key = Some(self.key.trim().to_string()).filter(|k| !k.is_empty());
        self.begin(order)
    }
    /// The game that is open to pick from.
    pub fn open_game(&self) -> Option<&crate::unreal::inside::Inside> {
        self.inside.as_ref().map(|l| &l.game)
    }
    pub fn begin(&mut self, order: Order) -> Result<(), String> {
        if self.job.is_some() {
            return Err("something from Unreal is being brought in already. Wait for it, or stop it".into());
        }
        (self.made, self.usmap, self.code, self.copied, self.said, self.source) = (None, None, None, false, None, Some(order.source.clone()));
        self.job = Some(Job::start(order));
        Ok(())
    }

    /// Brings in some things of the game that is open.
    pub fn take(&mut self, game: &crate::unreal::inside::Inside, chosen: Vec<usize>, root: PathBuf) -> Result<(), String> {
        if self.job.is_some() {
            return Err("something from Unreal is being brought in already. Wait for it, or stop it".into());
        }
        if chosen.is_empty() {
            return Err("nothing was picked".into());
        }
        (self.made, self.said) = (None, None);
        self.job = Some(game.take(chosen, root)?);
        Ok(())
    }
    /// Another page is open, so that nothing is looked at here.
    pub fn put_away(&mut self, doc: &mut Doc) {
        if let Some(l) = self.inside.as_mut().filter(|l| l.on_stage()) {
            l.put_away();
            super::inside::away(doc, None);
        }
    }
    /// The open game is closed.
    pub fn leave(&mut self) {
        (self.inside, self.made, self.said, self.source) = (None, None, None, None);
    }

    /// Takes what the work has made, once it is done.
    pub fn look(&mut self, doc: &mut Doc) {
        let Some(answer) = self.job.as_ref().and_then(Job::answer) else { return };
        self.report = self.job.take().zip(self.source.as_ref()).map(|(j, s)| j.report(s)).unwrap_or_default();
        self.said = Some(match answer {
            Ok(Outcome::Usmap(u)) => {
                let words = format!("The usmap has {} types{}", u.types, u.unreal.map(|v| format!(", from Unreal {v}")).unwrap_or_default());
                self.usmap = Some(u.file);
                Ok(words)
            }
            Ok(Outcome::Code(c, notes)) => {
                let words = written(&c);
                self.code = Some(c);
                self.made = Some(Made { notes, ..Default::default() }).filter(|m| !m.notes.is_empty());
                Ok(words)
            }
            Ok(Outcome::Inside(i)) => {
                let words = format!("{} is open, with {} things to pick from", i.game, i.items.len());
                super::inside::away(doc, None);
                let mut l = Look::new(*i);
                l.report = self.report.clone();
                self.inside = Some(l);
                Ok(words)
            }
            Ok(Outcome::Game(m)) => {
                doc.renew(&m.models);
                let parts = [(m.models.len(), "model"), (m.movements, "animation"), (m.materials, "material"), (m.pictures, "picture"), (m.sounds, "sound"), (m.lights, "light")];
                let parts: Vec<String> = parts.into_iter().filter(|p| p.0 > 0).map(|(n, w)| format!("{n} {w}{}", if n == 1 { "" } else { "s" })).collect();
                let all = match parts.split_last() {
                    Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
                    Some((last, _)) => last.clone(),
                    None => "nothing that could be read".into(),
                };
                let words = if self.inside.is_some() { format!("In your project now: {all}") } else { format!("{} is here, with {all}", m.game) };
                if let Some(l) = &mut self.inside {
                    l.arrived(&m);
                }
                self.code = m.code.clone();
                self.made = Some(m);
                Ok(words)
            }
            Err(e) if e == crate::unreal::STOPPED => {
                self.report.clear();
                Err("Stopped. What was made until then is still in the project".into())
            }
            Err(e) => Err(e),
        });
        if let (Some(l), Some(said)) = (&mut self.inside, &self.said) {
            l.told = (l.told.is_some() || self.made.is_some() || said.is_err()).then(|| (said.clone(), self.made.as_ref().map_or(vec![], |m| m.notes.clone())));
        }
    }

    #[cfg(test)]
    pub fn show(&mut self, doc: &mut Doc, state: usize) {
        *self = Self::default();
        super::inside::away(doc, None);
        match state {
            18 | 19 => {
                (self.source, self.said) = (Some("MyGame.exe".into()), Some(Err(if state == 18 { archive::NEEDS_KEY } else { archive::WRONG_KEY }.into())));
                self.key = if state == 18 { "" } else { "not the right one" }.into();
                return;
            }
            _ => {}
        }
        match state % 9 {
            n @ 5.. => self.inside = Some(Look::pretend(doc, n - 5)),
            1 => self.job = Some(Job::pretend("Material 48 of 120: M_Wall_Brick", 0.57)),
            2 => {
                self.made = Some(Made { game: "My Game".into(), scenes: vec!["my-game-harbour".into(), "my-game-main-menu".into()], models: vec![String::new(); 214], materials: 120, objects: 1480, lights: 36, notes: vec!["harbour: these parts of the level don't come across: 3 × BP_Door_C, Landscape".into()], ..Default::default() });
                self.source = Some("MyGame.exe".into());
                self.said = Some(Ok("My Game is here, with 214 models, 120 materials and 36 lights".into()));
            }
            4 => {
                let code = Code { game: "My Game".into(), folder: "unreal/my-game".into(), types: 84, blueprints: 126, functions: 903, data: 31, source: None };
                (self.said, self.code) = (Some(Ok(written(&code))), Some(code));
            }
            3 => (self.more, self.report, self.source, self.said) = (true, "Railshot".into(), Some("MyGame.exe".into()), Some(Err("this game is encrypted, and Railshot doesn't open games that somebody has locked".into()))),
            _ => {}
        }
    }

    fn order(&mut self, ui: &mut Ui, c: &Palette, actions: &mut Vec<Do>) {
        let g = look::galley(ui.painter(), "Bring your Unreal game into Railshot", 27.0, 650.0, c.ink, ui.available_width());
        let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(q.min, g, c.ink);
        w::about(ui, c, "Open a packaged game, its .exe, and pick the models, characters, animations, materials, pictures and sounds that you want. Or bring everything in, and every level becomes a scene that you can open.");
        ui.add_space(4.0);
        if let Some(now) = self.busy() {
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            look::text(ui.painter(), q.left_bottom() + vec2(2.0, 0.0), Align2::LEFT_BOTTOM, &format!("{:.0}%", now.part * 100.0), 34.0, 650.0, c.ink);
            let took: f32 = now.steps.iter().map(|s| s.1).sum();
            look::text(ui.painter(), q.right_bottom() - vec2(2.0, 5.0), Align2::RIGHT_BOTTOM, &time(took), 14.0, 450.0, c.muted);
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
            ui.painter().rect_filled(q, round(7.0), c.fill);
            let full = Rect::from_min_size(q.min, vec2((q.width() * now.part).max(14.0), 14.0));
            ui.painter().rect_filled(full, round(7.0), ORANGE);
            // A light that runs along tells that it is still at work, also while one step takes long.
            let x = q.left() + (ui.input(|i| i.time) as f32 * 0.5).fract() * (q.width() + 60.0) - 60.0;
            let shine = Rect::from_min_size(pos2(x, q.top()), vec2(60.0, 14.0)).intersect(q);
            if shine.width() > 14.0 {
                ui.painter().rect_filled(shine, round(7.0), if c.dark { egui::Color32::from_white_alpha(46) } else { egui::Color32::from_white_alpha(120) });
            }
            w::about(ui, c, &now.words);
            w::about(ui, c, "You can go on working on other pages meanwhile.");
            if w::wide(ui, c, "Stop", Some(icon::STOP), Kind::Plain) {
                self.stop();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        } else {
            for (name, path, kind, what) in [
                ("See what is in a game, and pick from it", icon::SEARCH, Kind::Hot, What::Look),
                ("Bring in everything of a game or project", icon::IMPORT, Kind::Main, What::All),
                ("Only its code, for your AI to convert", icon::SPARK, Kind::Plain, What::Code),
                ("Only make the usmap of a game", icon::SCRIPT, Kind::Plain, What::Usmap),
            ] {
                if w::wide(ui, c, name, Some(path), kind) {
                    actions.push(Do::Unreal(Ask::Choose(what)));
                }
            }
            w::about(ui, c, "Picking needs the packaged game, its .exe. Of a whole game, the project is the better choice if you have it: your own Unreal Editor then writes everything out, in the background.");
            w::switch(ui, c, "More settings", "For your own games whose version can't be told", &mut self.more);
            if self.more {
                w::label(ui, c, "Unreal's version, if it can't be told from the game");
                let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
                w::field(ui, c, q, &mut self.version, "Such as 5.4", None);
            }
        }
        ui.add_space(4.0);
        note(ui, c, ORANGE, icon::LOCK, "Only for games and projects that you made, or have the rights to. Railshot doesn't look for keys and doesn't get around any protection.");
    }

    /// Every step of the work, with what is done and what is going on.
    fn steps(ui: &mut Ui, c: &Palette, now: &Shown) {
        w::title(ui, c, "What is happening");
        for (i, (name, seconds)) in now.steps.iter().enumerate() {
            let last = i + 1 == now.steps.len();
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let (p, at) = (ui.painter(), pos2(r.left() + 15.0, r.center().y));
            if last {
                p.circle_stroke(at, 11.0, egui::Stroke::new(2.5, c.fill));
                let turn = ui.input(|i| i.time) as f32 * 4.0;
                let arc = (0..=12).map(|k| at + 11.0 * egui::Vec2::angled(turn + k as f32 * 0.13)).collect();
                p.add(egui::Shape::line(arc, egui::Stroke::new(2.5, ORANGE)));
            } else {
                p.circle_filled(at, 13.0, LEAF.gamma_multiply(0.22));
                look::icon(p, icon::CHECK, at, 14.0, 2.0, c.ink);
            }
            look::text(p, pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, name, 14.5, if last { 600.0 } else { 430.0 }, c.ink);
            look::text(p, pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, &time(*seconds), 13.0, 430.0, c.muted);
        }
    }

    /// What the person can do with a game's code: hand it to their AI.
    fn for_ai(&mut self, ui: &mut Ui, c: &Palette, actions: &mut Vec<Do>, root: &Path) {
        let Some(code) = &self.code else { return };
        w::title(ui, c, "Have your AI convert it");
        let folder = &code.folder;
        w::about(ui, c, &format!("What the game does is written out in the folder {folder}. Copy the sentence and paste it to Claude, or another AI that is connected."));
        if code.source.is_some() {
            note(ui, c, LEAF, icon::CHECK, "Your original C++ was found in the project's Source folder, and your AI can read all of it.");
        } else if code.types > 0 {
            note(ui, c, ORANGE, icon::STAR, "A packaged game only has the names, variables and functions of its C++, not what is inside the functions. If you have the project, choose its .uproject, and your AI gets the real C++.");
        }
        if w::wide(ui, c, if self.copied { "Copied. Paste it to your AI" } else { "Copy what to say to your AI" }, Some(if self.copied { icon::CHECK } else { icon::COPY }), Kind::Main) {
            ui.ctx().copy_text(code::wish(root, code));
            self.copied = true;
        }
        if w::wide(ui, c, "Show its folder", Some(icon::FOLDER), Kind::Plain) {
            actions.push(Do::Unreal(Ask::Show(root.join(folder).join("README.md"))));
        }
    }

    /// The game is encrypted in Unreal's own way. Whoever made it has its key.
    fn ask_key(&mut self, ui: &mut Ui, c: &Palette, e: &str, actions: &mut Vec<Do>) {
        let g = look::galley(ui.painter(), "This game is encrypted", 27.0, 650.0, c.ink, ui.available_width());
        let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(q.min, g, c.ink);
        if e == archive::NEEDS_KEY {
            note(ui, c, ORANGE, icon::LOCK, "It was locked with Unreal's own encryption when it was packaged. If it is yours, put in its key to open it.");
        } else {
            note(ui, c, RED, icon::CLOSE, &sentence(e));
        }
        w::label(ui, c, "The key of your game");
        secret(ui, c, &mut self.key, "0x and 64 digits, or 44 letters");
        let sent = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ready = !self.key.trim().is_empty();
        if (w::wide(ui, c, "Open it with this key", Some(icon::LOCK), if ready { Kind::Hot } else { Kind::Plain }) || sent) && ready && let Some(from) = &self.source {
            actions.push(Do::Unreal(Ask::Again(from.clone(), self.what.unwrap_or(What::Look))));
        }
        w::title(ui, c, "Where to find it");
        w::about(ui, c, "Open your project in Unreal, then Project Settings, Crypto, Encryption Key. The same key stands in your project's folder in Config/DefaultCrypto.ini, after EncryptionKey.");
        note(ui, c, LEAF, icon::CHECK, "The key stays in this window until you close Railshot or open another game. It isn't saved, and AI tools never see it.");
        note(ui, c, BLUE, icon::STAR, "Railshot doesn't look for keys. Without the key, the .uproject of your own project works too.");
    }

    fn result(&mut self, ui: &mut Ui, c: &Palette, actions: &mut Vec<Do>, root: &Path) {
        if let Some(now) = self.busy() {
            return Self::steps(ui, c, &now);
        }
        match &self.said {
            Some(Ok(s)) => note(ui, c, LEAF, icon::CHECK, s),
            Some(Err(e)) if packed::locked(e) => {
                let e = e.clone();
                return self.ask_key(ui, c, &e, actions);
            }
            Some(Err(e)) if self.report.is_empty() => note(ui, c, RED, icon::CLOSE, &sentence(e)),
            Some(Err(e)) => {
                // Nothing of what usually stands here, or it looks as if nothing had happened.
                let g = look::galley(ui.painter(), "This couldn't be opened", 27.0, 650.0, c.ink, ui.available_width());
                let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(q.min, g, c.ink);
                note(ui, c, RED, icon::CLOSE, &sentence(e));
                w::title(ui, c, "What works");
                note(ui, c, LEAF, icon::CUBE, "A game that you packaged yourself in Unreal: choose the .exe in the folder that it made.");
                note(ui, c, LEAF, icon::FOLDER, "The .uproject of your own project, with Unreal installed on this computer. Press \"Bring in everything\" for it.");
                note(ui, c, ORANGE, icon::LOCK, "Games by others that are protected or encrypted stay closed here, and Railshot doesn't get around that.");
                w::title(ui, c, "Is it your own game?");
                w::about(ui, c, "Then copy a short report and paste it where you ask for help. It says which archives were found and what couldn't be read, and holds no key and none of the game's content.");
                if w::wide(ui, c, if self.copied { "Copied" } else { "Copy the report" }, Some(if self.copied { icon::CHECK } else { icon::COPY }), Kind::Plain) {
                    ui.ctx().copy_text(format!("{}{e}\n", self.report));
                    self.copied = true;
                }
                return;
            }
            None => {}
        }
        // Whoever has opened a game wants to see what is in it, whatever they pressed first.
        if let (Some(from), Some(Ok(_))) = (&self.source, &self.said)
            && from.extension().is_none_or(|e| !e.eq_ignore_ascii_case("uproject"))
            && w::wide(ui, c, "See all its models, pictures and sounds", Some(icon::SEARCH), Kind::Hot)
        {
            actions.push(Do::Unreal(Ask::Again(from.clone(), What::Look)));
        }
        if let Some(f) = &self.usmap {
            w::about(ui, c, &f.display().to_string());
            if w::wide(ui, c, "Show its folder", Some(icon::FOLDER), Kind::Plain) {
                actions.push(Do::Unreal(Ask::Show(f.clone())));
            }
            w::title(ui, c, "What you can do with it");
            w::about(ui, c, "The usmap is a list of names and settings. What the game does is in its Blueprints and its C++, and Railshot can write that out for your AI to convert.");
            if let Some(from) = &self.source
                && w::wide(ui, c, "Write out its code for your AI", Some(icon::SPARK), Kind::Main)
            {
                actions.push(Do::Unreal(Ask::Again(from.clone(), What::Code)));
            }
            return;
        }
        self.for_ai(ui, c, actions, root);
        let Some(m) = &self.made else {
            if self.code.is_some() {
                return;
            }
            w::title(ui, c, "What comes across");
            for (path, words) in [
                (icon::SCENE, "Levels, with everything where it stood, the sun, the lamps and where the player starts."),
                (icon::CUBE, "Models with their real size, and characters with their bones and animations. Nanite models come in the simpler shape that Unreal keeps of them."),
                (icon::SPARK, "What the game does, as text that your AI can read and convert: its Blueprints, its tables, and its C++."),
                (icon::LOOK, "Materials with their colours, bumps, shine and glow, as close as Railshot can draw them. Also single pictures."),
                (icon::MUSIC, "Sounds and music, also those that Unreal has packed in its own way."),
            ] {
                note(ui, c, LEAF, path, words);
            }
            w::title(ui, c, "What doesn't, yet");
            for (path, words) in [
                (icon::SCRIPT, "Blueprints and C++ don't run here by themselves. Your AI writes the same rules for Railshot. From a packaged game it only sees the outline of the C++, and from a project all of it."),
                (icon::LAND, "Landscapes, effects and menus, and animations that are only mixed into others. Sounds packed as Opus or by other programs, such as Wwise."),
            ] {
                note(ui, c, BLUE, path, words);
            }
            if !cfg!(feature = "oodle") {
                note(ui, c, BLUE, icon::LOCK, "Packaged games that are compressed with Oodle, and most are. Choose the project instead, or turn off \"Compress\" in its packaging settings and package it again.");
            }
            w::about(ui, c, "A usmap is the list of everything that a game's files can hold. Railshot makes it from the .exe by itself, and other tools can use it too.");
            return;
        };
        if !m.scenes.is_empty() {
            w::title(ui, c, if m.scenes.len() == 1 { "Your level" } else { "Your levels" });
        }
        for s in &m.scenes {
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
            let a = tap(ui, &format!("open {s}"), q);
            button(ui, c, q, &a, Kind::Plain, icon::SCENE, s);
            if a.clicked() {
                actions.push(Do::AskFirst(Next::Want(Want::Scene { name: s.clone(), play: false })));
            }
        }
        if !m.notes.is_empty() {
            w::title(ui, c, "Good to know");
            for n in &m.notes {
                note(ui, c, ORANGE, icon::STAR, n);
            }
        }
    }
}

fn written(c: &Code) -> String {
    let mut all = vec![];
    for (n, one, many) in [(c.types, "C++ type", "C++ types"), (c.blueprints, "Blueprint", "Blueprints"), (c.data, "file with its numbers", "files with its numbers")] {
        if n > 0 {
            all.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    if all.is_empty() { format!("The C++ of {} is ready for your AI", c.game) } else { format!("The code of {} is ready for your AI: {}", c.game, all.join(", ")) }
}
/// Reasons begin small, because they often stand in the middle of a sentence.
fn sentence(e: &str) -> String {
    let mut all = e.chars();
    let out: String = all.next().into_iter().flat_map(char::to_uppercase).chain(all).collect();
    if out.ends_with(['.', '!', '?']) { out } else { out + "." }
}
/// How long something took, for people.
fn time(seconds: f32) -> String {
    let s = seconds as u32;
    if s < 60 { format!("{s} s") } else { format!("{}:{:02} min", s / 60, s % 60) }
}

impl Editor {
    pub(super) fn unreal_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Do>) {
        let c = self.colours;
        super::history(ui, &c, head.right_center(), doc, actions);
        self.unreal.look(doc);
        if self.unreal.inside.is_some() {
            return self.inside_page(ui, body, doc, facts, actions);
        }
        let root = doc.root.clone();
        let page = &mut self.unreal;
        let wide = (body.width() * 0.42).clamp(340.0, 520.0);
        let left = Rect::from_min_size(body.min, vec2(wide, body.height()));
        let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
        w::float(ui, &c, left, 24.0);
        w::column(ui, "unreal order", left.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            page.order(ui, &c, actions);
        });
        w::float(ui, &c, right, 24.0);
        w::column(ui, "unreal result", right.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if let Some(s) = page.source.as_ref().and_then(|s| s.file_name()) {
                let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                look::text(ui.painter(), q.left_center(), Align2::LEFT_CENTER, &s.to_string_lossy(), 20.0, 650.0, c.ink);
            }
            page.result(ui, &c, actions, &root);
        });
    }
}

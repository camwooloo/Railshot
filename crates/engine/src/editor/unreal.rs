//! The page that brings games and projects over from Unreal Engine.

use super::roblox::{button, note, secret};
use super::widgets::{self as w, BLUE, Kind, LEAF, LINE, ORANGE, Palette, RED, icon, look, round, tap};
use super::{Action as Do, Editor, Next};
use crate::doc::Doc;
use crate::unreal::{Job, Made, Order, Outcome, version};
use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use railshot_front::home::Want;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the window has to do for this page.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A game or a project, chosen by the person. Only its usmap when that is all they want.
    Choose { usmap: bool },
    /// The folder with the usmap.
    Show(PathBuf),
}

#[derive(Default)]
pub struct Page {
    version: String,
    key: String,
    more: bool,
    job: Option<Job>,
    /// What is being brought in, or was the last time.
    pub source: Option<PathBuf>,
    pub made: Option<Made>,
    usmap: Option<PathBuf>,
    pub said: Option<Result<String, String>>,
}

impl Page {
    pub fn busy(&self) -> Option<(String, f32)> {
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
    pub fn choose(&mut self, source: &Path, root: &Path, usmap: bool) -> Result<(), String> {
        let mut order = Order::new(source.into(), root.into());
        order.only_usmap = usmap;
        if !self.version.trim().is_empty() {
            order.version = Some(version(&self.version)?);
        }
        order.key = Some(self.key.trim().to_string()).filter(|k| !k.is_empty());
        self.begin(order)
    }
    pub fn begin(&mut self, order: Order) -> Result<(), String> {
        if self.job.is_some() {
            return Err("something from Unreal is being brought in already. Wait for it, or stop it".into());
        }
        (self.made, self.usmap, self.said, self.source) = (None, None, None, Some(order.source.clone()));
        self.job = Some(Job::start(order));
        Ok(())
    }

    /// Takes what the work has made, once it is done.
    pub fn look(&mut self, doc: &mut Doc) {
        let Some(answer) = self.job.as_ref().and_then(Job::answer) else { return };
        self.job = None;
        self.said = Some(match answer {
            Ok(Outcome::Usmap(u)) => {
                let words = format!("The usmap has {} types{}", u.types, u.unreal.map(|v| format!(", from Unreal {v}")).unwrap_or_default());
                self.usmap = Some(u.file);
                Ok(words)
            }
            Ok(Outcome::Game(m)) => {
                doc.renew(&m.models);
                let mut words = format!("{} is here, with {} models, {} materials and {} lights", m.game, m.models.len(), m.materials, m.lights);
                if m.movements + m.sounds > 0 {
                    words += &format!(", {} movements and {} sounds", m.movements, m.sounds);
                }
                self.made = Some(m);
                Ok(words)
            }
            Err(e) => Err(if e == crate::unreal::STOPPED { "Stopped. What was made until then is still in the project".into() } else { e }),
        });
    }

    #[cfg(test)]
    pub fn show(&mut self, state: usize) {
        *self = Self::default();
        match state % 4 {
            1 => self.job = Some(Job::pretend("Material 48 of 120: M_Wall_Brick", 0.57)),
            2 => {
                self.made = Some(Made { game: "My Game".into(), scenes: vec!["my-game-harbour".into(), "my-game-main-menu".into()], models: vec![String::new(); 214], materials: 120, objects: 1480, lights: 36, notes: vec!["harbour: these parts of the level don't come across: 3 × BP_Door_C, Landscape".into()], ..Default::default() });
                self.said = Some(Ok("My Game is here, with 214 models, 120 materials and 36 lights".into()));
            }
            3 => (self.more, self.said) = (true, Some(Err("this game's files are encrypted. Put in the key that you gave your project".into()))),
            _ => {}
        }
    }

    fn order(&mut self, ui: &mut Ui, c: &Palette, actions: &mut Vec<Do>) {
        let g = look::galley(ui.painter(), "Bring your Unreal game into Railshot", 27.0, 650.0, c.ink, ui.available_width());
        let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(q.min, g, c.ink);
        w::about(ui, c, "Choose your project, the .uproject, or a packaged game, its .exe. The levels, models, materials and lights become a part of this project, and every level a scene that you can open.");
        ui.add_space(4.0);
        if let Some((words, part)) = self.busy() {
            w::label(ui, c, &words);
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
            ui.painter().rect_filled(q, round(6.0), c.fill);
            ui.painter().rect_filled(Rect::from_min_size(q.min, vec2((q.width() * part).max(12.0), 12.0)), round(6.0), ORANGE);
            w::about(ui, c, "You can go on working on other pages meanwhile.");
            if w::wide(ui, c, "Stop", Some(icon::STOP), Kind::Plain) {
                self.stop();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        } else {
            w::about(ui, c, "The project is the better choice, if you have it: your own Unreal Editor writes everything out at full quality, in the background. A packaged game needs no Unreal at all.");
            if w::wide(ui, c, "Choose your game or project", Some(icon::IMPORT), Kind::Hot) {
                actions.push(Do::Unreal(Ask::Choose { usmap: false }));
            }
            if w::wide(ui, c, "Only make the usmap of a game", Some(icon::SCRIPT), Kind::Plain) {
                actions.push(Do::Unreal(Ask::Choose { usmap: true }));
            }
            w::switch(ui, c, "More settings", "For games whose version can't be told, or that you have encrypted", &mut self.more);
            if self.more {
                w::label(ui, c, "Unreal's version, if it can't be told from the game");
                let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
                w::field(ui, c, q, &mut self.version, "Such as 5.4", None);
                w::label(ui, c, "The key, if you have encrypted your project");
                secret(ui, c, &mut self.key, "From your project's settings in Unreal, under Crypto");
            }
        }
        ui.add_space(4.0);
        note(ui, c, ORANGE, icon::LOCK, "Only for games and projects that you made, or have the rights to. Railshot doesn't look for keys and doesn't get around any protection.");
    }

    fn result(&self, ui: &mut Ui, c: &Palette, actions: &mut Vec<Do>) {
        match &self.said {
            Some(Ok(s)) => note(ui, c, LEAF, icon::CHECK, s),
            Some(Err(e)) => note(ui, c, RED, icon::CLOSE, e),
            None => {}
        }
        if let Some(f) = &self.usmap {
            w::about(ui, c, &f.display().to_string());
            if w::wide(ui, c, "Show its folder", Some(icon::FOLDER), Kind::Plain) {
                actions.push(Do::Unreal(Ask::Show(f.clone())));
            }
        }
        let Some(m) = &self.made else {
            w::title(ui, c, "What comes across");
            for (path, words) in [
                (icon::SCENE, "Levels, with everything where it stood, the sun, the lamps and where the player starts."),
                (icon::CUBE, "Models with their real size, also characters with their bones. Nanite models come in the simpler shape that Unreal keeps of them."),
                (icon::LOOK, "Materials with their colours, bumps, shine and glow, as close as Railshot can draw them."),
            ] {
                note(ui, c, LEAF, path, words);
            }
            w::title(ui, c, "What doesn't, yet");
            for (path, words) in [
                (icon::SCRIPT, "Blueprints and C++ don't run here. From a project your AI gets them as text, and writes the same rules for Railshot."),
                (icon::LAND, "Landscapes, effects and menus. Animations and sounds only come from a project, not from a packaged game."),
            ] {
                note(ui, c, BLUE, path, words);
            }
            w::about(ui, c, "A usmap is the list of everything that a game's files can hold. Railshot makes it from the .exe by itself, and other tools can use it too.");
            return;
        };
        w::title(ui, c, if m.scenes.len() == 1 { "Your level" } else { "Your levels" });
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

impl Editor {
    pub(super) fn unreal_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, actions: &mut Vec<Do>) {
        let c = self.colours;
        super::history(ui, &c, head.right_center(), doc, actions);
        let page = &mut self.unreal;
        page.look(doc);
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
            page.result(ui, &c, actions);
        });
    }
}

//! The page for motions: the library as small moving figures, the chosen one on a figure that goes its way, what it is put together from on a
//! timeline below, and every setting at the right.

use super::stage::WHOLE;
use super::widgets::{self as w, Kind, ORANGE, Palette, icon, look, round, spoken};
use super::{Action, Editor, Facts};
use crate::doc::Doc;
use crate::motion::make::{EDITS, Edit, LARGER, Made, Next, Over, Part, Recipe, held, landings};
use crate::motion::{give, library, read, tools};
use egui::{Align2, Color32, CursorIcon, Key, Modifiers, Painter, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use glam::{Quat, Vec3};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

type Answer = (String, Recipe, Result<Made, String>);

pub struct Page {
    name: String,
    /// Its settings as they are being changed, and as they are in its file.
    now: Recipe,
    kept: Recipe,
    back: Vec<Recipe>,
    forth: Vec<Recipe>,
    own: bool,
    group: Option<String>,
    yours: bool,
    find: String,
    /// Who shows it. Nobody means whoever fits best.
    figure: String,
    /// What is on the stage: the motion, its settings, and who shows it in which light.
    shown: Option<(String, Recipe, String, bool)>,
    made: Option<Arc<Made>>,
    /// When the left and the right foot are on the ground.
    feet: [Vec<(f32, f32)>; 2],
    making: Option<Receiver<Answer>>,
    small: HashMap<String, Arc<Sticks>>,
    drawing: Option<(String, Receiver<Sticks>)>,
    /// How long the motions are that this one is made of.
    lengths: HashMap<String, f32>,
    /// The motions of the project, looked up again after every change.
    all: Option<Vec<(String, bool)>>,
    joint: &'static str,
    /// The first change to a joint is only there for a moment.
    brief: bool,
    rename: Option<String>,
    pull: Option<(Grip, f32, f32)>,
    here: bool,
    /// Which state of the project's motions this page knows.
    seen: u64,
    /// Where the end of the used part can be pulled, for the tests.
    pub end_of_part: egui::Pos2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    From,
    To,
    Over(usize),
    Key(usize, usize),
}

impl Default for Page {
    fn default() -> Self {
        let name = "Quick vault and turn";
        let first = library::find(name).unwrap_or(&library::all()[0]).name.clone();
        let now = Recipe::plain(&first);
        Self {
            name: first, kept: now.clone(), now, back: vec![], forth: vec![], own: false, group: None, yours: false, find: String::new(), figure: String::new(), shown: None, made: None,
            feet: Default::default(), making: None, small: HashMap::new(), drawing: None, lengths: HashMap::new(), all: None, joint: "Head", brief: true, rename: None, pull: None, here: false, seen: 0, end_of_part: egui::Pos2::ZERO,
        }
    }
}

/// Names that play by themselves, and others that the ready-made scripts know.
const CALLS: [(&str, &str); 13] = [
    ("Idle", "Plays while they stand"),
    ("Walk", "Plays while they walk. Best are steps made for that speed"),
    ("Run", "Plays while they run"),
    ("Sprint", "Plays at the highest speed"),
    ("Start", "Plays when they set off"),
    ("Stop", "Plays when they come to a stand"),
    ("Jump", "Plays in the air, on the way up"),
    ("Fall", "Plays in the air, on the way down"),
    ("Land", "Leads from the air back to standing"),
    ("TurnLeft", "For scripts: on the spot to the left"),
    ("TurnRight", "For scripts: on the spot to the right"),
    ("TurnBack", "For scripts: running, and back again"),
    ("Vault", "For scripts: over something low"),
];
const PARTS: [(Part, &str); 5] = [(Part::Upper, "Upper body"), (Part::Arms, "Arms"), (Part::LeftArm, "Left arm"), (Part::RightArm, "Right arm"), (Part::Head, "Head")];
const NAMES: f32 = 96.0;

/// A joint as people say it: LeftUpperArm is the left upper arm.
fn said(joint: &str) -> String {
    let mut t = String::new();
    for (i, c) in joint.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            t.push(' ');
            t.extend(c.to_lowercase());
        } else {
            t.push(c);
        }
    }
    t
}

/// A motion as lines on a card.
struct Sticks {
    /// Points for each picture, 15 in a second: across and up, in metres.
    points: Vec<[[f32; 2]; POINTS.len()]>,
    /// How far it has gone at each picture.
    gone: Vec<f32>,
    high: f32,
    seconds: f32,
}
const POINTS: [&str; 16] = ["Head", "Neck", "Spine", "Hips", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand", "LeftLowerLeg", "LeftFoot", "LeftToes", "RightLowerLeg", "RightFoot", "RightToes"];
/// What is joined with lines, from what is behind to what is in front. The first ones are on the far side.
const LINES: [(&[usize], bool); 5] = [(&[1, 4, 5, 6], true), (&[3, 10, 11, 12], true), (&[1, 2, 3], false), (&[3, 13, 14, 15], false), (&[1, 7, 8, 9], false)];
const SMALL_RATE: f32 = 15.0;

impl Sticks {
    fn of(m: &Made) -> Self {
        let body = read::body();
        let n = body.bones.len();
        let which = POINTS.map(|p| body.bones.iter().position(|b| b.name == p).unwrap_or(0));
        let last = m.clip.places.len() / n - 1;
        let many = ((m.clip.seconds * SMALL_RATE) as usize).clamp(2, 400);
        let (mut points, mut gone, mut high) = (vec![], vec![], 1.6f32);
        for i in 0..many {
            let k = i * last / (many - 1).max(1);
            let at = body.joints(&m.clip.places[k * n..(k + 1) * n]);
            let along = m.path.get(k.min(m.path.len().saturating_sub(1))).copied().unwrap_or_default();
            // Going to the right, and seen a little from the front.
            let turn = Quat::from_rotation_y(along.z + 65f32.to_radians());
            let pose = which.map(|j| {
                let p = turn * Vec3::new(at[j].x, at[j].y, at[j].z);
                high = high.max(p.y);
                [p.x, p.y]
            });
            points.push(pose);
            gone.push(if m.repeats { m.clip.speed * m.clip.seconds * i as f32 / (many - 1) as f32 } else { along.y });
        }
        Self { points, gone, high, seconds: m.clip.seconds }
    }

    fn paint(&self, p: &Painter, r: Rect, time: f64, near: Color32, far: Color32, line: Color32) {
        let t = (time % self.seconds.max(0.1) as f64) as f32 / self.seconds.max(0.1) * (self.points.len() - 1) as f32;
        let (i, k) = ((t as usize).min(self.points.len() - 2), t.fract());
        let scale = r.height() * 0.8 / self.high.max(1.0);
        let floor = r.bottom() - r.height() * 0.1;
        let at = |j: usize| {
            let (a, b) = (self.points[i][j], self.points[i + 1][j]);
            pos2(r.center().x + (a[0] + (b[0] - a[0]) * k) * scale, floor - (a[1] + (b[1] - a[1]) * k) * scale)
        };
        // The ground goes by below it.
        let gone = self.gone[i] + (self.gone[i + 1] - self.gone[i]) * k;
        p.hline(r.x_range().shrink(8.0), floor + 1.0, Stroke::new(1.0, line));
        let step = 0.8 * scale;
        let first = (gone * scale).rem_euclid(step);
        let mut x = r.left() + 8.0 + (step - first);
        while x < r.right() - 8.0 {
            p.vline(x, egui::Rangef::new(floor + 1.0, floor + 5.0), Stroke::new(1.0, line));
            x += step;
        }
        let wide = (scale * 0.075).max(1.6);
        for (points, behind) in LINES {
            let color = if behind { far } else { near };
            let all: Vec<_> = points.iter().map(|j| at(*j)).collect();
            all.iter().for_each(|q| _ = p.circle_filled(*q, wide * 0.5, color));
            p.add(egui::Shape::line(all, Stroke::new(wide, color)));
        }
        p.circle_filled(at(0) - vec2(0.0, scale * 0.07), scale * 0.115, near);
    }
}

/// The times at which a foot is on the ground.
fn standing(m: &Made, left: bool) -> Vec<(f32, f32)> {
    let body = read::body();
    let n = body.bones.len();
    let foot = body.bones.iter().position(|b| b.name == if left { "LeftFoot" } else { "RightFoot" }).unwrap_or(0);
    let last = (m.clip.places.len() / n - 1).max(1);
    let mut all: Vec<(f32, f32)> = vec![];
    let mut down = false;
    for i in 0..=last {
        let t = i as f32 / last as f32 * m.clip.seconds;
        let low = body.sole(&m.clip.places[i * n..(i + 1) * n], foot) < 0.03;
        match (low, down) {
            (true, false) => all.push((t, t)),
            (true, true) => all.last_mut().unwrap().1 = t,
            _ => {}
        }
        down = low;
    }
    all
}

impl Page {
    fn open(&mut self, root: &std::path::Path, name: &str) -> Result<(), String> {
        let now = give::recipe(root, name)?;
        self.own = root.join(give::FOLDER).join(format!("{name}.json")).is_file() || root.join(give::FOLDER).join(format!("{name}.motion")).is_file();
        (self.name, self.kept, self.now) = (name.into(), now.clone(), now);
        (self.back, self.forth, self.rename, self.pull) = (vec![], vec![], None, None);
        self.lengths.clear();
        Ok(())
    }
    pub fn leave(&mut self) {
        (self.here, self.shown) = (false, None);
    }
    /// Put it on the stage again.
    #[cfg(test)]
    pub fn again(&mut self) {
        self.shown = None;
    }
    fn changed(&mut self) {
        self.all = None;
        self.lengths.clear();
        let name = self.name.clone();
        self.small.remove(&name);
    }
    fn length(&mut self, root: &std::path::Path, name: &str) -> f32 {
        if let Some(e) = library::find(name).filter(|e| e.name == name) {
            return e.seconds;
        }
        *self.lengths.entry(name.into()).or_insert_with(|| give::seconds(root, name).unwrap_or(1.0))
    }
    /// A name for a copy that nobody has yet.
    fn free(&self, root: &std::path::Path, base: &str) -> String {
        let base = crate::surface::tidy_name(base);
        let base = if base.is_empty() { "motion".to_string() } else { base };
        let taken = |n: &str| library::find(n).is_some() || ["json", "motion"].iter().any(|e| root.join(give::FOLDER).join(format!("{n}.{e}")).exists());
        if !taken(&base) {
            return base;
        }
        let base = if library::find(&base).is_some() { format!("my-{base}") } else { base };
        if taken(&base) { (2..).map(|i| format!("{base}-{i}")).find(|n| !taken(n)).unwrap_or(base) } else { base }
    }
}

/// Every motion, to choose one from a list.
fn names(own: &[(String, bool)]) -> Vec<(String, String)> {
    own.iter().map(|(n, _)| (n.clone(), "Yours".to_string())).chain(library::all().iter().map(|e| (e.name.clone(), format!("{}, {:.1} seconds", e.group, e.seconds)))).collect()
}

impl Editor {
    pub fn open_motion(&mut self, doc: &Doc, name: &str) -> Result<(), String> {
        self.motions.open(&doc.root, name)?;
        self.stage.seek(0.0);
        if let Some(t) = &mut self.stage.trial {
            t.playing = true;
        }
        Ok(())
    }

    /// Recordings that somebody has chosen or dropped here. Returns what to tell them.
    pub fn bring_motions(&mut self, doc: &mut Doc, files: &[PathBuf]) -> String {
        let (mut names, mut words) = (vec![], vec![]);
        for f in files {
            match tools::import(doc, f, None) {
                Ok(all) => names.extend(all.into_iter().map(|a| a.0)),
                Err(e) => words.push(format!("Could not import {}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        self.motions.changed();
        if let Some(n) = names.first() {
            let _ = self.open_motion(doc, n);
            (self.motions.yours, self.motions.group) = (true, None);
            words.insert(0, if names.len() == 1 { format!("Imported the motion {}", spoken(n)) } else { format!("Imported {} motions", names.len()) });
        }
        words.join(". ")
    }

    pub(super) fn motions_keys(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            self.turn_back(doc, true, actions);
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            self.turn_back(doc, false, actions);
        }
        let Some(t) = &mut self.stage.trial else { return };
        if hit(Modifiers::NONE, Key::Space) {
            t.playing = !t.playing;
        }
        // One picture further.
        for (key, by) in [(Key::ArrowLeft, -1.0), (Key::ArrowRight, 1.0)] {
            if hit(Modifiers::NONE, key) {
                t.playing = false;
                let to = t.time + by / 30.0;
                self.stage.seek(to);
                return;
            }
        }
    }

    fn turn_back(&mut self, doc: &mut Doc, again: bool, actions: &mut Vec<Action>) {
        let p = &mut self.motions;
        let Some(r) = (if again { &mut p.forth } else { &mut p.back }).pop() else { return };
        if let Err(e) = tools::keep(doc, &p.name, &r) {
            return actions.push(Action::Note(e));
        }
        let old = std::mem::replace(&mut p.kept, r.clone());
        p.now = r;
        if again { &mut p.back } else { &mut p.forth }.push(old);
        p.changed();
    }

    pub(super) fn motions_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, _: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        if self.motions.figure.is_empty() || !doc.model_files().contains(&self.motions.figure) && !self.motions.figure.starts_with(crate::kit::PREFIX) {
            self.motions.figure = tools::usual_figure(doc);
        }
        self.look_again(doc);
        if self.motions.all.is_none() {
            self.motions.all = Some(tools::own(&doc.root));
        }
        self.show_motion(ui, doc, actions);
        if !self.motions.here && self.stage.trial.is_some() {
            self.motions.here = true;
            self.stage.turning = false;
            self.stage.aim(WHOLE);
            self.stage.from_side(50f32.to_radians());
            self.stage.jump();
        }

        let wide = if body.width() > 1000.0 { 252.0 } else { 160.0 };
        let left = Rect::from_min_max(body.min + Vec2::splat(14.0), pos2(body.left() + 14.0 + wide, body.bottom() - 14.0));
        let right = Rect::from_min_max(pos2(body.right() - 334.0, body.top() + 14.0), body.max - Vec2::splat(14.0));
        let mut r = self.motions.now.clone();
        let rows = 2 + r.over.len() + r.edits.len() + (r.steps.is_none() && !r.repeat) as usize;
        let tall = (86.0 + 28.0 * rows as f32).min((body.height() * 0.42).max(150.0));
        let time = Rect::from_min_max(pos2(left.right() + 14.0, body.bottom() - 14.0 - tall), pos2(right.left() - 14.0, body.bottom() - 14.0));
        self.stage.beside = ((left.right() - body.left()) - (body.right() - right.left())) * 0.5 / body.height();
        self.stage.above = (body.bottom() - time.top()) * 0.5 / body.height();
        self.turntable(ui, body);

        self.motion_words(ui, Rect::from_min_max(pos2(time.left(), body.top() + 14.0), pos2(time.right(), time.top())), doc);
        self.motion_cards(ui, left, doc, actions);
        // Another one may have been chosen just now.
        r = self.motions.now.clone();
        self.motion_time(ui, time, doc, &mut r);
        w::float(ui, &c, right, 24.0);
        let inside = Rect::from_min_max(right.min + vec2(14.0, 10.0), right.max - vec2(8.0, 10.0));
        let open = self.motions.name.clone();
        w::column(ui, "motion settings", inside, |ui| self.motion_settings(ui, doc, &mut r, actions));
        // What they have been given can be opened from there.
        if open == self.motions.name {
            self.motions.now = r;
        }
        self.motion_head(ui, head, doc, actions);
        self.keep_motion(ui, doc, actions);
    }

    /// AI tools change motions too, also the one that is open.
    fn look_again(&mut self, doc: &Doc) {
        let p = &mut self.motions;
        if p.seen == doc.motions_revision {
            return;
        }
        p.seen = doc.motions_revision;
        let own = p.all.iter().flatten().map(|a| a.0.clone()).collect::<Vec<_>>();
        p.small.retain(|n, _| !own.contains(n));
        p.changed();
        if !p.own || p.now != p.kept {
            return;
        }
        match give::recipe(&doc.root, &p.name) {
            Ok(r) if r != p.kept => {
                p.back.push(std::mem::replace(&mut p.kept, r.clone()));
                p.forth.clear();
                p.now = r;
            }
            Ok(_) => {}
            Err(_) => {
                let from = library::find(&p.now.motion).map_or("Walk", |e| &e.name).to_string();
                let _ = p.open(&doc.root, &from);
            }
        }
    }

    /// Write the file when the person lets go. A motion of the library stays as it is, and a copy is theirs.
    fn keep_motion(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let p = &mut self.motions;
        let busy = p.pull.is_some() || ui.ctx().input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        if busy || p.now == p.kept {
            return;
        }
        let name = if p.own { p.name.clone() } else { p.free(&doc.root, &p.name) };
        match tools::keep(doc, &name, &p.now) {
            Ok(_) => {
                if !p.own {
                    actions.push(Action::Note(format!("{} is your own copy now", spoken(&name))));
                    // What is on the stage is this one already.
                    if let Some(s) = &mut p.shown {
                        s.0 = name.clone();
                    }
                    (p.name, p.own) = (name, true);
                }
                p.back.push(std::mem::replace(&mut p.kept, p.now.clone()));
                p.forth.clear();
                p.changed();
            }
            Err(e) => {
                actions.push(Action::Note(format!("That can't be done: {e}")));
                p.now = p.kept.clone();
            }
        }
    }

    /// Make the motion on another thread while its settings change, and put it on the stage.
    fn show_motion(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let dark = self.colours.dark;
        let p = &mut self.motions;
        if let Some(Ok((name, r, made))) = p.making.as_ref().map(|m| m.try_recv()) {
            p.making = None;
            // Another one was chosen in the meantime, or it got a name of its own.
            if name != p.name {
                return ui.ctx().request_repaint();
            }
            match made {
                Ok(made) => {
                    let fresh = p.shown.as_ref().is_none_or(|s| s.0 != name);
                    if fresh {
                        self.stage.seek(0.0);
                    }
                    p.feet = [standing(&made, true), standing(&made, false)];
                    if let Err(e) = self.stage.show_motion(doc, &p.figure, &made, dark) {
                        actions.push(Action::Note(e));
                    }
                    p.made = Some(Arc::new(made));
                }
                Err(e) => {
                    actions.push(Action::Note(format!("That can't be done: {e}")));
                    if name == p.name && r == p.now {
                        p.now = p.kept.clone();
                    }
                }
            }
            p.shown = Some((name, r, p.figure.clone(), dark));
        }
        if p.making.is_some() {
            return ui.ctx().request_repaint();
        }
        if p.shown.as_ref().is_some_and(|(n, r, f, d)| *n == p.name && *r == p.now && *f == p.figure && *d == dark) {
            return;
        }
        let (send, made) = channel();
        let (name, r, root, ctx) = (p.name.clone(), p.now.clone(), doc.root.clone(), ui.ctx().clone());
        p.making = Some(made);
        std::thread::spawn(move || {
            let made = give::make(&root, &name, &r);
            let _ = send.send((name, r, made));
            ctx.request_repaint();
        });
    }

    /// What it does at the left, and who shows it from which side at the right.
    fn motion_words(&mut self, ui: &mut Ui, r: Rect, doc: &Doc) {
        let c = self.colours;
        let p = ui.painter().clone();
        let (ink, soft) = if c.dark { (Color32::WHITE, Color32::from_gray(0xb8)) } else { (Color32::from_gray(0x14), Color32::from_gray(0x48)) };
        if let Some(m) = &self.motions.made {
            let mut words = vec![format!("{} s", w::plain(m.clip.seconds, 2))];
            if m.repeats {
                words.push(format!("goes round at {} m/s", w::plain(m.clip.speed * LARGER, 1)));
            } else if let Some(e) = m.path.last() {
                let far = e.truncate().length() * LARGER;
                if far > 0.3 {
                    words.push(format!("goes {} m", w::plain(far, 1)));
                }
                if e.z.abs() > 0.3 {
                    words.push(format!("turns {}° to the {}", w::plain(e.z.abs().to_degrees(), 0), if e.z > 0.0 { "left" } else { "right" }));
                }
            }
            let steps = landings(&m.clip, true).len() + landings(&m.clip, false).len();
            if steps > 0 && !m.repeats {
                words.push(if steps == 1 { "1 step".into() } else { format!("{steps} steps") });
            }
            look::lines(&p, r.min + vec2(4.0, 4.0), Align2::LEFT_TOP, &words.join(", "), 14.5, 500.0, ink, (r.width() - 250.0).max(100.0));
            look::text(&p, r.min + vec2(4.0, 30.0), Align2::LEFT_TOP, "A line on the floor for every metre", 12.5, 450.0, soft);
        }
        let q = Rect::from_min_size(pos2(r.right() - 208.0, r.top()), vec2(208.0, 46.0));
        w::float(ui, &c, q, 23.0);
        for (i, (name, letter, yaw)) in [("From the front", "F", 0.0f32), ("From the side", "S", 90.0), ("From the back", "B", 180.0), ("Between front and side", "3/4", 50.0)].into_iter().enumerate() {
            let at = pos2(q.left() + 25.0 + i as f32 * 38.0, q.center().y);
            let a = look::tap(ui, name, Rect::from_center_size(at, Vec2::splat(36.0)));
            ui.painter().rect_filled(a.rect, round(12.0), c.fill.gamma_multiply(look::lit(ui, &a)));
            look::text(ui.painter(), at, Align2::CENTER_CENTER, letter, 14.0, 600.0, c.ink);
            if a.clicked() {
                self.stage.from_side(yaw.to_radians());
                self.stage.aim(WHOLE);
            }
            a.on_hover_ui(|ui| w::tip(ui, &c, name));
        }
        ui.painter().vline(q.right() - 47.0, q.y_range().shrink(12.0), Stroke::new(1.0, c.dots.gamma_multiply(0.6)));
        let who = look::tap(ui, "Who shows it", Rect::from_center_size(pos2(q.right() - 24.0, q.center().y), Vec2::splat(38.0)));
        ui.painter().rect_filled(who.rect, round(13.0), c.fill.gamma_multiply(look::lit(ui, &who)));
        look::icon(ui.painter(), icon::PEOPLE, who.rect.center(), 19.0, 1.8, c.ink);
        w::menu(&c, &who, 230.0, |ui| {
            w::title(ui, &c, "Who shows it");
            let hero = format!("{}anime-heroine", crate::kit::PREFIX);
            let mut all: Vec<String> = doc.model_files().into_iter().filter(|m| m.starts_with(crate::character::PREFIX)).collect();
            // Imported figures too, as soon as they are known to have arms and legs.
            all.extend(doc.library.models.iter().filter(|(n, m)| !n.contains('/') && m.rig.as_ref().is_some_and(|r| r.limbs.is_some())).map(|(n, _)| n.clone()));
            all.push(hero.clone());
            all.dedup();
            ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                for m in all {
                    if w::entry(ui, &c, &if m == hero { "The usual figure".into() } else { spoken(&m) }, "", m == self.motions.figure) {
                        self.motions.figure = m;
                    }
                }
            });
        });
        who.on_hover_ui(|ui| w::tip(ui, &c, "Who shows it"));
    }

    fn motion_cards(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let inside = r.shrink2(vec2(12.0, 12.0));
        w::field(ui, &c, Rect::from_min_size(inside.min, vec2(inside.width(), 38.0)), &mut self.motions.find, "Find a motion", Some(icon::SEARCH));
        let mut groups: Vec<&str> = vec![];
        for e in library::all() {
            if !groups.contains(&e.group.as_str()) {
                groups.push(&e.group);
            }
        }
        let row = Rect::from_min_size(inside.min + vec2(0.0, 46.0), vec2(inside.width(), 32.0));
        let yours = self.motions.all.as_ref().map_or(0, |a| a.len());
        let mut list: Vec<(String, String)> = vec![("All motions".into(), format!("{} that come along, and yours", library::all().len())), ("Yours".into(), format!("{yours} in this project"))];
        list.extend(groups.iter().map(|g| (g.to_string(), format!("{} motions", library::all().iter().filter(|e| e.group == *g).count()))));
        let p = &mut self.motions;
        let now = if p.yours { "Yours".to_string() } else { p.group.clone().unwrap_or("All motions".into()) };
        if let Some(i) = w::list_at(ui, &c, row, "a group of motions", &now, &list) {
            (p.yours, p.group) = (i == 1, (i > 1).then(|| list[i].0.clone()));
            p.find.clear();
        }

        let words = p.find.trim().to_lowercase();
        let fits = |n: &str, g: &str| words.is_empty() || n.to_lowercase().replace('-', " ").contains(&words) || g.to_lowercase().contains(&words);
        let mut all: Vec<String> = vec![];
        if p.group.is_none() || !words.is_empty() {
            all.extend(p.all.iter().flatten().filter(|(n, _)| fits(n, "")).map(|(n, _)| n.clone()));
        }
        if !p.yours || !words.is_empty() {
            all.extend(library::all().iter().filter(|e| if words.is_empty() { p.group.as_ref().is_none_or(|g| *g == e.group) } else { fits(&e.name, &e.group) }).map(|e| e.name.clone()));
        }
        let place = Rect::from_min_max(pos2(inside.left(), row.bottom() + 10.0), r.max - vec2(6.0, 10.0));
        let (mut open, mut wanted) = (None, None);
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical().id_salt(("motions", now.clone())).auto_shrink(false).show(ui, |ui| {
                let room = ui.available_width() - 8.0;
                let n = if room > 180.0 { 2 } else { 1 };
                let side = (room - 8.0 * (n - 1) as f32) / n as f32;
                let high = side * 0.94;
                let step = vec2(side + 8.0, high + 42.0);
                let (whole, _) = ui.allocate_exact_size(vec2(room, (all.len() + 1).div_ceil(n) as f32 * step.y), Sense::hover());
                let at = |i: usize| Rect::from_min_size(whole.min + vec2((i % n) as f32 * step.x, (i / n) as f32 * step.y), vec2(side, high + 34.0));
                let new = at(0);
                let a = w::card(ui, &c, Rect::from_min_size(new.min, vec2(side, high + 24.0)), "Steps", None, icon::PLUS, false, Sense::click());
                if a.on_hover_ui(|ui| w::tip(ui, &c, "Steps of your own, made for any speed from a stroll to a sprint")).clicked() {
                    open = Some(None);
                }
                for (i, name) in all.iter().enumerate() {
                    let q = at(i + 1);
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let on = self.motions.name == *name;
                    let a = look::tap(ui, &format!("Motion {name}"), q);
                    let lit = look::lit(ui, &a);
                    let pic = Rect::from_min_size(q.min, vec2(side, high));
                    let corner = (side * 0.16).clamp(10.0, 18.0);
                    let p = ui.painter().with_clip_rect(pic.intersect(ui.clip_rect()));
                    let under = if c.dark { c.tile } else { c.fill };
                    p.rect_filled(pic, round(corner), under);
                    match self.motions.small.get(name) {
                        Some(s) => {
                            let near = if on { ORANGE } else { look::mix(c.ink, ORANGE, lit * 0.8) };
                            s.paint(&p, pic, self.time + i as f64 * 0.3, near, look::mix(near, under, 0.55), c.dots.gamma_multiply(0.8));
                        }
                        None => {
                            wanted.get_or_insert_with(|| name.clone());
                            look::icon(&p, icon::MOTION, pic.center(), 22.0, 1.6, c.dots);
                        }
                    }
                    if on || lit > 0.0 {
                        p.rect_stroke(pic, round(corner), Stroke::new(3.0, ORANGE.gamma_multiply(if on { 1.0 } else { lit * 0.5 })), StrokeKind::Inside);
                    }
                    let own = library::find(name).is_none_or(|e| e.name != *name);
                    look::lines(ui.painter(), pos2(q.left() + 3.0, pic.bottom() + 5.0), Align2::LEFT_TOP, &spoken(name), 12.5, if own { 650.0 } else { 500.0 }, if own { w::warm(&c) } else { c.ink }, side - 4.0);
                    if a.clicked() {
                        open = Some(Some(name.clone()));
                    }
                }
                if all.is_empty() {
                    let words = if self.motions.yours && words.is_empty() { "Nothing of your own yet. Change any motion, and the changed one is yours. Or import a recording." } else { "No motion is called that. Ask AI to put it together." };
                    look::lines(ui.painter(), pos2(whole.left() + 4.0, at(0).bottom() + 10.0), Align2::LEFT_TOP, words, 13.5, 450.0, c.muted, room - 8.0);
                }
            });
        });
        self.small_ones(ui, doc, wanted);
        match open {
            Some(Some(name)) => {
                if let Err(e) = self.open_motion(doc, &name) {
                    actions.push(Action::Note(e));
                }
            }
            Some(None) => {
                let name = self.motions.free(&doc.root, "my-steps");
                let r = Recipe { steps: Some(3.0), motion: String::new(), repeat: false, ..Recipe::plain("") };
                match tools::keep(doc, &name, &r).and_then(|_| self.open_motion(doc, &name)) {
                    Ok(()) => self.motions.changed(),
                    Err(e) => actions.push(Action::Note(e)),
                }
            }
            None => {}
        }
    }

    /// Draw the next small figure on another thread, one after the other.
    fn small_ones(&mut self, ui: &Ui, doc: &Doc, wanted: Option<String>) {
        let p = &mut self.motions;
        if let Some((name, r)) = &p.drawing {
            match r.try_recv() {
                Ok(s) => _ = p.small.insert(name.clone(), Arc::new(s)),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => {}
            }
            p.drawing = None;
        }
        let Some(name) = wanted.filter(|n| !p.small.contains_key(n)) else { return };
        let (send, r) = channel();
        let (n, root, ctx) = (name.clone(), doc.root.clone(), ui.ctx().clone());
        p.drawing = Some((name, r));
        std::thread::spawn(move || {
            let made = give::recipe(&root, &n).and_then(|r| give::make(&root, &n, &r)).or_else(|_| give::make(&root, "", &Recipe::plain("Walk")));
            if let Ok(m) = made {
                let _ = send.send(Sticks::of(&m));
            }
            ctx.request_repaint();
        });
    }

    /// What it is put together from, over time, with a line for the moment that is shown.
    fn motion_time(&mut self, ui: &mut Ui, r: Rect, doc: &Doc, e: &mut Recipe) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        let Some((mut time, whole, mut playing, mut pace)) = self.stage.trial.as_ref().map(|t| (t.time, t.seconds, t.playing, t.pace)) else { return };
        let y = r.top() + 29.0;
        let (words, path) = if playing { ("Pause", icon::PAUSE) } else { ("Play", icon::PLAY) };
        if look::round_button(ui, &c, words, pos2(r.left() + 32.0, y), 38.0, path, Some(ORANGE)).on_hover_ui(|ui| w::tip(ui, &c, &format!("{words}   Space"))).clicked() {
            playing = !playing;
        }
        if w::tool(ui, &c, pos2(r.left() + 76.0, y), "From the start", "", icon::AGAIN, false) {
            (time, playing) = (0.0, true);
        }
        let bar = Rect::from_min_max(pos2(r.left() + 102.0, y - 15.0), pos2(r.right() - 14.0, y + 15.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal(|ui| {
                let speeds = [(0.1, "Tenth speed"), (0.25, "Quarter speed"), (0.5, "Half speed"), (1.0, "Full speed")];
                let now = speeds.iter().find(|s| s.0 == pace).map_or("Full speed", |s| s.1);
                let a = w::pick(ui, &c, now, None);
                w::menu(&c, &a, 160.0, |ui| {
                    for (v, name) in speeds {
                        if w::entry(ui, &c, name, "", v == pace) {
                            pace = v;
                        }
                    }
                });
                look::text(ui.painter(), pos2(ui.cursor().left() + 6.0, bar.center().y), Align2::LEFT_CENTER, &format!("{time:.2} of {whole:.2} s"), 14.0, 600.0, c.ink);
            });
        });

        let track = Rect::from_min_max(pos2(r.left() + 14.0 + NAMES, r.top() + 56.0), pos2(r.right() - 22.0, r.bottom() - 10.0));
        let x = |t: f32| track.left() + (t / whole).clamp(0.0, 1.0) * track.width();
        let ruler = Rect::from_min_size(track.min, vec2(track.width(), 18.0));
        let a = ui.interact(ruler.expand2(vec2(6.0, 2.0)), ui.scope_id().with("moment"), Sense::click_and_drag());
        if a.is_pointer_button_down_on() && let Some(m) = a.interact_pointer_pos() {
            (time, playing) = (((m.x - track.left()) / track.width()).clamp(0.0, 1.0) * whole, false);
        }
        if a.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let step = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0].into_iter().find(|s| s / whole * track.width() > 46.0).unwrap_or(10.0);
        for i in 0..=(whole / step) as usize {
            let t = i as f32 * step;
            look::text(&p, pos2(x(t) + 4.0, ruler.center().y), Align2::LEFT_CENTER, &format!("{} s", w::plain(t, 2)), 11.5, 450.0, c.muted);
            p.vline(x(t), egui::Rangef::new(ruler.top() + 3.0, track.bottom()), Stroke::new(1.0, c.dots.gamma_multiply(0.3)));
        }

        let root = doc.root.clone();
        let source = if e.motion.is_empty() { whole } else { self.motions.length(&root, &e.motion) };
        let rows = Rect::from_min_max(pos2(r.left() + 8.0, ruler.bottom() + 4.0), pos2(r.right() - 6.0, r.bottom() - 8.0));
        let mut seek = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rows), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().id_salt("motion rows").auto_shrink(false).show(ui, |ui| {
                let cuts = e.steps.is_none() && !e.repeat;
                let many = 2 + e.over.len() + e.edits.len() + cuts as usize;
                let (all, _) = ui.allocate_exact_size(vec2(rows.width() - 8.0, 28.0 * many as f32), Sense::hover());
                let mut i = 0;
                let mut line = || {
                    i += 1;
                    Rect::from_min_size(all.min + vec2(0.0, (i - 1) as f32 * 28.0), vec2(all.width(), 26.0))
                };
                let title = |q: Rect, words: &str, on: bool| _ = look::short(ui.painter(), pos2(q.left() + 8.0, q.center().y), words, 13.0, if on { 600.0 } else { 480.0 }, c.ink, NAMES - 8.0);
                let on_track = |q: Rect| Rect::from_min_max(pos2(track.left(), q.top() + 3.0), pos2(track.right(), q.bottom() - 3.0));

                // Which part of the motion is used. This row stands for all of it, whatever comes after.
                if cuts {
                    let q = line();
                    title(q, "Part of it", false);
                    let b = on_track(q);
                    let sx = |t: f32| b.left() + t / source.max(0.01) * b.width();
                    let (from, to) = (e.from.clamp(0.0, source), e.to.unwrap_or(source).clamp(0.0, source));
                    let p = ui.painter().clone();
                    p.rect_filled(b, round(7.0), c.ink.gamma_multiply(0.09));
                    let used = Rect::from_x_y_ranges(sx(from)..=sx(to).max(sx(from) + 2.0), b.y_range());
                    p.rect_filled(used, round(7.0), ORANGE.gamma_multiply(0.28));
                    p.rect_stroke(used, round(7.0), Stroke::new(1.5, ORANGE), StrokeKind::Inside);
                    if used.width() > 120.0 {
                        look::text(&p, used.center(), Align2::CENTER_CENTER, &format!("{} to {} of {} s", w::plain(from, 2), w::plain(to, 2), w::plain(source, 2)), 12.0, 500.0, c.ink);
                    }
                    let scale = source / b.width();
                    self.motions.end_of_part = pos2(used.right(), b.center().y);
                    let edge = |x: f32| Rect::from_center_size(pos2(x, b.center().y), vec2(13.0, 26.0));
                    for v in [used.left() + 4.0, used.right() - 4.0] {
                        p.rect_filled(Rect::from_center_size(pos2(v, b.center().y), vec2(3.0, 10.0)), round(1.5), ORANGE);
                    }
                    if let Some(v) = self.motion_grip(ui, edge(used.left()), Grip::From, from, scale, "Where it begins") {
                        e.from = v.clamp(0.0, (to - 0.1).max(0.0));
                    }
                    if let Some(v) = self.motion_grip(ui, edge(used.right()), Grip::To, to, scale, "Where it ends") {
                        let v = v.clamp((from + 0.1).min(source), source);
                        e.to = (v < source - 0.01).then_some(v);
                    }
                }

                // One motion after the other.
                let q = line();
                title(q, "Motions", false);
                let b = on_track(q);
                let mut pieces = vec![];
                let first = if e.then.is_empty() { whole } else if e.repeat || e.steps.is_some() { (whole - e.then.iter().map(|n| self.motions.long(&root, n) - n.blend).sum::<f32>()).max(0.05) } else { (e.to.unwrap_or(source) - e.from).max(0.05) / e.pace };
                pieces.push((0.0, first, e.steps.map_or_else(|| spoken(&e.motion), |v| format!("Steps, {} m/s", w::plain(v, 1)))));
                let mut end = first;
                for n in &e.then {
                    let long = self.motions.long(&root, n);
                    let from = end - n.blend.clamp(0.0, (end.min(long) * 0.9).max(0.0));
                    end = from + long;
                    pieces.push((from, end, spoken(&n.motion)));
                }
                let p = ui.painter().clone();
                for (i, (from, to, name)) in pieces.iter().enumerate() {
                    let q = Rect::from_x_y_ranges(x(*from)..=x(*to).max(x(*from) + 4.0), b.y_range());
                    p.rect_filled(q, round(7.0), if i % 2 == 0 { look::mix(c.ink, c.panel, 0.25) } else { ORANGE });
                    look::short(&p, pos2(q.left() + 9.0, q.center().y), name, 12.5, 550.0, if i % 2 == 0 { c.panel } else { look::EMBER }, (q.width() - 14.0).max(1.0));
                }

                // The feet on the ground: nothing may slide there.
                let q = line();
                title(q, "Feet down", false);
                let b = on_track(q);
                for (n, all) in self.motions.feet.iter().enumerate() {
                    let y = b.top() + 5.0 + n as f32 * 10.0;
                    p.hline(b.x_range(), y, Stroke::new(1.0, c.dots.gamma_multiply(0.5)));
                    for (from, to) in all {
                        p.rect_filled(Rect::from_x_y_ranges(x(*from)..=x(*to).max(x(*from) + 2.0), y - 3.0..=y + 3.0), round(3.0), if n == 0 { w::LEAF } else { look::mix(w::LEAF, c.ink, 0.45) });
                    }
                }
                let a = ui.interact(b, ui.scope_id().with("feet"), Sense::hover());
                a.on_hover_ui(|ui| w::tip(ui, &c, "When the left foot (above) and the right foot (below) stand on the ground"));

                for (n, o) in e.over.iter_mut().enumerate() {
                    let q = line();
                    title(q, PARTS.iter().find(|p| p.0 == o.part).map_or("Over it", |p| p.1), false);
                    let b = on_track(q);
                    let long = (o.to.unwrap_or_else(|| self.motions.length(&root, &o.motion)) - o.from).max(0.05);
                    let q = Rect::from_x_y_ranges(x(o.at)..=x(o.at + long).max(x(o.at) + 6.0), b.y_range());
                    p.rect_filled(q, round(7.0), ORANGE.gamma_multiply(0.3 + 0.5 * o.amount.clamp(0.0, 1.0)));
                    look::short(&p, pos2(q.left() + 9.0, q.center().y), &spoken(&o.motion), 12.5, 550.0, c.ink, (q.width() - 14.0).max(1.0));
                    if let Some(v) = self.motion_grip(ui, q, Grip::Over(n), o.at, whole / track.width(), "Pull it to begin sooner or later") {
                        o.at = v.clamp(0.0, (whole - 0.05).max(0.0));
                    }
                }
                for (n, j) in e.edits.iter_mut().enumerate() {
                    let q = line();
                    let on = self.motions.joint.eq_ignore_ascii_case(&j.joint);
                    title(q, &said(&j.joint), on);
                    let b = on_track(q);
                    let name = look::tap(ui, &format!("Joint {}", j.joint), Rect::from_min_size(q.min, vec2(NAMES, 26.0)));
                    if name.clicked() && let Some(k) = EDITS.iter().find(|k| k.eq_ignore_ascii_case(&j.joint)) {
                        self.motions.joint = k;
                    }
                    p.hline(b.x_range(), b.center().y, Stroke::new(1.5, c.dots.gamma_multiply(0.7)));
                    for (m, k) in j.keys.iter_mut().enumerate() {
                        let at = pos2(x(k[0]), b.center().y);
                        let now = (k[0] - time).abs() < 0.02;
                        let s = if now { 7.0 } else { 5.5 };
                        p.add(egui::Shape::convex_polygon(vec![at - vec2(0.0, s), at + vec2(s, 0.0), at + vec2(0.0, s), at - vec2(s, 0.0)], if now || on { ORANGE } else { c.ink }, Stroke::new(1.5, c.panel)));
                        let grip = Rect::from_center_size(at, vec2(14.0, 24.0));
                        if let Some(v) = self.motion_grip(ui, grip, Grip::Key(n, m), k[0], whole / track.width(), "Pull it to another moment. Click it to go there") {
                            k[0] = v.clamp(0.0, whole);
                            (self.motions.joint, seek) = (EDITS.iter().find(|n| n.eq_ignore_ascii_case(&j.joint)).unwrap_or(&"Head"), Some(k[0]));
                        }
                        // A click without a pull.
                        let click = look::tap(ui, &format!("Key {n} {m}"), grip.shrink(3.0));
                        if click.clicked() {
                            (self.motions.joint, seek) = (EDITS.iter().find(|n| n.eq_ignore_ascii_case(&j.joint)).unwrap_or(&"Head"), Some(k[0]));
                        }
                    }
                }
            });
        });
        if let Some(t) = seek {
            (time, playing) = (t, false);
        }
        let at = x(time);
        let p = ui.painter();
        p.vline(at, egui::Rangef::new(ruler.top() + 10.0, r.bottom() - 10.0), Stroke::new(2.0, ORANGE));
        p.circle_filled(pos2(at, ruler.top() + 9.0), 5.5, ORANGE);
        let t = self.stage.trial.as_mut().unwrap();
        let moved = t.time != time;
        (t.playing, t.pace) = (playing, pace);
        if moved {
            self.stage.seek(time);
        }
    }

    fn motion_grip(&mut self, ui: &Ui, r: Rect, what: Grip, v: f32, scale: f32, about: &str) -> Option<f32> {
        let a = ui.interact(r, ui.scope_id().with(format!("{what:?}")), Sense::drag());
        if a.hovered() || a.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let c = self.colours;
        let (at, started, stopped, dragged) = (a.interact_pointer_pos(), a.drag_started(), a.drag_stopped(), a.dragged());
        a.on_hover_ui(|ui| w::tip(ui, &c, about));
        let m = at?;
        if started {
            self.motions.pull = Some((what, v, m.x));
        }
        let (_, old, from) = self.motions.pull.filter(|p| p.0 == what)?;
        if stopped {
            self.motions.pull = None;
        }
        dragged.then(|| ((old + (m.x - from) * scale) * 100.0).round() / 100.0)
    }

    fn motion_settings(&mut self, ui: &mut Ui, doc: &mut Doc, e: &mut Recipe, actions: &mut Vec<Action>) {
        let c = self.colours;
        let own = self.motions.all.clone().unwrap_or_default();
        let all = || names(&own);
        let now = self.stage.trial.as_ref().map_or(0.0, |t| t.time);
        let long = self.stage.trial.as_ref().map_or(1.0, |t| t.seconds);

        w::section(ui, &c, "Movement", icon::MOTION, true, |ui| {
            if let Some(v) = &mut e.steps {
                w::slider_to(ui, &c, "Speed", "Steps are made for this speed: walking, jogging or a sprint", v, (0.5, 9.0), (0.3, 12.0), " m/s", None);
            } else {
                let list = all();
                if let Some(i) = w::list(ui, &c, "Made from", "The motion that this one begins with", &spoken(&e.motion), &list) {
                    let new = Recipe::plain(&list[i].0);
                    (e.motion, e.repeat, e.from, e.to) = (new.motion, new.repeat, 0.0, None);
                }
            }
            w::slider_to(ui, &c, "Pace", "How fast it is played. A motion looks most natural near 1", &mut e.pace, (0.5, 2.0), (0.1, 5.0), "", Some(1.0));
            if e.steps.is_none() {
                w::switch(ui, &c, "Goes round", "Finds two equal moments of the steps and repeats what is between them", &mut e.repeat);
            }
            w::switch(ui, &c, "Mirrored", "Left and right change places", &mut e.mirror);
        });
        w::section(ui, &c, "How they move", icon::BODY, true, |ui| {
            w::slider_to(ui, &c, "Lean", "How far the upper body leans ahead", &mut e.lean, (-20.0, 35.0), (-45.0, 60.0), "°", Some(0.0));
            w::slider_to(ui, &c, "Arms", "How much the arms swing", &mut e.arms, (0.0, 2.0), (0.0, 2.5), "", Some(1.0));
            w::slider_to(ui, &c, "Bounce", "How much the hips go up and down with the steps", &mut e.bounce, (0.0, 2.0), (0.0, 2.5), "", Some(1.0));
            w::slider_to(ui, &c, "Low", "How much lower they go, as in sneaking", &mut e.low, (0.0, 0.3), (-0.05, 0.6), " m", Some(0.0));
            w::slider_to(ui, &c, "Feet apart", "How much further the feet are from each other", &mut e.wide, (0.0, 0.2), (-0.1, 0.5), " m", Some(0.0));
            w::slider(ui, &c, "Fists", "How far the hands are closed", &mut e.fists, (0.0, 1.0), "", Some(0.0));
        });
        w::section(ui, &c, "Single joints", icon::WRENCH, !e.edits.is_empty(), |ui| {
            let list: Vec<(String, String)> = EDITS.iter().map(|j| (said(j), if e.edits.iter().any(|x| x.joint.eq_ignore_ascii_case(j)) { "Changed".into() } else { String::new() })).collect();
            if let Some(i) = w::list(ui, &c, "Joint", "Which part of the body to turn", &said(self.motions.joint), &list) {
                self.motions.joint = EDITS[i];
            }
            let joint = self.motions.joint;
            let old = e.edits.iter().find(|x| x.joint.eq_ignore_ascii_case(joint));
            let round = (e.steps.is_some() || e.repeat).then_some(long);
            let at = old.filter(|x| !x.keys.is_empty()).map_or(Vec3::ZERO, |x| held(&x.keys, now, round));
            if old.is_none() {
                w::choice(ui, &c, "Change it", &mut self.motions.brief, &[(true, "For a moment"), (false, "All the time")]);
            }
            let mut v = at.to_array();
            let mut any = false;
            for (i, (name, hint)) in [("Ahead", "Turns to the front. An arm that hangs down is lifted by less than 0"), ("Left", "Turns to the left, as the body sees it"), ("Sideways", "Tips over to the left")].into_iter().enumerate() {
                any |= w::slider_to(ui, &c, name, hint, &mut v[i], (-90.0, 90.0), (-180.0, 180.0), "°", Some(0.0));
            }
            if any {
                // So that it is this moment that changes.
                if let Some(t) = &mut self.stage.trial {
                    t.playing = false;
                }
                set_key(e, joint, now, v, self.motions.brief.then_some(long));
            }
            if let Some(i) = e.edits.iter().position(|x| x.joint.eq_ignore_ascii_case(joint)) {
                let here = e.edits[i].keys.iter().position(|k| (k[0] - now).abs() < 0.02);
                ui.horizontal(|ui| {
                    if let Some(k) = here {
                        if w::small(ui, &c, "Remove this key", "").clicked() {
                            e.edits[i].keys.remove(k);
                        }
                    } else if w::small(ui, &c, "Hold it here", "A key with what it is at this moment").clicked() {
                        set_key(e, joint, now, at.to_array(), None);
                    }
                    if w::small(ui, &c, "As it was", "Takes away every change to this joint").clicked() {
                        e.edits[i].keys.clear();
                    }
                });
                e.edits.retain(|x| !x.keys.is_empty());
            }
        });
        w::section(ui, &c, "What comes after", icon::RIGHT, !e.then.is_empty(), |ui| {
            let mut gone = None;
            for (i, n) in e.then.iter_mut().enumerate() {
                ui.push_id(("then", i), |ui| {
                    let list = all();
                    let long = self.motions.length(&doc.root, &n.motion);
                    if let Some(k) = w::list(ui, &c, &format!("{}.", i + 2), "", &spoken(&n.motion), &list) {
                        (n.motion, n.from, n.to) = (list[k].0.clone(), 0.0, None);
                    }
                    part_of(ui, &c, &mut n.from, &mut n.to, long);
                    w::slider_to(ui, &c, "Blend", "Seconds in which one goes over into the other", &mut n.blend, (0.0, 1.0), (0.0, 3.0), " s", Some(0.3));
                    w::switch(ui, &c, "Mirrored", "Left and right change places", &mut n.mirror);
                    if w::small(ui, &c, "Take it away", "").clicked() {
                        gone = Some(i);
                    }
                    w::gap_line(ui, &c);
                });
            }
            if let Some(i) = gone {
                e.then.remove(i);
            }
            if e.then.len() < 12 {
                let list = all();
                if let Some(i) = w::list(ui, &c, "", "", "Add a motion", &list) {
                    e.then.push(Next { motion: list[i].0.clone(), pace: 1.0, blend: 0.3, ..Default::default() });
                }
            }
        });
        w::section(ui, &c, "Over it", icon::SPLIT, !e.over.is_empty(), |ui| {
            let mut gone = None;
            for (i, o) in e.over.iter_mut().enumerate() {
                ui.push_id(("over", i), |ui| {
                    let list = all();
                    let long = self.motions.length(&doc.root, &o.motion);
                    if let Some(k) = w::list(ui, &c, "Motion", "", &spoken(&o.motion), &list) {
                        (o.motion, o.from, o.to) = (list[k].0.clone(), 0.0, None);
                    }
                    let parts: Vec<(String, String)> = PARTS.iter().map(|p| (p.1.to_string(), String::new())).collect();
                    let now = PARTS.iter().find(|p| p.0 == o.part).map_or("", |p| p.1);
                    if let Some(k) = w::list(ui, &c, "Part", "The part of the body that follows it", now, &parts) {
                        o.part = PARTS[k].0;
                    }
                    part_of(ui, &c, &mut o.from, &mut o.to, long);
                    w::slider(ui, &c, "Amount", "How much of it is seen", &mut o.amount, (0.0, 1.0), "", Some(1.0));
                    w::slider_to(ui, &c, "Blend", "Seconds in which it comes and goes", &mut o.blend, (0.0, 1.0), (0.0, 3.0), " s", Some(0.3));
                    w::switch(ui, &c, "Mirrored", "Left and right change places", &mut o.mirror);
                    if w::small(ui, &c, "Take it away", "").clicked() {
                        gone = Some(i);
                    }
                    w::gap_line(ui, &c);
                });
            }
            if let Some(i) = gone {
                e.over.remove(i);
            }
            if e.over.len() < 12 {
                let list = all();
                if let Some(i) = w::list(ui, &c, "", "", "Add a motion for a part of the body", &list) {
                    // Somebody who waves does so with one arm.
                    let part = if list[i].1.starts_with("Gestures") { Part::Arms } else { Part::Upper };
                    e.over.push(Over { motion: list[i].0.clone(), part, at: if now < long - 0.3 { now } else { 0.0 }, amount: 1.0, blend: 0.3, ..Default::default() });
                }
            }
        });
        let figure = self.motions.figure.clone();
        let who = if figure.starts_with(crate::kit::PREFIX) { "The usual figure".into() } else { spoken(&figure) };
        let given = give::given(&doc.root);
        w::section(ui, &c, "What they have been given", icon::PEOPLE, true, |ui| {
            let mut none = true;
            for (model, name) in [(figure.as_str(), who.as_str()), (give::EVERYBODY, "Everybody")] {
                for (call, motion) in given.get(model).into_iter().flatten() {
                    none = false;
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                    let a = look::tap(ui, &format!("Open {call} of {name}"), Rect::from_min_max(r.min, r.max - vec2(40.0, 0.0)));
                    let p = ui.painter();
                    p.rect_filled(a.rect, round(10.0), c.fill.gamma_multiply(look::lit(ui, &a)));
                    let t = look::text(p, pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, call, 14.0, 600.0, c.ink);
                    look::short(p, pos2(t.right() + 8.0, r.center().y), &format!("{}, {name}", spoken(motion)), 13.0, 450.0, c.muted, (a.rect.right() - t.right() - 14.0).max(1.0));
                    if a.clicked() && let Err(e) = self.open_motion(doc, motion) {
                        actions.push(Action::Note(e));
                    }
                    if w::tool(ui, &c, pos2(r.right() - 20.0, r.center().y), &format!("Take {call} away from {name}"), "", icon::CLOSE, false)
                        && let Err(e) = tools::hand(doc, model, call, None)
                    {
                        actions.push(Action::Note(e));
                    }
                }
            }
            if none {
                w::about(ui, &c, &format!("{who} moves as usual. Give them this motion with the button at the top, and they play it in the game."));
            }
        });
    }

    /// The name, and what can be done with the whole motion.
    fn motion_head(&mut self, ui: &mut Ui, head: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        let y = head.center().y;
        let (name, own) = (self.motions.name.clone(), self.motions.own);
        let r = Rect::from_min_max(pos2(head.right() - 92.0, y - 23.0), pos2(head.right(), y + 23.0));
        ui.painter().rect_filled(r, round(23.0), c.panel);
        let can = [!self.motions.back.is_empty(), !self.motions.forth.is_empty()];
        for (i, (words, keys, path)) in [("Undo", "Ctrl Z", icon::UNDO), ("Redo", "Ctrl Y", icon::REDO)].into_iter().enumerate() {
            if w::tool_if(ui, &c, pos2(r.left() + 25.0 + i as f32 * 42.0, y), words, keys, path, can[i]) {
                self.turn_back(doc, i == 1, actions);
            }
        }
        let figure = self.motions.figure.clone();
        let block = figure.starts_with(crate::kit::PREFIX);
        let who = if block { "everybody".to_string() } else { spoken(&figure) };
        let (a, q) = look::pill(ui, &c, pos2(r.left() - 10.0, y - 21.0), true, 42.0, Kind::Hot, Some(icon::CHECK), if head.width() > 760.0 { "Give it to somebody" } else { "Give" });
        w::menu(&c, &a, 300.0, |ui| {
            w::title(ui, &c, &format!("{} plays it as", if block { "Everybody".into() } else { who.clone() }));
            let mine = spoken(&name).split_whitespace().map(|t| t[..1].to_uppercase() + &t[1..]).collect::<String>();
            let model = if block { give::EVERYBODY } else { &figure };
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let has = give::given(&doc.root).get(model).cloned().unwrap_or_default();
                for (call, hint) in std::iter::once((mine.as_str(), "For scripts and cutscenes, under its own name")).chain(CALLS) {
                    let on = has.get(call).is_some_and(|m| m.eq_ignore_ascii_case(&name));
                    if w::entry(ui, &c, call, hint, on) {
                        actions.push(Action::Note(match tools::hand(doc, model, call, (!on).then_some(name.as_str())) {
                            Ok(()) if on => format!("{call} is as it was"),
                            Ok(()) => format!("{} has {} as {call}", if block { "Everybody" } else { &who }, spoken(&name)),
                            Err(e) => e,
                        }));
                    }
                }
            });
        });
        let (b, q) = look::pill(ui, &c, pos2(q.left() - 8.0, y - 21.0), true, 42.0, Kind::Plain, Some(icon::IMPORT), "Import");
        if b.on_hover_ui(|ui| w::tip(ui, &c, "A recording from another program: BVH, FBX, GLB or glTF, of anybody with arms and legs")).clicked() {
            actions.push(Action::ChooseMotion);
        }
        let mut x = head.left();
        if let Some(t) = &mut self.motions.rename {
            let f = Rect::from_min_size(pos2(x, y - 20.0), vec2(220.0, 40.0));
            let a = w::field(ui, &Palette { fill: c.panel, ..c }, f, t, "Name of this motion", None);
            if !a.has_focus() && !a.lost_focus() {
                a.request_focus();
            }
            if a.lost_focus() {
                let new = crate::surface::tidy_name(t.trim());
                let keep = !ui.input(|i| i.key_pressed(Key::Escape));
                self.motions.rename = None;
                if keep && !new.is_empty() && new != name {
                    match tools::rename(doc, &name, &new).and_then(|()| self.open_motion(doc, &new)) {
                        Ok(()) => self.motions.changed(),
                        Err(e) => actions.push(Action::Note(e)),
                    }
                }
            }
            return;
        }
        let g = look::galley(ui.painter(), &spoken(&name), 21.0, 650.0, c.ink, (q.left() - x - 120.0).max(60.0));
        let title = Rect::from_min_size(pos2(x, y - g.size().y * 0.5), g.size());
        ui.painter().galley(title.min, g, c.ink);
        x = title.right() + 8.0;
        if own {
            let t = look::text(ui.painter(), pos2(x + 11.0, y + 1.0), Align2::LEFT_CENTER, "Yours", 12.5, 600.0, w::warm(&c));
            ui.painter().rect_stroke(t.expand2(vec2(9.0, 4.0)), round(12.0), Stroke::new(1.0, ORANGE.gamma_multiply(0.6)), StrokeKind::Inside);
            x = t.right() + 15.0;
        }
        let more = look::tap(ui, "More about this motion", Rect::from_center_size(pos2(x + 17.0, y), Vec2::splat(34.0)));
        ui.painter().rect_filled(more.rect, round(17.0), c.ink.gamma_multiply(0.08 * look::lit(ui, &more)));
        look::icon(ui.painter(), icon::MORE, more.rect.center(), 18.0, 2.8, c.ink);
        w::menu(&c, &more, 260.0, |ui| {
            if w::row(ui, &c, "Make a copy", Some(icon::COPY), "", "", false) {
                let new = self.motions.free(&doc.root, &name);
                // Of an imported one the copy is made from it, and of any other it has the same settings.
                let now = self.motions.now.clone();
                match tools::keep(doc, &new, &now).and_then(|_| self.open_motion(doc, &new)) {
                    Ok(()) => self.motions.changed(),
                    Err(e) => actions.push(Action::Note(e)),
                }
            }
            if own && w::row(ui, &c, "Another name", Some(icon::SCRIPT), "", "", false) {
                self.motions.rename = Some(name.clone());
            }
            if own && w::row(ui, &c, "Delete it", Some(icon::TRASH), "", "Whoever has been given it has to give it back first", false) {
                match tools::delete(doc, &name) {
                    Ok(()) => {
                        let from = library::find(&self.motions.now.motion).map_or("Walk", |e| &e.name).to_string();
                        let _ = self.open_motion(doc, &from);
                        self.motions.changed();
                        actions.push(Action::Note(format!("{} is gone", spoken(&name))));
                    }
                    Err(e) => actions.push(Action::Note(e)),
                }
            }
        });
    }

    /// The stage shows what is chosen.
    #[cfg(test)]
    pub fn motion_ready(&self) -> bool {
        self.stage.trial.is_some() && self.motions.making.is_none() && self.motions.shown.as_ref().is_some_and(|s| s.0 == self.motions.name && s.1 == self.motions.now)
    }
}

impl Page {
    fn long(&mut self, root: &std::path::Path, n: &Next) -> f32 {
        (n.to.unwrap_or_else(|| self.length(root, &n.motion)) - n.from).max(0.05) / n.pace.max(0.1)
    }
}

/// From where to where something is used.
fn part_of(ui: &mut Ui, c: &Palette, from: &mut f32, to: &mut Option<f32>, long: f32) {
    let mut end = to.unwrap_or(long);
    if w::slider(ui, c, "From", "The second of it at which it begins", from, (0.0, long), " s", Some(0.0)) {
        *from = from.min(end - 0.1).max(0.0);
    }
    if w::slider(ui, c, "To", "The second of it at which it ends", &mut end, (0.0, long), " s", Some(long)) {
        *to = (end < long - 0.01).then_some(end.max(*from + 0.1));
    }
}

/// Turn a joint at a moment. What is only there for a moment begins and ends shortly before and after it.
fn set_key(e: &mut Recipe, joint: &str, at: f32, v: [f32; 3], brief: Option<f32>) {
    let at = (at * 100.0).round() / 100.0;
    let i = e.edits.iter().position(|x| x.joint.eq_ignore_ascii_case(joint)).unwrap_or_else(|| {
        e.edits.push(Edit { joint: joint.into(), keys: vec![] });
        e.edits.len() - 1
    });
    let keys = &mut e.edits[i].keys;
    if keys.is_empty() && let Some(long) = brief {
        for t in [at - 0.35, at + 0.35] {
            if t > 0.0 && t < long {
                keys.push([(t * 100.0).round() / 100.0, 0.0, 0.0, 0.0]);
            }
        }
    }
    let key = [at, v[0], v[1], v[2]];
    match keys.iter_mut().find(|k| (k[0] - at).abs() < 0.021) {
        Some(k) => *k = key,
        None => keys.push(key),
    }
    keys.sort_by(|a, b| a[0].total_cmp(&b[0]));
}

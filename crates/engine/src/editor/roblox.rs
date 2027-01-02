//! What people need for games on Roblox besides what every game has: their settings in studs, and the side of the export window
//! that makes a place, opens it in Roblox Studio or sends it. Their scripts are in `scripts.rs`, with those of all other games.

use super::Action as Do;
use super::widgets::{self as w, BLUE, EMBER, Kind, LEAF, LINE, ORANGE, Palette, RED, icon, look, round};
use crate::doc::Doc;
use crate::roblox::{moves, publish::Keys};
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// Where people make a key, and what it needs.
const KEYS_PAGE: &str = "https://create.roblox.com/dashboard/credentials";
/// How Roblox Studio lets AI tools in.
const STUDIO_PAGE: &str = "https://create.roblox.com/docs/studio/mcp";

/// What the window has to do for games on Roblox.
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
    Send { live: bool },
}

#[derive(Default)]
pub struct Page {
    key: String,
    place: Option<String>,
    /// The next press puts the game in front of players.
    sure: bool,
    /// Which scene this was last shown for.
    scene: String,
    pub made: Option<(PathBuf, Vec<String>)>,
    /// What didn't come along from a place.
    pub brought: Vec<String>,
    pub said: Option<Result<String, String>>,
    pub sending: Option<Receiver<Result<Value, String>>>,
}

/// The settings of a game for Roblox, in the settings of its scene.
pub(super) fn settings(ui: &mut Ui, c: &Palette, doc: &mut Doc) {
    let Some(old) = doc.scene.roblox.as_deref().cloned() else { return };
    let mut p = old.clone();
    w::about(ui, c, "In studs, as on Roblox: 3 studs are 1 metre.");
    w::slider_to(ui, c, "Walking", "Studs a second. 16 is usual on Roblox", &mut p.walk_speed, (4.0, 60.0), (0.0, 500.0), "", Some(16.0));
    w::slider_to(ui, c, "Jump", "How many studs high. 7.2 is usual", &mut p.jump_height, (0.0, 40.0), (0.0, 300.0), "", Some(7.2));
    w::slider_to(ui, c, "Gravity", "196.2 is usual. Less makes long, floating jumps", &mut p.gravity, (10.0, 400.0), (1.0, 1000.0), "", Some(196.2));
    w::slider_to(ui, c, "Health", "100 is usual", &mut p.health, (10.0, 500.0), (1.0, 1e6), "", Some(100.0));
    w::slider(ui, c, "Back after", "Seconds until somebody who died is there again", &mut p.respawn, (0.0, 20.0), " s", Some(3.0));
    w::slider_to(ui, c, "Camera", "How many studs it can go away. 0.5 keeps the game in first person", &mut p.camera_far, (0.5, 200.0), (0.5, 2000.0), "", Some(128.0));
    w::slider_to(ui, c, "Lowest", "Who falls below this height in studs is out", &mut p.lowest, (-1000.0, 0.0), (-50_000.0, 0.0), "", Some(-200.0));
    w::label(ui, c, "How everybody moves");
    let mut all = vec![("As on Roblox".to_string(), String::new())];
    all.extend(crate::motion::give::own_names(&doc.root).into_iter().map(|n| (n, "From this project".to_string())));
    all.extend(crate::motion::library::all().iter().map(|e| (e.name.clone(), e.group.clone())));
    let others: Vec<String> = p.motions.keys().filter(|k| !moves::USUAL.iter().any(|u| u.0 == *k)).cloned().collect();
    for (call, hint) in moves::USUAL.iter().map(|u| (u.0.to_string(), u.1)).chain(others.into_iter().map(|o| (o, "Scripts play it with the module motions"))) {
        let now = p.motions.get(&call).cloned().unwrap_or_else(|| all[0].0.clone());
        match w::list(ui, c, &call, hint, &now, &all) {
            Some(0) => drop(p.motions.remove(&call)),
            Some(i) => drop(p.motions.insert(call, all[i].0.clone())),
            None => {}
        }
    }
    if let Some(i) = w::list(ui, c, "Another", "A motion that a script plays, such as a wave or a kick", "Choose", &all[1..])
        && p.motions.len() < moves::MOST
    {
        let n = &all[i + 1].0;
        let call: String = n.chars().filter(|c| c.is_ascii_alphanumeric() || " -_".contains(*c)).take(40).collect();
        p.motions.insert(call.trim().into(), n.clone());
    }
    let off = w::wide(ui, c, "Not a Roblox game any more", None, Kind::Plain);
    if off || p != old {
        let _ = doc.edit_all_live(|s, _| {
            s.roblox = (!off).then(|| Box::new(p));
            Ok(())
        });
    }
}

impl Page {
    /// Hear how sending went, and forget what belongs to another game.
    pub(super) fn follow(&mut self, ui: &Ui, doc: &Doc) {
        if let Some(r) = &self.sending {
            match r.try_recv() {
                Ok(Ok(v)) => {
                    self.sending = None;
                    self.said = Some(Ok(format!("Roblox has version {} of your game. {}", v["version"].as_str().unwrap_or("?"), if v["live"] == true { "Players get it from now on." } else { "Players don't see it until you publish it." })));
                }
                Ok(Err(e)) => (self.sending, self.said) = (None, Some(Err(e))),
                Err(TryRecvError::Disconnected) => (self.sending, self.said) = (None, Some(Err("sending was cut off".into()))),
                Err(TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(250)),
            }
        }
        if self.scene != doc.file {
            (self.scene, self.place, self.sure, self.made, self.said) = (doc.file.clone(), None, false, None, None);
        }
    }

    /// The left of the window: what kind of game this is, and how AI can check it.
    pub(super) fn about(&self, ui: &mut Ui, c: &Palette, doc: &mut Doc, actions: &mut Vec<Do>) {
        ui.spacing_mut().item_spacing.y = 8.0;
        let mut on = doc.scene.roblox.is_some();
        if w::switch(ui, c, "A Roblox game", "Play then tries it out as Roblox would, with Roblox's own scripts. Its settings are in those of the scene", &mut on) {
            let _ = doc.edit(|s, _| {
                s.roblox = on.then(Default::default);
                Ok(())
            });
        }
        w::about(ui, c, if on { "Play tries it out as Roblox would. Its scripts are on the page Scripts, and its settings in studs in the settings of the scene." } else { "The map, its light and ready-made things such as coins, doors and checkpoints come along. Railshot's own scripts can't run on Roblox. Switch this on to write Roblox's." });
        w::gap_line(ui, c);
        w::title(ui, c, "Let AI check it");
        w::about(ui, c, "With Roblox Studio on this PC, your AI can open the place there, press Play, walk around and read the errors. Turn on \"Enable Studio as MCP server\" in Studio's Assistant settings, and add the Roblox Studio plugin to Claude.");
        if w::wide(ui, c, "How it works", Some(icon::GLOBE), Kind::Plain) {
            actions.push(Do::Roblox(Ask::Web(STUDIO_PAGE)));
        }
    }

    /// The right of the window: a key and a place, sending, and what there is to know.
    pub(super) fn send(&mut self, ui: &mut Ui, c: &Palette, doc: &Doc, actions: &mut Vec<Do>) {
        let keys = Keys::mine();
        ui.spacing_mut().item_spacing.y = 8.0;
        let notes: Vec<&String> = self.made.iter().flat_map(|m| &m.1).chain(&self.brought).collect();
        if !notes.is_empty() {
            w::title(ui, c, "Good to know");
            for n in notes {
                note(ui, c, ORANGE, icon::STAR, n);
            }
            w::gap_line(ui, c);
        }
        w::title(ui, c, "Straight to Roblox");
        let (has, place) = (keys.has_key(), keys.place(&doc.root, &doc.file));
        if has {
            let mut off = false;
            ui.horizontal(|ui| {
                w::label(ui, c, "Your key is on this PC");
            });
            off |= w::wide(ui, c, "Take the key away", Some(icon::TRASH), Kind::Plain);
            if off {
                self.say(keys.set_key("").map(|()| "The key is gone from this PC".into()));
            }
        } else {
            w::about(ui, c, "It needs a key that you make in Roblox's Creator Hub: give it access to your game, with the permission to write and publish places. It stays on this PC, outside of your project, and AI never sees it.");
            if w::wide(ui, c, "Open the Creator Hub", Some(icon::GLOBE), Kind::Plain) {
                actions.push(Do::Roblox(Ask::Web(KEYS_PAGE)));
            }
            secret(ui, c, &mut self.key, "Paste the key here");
            if !self.key.trim().is_empty() && w::wide(ui, c, "Keep the key", Some(icon::LOCK), Kind::Main) {
                let kept = keys.set_key(&self.key);
                if kept.is_ok() {
                    self.key.clear();
                }
                self.say(kept.map(|()| "The key is kept on this PC".into()));
            }
        }
        w::label(ui, c, "Your game on Roblox: its address, or the number of its place");
        let words = self.place.get_or_insert_with(|| place.map(|p| p.to_string()).unwrap_or_default());
        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
        if w::field(ui, c, q, words, "roblox.com/games/...", None).lost_focus() {
            let words = words.clone();
            match keys.set_place(&doc.root, &doc.file, &words) {
                Ok(p) => self.place = Some(p.map(|p| p.to_string()).unwrap_or_default()),
                Err(e) => self.say(Err(e)),
            }
        }
        if has && place.is_some() {
            if self.sending.is_some() {
                w::about(ui, c, "Sending...");
            } else {
                if w::wide(ui, c, "Send as a new version", Some(icon::SAVE), Kind::Main) {
                    (self.sure, self.said) = (false, None);
                    actions.push(Do::Roblox(Ask::Send { live: false }));
                }
                let words = if self.sure { "Yes, players get it now" } else { "Publish for players" };
                if w::wide(ui, c, words, Some(icon::GLOBE), if self.sure { Kind::Hot } else { Kind::Plain }) {
                    if self.sure {
                        self.said = None;
                        actions.push(Do::Roblox(Ask::Send { live: true }));
                    }
                    self.sure = !self.sure;
                }
            }
        }
        w::gap_line(ui, c);
        w::title(ui, c, "What only Roblox can show");
        for n in ["Several players at once, and how it feels on a phone.", "Sounds, pictures and animations with an id from Roblox.", "Saving, purchases, badges and teleports."] {
            note(ui, c, c.dots, icon::GLOBE, n);
        }
    }

    fn say(&mut self, r: Result<String, String>) {
        self.said = Some(r);
    }

    /// The bottom of the window: how it went, and the buttons for the place.
    pub(super) fn end(&mut self, ui: &mut Ui, c: &Palette, r: Rect, doc: &Doc, actions: &mut Vec<Do>) {
        let p = ui.painter().clone();
        let y = r.top() + 4.0;
        let mut x = r.right();
        let mut pill = |ui: &mut Ui, kind, path, words: &str, ask: Ask| {
            let (a, q) = look::pill(ui, c, pos2(x, y), true, 46.0, kind, Some(path), words);
            x = q.left() - 8.0;
            if a.clicked() {
                actions.push(Do::Roblox(ask));
            }
        };
        if self.made.is_some() {
            pill(ui, Kind::Hot, icon::PLAY, "Open in Roblox Studio", Ask::Studio);
            pill(ui, Kind::Plain, icon::FOLDER, "Show the folder", Ask::Show);
            pill(ui, Kind::Plain, icon::DOWNLOAD, "Make it again", Ask::Export);
        } else {
            pill(ui, Kind::Hot, icon::DOWNLOAD, "Make the place", Ask::Export);
        }
        let (title, more, bad) = match &self.said {
            Some(Err(e)) => ("It didn't work".to_string(), e.clone(), true),
            _ if self.sending.is_some() => ("Sending the place to Roblox".into(), "You can go on working".into(), false),
            Some(Ok(s)) => match s.split_once(", ").or(s.split_once(". ")) {
                Some((a, b)) => (a.to_string(), b.to_string(), false),
                _ => (s.clone(), String::new(), false),
            },
            None => ("A copy for Roblox".into(), format!("It goes to exports/{}.rbxl in your project", doc.file), false),
        };
        let room = x - r.left() - 12.0;
        look::short(&p, pos2(r.left(), y + 12.0), &title, 15.0, 550.0, c.ink, room);
        let g = look::galley(&p, &more, 13.0, 420.0, if bad { w::warm(c) } else { c.muted }, room);
        p.galley(pos2(r.left(), y + 23.0), g, c.muted);
    }
}

/// A small name with a sentence and an icon.
pub(super) fn note(ui: &mut Ui, c: &Palette, color: Color32, path: &str, words: &str) {
    let g = look::galley(ui.painter(), words, 14.0, 430.0, c.ink, ui.available_width() - 44.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y.max(28.0) + 4.0), Sense::hover());
    let p = ui.painter();
    p.circle_filled(r.min + vec2(15.0, 16.0), 13.0, color.gamma_multiply(0.22));
    look::icon(p, path, r.min + vec2(15.0, 16.0), 14.0, 2.0, c.ink);
    p.galley(pos2(r.left() + 40.0, r.top() + 16.0 - (g.size().y * 0.5).min(10.0)), g, c.ink);
}

pub(super) fn button(ui: &Ui, c: &Palette, q: Rect, a: &egui::Response, kind: Kind, path: &str, words: &str) {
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
pub(super) fn secret(ui: &mut Ui, c: &Palette, t: &mut String, hint: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(r, round(w::CORNER), c.fill);
    let inside = Rect::from_min_max(pos2(r.left() + 12.0, r.center().y - 9.0), pos2(r.right() - 10.0, r.center().y + 9.0));
    let edit = TextEdit::singleline(t).id(ui.scope_id().with("secret")).password(true).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).font(FontId::proportional(14.0)).text_color(c.ink).desired_width(inside.width());
    let a = ui.put(inside, edit);
    if t.is_empty() {
        look::text(&p, pos2(inside.left(), r.center().y), Align2::LEFT_CENTER, hint, 14.0, 400.0, c.muted);
    }
    if a.has_focus() {
        p.rect_stroke(r, round(w::CORNER), Stroke::new(2.0, ORANGE), StrokeKind::Inside);
    }
}
